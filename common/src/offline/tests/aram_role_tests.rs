use super::*;
use shared::{BASIC_ATTACK_ACTION_SLOT, SkillSlot, combat::ProjectileStyle, wire::StructureKind};

fn controlled(class: HeroClass) -> (PracticeSession, SocketAddr) {
    controlled_on(class, true)
}

fn controlled_on(class: HeroClass, aram: bool) -> (PracticeSession, SocketAddr) {
    let now = Instant::now();
    let mut practice = if aram {
        PracticeSession::new_aram(now)
    } else {
        PracticeSession::new(now)
    };
    practice.command(join(class));
    let defender = practice
        .world
        .players
        .iter()
        .filter(|(_, p)| p.hero.identity.team == Team::Blue)
        .min_by_key(|(_, p)| p.hero.identity.id)
        .map(|(&address, _)| address)
        .unwrap();
    practice.bots = Default::default();
    practice.world.last_wave_spawn_at = practice.now;
    for (&addr, player) in &mut practice.world.players {
        let x = if addr == LOCAL_ADDR { 0.0 } else { -20.0 };
        player.hero.x = x;
        player.hero.z = 0.0;
    }
    (practice, defender)
}

fn player_target(p: &PracticeSession, addr: SocketAddr) -> TargetId {
    TargetId {
        kind: TargetKind::Player,
        id: p.world.players[&addr].hero.identity.id,
    }
}

fn press(p: &mut PracticeSession, target: TargetId, slot: u8, id: u64) {
    let packet = if slot == BASIC_ATTACK_ACTION_SLOT {
        ClientPacket::BasicAttack {
            target,
            server_epoch: EPOCH,
            match_id: p.match_id,
            request_id: id,
        }
    } else {
        ClientPacket::Cast { target, slot }
    };
    p.command(packet);
}

#[test]
fn aram_keeps_every_class_and_its_kit_on_join_and_rematch() {
    let mut practice = PracticeSession::new_aram(Instant::now());
    let default_handheld = HandheldSelection::ClassDefault;
    for class in HeroClass::ALL {
        let weapon = if class == HeroClass::Cleric {
            Some("dawn-scepter")
        } else {
            default_handheld.resolve(class)
        };
        practice.command(join(class));
        for rematch in [false, true] {
            if rematch {
                practice.world.game_state = GameState::Victory {
                    winner: Team::Green,
                };
                practice.command(ClientPacket::RequestRematch);
            }
            let ServerPacket::Snapshot {
                your_id, players, ..
            } = practice.snapshot()
            else {
                panic!("expected snapshot")
            };
            let local = players.iter().find(|p| p.id == your_id).unwrap();
            assert_eq!(local.hero_class, class);
            assert_eq!(local.avatar.as_deref(), Some(class.default_avatar_slug()));
            assert_eq!(local.handheld.resolve(class), weapon);
            assert_eq!(local.action_sequence, 0);
            assert_eq!(local.level, START_LEVEL);
            assert!(local.ranks.iter().all(|&rank| rank > 0));
            assert_eq!(
                practice.world.players[&LOCAL_ADDR].hero.skills.loadout,
                shared::loadout::preset_for_class(class)
            );
            assert!(
                players
                    .iter()
                    .filter(|p| p.hero_class == class)
                    .all(|p| p.handheld.resolve(class) == weapon)
            );
        }
        practice.command(ClientPacket::Leave);
    }
}

#[test]
fn aram_fills_distinct_roles_and_keeps_support_on_both_teams() {
    for local_team in [Team::Green, Team::Blue] {
        for class in HeroClass::ALL {
            let mut practice = PracticeSession::new_aram(Instant::now());
            let mut packet = join(class);
            let ClientPacket::Join { team, .. } = &mut packet else {
                unreachable!()
            };
            *team = local_team;
            practice.command(packet);
            for rematch in [false, true] {
                if rematch {
                    practice.world.game_state = GameState::Victory { winner: local_team };
                    practice.command(ClientPacket::RequestRematch);
                }
                let local = &practice.world.players[&LOCAL_ADDR];
                assert_eq!(local.hero.identity.team, local_team);
                assert_eq!(local.hero.identity.hero_class, class);

                let players = practice.world.players.values().filter(|p| p.joined);
                let (allies, mut enemies): (Vec<_>, Vec<_>) =
                    players.partition(|p| p.hero.identity.team == local_team);
                assert_eq!(allies.len(), 3);
                let roles: Vec<_> = allies.iter().map(|p| p.draft.role).collect();
                assert_eq!(local.draft.role, class.primary_role());
                assert!(
                    roles.contains(&Role::Support),
                    "{class:?} on {local_team:?} must have support: {roles:?}"
                );
                assert!(
                    roles
                        .iter()
                        .enumerate()
                        .all(|(i, role)| !roles[..i].contains(role)),
                    "{class:?} on {local_team:?} must have distinct roles: {roles:?}"
                );

                enemies.sort_by_key(|p| p.hero.identity.id);
                assert_eq!(
                    enemies
                        .iter()
                        .map(|p| p.hero.identity.hero_class)
                        .collect::<Vec<_>>(),
                    shared::aram::STARTER_CLASSES
                );
            }
        }
    }
}

#[test]
fn aram_rejects_an_incompatible_handheld() {
    let mut practice = PracticeSession::new_aram(Instant::now());
    let mut packet = join(HeroClass::Mage);
    let ClientPacket::Join { handheld, .. } = &mut packet else {
        unreachable!();
    };
    *handheld = HandheldSelection::Item("verdant-bow".into());
    practice.command(packet);
    let ServerPacket::Snapshot {
        players,
        join_error,
        ..
    } = practice.snapshot()
    else {
        panic!("expected snapshot");
    };
    assert_eq!(join_error, Some(JoinRejection::AvatarNotAuthorized));
    assert!(players.is_empty());
}

#[test]
fn warrior_contact_has_one_reach_and_no_projectile_in_either_mode() {
    for aram in [false, true] {
        for (slot, delay_ms) in [
            (BASIC_ATTACK_ACTION_SLOT, 140),
            (0, 130),
            (2, 220),
            (3, 380),
        ] {
            let (mut p, enemy) = controlled_on(HeroClass::Warrior, aram);
            let target = player_target(&p, enemy);
            let reach = 4.0 + crate::balance::PLAYER_HIT_RADIUS;
            let enemy_player = p.world.players.get_mut(&enemy).unwrap();
            enemy_player.hero.x = reach + 0.2;
            enemy_player.modifiers.armor = 25.0;
            enemy_player.modifiers.resistance = 100.0;
            let hp = enemy_player.hero.hp;
            let player = &p.world.players[&LOCAL_ADDR];
            let mana = player.hero.mana;
            let expected_damage = if let Some(skill) = SkillSlot::from_index(slot) {
                let def = HeroClass::Warrior.ability(skill);
                let rank = player.hero.progress.ranks[skill.index()].max(1);
                let scale = crate::sim::cast::legacy_effect_scale(player, rank);
                let mitigation = if aram { 0.8 } else { 0.5 };
                assert_eq!(shared::scaled_cast_range(def, rank), 4.0);
                def.projectile_damage.unwrap() * scale * mitigation
            } else {
                crate::hero_stats::basic_attack_damage(player) * 0.8
            };

            press(&mut p, target, slot, 1);
            assert!(p.world.timed_strikes.is_empty());
            assert_eq!(p.world.players[&LOCAL_ADDR].hero.last_action.sequence, 0);
            assert_eq!(p.world.players[&LOCAL_ADDR].hero.mana, mana);

            p.world.players.get_mut(&enemy).unwrap().hero.x = reach - 0.1;
            press(&mut p, target, slot, 2);
            assert!(p.world.timed_strikes.contains_key(&LOCAL_ADDR));
            assert_eq!(p.world.players[&enemy].hero.hp, hp);

            let contact = p.now + Duration::from_millis(delay_ms);
            let before = contact - Duration::from_millis(1);
            crate::tick::skills(&mut p.world, &mut p.combat_log, before, 0.0);
            assert_eq!(p.world.players[&enemy].hero.hp, hp);
            assert!(p.combat_log.snapshot(before).is_empty());

            let after = contact + Duration::from_millis(1);
            crate::tick::skills(&mut p.world, &mut p.combat_log, after, 0.0);
            crate::tick::skills(&mut p.world, &mut p.combat_log, after, 0.0);
            assert!(p.world.timed_strikes.is_empty());
            assert!(p.world.projectiles.is_empty());
            let receipts = p.combat_log.snapshot(after);
            assert_eq!(receipts.len(), 1, "{aram} {slot}");
            let receipt = &receipts[0];
            assert_eq!(receipt.target.id, target.id);
            assert_eq!(receipt.action_slot, Some(slot));
            assert!(
                (receipt.amount - expected_damage).abs() < 0.001,
                "{aram} {slot}"
            );
            assert!((hp - p.world.players[&enemy].hero.hp - receipt.amount).abs() < 0.001);
        }
    }
}

#[test]
fn warrior_whiffs_when_target_leaves_reach_or_attacker_is_interrupted() {
    for aram in [false, true] {
        for interrupt in [false, true] {
            let (mut p, enemy) = controlled_on(HeroClass::Warrior, aram);
            let target = player_target(&p, enemy);
            p.world.players.get_mut(&enemy).unwrap().hero.x = 3.0;
            let hp = p.world.players[&enemy].hero.hp;
            press(&mut p, target, 3, 1);
            assert!(p.world.timed_strikes.contains_key(&LOCAL_ADDR));

            let after = p.now + Duration::from_millis(400);
            if interrupt {
                p.world
                    .players
                    .get_mut(&LOCAL_ADDR)
                    .unwrap()
                    .hero
                    .skills
                    .control
                    .stun_until = Some(after + Duration::from_secs(1));
            } else {
                p.world.players.get_mut(&enemy).unwrap().hero.x = 7.0;
            }
            crate::tick::skills(&mut p.world, &mut p.combat_log, after, 0.0);
            assert_eq!(p.world.players[&enemy].hero.hp, hp);
            assert!(p.combat_log.snapshot(after).is_empty());
            assert!(p.world.timed_strikes.is_empty());
            assert!(p.world.projectiles.is_empty());
        }
    }
}

#[test]
fn aram_warrior_checks_reach_again_at_contact_and_honors_siege_protection() {
    let (mut p, enemy) = controlled(HeroClass::Warrior);
    let target = player_target(&p, enemy);
    p.world.players.get_mut(&enemy).unwrap().hero.x = 3.0;
    press(&mut p, target, 3, 1);
    p.world.players.get_mut(&enemy).unwrap().hero.x = 7.0;
    let hp = p.world.players[&enemy].hero.hp;
    run(&mut p, 0.5);
    assert_eq!(p.world.players[&enemy].hero.hp, hp);
    assert!(p.world.projectiles.is_empty());

    let (nexus, tower) = p
        .world
        .structures
        .values()
        .filter(|s| s.state.team == Team::Blue)
        .fold((None, None), |(nexus, tower), s| match s.state.kind {
            StructureKind::BaseTower => (Some(s.state.id), tower),
            StructureKind::Tower => (nexus, Some(s.state.id)),
        });
    let nexus = nexus.unwrap();
    let tower = tower.unwrap();
    let place = |p: &mut PracticeSession, id| {
        let structure = &p.world.structures[&id].state;
        let local = &mut p.world.players.get_mut(&LOCAL_ADDR).unwrap().hero;
        local.x = structure.x - crate::world::structure_radius(structure.kind) - 3.8;
        local.z = structure.z;
    };
    place(&mut p, nexus);
    press(
        &mut p,
        TargetId {
            kind: TargetKind::Structure,
            id: nexus,
        },
        0,
        2,
    );
    assert!(p.world.timed_strikes.is_empty());
    place(&mut p, tower);
    let tower_hp = p.world.structures[&tower].state.hp;
    press(
        &mut p,
        TargetId {
            kind: TargetKind::Structure,
            id: tower,
        },
        0,
        3,
    );
    // Resolve the queued action before advancing unrelated tower fire.
    p.now += Duration::from_millis(200);
    crate::tick::skills(&mut p.world, &mut p.combat_log, p.now, 0.2);
    assert!(p.world.structures[&tower].state.hp < tower_hp);

    crate::world::spawn_minion_wave_for_team_lane(
        &p.world.map_layout,
        &mut p.world.minions,
        &mut p.world.next_minion_id,
        Team::Blue,
        shared::map::Lane::Mid,
    );
    let minion = p
        .world
        .minions
        .values()
        .find(|m| m.state.team == Team::Blue)
        .unwrap();
    let id = minion.state.id;
    let hp = minion.state.hp;
    let local = &mut p.world.players.get_mut(&LOCAL_ADDR).unwrap().hero;
    local.x = minion.state.x - 3.8;
    local.z = minion.state.z;
    p.now += Duration::from_secs(1);
    press(
        &mut p,
        TargetId {
            kind: TargetKind::Minion,
            id,
        },
        2,
        4,
    );
    p.now += Duration::from_millis(300);
    crate::tick::skills(&mut p.world, &mut p.combat_log, p.now, 0.3);
    assert!(p.world.minions[&id].state.hp < hp);
}

#[test]
fn aram_ranger_arrows_release_in_order_and_damage_on_arrival() {
    let class = HeroClass::Ranger;
    let ranges = [SkillSlot::Q, SkillSlot::E, SkillSlot::R]
        .map(|slot| shared::scaled_cast_range(class.ability(slot), 1));
    assert!(ranges[0] < ranges[1] && ranges[1] < ranges[2]);
    let delays = [0, 2, 3].map(|slot| shared::aram::attack_release_secs(class, slot).unwrap());
    assert!(delays[0] < delays[1] && delays[1] < delays[2]);

    for slot in [BASIC_ATTACK_ACTION_SLOT, 0, 2, 3] {
        let (mut p, enemy) = controlled(class);
        p.world.structures.clear();
        let target = player_target(&p, enemy);
        let reach = SkillSlot::from_index(slot).map_or_else(
            || shared::basic_attack_for_class(class).range,
            |skill| {
                let rank = p.world.players[&LOCAL_ADDR].hero.progress.ranks[skill.index()].max(1);
                shared::scaled_cast_range(class.ability(skill), rank)
            },
        );
        let outside = reach + crate::balance::PLAYER_HIT_RADIUS + 0.2;
        p.world.players.get_mut(&enemy).unwrap().hero.x = outside;
        let now = p.now;
        let scout = p
            .world
            .players
            .values_mut()
            .find(|player| player.hero.identity.team == Team::Green && player.hero.identity.is_bot)
            .unwrap();
        scout.hero.x = outside - 1.0;
        assert!(crate::vision::target_visible(
            Team::Green,
            target,
            &p.world,
            now
        ));
        press(&mut p, target, slot, 1);
        assert!(p.world.timed_strikes.is_empty());
        p.world.players.get_mut(&enemy).unwrap().hero.x = 13.0;
        let hp = p.world.players[&enemy].hero.hp;
        press(&mut p, target, slot, 2);
        run(&mut p, 0.05);
        assert!(p.world.projectiles.is_empty());
        for _ in 0..15 {
            if !p.world.projectiles.is_empty() {
                break;
            }
            p.advance(0.05);
        }
        let projectile = p
            .world
            .projectiles
            .values()
            .next()
            .expect("the bow released a projectile");
        assert_eq!(projectile.state.style, ProjectileStyle::Arrow);
        assert_eq!(projectile.state.action_slot, Some(slot));
        assert_eq!(p.world.players[&enemy].hero.hp, hp);
        run(&mut p, 0.6);
        assert!(p.world.players[&enemy].hero.hp < hp);
        assert!(
            p.combat_log
                .snapshot(p.now)
                .iter()
                .any(|event| event.target.id == target.id
                    && event.action_slot == Some(slot)
                    && event.amount > 0.0)
        );
    }
}

#[test]
fn aram_heals_report_recipients_and_blessing_absorbs_damage() {
    for class in [HeroClass::Warrior, HeroClass::Ranger] {
        let (mut p, _) = controlled(class);
        let target = player_target(&p, LOCAL_ADDR);
        p.world.players.get_mut(&LOCAL_ADDR).unwrap().hero.hp = 60.0;
        let mana = p.world.players[&LOCAL_ADDR].hero.mana;
        press(&mut p, target, 1, 1);
        assert!(p.world.players[&LOCAL_ADDR].hero.hp > 60.0);
        assert!(p.world.players[&LOCAL_ADDR].hero.mana < mana);
    }
    let (mut p, _) = controlled(HeroClass::Cleric);
    let target = player_target(&p, LOCAL_ADDR);
    let mut allies: Vec<_> = p
        .world
        .players
        .iter()
        .filter_map(|(&addr, pl)| {
            (addr != LOCAL_ADDR && pl.hero.identity.team == Team::Green).then_some(addr)
        })
        .collect();
    allies.sort();
    let [lowest, other] = [allies[0], allies[1]];
    let mana = p.world.players[&LOCAL_ADDR].hero.mana;
    press(&mut p, target, 1, 1);
    assert_eq!(p.world.players[&LOCAL_ADDR].hero.mana, mana);
    assert_eq!(p.world.players[&LOCAL_ADDR].timers.last_cast_at[1], None);
    for (addr, x, hp, max) in [(lowest, 2.0, 90.0, 300.0), (other, 3.5, 60.0, 150.0)] {
        let hero = &mut p.world.players.get_mut(&addr).unwrap().hero;
        hero.x = x;
        hero.hp = hp;
        hero.max_hp = max;
    }
    press(&mut p, target, 1, 2);
    let healed = p.world.players[&lowest].hero.hp - 90.0;
    assert!(healed > 0.0);
    assert_eq!(p.world.players[&other].hero.hp, 60.0);
    p.advance(0.05);
    let target_id = player_target(&p, lowest).id;
    assert!(
        p.combat_log
            .snapshot(p.now)
            .iter()
            .any(|e| e.target.id == target_id
                && e.source.id == target.id
                && e.healing == Some(healed)
                && e.amount == 0.0)
    );

    p.now += Duration::from_secs(1);
    press(&mut p, target, 2, 3);
    assert!(p.world.players[&LOCAL_ADDR].hero.mana > mana - 10.0);
    p.now += Duration::from_secs(1);
    press(&mut p, target, 3, 4);
    for addr in [lowest, other, LOCAL_ADDR] {
        assert!(
            crate::skills::state(&p.world.players[&addr], p.now).is_some_and(|s| s.shield_hp > 0.0)
        );
    }
    let hp = p.world.players[&lowest].hero.hp;
    let shield = |p: &PracticeSession, addr| {
        crate::skills::state(&p.world.players[&addr], p.now).map_or(0.0, |s| s.shield_hp)
    };
    let before = shield(&p, lowest);
    assert!(
        crate::combat_feedback::apply_player_damage(&mut p.world.players, target_id, 5.0, p.now)
            .is_none()
    );
    assert_eq!(p.world.players[&lowest].hero.hp, hp);
    assert!(shield(&p, lowest) < before);

    assert!(
        crate::combat_feedback::apply_player_damage(
            &mut p.world.players,
            target_id,
            before + 100.0,
            p.now
        )
        .is_some()
    );
    assert_eq!(shield(&p, lowest), 0.0);
    p.now += Duration::from_secs(4);
    assert_eq!(shield(&p, other), 0.0);
}

#[test]
fn aram_draw_is_cancelled_by_an_interrupt() {
    let (mut p, enemy) = controlled(HeroClass::Ranger);
    p.world.structures.clear();
    let target = player_target(&p, enemy);
    p.world.players.get_mut(&enemy).unwrap().hero.x = 13.0;
    press(&mut p, target, 3, 1);
    p.world
        .players
        .get_mut(&LOCAL_ADDR)
        .unwrap()
        .hero
        .skills
        .control
        .stun_until = Some(p.now + Duration::from_millis(100));
    run(&mut p, 0.8);
    assert!(p.world.timed_strikes.is_empty());
    assert!(p.world.projectiles.is_empty());
    assert!(p.combat_log.snapshot(p.now).is_empty());
}

#[test]
fn aram_bot_controllers_use_contact_ranged_and_ally_actions() {
    for class in shared::aram::STARTER_CLASSES {
        let mut p = PracticeSession::new_aram(Instant::now());
        p.command(join(class));
        p.world.structures.clear();
        p.world.last_wave_spawn_at = p.now;
        let actor = p
            .world
            .players
            .iter()
            .find(|(addr, player)| {
                **addr != LOCAL_ADDR
                    && player.hero.identity.team == Team::Blue
                    && player.hero.identity.hero_class == class
            })
            .map(|(&addr, _)| addr)
            .unwrap();
        let recipient = if class == HeroClass::Cleric {
            p.world
                .players
                .iter()
                .find(|(addr, player)| **addr != actor && player.hero.identity.team == Team::Blue)
                .map(|(&addr, _)| addr)
                .unwrap()
        } else {
            LOCAL_ADDR
        };
        for addr in p
            .world
            .players
            .keys()
            .copied()
            .filter(|addr| *addr != actor)
        {
            p.bots.detach(addr);
        }
        p.world
            .players
            .retain(|addr, _| *addr == actor || *addr == recipient);
        let actor_id = p.world.players[&actor].hero.identity.id;
        let recipient_id = p.world.players[&recipient].hero.identity.id;
        let bot = &mut p.world.players.get_mut(&actor).unwrap().hero;
        bot.x = 0.0;
        bot.z = 0.0;
        let target = &mut p.world.players.get_mut(&recipient).unwrap().hero;
        target.x = if class == HeroClass::Ranger { 9.0 } else { 2.8 };
        target.z = 0.0;
        if class == HeroClass::Cleric {
            target.hp = target.max_hp * 0.5;
        }
        let mut saw_arrow = false;
        let mut matched = false;
        for _ in 0..60 {
            p.advance(0.05);
            saw_arrow |= p.world.projectiles.values().any(|proj| {
                proj.state.owner_id == actor_id && proj.state.style == ProjectileStyle::Arrow
            });
            matched = p.combat_log.snapshot(p.now).iter().any(|event| {
                event.source.id == actor_id
                    && event.target.id == recipient_id
                    && match class {
                        HeroClass::Warrior => {
                            event.style == ProjectileStyle::Crescent && event.amount > 0.0
                        }
                        HeroClass::Ranger => {
                            saw_arrow && event.style == ProjectileStyle::Arrow && event.amount > 0.0
                        }
                        HeroClass::Cleric => {
                            event.action_slot == Some(1) && event.healing.is_some()
                        }
                        _ => false,
                    }
            });
            if matched {
                break;
            }
        }
        assert!(matched, "{class:?} bot did not use its role action");
    }
}
