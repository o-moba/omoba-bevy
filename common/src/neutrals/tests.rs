use shared::clock::Instant;
use std::collections::HashMap;
use std::net::SocketAddr;
use std::time::Duration;

use shared::HeroClass;
use shared::map::Team;
use shared::shop::STARTING_GOLD;
use shared::wire::{
    CharacterChoice, GameState, NeutralAiState, NeutralCampType, TargetId, TargetKind,
};

use super::*;
use crate::balance::{
    LEVEL_XP_THRESHOLDS, MANA_REGEN_PER_SECOND, MAX_LEVEL, NEUTRAL_LEASH_DISTANCE,
    NEUTRAL_RESPAWN_COOLDOWN, NEUTRAL_SPAWN_HEIGHT, SKIRMISHER_KILL_GOLD, SKIRMISHER_KILL_XP,
};
use crate::basic_attack::handle_basic_attack_request;
use crate::entities::{Neutral, TeamBuffs, Vec3f};
use crate::game_world::{GameWorld, TickCtx};
use crate::session::handle_join_request;
use crate::sim::cast::handle_cast_request;
use crate::sim::neutrals::{apply_neutral_damage, simulate_neutrals};
use crate::sim::projectiles::simulate_projectiles;
use crate::world::build_map_layout;

/// One joined green hero of `class` in a running world that holds the
/// jungle camps.
fn player_fixture(class: HeroClass, now: Instant) -> (GameWorld, SocketAddr) {
    let mut world = GameWorld::empty();
    world.neutrals = camps();
    let addr = "127.0.0.1:58401".parse().unwrap();
    world.ensure_connected(addr, now);
    handle_join_request(
        world.players.get_mut(&addr).unwrap(),
        Team::Green,
        CharacterChoice::Ipfs,
        class,
        None,
        &world.map_layout,
        now,
    );
    (world, addr)
}

fn camps() -> HashMap<u64, Neutral> {
    build_neutral_camps(&mut 9_001)
}

fn assert_reset(neutral: &Neutral) {
    assert_eq!(neutral.state.hp, neutral.state.max_hp);
    assert_eq!(neutral.state.x, neutral.anchor.x);
    assert_eq!(neutral.state.y, neutral.anchor.y);
    assert_eq!(neutral.state.z, neutral.anchor.z);
    assert_eq!(neutral.state.yaw, 0.0);
    assert_eq!(neutral.state.ai_state, NeutralAiState::Idle);
    assert!(neutral.target_player_id.is_none());
    assert!(neutral.last_attack_at.is_none());
}

#[test]
fn all_camps_have_shared_symmetric_reachable_anchors_and_stable_ids() {
    let camps = camps();
    assert_eq!(camps.len(), shared::jungle::CAMP_COUNT);
    let navigation = shared::navigation::world_navigation();
    let layout = build_map_layout();
    for (index, (point, kind)) in shared::jungle::camp_layout(jungle_map_size())
        .into_iter()
        .enumerate()
    {
        let neutral = &camps[&(9_001 + index as u64)];
        assert_reset(neutral);
        assert_eq!([neutral.anchor.x, neutral.anchor.z], point);
        let expected_kind = match kind {
            shared::jungle::JungleCampKind::Skirmisher => NeutralCampType::Skirmisher,
            shared::jungle::JungleCampKind::Bruiser => NeutralCampType::Bruiser,
            shared::jungle::JungleCampKind::Spitter => NeutralCampType::Spitter,
        };
        assert_eq!(neutral.state.camp_type, expected_kind);
        assert!(navigation.point_clear(point));
        let mirror = camps.values().find(|other| {
            other.anchor.x == -neutral.anchor.x && other.anchor.z == -neutral.anchor.z
        });
        assert_eq!(mirror.unwrap().state.camp_type, expected_kind);
        for base in [layout.home, layout.away] {
            let start = [base.x, base.z];
            let route = navigation.plan_route(start, point, &[]).unwrap();
            let end = route.last().copied().unwrap_or(start);
            assert!((end[0] - point[0]).hypot(end[1] - point[1]) < 0.1);
        }
    }
}

#[test]
fn each_camp_pays_once_and_respawns_exactly_at_forty_seconds_only_when_running() {
    let now = Instant::now();
    for id in 9_001..9_001 + shared::jungle::CAMP_COUNT as u64 {
        let (mut world, addr) = player_fixture(HeroClass::Warrior, now);
        let killer = world.players[&addr].hero.identity.id;
        let kind = world.neutrals[&id].state.camp_type;
        let template = neutral_template(kind);
        let mut buffs = TeamBuffs::default();
        for _ in 0..2 {
            apply_neutral_damage(
                &mut world.players,
                &mut world.neutrals,
                &mut buffs,
                id,
                999.0,
                killer,
                now,
            );
        }
        assert_eq!(
            world.players[&addr].economy.gold,
            STARTING_GOLD + template.kill_gold
        );
        assert_eq!(world.players[&addr].hero.progress.xp, template.kill_xp);
        let deadline = now + Duration::from_secs(40);
        assert_eq!(world.neutrals[&id].dead_until, Some(deadline));
        assert!(world.neutrals[&id].target_player_id.is_none());
        simulate_neutrals(
            &mut world,
            TickCtx {
                now: deadline - Duration::from_nanos(1),
                dt: 0.1,
            },
        );
        assert_eq!(world.neutrals[&id].state.hp, 0.0);
        for state in [
            GameState::Lobby,
            GameState::Victory {
                winner: Team::Green,
            },
        ] {
            world.game_state = state;
            simulate_neutrals(
                &mut world,
                TickCtx {
                    now: deadline,
                    dt: 0.1,
                },
            );
            assert_eq!(world.neutrals[&id].state.hp, 0.0);
        }
        world.game_state = GameState::Running;
        simulate_neutrals(
            &mut world,
            TickCtx {
                now: deadline,
                dt: 0.1,
            },
        );
        assert_reset(&world.neutrals[&id]);
        assert!(world.neutrals[&id].dead_until.is_none());
        apply_neutral_damage(
            &mut world.players,
            &mut world.neutrals,
            &mut buffs,
            id,
            999.0,
            killer,
            deadline,
        );
        assert_eq!(
            world.players[&addr].economy.gold,
            STARTING_GOLD + 2 * template.kill_gold
        );
        assert_eq!(world.players[&addr].hero.progress.level, 2);
        assert_eq!(
            world.players[&addr].hero.progress.xp,
            2 * template.kill_xp - LEVEL_XP_THRESHOLDS[0]
        );
    }
}

#[test]
fn fire_and_ice_camp_kills_add_basic_hit_rewards_then_expire_and_reset() {
    use crate::combat_feedback::HitSource;
    use shared::combat::{CombatEntityKind, ProjectileStyle};
    for (camps, expected_damage, expected_movement) in [
        (&[9_003][..], 14.0, 1.0),
        (&[9_005][..], 12.0, 0.9),
        (&[9_003, 9_005][..], 16.0, 0.9),
    ] {
        let now = Instant::now();
        let (mut world, addr) = player_fixture(HeroClass::Warrior, now);
        let owner = world.players[&addr].hero.identity.id;
        let target = TargetId {
            kind: TargetKind::Neutral,
            id: 9_001,
        };
        let source = HitSource::new(CombatEntityKind::Player, owner, ProjectileStyle::Standard);
        for &camp in camps {
            apply_neutral_damage(
                &mut world.players,
                &mut world.neutrals,
                &mut world.team_buffs,
                camp,
                9999.0,
                owner,
                now,
            );
        }
        let before = world.neutrals[&target.id].state.hp;
        crate::skills::basic_impact(&mut world, target, 10.0, source, Team::Green, 0, now);
        assert_eq!(
            before - world.neutrals[&target.id].state.hp,
            expected_damage
        );
        assert_eq!(
            world.skill_runtime.npc_movement(target, now),
            expected_movement
        );
        assert_eq!(
            world
                .skill_runtime
                .npc_movement(target, now + Duration::from_secs(1)),
            1.0
        );
        let after_expiry = now + crate::jungle_buffs::DURATION;
        let before = world.neutrals[&target.id].state.hp;
        crate::skills::basic_impact(
            &mut world,
            target,
            10.0,
            source,
            Team::Green,
            0,
            after_expiry,
        );
        assert_eq!(before - world.neutrals[&target.id].state.hp, 10.0);
        assert_eq!(world.skill_runtime.npc_movement(target, after_expiry), 1.0);
        world.reset_round(now);
        let buffs = &world.players[&addr].economy.jungle_buffs;
        assert_eq!(buffs.on_hit_damage(now), 0.0);
        assert!(!buffs.ice_active(now));
    }
}

#[test]
fn aggro_resets_after_target_death_disconnect_leave_or_leash_escape() {
    let now = Instant::now();
    for cause in ["death", "disconnect", "leave", "leash"] {
        let (mut world, addr) = player_fixture(HeroClass::Warrior, now);
        let neutral = world.neutrals.get_mut(&9_001).unwrap();
        let player = world.players.get_mut(&addr).unwrap();
        player.hero.x = neutral.anchor.x + 2.0;
        player.hero.z = neutral.anchor.z;
        neutral.target_player_id = Some(player.hero.identity.id);
        neutral.state.ai_state = NeutralAiState::Aggro;
        neutral.state.hp -= 20.0;
        neutral.state.x += 1.0;
        neutral.state.yaw = 1.0;
        neutral.last_attack_at = Some(now);
        match cause {
            "death" => player.hero.hp = 0.0,
            "leave" => player.joined = false,
            "leash" => player.hero.x = neutral.anchor.x + NEUTRAL_LEASH_DISTANCE + 0.1,
            "disconnect" => {
                world.players.remove(&addr);
            }
            _ => unreachable!(),
        }
        simulate_neutrals(&mut world, TickCtx { now, dt: 0.1 });
        assert_reset(&world.neutrals[&9_001]);
    }
}

#[test]
fn ordinary_last_hit_recovery_is_bounded_once_only_and_never_revives_or_heals_boss_killers() {
    let now = Instant::now();
    for (kind, starting_hp, expected_hp) in [
        (NeutralCampType::Skirmisher, 10.0, 46.0),
        (NeutralCampType::Skirmisher, 175.0, 180.0),
        (NeutralCampType::Skirmisher, 0.0, 0.0),
        (NeutralCampType::WendigoBoss, 10.0, 10.0),
    ] {
        let (mut world, addr) = player_fixture(HeroClass::Mage, now);
        let player = world.players.get_mut(&addr).unwrap();
        player.hero.hp = starting_hp;
        // Isolate recovery from the separate HP increase granted by a level-up.
        player.hero.progress.level = MAX_LEVEL;
        player.hero.progress.next_level_xp = 0;
        let killer = player.hero.identity.id;
        world.neutrals.get_mut(&9_001).unwrap().state.camp_type = kind;
        let mut buffs = TeamBuffs::default();
        for _ in 0..2 {
            apply_neutral_damage(
                &mut world.players,
                &mut world.neutrals,
                &mut buffs,
                9_001,
                999.0,
                killer,
                now,
            );
            assert_eq!(world.players[&addr].hero.hp, expected_hp);
            assert_eq!(
                world.players[&addr].economy.gold,
                STARTING_GOLD + neutral_template(kind).kill_gold
            );
        }
    }
}

#[test]
fn rematch_restores_all_camps_and_discards_old_deaths_and_targets() {
    let now = Instant::now();
    let (mut world, _) = player_fixture(HeroClass::Warrior, now);
    for neutral in world.neutrals.values_mut() {
        neutral.state.hp = 0.0;
        neutral.state.x += 3.0;
        neutral.dead_until = Some(now + Duration::from_secs(40));
        neutral.target_player_id = Some(1);
        neutral.last_attack_at = Some(now);
    }
    world.game_state = GameState::Victory {
        winner: Team::Green,
    };
    world.reset_round(now);
    assert!(matches!(world.game_state, GameState::Lobby));
    assert_eq!(world.neutrals.len(), shared::jungle::CAMP_COUNT + 2);
    for id in 9_001..9_001 + shared::jungle::CAMP_COUNT as u64 {
        assert_reset(&world.neutrals[&id]);
        assert!(world.neutrals[&id].dead_until.is_none());
    }
    for boss in world
        .neutrals
        .values()
        .filter(|neutral| neutral.state.camp_type.is_boss())
    {
        assert_eq!(boss.state.hp, 0.0);
        assert!(boss.dead_until.is_none());
    }
}

#[test]
fn ordinary_chase_evades_obstacles_without_tunneling_and_boss_chase_is_unchanged() {
    use shared::navigation::{Bounds, NavigationMap, Obstacle};
    let navigation = NavigationMap::new(
        Bounds {
            min: [-20.0, -20.0],
            max: [20.0, 20.0],
        },
        vec![Obstacle {
            id: "wall".into(),
            kind: "test".into(),
            vertices: vec![[0.0, -3.0], [1.0, -3.0], [1.0, 3.0], [0.0, 3.0]],
        }],
    )
    .unwrap();
    let mut camps = camps();
    let neutral = camps.get_mut(&9_001).unwrap();
    neutral.anchor = Vec3f::new(-4.0, NEUTRAL_SPAWN_HEIGHT, 0.0);
    reset_neutral_at_anchor(neutral);
    neutral.target_player_id = Some(1);
    neutral.state.ai_state = NeutralAiState::Aggro;
    neutral.state.hp -= 10.0;
    chase_neutral(neutral, [-2.0, 0.0], 0.1, &navigation);
    assert!(neutral.state.x > -4.0 && neutral.state.x < -2.0);
    assert!(navigation.point_clear([neutral.state.x, neutral.state.z]));
    // A large step ending beyond the wall must still be rejected by the sweep.
    chase_neutral(neutral, [4.0, 0.0], 10.0, &navigation);
    assert_reset(neutral);
    neutral.state.camp_type = NeutralCampType::WendigoBoss;
    chase_neutral(neutral, [4.0, 0.0], 10.0, &navigation);
    assert_eq!(neutral.state.x, 4.0);
}

#[test]
fn fresh_level_one_heroes_can_clear_three_camps_with_basic_attacks_and_unlocked_skills() {
    for class in [
        HeroClass::Warrior,
        HeroClass::Mage,
        HeroClass::Ranger,
        HeroClass::Cleric,
    ] {
        let start = Instant::now();
        let (mut world, addr) = player_fixture(class, start);
        let mut combat_log = crate::combat_feedback::CombatLog::default();
        let mut tick = 0_u64;
        for id in [9_001, 9_005, 9_003] {
            let anchor = world.neutrals[&id].anchor;
            let hero = &mut world.players.get_mut(&addr).unwrap().hero;
            hero.x = anchor.x + 2.0;
            hero.z = anchor.z;
            let target = TargetId {
                kind: TargetKind::Neutral,
                id,
            };
            let fight_start = tick;
            while world.neutrals[&id].state.hp > 0.0 && tick - fight_start < 300 {
                tick += 1;
                let now = start + Duration::from_millis(100 * tick);
                // Complete earlier windups before starting this frame's next input.
                crate::tick::skills(&mut world, &mut combat_log, now, 0.1);
                if world.neutrals[&id].state.hp <= 0.0 {
                    break;
                }
                let hero = &mut world.players.get_mut(&addr).unwrap().hero;
                hero.mana = (hero.mana + MANA_REGEN_PER_SECOND * 0.1).min(hero.max_mana);
                handle_basic_attack_request(&mut world, addr, target, tick, now);
                handle_cast_request(&mut world, addr, target, 0, now);
                // The second kill unlocks W. Use a self-sustain effect when
                // the kit supplies one and there is HP or mana to restore.
                let player = &world.players[&addr].hero;
                let sustain = class.ability(shared::SkillSlot::W);
                let needs_recovery = (sustain.self_mana_restore.is_some()
                    && player.mana < player.max_mana * 0.5)
                    || (sustain.self_heal.is_some() && player.hp < player.max_hp * 0.8);
                if needs_recovery {
                    handle_cast_request(&mut world, addr, target, 1, now);
                }
                simulate_projectiles(&mut world, TickCtx { now, dt: 0.1 });
                simulate_neutrals(&mut world, TickCtx { now, dt: 0.1 });
                assert!(
                    world.players[&addr].hero.hp > 0.0,
                    "{class:?} died clearing camp {id}"
                );
            }
            assert_eq!(
                world.neutrals[&id].state.hp, 0.0,
                "{class:?} failed to kill camp {id}"
            );
        }
        let player = &world.players[&addr];
        assert_eq!(player.hero.progress.level, 2, "{class:?}");
        assert_eq!(player.hero.progress.xp, 100);
        assert_eq!(player.economy.gold, STARTING_GOLD + 115);
        println!(
            "{class:?} three-camp clear: {:.1} seconds, {:.1}/{:.1} HP",
            tick as f32 * 0.1,
            player.hero.hp,
            player.hero.max_hp
        );
    }
}

#[test]
fn orphan_chip_damage_resets_uncontested_camps_but_living_nearby_players_keep_aggro() {
    let now = Instant::now();
    for cause in ["death", "disconnect", "leave"] {
        let (mut world, addr) = player_fixture(HeroClass::Ranger, now);
        let killer = world.players[&addr].hero.identity.id;
        let mut buffs = TeamBuffs::default();
        let anchor = world.neutrals[&9_001].anchor;
        // The first arrow acquires aggro; target loss then fully evades.
        apply_neutral_damage(
            &mut world.players,
            &mut world.neutrals,
            &mut buffs,
            9_001,
            9.0,
            killer,
            now,
        );
        match cause {
            "death" => world.players.get_mut(&addr).unwrap().hero.hp = 0.0,
            "leave" => world.players.get_mut(&addr).unwrap().joined = false,
            "disconnect" => {
                world.players.remove(&addr);
            }
            _ => unreachable!(),
        }
        simulate_neutrals(&mut world, TickCtx { now, dt: 0.1 });
        assert_reset(&world.neutrals[&9_001]);
        // A second arrow lands after that reset, with its owner now ineligible.
        apply_neutral_damage(
            &mut world.players,
            &mut world.neutrals,
            &mut buffs,
            9_001,
            9.0,
            killer,
            now,
        );
        assert!(world.neutrals[&9_001].target_player_id.is_none());
        assert!(world.neutrals[&9_001].state.hp < world.neutrals[&9_001].state.max_hp);
        simulate_neutrals(&mut world, TickCtx { now, dt: 0.1 });
        assert_reset(&world.neutrals[&9_001]);

        let (mut other, new_addr) = player_fixture(HeroClass::Warrior, now);
        let mut nearby = other.players.remove(&new_addr).unwrap();
        nearby.hero.identity.id = killer + 1;
        nearby.hero.x = anchor.x + 2.0;
        nearby.hero.z = anchor.z;
        world
            .players
            .insert("127.0.0.1:58402".parse().unwrap(), nearby);
        apply_neutral_damage(
            &mut world.players,
            &mut world.neutrals,
            &mut buffs,
            9_001,
            9.0,
            killer,
            now,
        );
        let wounded_hp = world.neutrals[&9_001].state.hp;
        simulate_neutrals(&mut world, TickCtx { now, dt: 0.1 });
        assert_eq!(world.neutrals[&9_001].state.hp, wounded_hp);
        assert_eq!(world.neutrals[&9_001].target_player_id, Some(killer + 1));
        assert_eq!(world.neutrals[&9_001].state.ai_state, NeutralAiState::Aggro);
    }
}

#[test]
fn lethal_posthumous_neutral_hit_still_pays_once_and_waits_for_respawn() {
    let now = Instant::now();
    let (mut world, addr) = player_fixture(HeroClass::Ranger, now);
    let killer = world.players[&addr].hero.identity.id;
    world.players.get_mut(&addr).unwrap().hero.hp = 0.0;
    let mut buffs = TeamBuffs::default();
    for _ in 0..2 {
        apply_neutral_damage(
            &mut world.players,
            &mut world.neutrals,
            &mut buffs,
            9_001,
            999.0,
            killer,
            now,
        );
        simulate_neutrals(&mut world, TickCtx { now, dt: 0.1 });
    }
    assert_eq!(
        world.players[&addr].economy.gold,
        STARTING_GOLD + SKIRMISHER_KILL_GOLD
    );
    assert_eq!(world.players[&addr].hero.progress.xp, SKIRMISHER_KILL_XP);
    assert_eq!(world.players[&addr].hero.hp, 0.0);
    assert_eq!(world.neutrals[&9_001].state.hp, 0.0);
    assert_eq!(
        world.neutrals[&9_001].dead_until,
        Some(now + NEUTRAL_RESPAWN_COOLDOWN)
    );
}

#[test]
fn warden_forest_tracker_hits_camps_harder_and_earns_extra_gold_without_extra_xp() {
    let now = Instant::now();
    let mut dealt = Vec::new();
    let mut progress = Vec::new();
    for class in [HeroClass::Warrior, HeroClass::Warden] {
        let (mut world, addr) = player_fixture(class, now);
        let killer = world.players[&addr].hero.identity.id;
        let mut buffs = TeamBuffs::default();
        let id = 9_003;
        let template = neutral_template(world.neutrals[&id].state.camp_type);
        apply_neutral_damage(
            &mut world.players,
            &mut world.neutrals,
            &mut buffs,
            id,
            10.0,
            killer,
            now,
        );
        dealt.push(template.max_hp - world.neutrals[&id].state.hp);
        apply_neutral_damage(
            &mut world.players,
            &mut world.neutrals,
            &mut buffs,
            id,
            999.0,
            killer,
            now,
        );
        let (gold, _) = shared::jungle::neutral_kill_rewards(
            class,
            false,
            template.kill_gold,
            template.kill_xp,
        );
        assert_eq!(world.players[&addr].economy.gold, STARTING_GOLD + gold);
        progress.push((
            world.players[&addr].hero.progress.level,
            world.players[&addr].hero.progress.xp,
        ));
        assert_eq!((gold > template.kill_gold), class == HeroClass::Warden);
    }
    assert_eq!(progress[1], progress[0], "camp XP is shared across classes");
    assert_eq!(dealt[0], 10.0);
    assert!((dealt[1] - 10.0 * shared::jungle::WARDEN_CAMP_DAMAGE_MULTIPLIER).abs() < 0.001);
}

#[test]
fn three_dragons_pay_once_in_order_then_stop_and_reset_for_rematch() {
    use shared::wire::TeamBuffKind;
    let start = Instant::now();
    let (mut world, addr) = player_fixture(HeroClass::Warrior, start);
    world.neutrals = build_boss_neutrals(&mut 12000);
    schedule_boss_spawns(&mut world.neutrals, start);
    let id = *world
        .neutrals
        .iter()
        .find(|(_, n)| n.state.camp_type.is_dragon())
        .unwrap()
        .0;
    let killer = world.players[&addr].hero.identity.id;
    let sequence = [
        (NeutralCampType::WindDragon, TeamBuffKind::DragonSpeed),
        (NeutralCampType::StoneDragon, TeamBuffKind::DragonDefense),
        (NeutralCampType::KingMutatioBoss, TeamBuffKind::DragonAttack),
    ];
    let mut at = start + TOP_BOSS_SPAWN_DELAY;
    for (kind, buff) in sequence {
        simulate_neutrals(&mut world, TickCtx { now: at, dt: 0.0 });
        assert_eq!(world.neutrals[&id].state.camp_type, kind);
        assert!(world.neutrals[&id].state.hp > 0.0);
        apply_neutral_damage(
            &mut world.players,
            &mut world.neutrals,
            &mut world.team_buffs,
            id,
            1_000_000.0,
            killer,
            at,
        )
        .unwrap();
        assert!(world.team_buffs.is_active(Team::Green, buff, at));
        assert!(!world.team_buffs.is_active(Team::Blue, buff, at));
        let gold = world.players[&addr].economy.gold;
        assert!(
            apply_neutral_damage(
                &mut world.players,
                &mut world.neutrals,
                &mut world.team_buffs,
                id,
                1_000_000.0,
                killer,
                at
            )
            .is_none()
        );
        assert_eq!(world.players[&addr].economy.gold, gold);
        crate::sim::regenerate_team_buff_hp(&mut world, TickCtx { now: at, dt: 0.01 });
        let player = &world.players[&addr];
        if buff == TeamBuffKind::DragonSpeed {
            assert!(
                (crate::hero_stats::combat_bonuses(player).move_speed_multiplier - 1.08).abs()
                    < 0.001
            );
        }
        if buff == TeamBuffKind::DragonDefense {
            assert!(crate::hero_stats::mitigate(player, 100.0, false) < 84.0);
            assert!(crate::hero_stats::mitigate(player, 100.0, true) < 84.0);
        }
        if buff == TeamBuffKind::DragonAttack {
            assert!((world.team_buffs.damage_multiplier(Team::Green, at) - 1.12).abs() < 0.001);
        }
        at += Duration::from_secs(75);
    }
    assert!(world.neutrals[&id].dead_until.is_none());
    simulate_neutrals(
        &mut world,
        TickCtx {
            now: at + Duration::from_secs(500),
            dt: 0.1,
        },
    );
    assert_eq!(world.neutrals[&id].state.hp, 0.0);
    crate::sim::regenerate_team_buff_hp(
        &mut world,
        TickCtx {
            now: at + Duration::from_secs(500),
            dt: 0.1,
        },
    );
    assert_eq!(world.players[&addr].economy.dragon_speed, 1.0);
    assert_eq!(world.players[&addr].economy.dragon_armor, 0.0);
    schedule_boss_spawns(&mut world.neutrals, at);
    assert_eq!(
        world.neutrals[&id].state.camp_type,
        NeutralCampType::WindDragon
    );
}
