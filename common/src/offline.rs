//! In-process practice host. Its only inputs are admitted commands and elapsed time.
//! There is no transport, account backend, persistence, or wall-clock polling.
use crate::{
    bots::BotControllers,
    combat_feedback::CombatLog,
    game_world::GameWorld,
    host::CombatHost,
    match_rules::{MatchMode, MatchRules},
};
use shared::clock::Instant;
#[cfg(any(test, feature = "test-support"))]
use shared::{HeroClass, map::Team, prematch::Role};
use shared::{
    bot_profile::BotDifficulty,
    debug::{DebugAccess, DebugCommand, OFFLINE_PRACTICE_MODE},
    handheld::HandheldSelection,
    protocol::{JoinRejection, SnapshotMeta},
    wire::{ClientPacket, GameState, ServerPacket},
};
use std::{net::SocketAddr, time::Duration};
pub const START_LEVEL: u32 = 6;
pub const EPOCH: u64 = u64::MAX;
pub const LOCAL_ADDR: SocketAddr =
    SocketAddr::new(std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST), 0);
pub(crate) fn prepare_practice_kit(player: &mut crate::entities::ConnectedPlayer) {
    while player.hero.progress.level < START_LEVEL {
        let xp = player.hero.progress.next_level_xp;
        crate::progression::grant_player_xp(&mut player.hero, xp);
    }
    crate::bots::auto_rank_skills(player);
    player.hero.hp = player.hero.max_hp;
    player.hero.mana = player.hero.max_mana;
}

pub struct PracticeSession {
    pub world: GameWorld,
    pub bots: BotControllers,
    pub combat_log: CombatLog,
    pub now: Instant,
    pub match_id: u64,
    tick: u64,
    error: Option<JoinRejection>,
    /// Behaviour level of both teams' bots. A local practice setting, so it
    /// survives Leave and Rematch; Elite until the host sets it.
    bot_difficulty: BotDifficulty,
}
impl PracticeSession {
    pub fn new(now: Instant) -> Self {
        Self::with_map(Default::default(), now)
    }

    pub fn new_aram(now: Instant) -> Self {
        Self::with_map(shared::map::ResolvedMap::aram(), now)
    }

    fn with_map(map: shared::map::ResolvedMap, now: Instant) -> Self {
        Self {
            world: GameWorld::new(map, now),
            bots: Default::default(),
            combat_log: Default::default(),
            now,
            match_id: 1,
            tick: 0,
            error: None,
            bot_difficulty: BotDifficulty::Elite,
        }
    }
    pub fn bot_difficulty(&self) -> BotDifficulty {
        self.bot_difficulty
    }
    /// Set the level of both teams' bots, retuning live bots in place.
    pub fn set_bot_difficulty(&mut self, level: BotDifficulty) {
        self.bot_difficulty = level;
        for team in [shared::map::Team::Green, shared::map::Team::Blue] {
            self.bots.set_difficulty(team, level, &self.world.players);
        }
    }
    /// A fresh round keeping the local settings.
    fn reset_for_round(&mut self, round: u64) {
        let level = self.bot_difficulty;
        *self = Self::with_map(self.world.map_config.clone(), self.now);
        self.match_id = round;
        self.set_bot_difficulty(level);
    }
    pub fn host(&mut self) -> CombatHost<'_> {
        let team_size = if self.world.map_layout.is_aram() {
            3
        } else {
            5
        };
        CombatHost {
            world: &mut self.world,
            bots: &mut self.bots,
            combat_log: &mut self.combat_log,
            rules: MatchRules::for_mode(MatchMode::Practice, team_size),
            match_id: self.match_id,
        }
    }
    pub fn reject_join(&mut self, reason: JoinRejection) {
        self.error = Some(reason);
    }

    /// Fill the bundled avatar before checking the associated cosmetics.
    pub fn normalize_join(&self, packet: &mut ClientPacket) {
        if !self.world.map_layout.is_aram() {
            return;
        }
        let ClientPacket::Join {
            hero_class, avatar, ..
        } = packet
        else {
            return;
        };
        if avatar.is_none() {
            *avatar = Some(hero_class.default_avatar_slug().into());
        }
    }

    /// Avatar entitlement/asset admission is supplied by the UI host before this call.
    pub fn command(&mut self, mut packet: ClientPacket) {
        self.normalize_join(&mut packet);
        if let Some(debug) = DebugCommand::from_packet(&packet) {
            if self.world.map_layout.is_aram() {
                return;
            }
            match debug {
                DebugCommand::Practice(command) => {
                    let now = self.now;
                    self.host()
                        .handle_practice_command(LOCAL_ADDR, command, now);
                    self.register_scoreboard();
                }
                DebugCommand::GodMode(enabled) => {
                    if let Some(p) = self.world.players.get_mut(&LOCAL_ADDR) {
                        p.modifiers.god_mode = enabled;
                        p.modifiers.infinite_resource = enabled;
                        if enabled {
                            p.hero.hp = p.hero.max_hp;
                            p.hero.mana = p.hero.max_mana;
                            p.timers.respawn_at = None;
                        }
                    }
                }
                DebugCommand::SpeedBoost(enabled) => {
                    if let Some(p) = self.world.players.get_mut(&LOCAL_ADDR) {
                        p.modifiers.move_speed_mult = if enabled {
                            crate::balance::DEBUG_SPEED_MULTIPLIER
                        } else {
                            1.0
                        };
                    }
                }
            }
            return;
        }
        match packet {
            ClientPacket::Join {
                handheld,
                team,
                character,
                hero_class,
                avatar,
                sprite_character,
                ..
            } => {
                if self
                    .world
                    .players
                    .get(&LOCAL_ADDR)
                    .is_some_and(|p| p.joined)
                {
                    return;
                }
                if !handheld.compatible(hero_class) {
                    self.reject_join(JoinRejection::AvatarNotAuthorized);
                    return;
                }
                self.error = None;
                self.world.ensure_connected(LOCAL_ADDR, self.now);
                let p = self.world.players.get_mut(&LOCAL_ADDR).unwrap();
                crate::session::handle_join_request_with_sprite(
                    p,
                    team,
                    character,
                    hero_class,
                    avatar.as_deref(),
                    sprite_character.as_deref(),
                    &self.world.map_layout,
                    self.now,
                );
                let handheld = if handheld.allowed_in_match() {
                    handheld
                } else {
                    HandheldSelection::ClassDefault
                };
                p.hero.identity.handheld = if self.world.map_layout.is_aram() {
                    crate::aram::handheld(hero_class, handheld)
                } else {
                    handheld
                };
                prepare_practice_kit(p);
                self.start_round();
            }
            ClientPacket::Leave => self.reset_for_round(self.match_id + 1),
            ClientPacket::RequestRematch => {
                // A late/repeated Play Again must never reset a running round.
                // Match the authoritative server's terminal-only transition.
                if !matches!(self.world.game_state, GameState::Victory { .. }) {
                    return;
                }
                let Some(player) = self.world.players.get(&LOCAL_ADDR).filter(|p| p.joined) else {
                    return;
                };
                let identity = &player.hero.identity;
                let join = ClientPacket::Join {
                    handheld: identity.handheld.clone(),
                    prematch: false,
                    team: identity.team,
                    character: identity.character,
                    hero_class: identity.hero_class,
                    avatar: identity.avatar.clone(),
                    sprite_character: identity.sprite_character.clone(),
                    session_id: None,
                    passport_ticket: None,
                };
                self.reset_for_round(self.match_id + 1);
                self.command(join);
            }
            packet => {
                crate::command::apply(
                    &mut self.world,
                    LOCAL_ADDR,
                    &packet,
                    EPOCH,
                    self.match_id,
                    self.now,
                );
            }
        }
    }
    /// The round start a `Join` triggers: Running, the first wave timer, the
    /// boss schedule and the started ledger, then the practice bots, each on
    /// the scoreboard.
    fn start_round(&mut self) {
        self.start_round_with(|host, now| host.fill_practice_bots(now));
    }
    fn start_round_with(&mut self, spawn_bots: impl FnOnce(&mut CombatHost<'_>, Instant)) {
        self.world.game_state = GameState::Running;
        let (interval, initial_delay) =
            crate::world::minion_wave_timing(self.world.map_layout.is_aram());
        self.world.last_wave_spawn_at = self.now - (interval - initial_delay);
        crate::neutrals::schedule_boss_spawns(&mut self.world.neutrals, self.now);
        self.combat_log
            .ledger
            .begin(Vec::new())
            .expect("fresh practice ledger");
        let now = self.now;
        spawn_bots(&mut self.host(), now);
        self.register_scoreboard();
    }
    /// A human-less round for the difficulty simulator
    /// (docs/plans/bot-personas.md, S3): the round start a `Join` performs,
    /// with each team's bots at its own level, Green then Blue. The levels
    /// are the teams' own, not the practice setting, so they do not survive
    /// Leave or Rematch.
    #[cfg(any(test, feature = "test-support"))]
    pub fn bots_only(now: Instant, levels: [BotDifficulty; 2]) -> Self {
        let mut practice = Self::with_team_levels(now, levels);
        practice.start_round();
        practice
    }

    /// A human-less 5v5 round with explicit picks for Green then Blue.
    /// Each roster follows `Role::ALL` order and each pick must match its role.
    #[cfg(any(test, feature = "test-support"))]
    pub fn bots_with_rosters(
        now: Instant,
        levels: [BotDifficulty; 2],
        rosters: [[HeroClass; 5]; 2],
    ) -> Self {
        let mut practice = Self::with_team_levels(now, levels);
        practice.start_round_with(|host, now| {
            for (team, roster) in [Team::Green, Team::Blue].into_iter().zip(rosters) {
                for (role, class) in Role::ALL.into_iter().zip(roster) {
                    assert_eq!(class.primary_role(), role, "{class:?} in {team:?} roster");
                    host.spawn_roster_bot(team, class, role, now)
                        .expect("fresh practice roster has room for both teams");
                }
            }
        });
        practice
    }

    #[cfg(any(test, feature = "test-support"))]
    fn with_team_levels(now: Instant, levels: [BotDifficulty; 2]) -> Self {
        let mut practice = Self::new(now);
        for (team, level) in [Team::Green, Team::Blue].into_iter().zip(levels) {
            practice
                .bots
                .set_difficulty(team, level, &practice.world.players);
        }
        practice
    }
    pub fn advance(&mut self, dt: f32) {
        let dt = if dt.is_finite() {
            dt.clamp(0.0, 0.1)
        } else {
            0.0
        };
        self.now += Duration::from_secs_f32(dt);
        self.tick += 1;
        crate::tick::prepare(&mut self.world, &mut self.combat_log, self.now, dt);
        crate::tick::skills(&mut self.world, &mut self.combat_log, self.now, dt);
        let now = self.now;
        self.host().simulate_bots(now, dt);
        crate::tick::finish(
            &mut self.world,
            &mut self.combat_log,
            self.now,
            dt,
            dt,
            Default::default(),
        );
    }
    fn register_scoreboard(&mut self) {
        for p in self.world.players.values().filter(|p| p.joined) {
            let _ = self
                .combat_log
                .ledger
                .register(shared::career::ParticipantResult {
                    input_kind: Default::default(),
                    participation: None,
                    player_id: p.hero.identity.id,
                    is_bot: p.hero.identity.is_bot,
                    bot_persona: p.bot_persona.map(|persona| persona.slug().to_owned()),
                    profile_id: None,
                    nickname: if p.hero.identity.is_bot {
                        p.display_nickname()
                    } else {
                        format!("Practice {}", p.hero.identity.id)
                    },
                    team: p.hero.identity.team,
                    hero_class: p.hero.identity.hero_class,
                    character: "ipfs".into(),
                    avatar: p.hero.identity.avatar.clone(),
                    sprite_character: p.hero.identity.sprite_character.clone(),
                    stats: shared::career::MatchStats {
                        final_level: p.hero.progress.level,
                        ..Default::default()
                    },
                    disconnected: false,
                    rating: None,
                    progression_xp_gained: 0,
                });
        }
    }
    pub fn snapshot(&mut self) -> ServerPacket {
        let world = &self.world;
        let now = self.now;
        let local = world.players.get(&LOCAL_ADDR);
        let your_id = local.map_or(0, |p| p.hero.identity.id);
        for p in world.players.values().filter(|p| p.joined) {
            self.combat_log
                .ledger
                .update_player(p.hero.identity.id, p.hero.progress.level, false);
            self.combat_log
                .ledger
                .update_earned_gold(p.hero.identity.id, p.economy.earned_gold);
        }
        let mut structures: Vec<_> = world
            .structures
            .values()
            .filter(|s| s.state.hp > 0.0)
            .map(|s| {
                let mut s = s.state.clone();
                s.protected = crate::sim::towers::structure_is_protected(&world.structures, s.id);
                s
            })
            .collect();
        structures.sort_by_key(|s| s.id);
        let mut minions: Vec<_> = world
            .minions
            .values()
            .filter(|m| m.state.hp > 0.0)
            .map(|m| m.state.clone())
            .collect();
        minions.sort_by_key(|m| m.id);
        let mut neutrals: Vec<_> = world
            .neutrals
            .values()
            .filter(|n| n.dead_until.is_none() && n.state.hp > 0.0)
            .map(|n| n.state.clone())
            .collect();
        neutrals.sort_by_key(|n| n.id);
        let mut projectiles: Vec<_> = world
            .projectiles
            .values()
            .map(|p| p.state.clone())
            .collect();
        projectiles.sort_by_key(|p| p.id);
        let mut packet = ServerPacket::Snapshot {
            vision: None,
            sandbox: None,
            debug_access: local
                .filter(|p| p.joined && !world.map_layout.is_aram())
                .map(|_| DebugAccess {
                    toggles: true,
                    practice: true,
                }),
            match_mode: OFFLINE_PRACTICE_MODE.into(),
            geometry_id: world.map_config.geometry_id.clone(),
            map_profile: world.map_config.map_profile.clone(),
            meta: SnapshotMeta::new(EPOCH, self.match_id, self.tick),
            join_error: self.error,
            your_id,
            players: crate::snapshot::build_players_snapshot(world, Some(your_id), now),
            scoreboard: self.combat_log.ledger.live_scoreboard().map(|mut board| {
                crate::match_stats::update_live_timers(&mut board, world, now);
                board
            }),
            prematch: None,
            skill_effects: crate::skills::effects(world, now),
            projectiles,
            combat_events: self.combat_log.snapshot(now),
            structures,
            minions,
            neutrals,
            team_buffs: world.team_buffs.snapshot(now),
            forest_pickups: if world.map_layout.is_aram() {
                Vec::new()
            } else {
                world.forest_pickups.snapshot(&world.game_state)
            },
            game_state: world.game_state.clone(),
            rematch_in_secs: None,
        };
        if let Some(local) = local {
            crate::vision::filter_snapshot(&mut packet, local, world, now);
        }
        packet
    }
}

#[cfg(test)]
mod tests {
    mod aram_role_tests;
    use super::*;
    use shared::{
        HeroClass,
        map::Team,
        practice::PracticeCommand,
        wire::{CharacterChoice, TargetId, TargetKind},
    };
    fn join(class: HeroClass) -> ClientPacket {
        ClientPacket::Join {
            handheld: Default::default(),
            prematch: false,
            team: Team::Green,
            character: CharacterChoice::Ipfs,
            hero_class: class,
            avatar: None,
            sprite_character: None,
            session_id: None,
            passport_ticket: None,
        }
    }
    fn joined(class: HeroClass) -> PracticeSession {
        let mut p = PracticeSession::new(Instant::now());
        p.command(join(class));
        p.command(ClientPacket::Practice {
            command: PracticeCommand::ClearBots,
        });
        p
    }
    fn run(p: &mut PracticeSession, seconds: f32) {
        for _ in 0..(seconds / 0.05).ceil() as u32 {
            p.advance(0.05);
        }
    }

    #[test]
    fn cleric_legacy_cast_packets_protect_allies_offline() {
        let mut practice = PracticeSession::new(Instant::now());
        practice.command(join(HeroClass::Cleric));
        let local = &practice.world.players[&LOCAL_ADDR].hero;
        let target = TargetId {
            kind: TargetKind::Player,
            id: local.identity.id,
        };
        let (x, z) = (local.x, local.z);
        let ally_addr = practice
            .world
            .players
            .iter()
            .filter(|(addr, player)| {
                **addr != LOCAL_ADDR && player.hero.identity.team == Team::Green
            })
            .min_by_key(|(_, player)| player.hero.identity.id)
            .map(|(&addr, _)| addr)
            .unwrap();
        let ally = &mut practice.world.players.get_mut(&ally_addr).unwrap().hero;
        ally.x = x + 2.0;
        ally.z = z;
        ally.hp = 20.0;
        practice.command(ClientPacket::Cast { target, slot: 1 });
        assert!(practice.world.players[&ally_addr].hero.hp > 20.0);
        practice.now += Duration::from_secs(1);
        practice.command(ClientPacket::Cast { target, slot: 3 });
        assert!(
            crate::skills::state(&practice.world.players[&ally_addr], practice.now)
                .is_some_and(|state| state.shield_hp > 0.0)
        );
    }

    #[test]
    fn incompatible_handheld_is_rejected_before_join_and_can_be_retried() {
        use shared::handheld::HandheldSelection;
        let mut practice = PracticeSession::new(Instant::now());
        let equipped = |id: &str| {
            let mut packet = join(HeroClass::Wildspark);
            let ClientPacket::Join { handheld, .. } = &mut packet else {
                unreachable!()
            };
            *handheld = HandheldSelection::Item(id.into());
            packet
        };
        practice.command(equipped("forge-sword"));
        assert_eq!(practice.error, Some(JoinRejection::AvatarNotAuthorized));
        assert!(practice.world.players.is_empty());

        practice.command(equipped("wildspark-repeater"));
        assert_eq!(practice.error, None);
        assert_eq!(
            practice.world.players[&LOCAL_ADDR].hero.identity.handheld,
            HandheldSelection::Item("wildspark-repeater".into())
        );
    }

    #[test]
    fn offline_join_with_empty_equipment_uses_the_class_default() {
        for (class, expected) in [
            (HeroClass::Warrior, Some("forge-sword")),
            (HeroClass::Stormfist, None),
        ] {
            let mut practice = PracticeSession::new(Instant::now());
            let mut packet = join(class);
            let ClientPacket::Join { handheld, .. } = &mut packet else {
                unreachable!()
            };
            *handheld = HandheldSelection::Unequipped;
            practice.command(packet);
            let equipped = &practice.world.players[&LOCAL_ADDR].hero.identity.handheld;
            assert_eq!(*equipped, HandheldSelection::ClassDefault);
            assert_eq!(equipped.resolve(class), expected);
        }
    }

    #[test]
    fn aram_runs_three_roles_and_one_mid_wave_per_team() {
        use shared::map::{ARAM_GEOMETRY_ID, Lane};

        let mut p = PracticeSession::new_aram(Instant::now());
        p.command(join(HeroClass::Ranger));
        assert_eq!(p.world.map_config.geometry_id, ARAM_GEOMETRY_ID);
        assert!(p.world.neutrals.is_empty());
        assert!(matches!(p.world.game_state, GameState::Running));
        assert_eq!(p.world.structures.len(), 4);
        for team in [Team::Green, Team::Blue] {
            let players: Vec<_> = p
                .world
                .players
                .values()
                .filter(|player| player.joined && player.hero.identity.team == team)
                .collect();
            assert_eq!(players.len(), 3);
            assert!(shared::aram::STARTER_CLASSES.iter().all(|&class| {
                players
                    .iter()
                    .any(|player| player.hero.identity.hero_class == class)
            }));
            assert!(
                crate::world::build_minion_path(&p.world.map_layout, Lane::Top, team).is_empty()
            );
            assert!(
                crate::world::build_minion_path(&p.world.map_layout, Lane::Bot, team).is_empty()
            );
        }
        let positions: Vec<_> = p
            .world
            .players
            .values()
            .map(|player| (player.hero.identity.id, player.hero.x))
            .collect();
        run(&mut p, 4.0);
        assert_eq!(p.world.minions.len(), 6);
        assert!(
            p.world
                .minions
                .values()
                .all(|minion| minion.path.iter().all(|point| point.z == 0.0))
        );
        assert!(
            p.world
                .players
                .values()
                .filter(|player| player.hero.identity.is_bot)
                .all(|player| {
                    let id = player.hero.identity.id;
                    let from = positions.iter().find(|(other, _)| *other == id).unwrap().1;
                    (player.hero.x - from).abs() > 1.0
                        && p.world
                            .map_layout
                            .navigation()
                            .point_clear([player.hero.x, player.hero.z])
                })
        );
        assert!(
            matches!(p.snapshot(), ServerPacket::Snapshot { forest_pickups, debug_access: None, .. } if forest_pickups.is_empty())
        );
    }

    #[test]
    fn aram_uses_structure_siege_and_keeps_geometry_on_rematch() {
        use crate::sim::towers::apply_structure_damage;
        use shared::map::{ARAM_GEOMETRY_ID, ARAM_NEXUS_X, ARAM_TOWER_X};
        use shared::wire::StructureKind;

        let mut p = PracticeSession::new_aram(Instant::now());
        p.set_bot_difficulty(BotDifficulty::Regular);
        p.command(join(HeroClass::Cleric));
        let assert_objective_spacing = |practice: &PracticeSession| {
            let objective = |team, kind| {
                practice
                    .world
                    .structures
                    .values()
                    .map(|item| &item.state)
                    .find(|state| state.team == team && state.kind == kind)
                    .unwrap()
            };
            let green_nexus = objective(Team::Green, StructureKind::BaseTower);
            let green_tower = objective(Team::Green, StructureKind::Tower);
            let blue_tower = objective(Team::Blue, StructureKind::Tower);
            let blue_nexus = objective(Team::Blue, StructureKind::BaseTower);
            let centers = [
                green_nexus.x,
                green_tower.x,
                0.0,
                blue_tower.x,
                blue_nexus.x,
            ];
            assert_eq!(
                centers,
                [
                    -ARAM_NEXUS_X,
                    -ARAM_TOWER_X,
                    0.0,
                    ARAM_TOWER_X,
                    ARAM_NEXUS_X
                ]
            );
            for pair in centers.windows(2) {
                assert_eq!(pair[1] - pair[0], ARAM_TOWER_X);
            }
            for structure in [green_nexus, green_tower, blue_tower, blue_nexus] {
                assert_eq!(structure.z, 0.0);
            }
            (blue_tower.id, blue_nexus.id)
        };
        let (tower, nexus) = assert_objective_spacing(&p);
        let mut damage = |id| {
            apply_structure_damage(
                &mut p.world.structures,
                id,
                10_000.0,
                Team::Green,
                &mut p.world.game_state,
            )
        };
        assert!(damage(nexus).is_none());
        assert!(damage(tower).is_some());
        assert!(damage(nexus).is_some());
        assert!(matches!(
            p.world.game_state,
            GameState::Victory {
                winner: Team::Green
            }
        ));

        p.command(ClientPacket::RequestRematch);
        assert_eq!(p.match_id, 2);
        assert_eq!(p.bot_difficulty(), BotDifficulty::Regular);
        assert_eq!(p.world.map_config.geometry_id, ARAM_GEOMETRY_ID);
        assert_eq!(p.world.structures.len(), 4);
        assert_objective_spacing(&p);
        assert_eq!(
            p.world
                .players
                .values()
                .filter(|player| player.joined)
                .count(),
            6
        );
        assert_eq!(
            p.world.players[&LOCAL_ADDR].hero.identity.hero_class,
            HeroClass::Cleric
        );
    }

    #[test]
    fn terminal_rematch_is_once_only_and_late_retries_do_not_reset_movement() {
        let mut p = PracticeSession::new(Instant::now());
        p.command(ClientPacket::RequestRematch);
        assert_eq!(p.match_id, 1, "no rematch before joining");
        p.command(join(HeroClass::Wildspark));
        p.command(ClientPacket::RequestRematch);
        assert_eq!(p.match_id, 1, "running round cannot be restarted");
        for round in 2..=4 {
            p.world.game_state = GameState::Victory {
                winner: Team::Green,
            };
            p.command(ClientPacket::RequestRematch);
            assert_eq!(p.match_id, round);
            let before: Vec<_> = p
                .world
                .players
                .values()
                .filter(|p| p.hero.identity.is_bot)
                .map(|p| (p.hero.identity.id, p.hero.x, p.hero.z))
                .collect();
            // Simulate queued repeats arriving over subsequent frames.
            for _ in 0..40 {
                p.command(ClientPacket::RequestRematch);
                p.advance(0.05);
                assert_eq!(p.match_id, round);
            }
            assert!(before.iter().any(|(id, x, z)| {
                p.world
                    .players
                    .values()
                    .any(|p| p.hero.identity.id == *id && (p.hero.x - x).hypot(p.hero.z - z) > 1.0)
            }));
            assert!(matches!(p.world.game_state, GameState::Running));
        }
    }

    #[test]
    fn bot_level_applies_to_both_teams_and_survives_leave_and_rematch() {
        use crate::bots::BotProfile;
        let profiles = |p: &PracticeSession| -> Vec<_> {
            p.world
                .players
                .iter()
                .filter(|(_, player)| player.hero.identity.is_bot)
                .map(|(addr, _)| p.bots.profile(*addr))
                .collect()
        };
        let mut p = PracticeSession::new(Instant::now());
        assert_eq!(p.bot_difficulty(), BotDifficulty::Elite);
        p.command(join(HeroClass::Warrior));
        assert_eq!(profiles(&p).len(), 9);
        assert!(profiles(&p).iter().all(|b| *b == Some(BotProfile::ELITE)));

        p.set_bot_difficulty(BotDifficulty::Regular);
        assert!(profiles(&p).iter().all(|b| *b == Some(BotProfile::REGULAR)));
        p.world.game_state = GameState::Victory {
            winner: Team::Green,
        };
        p.command(ClientPacket::RequestRematch);
        assert_eq!(p.match_id, 2);
        assert_eq!(profiles(&p).len(), 9);
        assert!(profiles(&p).iter().all(|b| *b == Some(BotProfile::REGULAR)));
        p.command(ClientPacket::Leave);
        p.command(join(HeroClass::Mage));
        assert_eq!(p.bot_difficulty(), BotDifficulty::Regular);
        assert_eq!(profiles(&p).len(), 9);
        assert!(profiles(&p).iter().all(|b| *b == Some(BotProfile::REGULAR)));
    }

    #[test]
    fn repeated_practice_keeps_roster_separated_and_movable() {
        let mut p = PracticeSession::new(Instant::now());
        p.command(join(HeroClass::Wildspark));
        let mut previous = Vec::new();
        for _ in 0..3 {
            assert_eq!(p.world.players.values().filter(|p| p.joined).count(), 10);
            let players: Vec<_> = p.world.players.values().filter(|p| p.joined).collect();
            let mut roster: Vec<_> = players
                .iter()
                .map(|p| (p.hero.identity.id, p.hero.identity.hero_class))
                .collect();
            roster.sort_unstable_by_key(|(id, _)| *id);
            let classes: Vec<_> = roster.into_iter().map(|(_, class)| class).collect();
            assert_eq!(
                classes
                    .iter()
                    .copied()
                    .collect::<std::collections::HashSet<_>>()
                    .len(),
                10
            );
            // The selected human keeps the chosen class as bot pools rotate.
            assert_eq!(
                p.world.players[&LOCAL_ADDR].hero.identity.hero_class,
                HeroClass::Wildspark
            );
            assert_ne!(classes, previous);
            previous = classes;
            for (i, a) in players.iter().enumerate() {
                for b in players.iter().skip(i + 1) {
                    assert!(
                        (a.hero.x - b.hero.x).hypot(a.hero.z - b.hero.z)
                            > shared::PLAYER_TARGET_RADIUS * 2.0
                    );
                }
            }
            let before: Vec<_> = players
                .iter()
                .filter(|p| p.hero.identity.is_bot)
                .map(|p| (p.hero.identity.id, p.hero.x, p.hero.z))
                .collect();
            run(&mut p, 2.0);
            assert!(before.iter().any(|(id, x, z)| {
                p.world
                    .players
                    .values()
                    .any(|p| p.hero.identity.id == *id && (p.hero.x - x).hypot(p.hero.z - z) > 1.0)
            }));
            p.world.game_state = GameState::Victory {
                winner: Team::Green,
            };
            p.command(ClientPacket::RequestRematch);
        }
    }

    #[test]
    fn offline_snapshot_carries_public_respawn_countdown() {
        let mut practice = joined(HeroClass::Warrior);
        let player = practice.world.players.get_mut(&LOCAL_ADDR).unwrap();
        let id = player.hero.identity.id;
        player.hero.hp = 0.0;
        player.timers.respawn_at = Some(practice.now + std::time::Duration::from_millis(3400));
        let ServerPacket::Snapshot {
            scoreboard: Some(board),
            ..
        } = practice.snapshot()
        else {
            panic!("joined practice must publish scoreboard");
        };
        assert_eq!(
            board
                .players
                .iter()
                .find(|p| p.player_id == id)
                .unwrap()
                .respawn_remaining_ms,
            3400
        );
    }

    #[test]
    fn offline_practice_zero_cooldown_and_disposable_targets_use_shared_authority() {
        let mut p = joined(HeroClass::Ranger);
        p.world
            .players
            .get_mut(&LOCAL_ADDR)
            .unwrap()
            .timers
            .last_cast_at[0] = Some(p.now);
        p.command(ClientPacket::Practice {
            command: PracticeCommand::SetNoCooldowns { enabled: true },
        });
        assert!(p.world.players[&LOCAL_ADDR].modifiers.no_cooldowns);
        assert!(
            p.world.players[&LOCAL_ADDR]
                .timers
                .last_cast_at
                .iter()
                .all(Option::is_none)
        );
        p.command(ClientPacket::Practice {
            command: PracticeCommand::SetNoCooldowns { enabled: false },
        });
        assert!(!p.world.players[&LOCAL_ADDR].modifiers.no_cooldowns);
        for command in [
            PracticeCommand::SpawnDummy,
            PracticeCommand::SpawnMovingDummy,
            PracticeCommand::SpawnAggressiveDummy,
        ] {
            p.command(ClientPacket::Practice { command });
            let (&addr, _) = p
                .world
                .players
                .iter()
                .find(|(_, player)| player.hero.identity.is_bot)
                .unwrap();
            p.world.players.get_mut(&addr).unwrap().hero.hp = 0.0;
            run(&mut p, 15.0);
            assert!(!p.world.players.contains_key(&addr));
            assert!(
                p.world
                    .players
                    .values()
                    .all(|player| !player.hero.identity.is_bot)
            );
        }
    }

    #[test]
    fn every_class_joins_without_transport_and_publishes_real_kit() {
        for class in HeroClass::ALL {
            let mut p = joined(class);
            let hero = &p.world.players[&LOCAL_ADDR].hero;
            assert_eq!(hero.identity.hero_class, class);
            assert_eq!(hero.progress.level, START_LEVEL);
            assert!(hero.progress.ranks.iter().all(|rank| *rank > 0));
            assert_eq!(
                hero.skills.loadout,
                shared::loadout::preset_for_class(class)
            );
            let ServerPacket::Snapshot {
                players,
                debug_access,
                match_mode,
                ..
            } = p.snapshot()
            else {
                panic!()
            };
            assert_eq!(players.len(), 1);
            assert_eq!(match_mode, OFFLINE_PRACTICE_MODE);
            assert!(debug_access.unwrap().practice);
        }
    }

    #[test]
    fn lane_brush_offline_authority_hides_reveals_and_clears_on_exit() {
        use shared::vision::{HOSTILE_REVEAL_SECS, brush_layout};

        for zone in brush_layout().iter().filter(|zone| zone.id >= 11) {
            let mut p = joined(HeroClass::Ranger);
            p.command(ClientPacket::Practice {
                command: PracticeCommand::SpawnDummy,
            });
            let (&opponent, bot) = p
                .world
                .players
                .iter()
                .find(|(_, player)| player.hero.identity.is_bot)
                .unwrap();
            let bot_id = bot.hero.identity.id;
            assert_eq!(bot.hero.identity.team, Team::Blue);
            let outside = [zone.center[0] + zone.radius + 1.0, zone.center[1]];
            let move_to = |p: &mut PracticeSession, addr, point: [f32; 2]| {
                let player = p.world.players.get_mut(&addr).unwrap();
                player.hero.x = point[0];
                player.hero.z = point[1];
            };
            let state = |p: &mut PracticeSession| {
                let ServerPacket::Snapshot {
                    vision, players, ..
                } = p.snapshot()
                else {
                    panic!("practice publishes a snapshot")
                };
                (
                    vision.expect("practice publishes authoritative team vision"),
                    players.iter().any(|player| player.id == bot_id),
                )
            };

            // Keep the normal default structures alive: these new lane pockets
            // are concealed without removing any tower's vision source.
            move_to(&mut p, LOCAL_ADDR, zone.center);
            move_to(&mut p, opponent, outside);
            let (vision, opponent_visible) = state(&mut p);
            assert_eq!(vision.local_brush, Some(zone.id));
            assert!(vision.local_hidden, "brush {} hides its occupant", zone.id);
            assert!(opponent_visible, "an occupant still sees outside the brush");

            // A real admitted attack reveals its author until the normal
            // hostile-action timeout; the fixture does not set reveal flags.
            p.command(ClientPacket::BasicAttack {
                target: TargetId {
                    kind: TargetKind::Player,
                    id: bot_id,
                },
                server_epoch: EPOCH,
                match_id: 1,
                request_id: 1,
            });
            assert!(
                p.world.players[&LOCAL_ADDR]
                    .timers
                    .last_basic_attack_at
                    .is_some()
            );
            assert!(!state(&mut p).0.local_hidden);
            p.now += Duration::from_secs_f32(HOSTILE_REVEAL_SECS + 0.01);
            assert!(state(&mut p).0.local_hidden);

            move_to(&mut p, opponent, [zone.center[0] + 0.5, zone.center[1]]);
            let (vision, opponent_visible) = state(&mut p);
            assert_eq!(vision.local_brush, Some(zone.id));
            assert!(!vision.local_hidden, "sharing brush reveals both occupants");
            assert!(opponent_visible);

            move_to(&mut p, LOCAL_ADDR, outside);
            let (vision, opponent_visible) = state(&mut p);
            assert_eq!(vision.local_brush, None);
            assert!(!vision.local_hidden);
            assert!(
                !opponent_visible,
                "brush {} removes the hidden enemy from the snapshot",
                zone.id
            );
            move_to(&mut p, opponent, [outside[0] + 0.5, outside[1]]);
            assert!(state(&mut p).1, "leaving brush restores enemy visibility");
        }
    }

    #[test]
    fn practice_controls_leave_reentry_and_manual_clock_are_clean() {
        let mut p = joined(HeroClass::Dawnweaver);
        let before = p.now;
        p.advance(f32::NAN);
        assert_eq!(p.now, before);
        p.command(ClientPacket::Practice {
            command: PracticeCommand::SpawnDummy,
        });
        let dummy = p
            .world
            .players
            .values()
            .find(|p| p.hero.identity.is_bot)
            .unwrap();
        assert_eq!(dummy.hero.max_hp, shared::debug::DUMMY_MAX_HP);
        let aim = [dummy.hero.x, dummy.hero.z];
        p.command(ClientPacket::CastSkill {
            slot: 0,
            aim,
            server_epoch: EPOCH,
            match_id: 1,
            request_id: 1,
        });
        run(&mut p, 0.75);
        assert!(
            p.world
                .players
                .values()
                .find(|p| p.hero.identity.is_bot)
                .unwrap()
                .hero
                .hp
                < shared::debug::DUMMY_MAX_HP
        );
        p.command(ClientPacket::SetGodMode { enabled: true });
        assert!(p.world.players[&LOCAL_ADDR].modifiers.god_mode);
        p.command(ClientPacket::SetSpeedBoost { enabled: true });
        assert!(p.world.players[&LOCAL_ADDR].modifiers.move_speed_mult > 1.0);
        p.command(ClientPacket::Practice {
            command: PracticeCommand::StartDuel {
                level: 7,
                gold: 500,
            },
        });
        let bot = p
            .world
            .players
            .values()
            .find(|p| p.hero.identity.is_bot)
            .unwrap();
        assert_eq!(bot.hero.progress.level, 7);
        assert!(!bot.economy.inventory.is_empty());
        let pos = [bot.hero.x, bot.hero.z];
        run(&mut p, 1.0);
        let bot = p
            .world
            .players
            .values()
            .find(|p| p.hero.identity.is_bot)
            .unwrap();
        assert_ne!(pos, [bot.hero.x, bot.hero.z]);
        p.command(ClientPacket::Practice {
            command: PracticeCommand::Roster,
        });
        assert_eq!(p.world.players.len(), 10);
        p.command(ClientPacket::Leave);
        assert!(p.world.players.is_empty());
        assert!(p.combat_log.snapshot(p.now).is_empty());
        assert!(crate::skills::effects(&p.world, p.now).is_empty());
        p.command(join(HeroClass::Wildspark));
        let hero = &p.world.players[&LOCAL_ADDR];
        assert_eq!(hero.hero.skills.request_id, 0);
        assert!(!hero.modifiers.god_mode);
        assert!(hero.timers.last_cast_at.iter().all(Option::is_none));
        assert_eq!(p.match_id, 2);
    }
    #[test]
    fn rematch_reapplies_practice_config_and_clears_owned_effects_and_replay() {
        let mut p = joined(HeroClass::Dawnweaver);
        p.command(ClientPacket::Practice {
            command: PracticeCommand::SpawnDummy,
        });
        let dummy = p
            .world
            .players
            .values()
            .find(|p| p.hero.identity.is_bot)
            .unwrap();
        p.command(ClientPacket::CastSkill {
            slot: 2,
            aim: [dummy.hero.x, dummy.hero.z],
            server_epoch: EPOCH,
            match_id: 1,
            request_id: 9,
        });
        assert!(!crate::skills::effects(&p.world, p.now).is_empty());
        p.world.game_state = GameState::Victory {
            winner: Team::Green,
        };
        p.command(ClientPacket::RequestRematch);
        let local = &p.world.players[&LOCAL_ADDR];
        assert_eq!(local.hero.progress.level, START_LEVEL);
        assert!(local.hero.progress.ranks.iter().all(|r| *r > 0));
        assert_eq!(local.hero.skills.request_id, 0);
        assert!(local.timers.last_cast_at.iter().all(Option::is_none));
        assert!(crate::skills::effects(&p.world, p.now).is_empty());
        assert!(p.combat_log.snapshot(p.now).is_empty());
        assert_eq!(p.world.players.len(), 10);
        assert_eq!(p.match_id, 2);
        assert!(!p.bots.sandbox);
        assert_eq!(
            p.now.duration_since(p.world.last_wave_spawn_at),
            crate::balance::MINION_WAVE_INTERVAL - crate::balance::FIRST_MINION_WAVE_DELAY
        );
        p.command(ClientPacket::CastSkill {
            slot: 0,
            aim: [0.0, 0.0],
            server_epoch: EPOCH,
            match_id: 1,
            request_id: 10,
        });
        assert_eq!(
            p.world.players[&LOCAL_ADDR].hero.skills.request_id, 0,
            "previous-round request rejected"
        );
    }
    #[test]
    fn authoritative_movement_budget_and_dash_sequence_are_preserved_offline() {
        let mut p = joined(HeroClass::Ranger);
        p.world.structures.clear();
        let hero = &mut p.world.players.get_mut(&LOCAL_ADDR).unwrap().hero;
        hero.x = 10.0;
        hero.z = 0.0;
        run(&mut p, 0.1);
        p.command(ClientPacket::Transform {
            input_kind: Default::default(),
            input_active: false,
            x: 10.5,
            y: 0.5,
            z: 0.0,
            yaw: 0.0,
            dash_sequence: 0,
        });
        assert!((p.world.players[&LOCAL_ADDR].hero.x - 10.5).abs() < 0.01);
        p.command(ClientPacket::Utility {
            action: shared::utility::UtilityAction::Dash,
            direction: [1.0, 0.0],
            server_epoch: EPOCH,
            match_id: 1,
            request_id: 1,
        });
        let after = p.world.players[&LOCAL_ADDR].hero.x;
        p.command(ClientPacket::Transform {
            input_kind: Default::default(),
            input_active: false,
            x: 10.0,
            y: 0.5,
            z: 0.0,
            yaw: 0.0,
            dash_sequence: 0,
        });
        assert_eq!(p.world.players[&LOCAL_ADDR].hero.x, after);
    }
    /// Direction and facing never enter the authoritative speed budget. Drive
    /// actual practice commands/ticks with a live bot, isolating clear ground
    /// from combat and collision so a sharp reversal must retain full speed.
    #[test]
    fn offline_authority_preserves_speed_on_sharp_reversal_at_30_60_120_hz() {
        for fps in [30, 60, 120] {
            let mut p = joined(HeroClass::Ranger);
            p.command(ClientPacket::Practice {
                command: PracticeCommand::SpawnDummy,
            });
            assert!(
                p.world
                    .players
                    .values()
                    .any(|player| player.hero.identity.is_bot)
            );
            // The dummy retains its real controller/anchor near the original
            // base spawn. The local hero exercises a separate open corridor.
            p.world.structures.clear();
            p.world.neutrals.clear();
            p.world.minions.clear();
            p.world.last_wave_spawn_at = p.now;
            let speed = crate::hero_stats::move_speed(&p.world.players[&LOCAL_ADDR]);
            let origin = [-12.0, 0.0];
            assert!(
                shared::navigation::world_navigation()
                    .segment_clear(origin, [origin[0] + speed, origin[1]])
            );
            let player = p.world.players.get_mut(&LOCAL_ADDR).unwrap();
            player.hero.x = origin[0];
            player.hero.z = origin[1];
            player.timers.last_movement_at = p.now;
            let dt = 1.0 / fps as f32;
            let mut predicted_x = origin[0];
            for direction in [1.0, -1.0] {
                let leg_start = p.world.players[&LOCAL_ADDR].hero.x;
                for frame in 0..fps {
                    p.advance(dt);
                    let before = p.world.players[&LOCAL_ADDR].hero.x;
                    predicted_x += direction * speed * dt;
                    let yaw = shared::math::hero_yaw_towards(direction, 0.0);
                    p.command(ClientPacket::Transform {
                        input_kind: Default::default(),
                        input_active: false,
                        x: predicted_x,
                        y: crate::balance::PLAYER_GROUND_Y,
                        z: origin[1],
                        yaw,
                        dash_sequence: 0,
                    });
                    let hero = &p.world.players[&LOCAL_ADDR].hero;
                    assert!(
                        (hero.x - predicted_x).abs() < 0.001,
                        "{fps}Hz direction {direction} frame {frame}: step clipped"
                    );
                    assert!(
                        ((hero.x - before) * direction - speed * dt).abs() < 0.001,
                        "{fps}Hz direction {direction} frame {frame}: speed changed"
                    );
                    assert_eq!(hero.yaw, yaw, "reversal is accepted on its first frame");
                }
                let distance = (p.world.players[&LOCAL_ADDR].hero.x - leg_start) * direction;
                assert!(
                    (distance - speed).abs() < 0.001,
                    "{fps}Hz direction {direction}: one-second travel {distance}, expected {speed}"
                );
            }
            assert!((p.world.players[&LOCAL_ADDR].hero.x - origin[0]).abs() < 0.001);
            assert!(
                p.world
                    .players
                    .values()
                    .any(|player| player.hero.identity.is_bot)
            );
        }
    }

    #[test]
    fn offline_authoritative_damage_and_death_reach_every_world_category() {
        for kind in [
            TargetKind::Player,
            TargetKind::Minion,
            TargetKind::Structure,
            TargetKind::Neutral,
        ] {
            let mut p = joined(HeroClass::Warrior);
            let target = match kind {
                TargetKind::Player => {
                    p.command(ClientPacket::Practice {
                        command: PracticeCommand::SpawnDummy,
                    });
                    let bot = p
                        .world
                        .players
                        .values_mut()
                        .find(|p| p.hero.identity.is_bot)
                        .unwrap();
                    bot.hero.x = 13.0;
                    bot.hero.z = 0.0;
                    bot.hero.hp = 1.0;
                    TargetId {
                        kind,
                        id: bot.hero.identity.id,
                    }
                }
                TargetKind::Minion => {
                    crate::world::spawn_minion_wave_for_team_lane(
                        &p.world.map_layout,
                        &mut p.world.minions,
                        &mut p.world.next_minion_id,
                        Team::Blue,
                        shared::map::Lane::Mid,
                    );
                    let id = *p.world.minions.keys().min().unwrap();
                    p.world.minions.retain(|key, _| *key == id);
                    let m = p.world.minions.get_mut(&id).unwrap();
                    m.state.x = 13.0;
                    m.state.z = 0.0;
                    m.state.hp = 1.0;
                    TargetId { kind, id }
                }
                TargetKind::Structure => {
                    let id = p
                        .world
                        .structures
                        .values()
                        .filter(|s| {
                            s.state.team == Team::Blue
                                && s.state.kind == shared::wire::StructureKind::Tower
                        })
                        .map(|s| s.state.id)
                        .min()
                        .unwrap();
                    p.world.structures.retain(|key, _| *key == id);
                    let s = p.world.structures.get_mut(&id).unwrap();
                    s.state.x = 13.0;
                    s.state.z = 0.0;
                    s.state.hp = 1.0;
                    TargetId { kind, id }
                }
                TargetKind::Neutral => {
                    let id = *p.world.neutrals.keys().min().unwrap();
                    p.world.neutrals.retain(|key, _| *key == id);
                    let n = p.world.neutrals.get_mut(&id).unwrap();
                    n.state.x = 13.0;
                    n.state.z = 0.0;
                    n.anchor.x = 13.0;
                    n.anchor.z = 0.0;
                    n.state.hp = 1.0;
                    TargetId { kind, id }
                }
            };
            p.bots = Default::default();
            let local = p.world.players.get_mut(&LOCAL_ADDR).unwrap();
            local.hero.x = 11.0;
            local.hero.z = 0.0;
            p.command(ClientPacket::BasicAttack {
                target,
                server_epoch: EPOCH,
                match_id: 1,
                request_id: 1,
            });
            run(&mut p, 0.5);
            let dead = match kind {
                TargetKind::Player => {
                    p.world
                        .players
                        .values()
                        .find(|p| p.hero.identity.id == target.id)
                        .unwrap()
                        .hero
                        .hp
                        <= 0.0
                }
                TargetKind::Minion => !p.world.minions.contains_key(&target.id),
                TargetKind::Structure => p.world.structures[&target.id].state.hp <= 0.0,
                TargetKind::Neutral => p.world.neutrals[&target.id].dead_until.is_some(),
            };
            assert!(dead, "{kind:?}");
            assert!(
                p.combat_log
                    .snapshot(p.now)
                    .iter()
                    .any(|e| e.target.id == target.id && e.killed),
                "{kind:?} receipt"
            );
            if kind == TargetKind::Player {
                run(&mut p, crate::balance::RESPAWN_DELAY.as_secs_f32() + 0.1);
                assert!(
                    p.world
                        .players
                        .values()
                        .find(|p| p.hero.identity.id == target.id)
                        .unwrap()
                        .hero
                        .hp
                        > 0.0
                );
            }
        }
    }
}
