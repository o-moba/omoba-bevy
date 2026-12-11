use std::net::SocketAddr;
use std::time::{Duration, Instant};

use shared::combat::MinionKind;
use shared::map::{Lane, Team};
use shared::wire::{
    CharacterChoice, MinionBrainState, MinionState, StructureKind, TargetId, TargetKind,
};
use shared::{
    HeroClass, PlayerActionKind, SkillSlot, TargetingMode, ability_for_class_slot,
    rank_effect_scale, scaled_cooldown, scaled_mana_cost,
};

use super::*;
use crate::balance::{MAX_MANA, MINION_MAX_HP, MINION_SPAWN_HEIGHT, PLAYER_HIT_RADIUS};
use crate::entities::{Minion, StructureRole, Vec3f};
use crate::game_world::GameWorld;
use crate::neutrals::build_neutral_camps;
use crate::progression::grant_player_xp;
use crate::session::handle_join_request;
use crate::sim::cast::{apply_skill_upgrade, handle_cast_request};
use crate::world::add_structure;

#[test]
fn cast_drains_mana_respects_cooldown_and_blocks_empty_mana() {
    let mut world = GameWorld::empty();
    let addr_a: SocketAddr = "127.0.0.1:51001".parse().unwrap();
    let addr_b: SocketAddr = "127.0.0.1:51002".parse().unwrap();
    let now = Instant::now();
    let q = ability_for_class_slot(HeroClass::Warrior, SkillSlot::Q);
    let b_id = setup_caster_and_target(
        &mut world,
        addr_a,
        addr_b,
        HeroClass::Warrior,
        q.cast_range * 0.5,
        now,
    );
    let target = TargetId {
        kind: TargetKind::Player,
        id: b_id,
    };
    let a_mana_before = world.players.get(&addr_a).unwrap().hero.mana;

    let mut log = common::combat_feedback::CombatLog::default();
    let victim_hp = world.players[&addr_b].hero.hp;
    cast_slot(&mut world, addr_a, target, 0, now);
    assert!(world.projectiles.is_empty());
    assert_eq!(world.players[&addr_b].hero.hp, victim_hp);
    let action = world.players[&addr_a].hero.last_action;
    assert_eq!(action.sequence, 1);
    assert_eq!(action.kind, PlayerActionKind::Attack);
    assert_eq!(action.slot, 0);
    let mana_after_first = world.players[&addr_a].hero.mana;
    assert!((mana_after_first - (a_mana_before - scaled_mana_cost(q, 1))).abs() < EPSILON);

    let contact = now + Duration::from_millis(150);
    common::tick::skills(&mut world, &mut log, contact, 0.15);
    assert_eq!(log.snapshot(contact).len(), 1);
    assert!(world.players[&addr_b].hero.hp < victim_hp);

    cast_slot(&mut world, addr_a, target, 0, contact);
    assert_eq!(world.players[&addr_a].hero.last_action.sequence, 1);
    assert_eq!(world.players[&addr_a].hero.mana, mana_after_first);

    let later = now + scaled_cooldown(q, 1) + Duration::from_millis(1);
    cast_slot(&mut world, addr_a, target, 0, later);
    assert_eq!(world.players[&addr_a].hero.last_action.sequence, 2);
    let contact = later + Duration::from_millis(150);
    common::tick::skills(&mut world, &mut log, contact, 0.15);
    assert_eq!(log.snapshot(contact).len(), 1);

    world.players.get_mut(&addr_a).unwrap().hero.mana = 0.0;
    cast_slot(&mut world, addr_a, target, 0, later + scaled_cooldown(q, 1));
    assert_eq!(world.players[&addr_a].hero.last_action.sequence, 2);
    assert!(world.projectiles.is_empty());
}

#[test]
fn join_applies_class_and_normalizes_avatar() {
    let mut world = GameWorld::empty();
    let addr: SocketAddr = "127.0.0.1:51050".parse().unwrap();
    let now = Instant::now();
    world.ensure_connected(addr, now);

    let valid_slug = omoba_passport::avatars::avatar_roster()[0].slug.clone();
    handle_join_request(
        world.players.get_mut(&addr).unwrap(),
        Team::Blue,
        CharacterChoice::Ipfs,
        HeroClass::Cleric,
        Some(valid_slug.as_str()),
        &world.map_layout,
        now,
    );
    {
        let state = &world.players.get(&addr).unwrap().hero;
        assert_eq!(state.identity.hero_class, HeroClass::Cleric);
        assert_eq!(state.identity.avatar.as_deref(), Some(valid_slug.as_str()));
    }

    // Unknown or malicious avatar slugs on a fresh admission fall back safely.
    world.players.remove(&addr);
    world.ensure_connected(addr, now);
    handle_join_request(
        world.players.get_mut(&addr).unwrap(),
        Team::Blue,
        CharacterChoice::Ipfs,
        HeroClass::Mage,
        Some("../../etc/passwd"),
        &world.map_layout,
        now,
    );
    let state = &world.players.get(&addr).unwrap().hero;
    assert_eq!(state.identity.hero_class, HeroClass::Mage);
    assert_eq!(state.identity.avatar, None);
}

#[test]
fn class_kits_apply_distinct_authoritative_numbers() {
    let now = Instant::now();
    let mut results = Vec::new();
    for (index, class) in [HeroClass::Warrior, HeroClass::Mage]
        .into_iter()
        .enumerate()
    {
        let mut world = GameWorld::empty();
        let caster: SocketAddr = format!("127.0.0.1:5210{index}").parse().unwrap();
        let victim: SocketAddr = format!("127.0.0.1:5220{index}").parse().unwrap();
        let q = ability_for_class_slot(class, SkillSlot::Q);
        let victim_id =
            setup_caster_and_target(&mut world, caster, victim, class, q.cast_range * 0.5, now);
        cast_slot(
            &mut world,
            caster,
            TargetId {
                kind: TargetKind::Player,
                id: victim_id,
            },
            0,
            now,
        );
        let damage = if class == HeroClass::Warrior {
            assert!(world.projectiles.is_empty());
            let mut log = common::combat_feedback::CombatLog::default();
            let contact = now + Duration::from_millis(150);
            common::tick::skills(&mut world, &mut log, contact, 0.15);
            let receipts = log.snapshot(contact);
            assert_eq!(receipts.len(), 1);
            receipts[0].amount
        } else {
            assert_eq!(world.projectiles.len(), 1);
            world.projectiles.values().next().unwrap().damage
        };
        assert!((damage - q.projectile_damage.unwrap()).abs() < EPSILON);
        let mana_spent = MAX_MANA - world.players[&caster].hero.mana;
        assert!((mana_spent - q.base_mana_cost).abs() < EPSILON);
        results.push((damage, mana_spent));
    }
    assert!(
        (results[0].0 - results[1].0).abs() > EPSILON,
        "warrior and mage Q damage must differ"
    );
    assert!(
        (results[0].1 - results[1].1).abs() > EPSILON,
        "warrior and mage Q mana cost must differ"
    );
}

#[test]
fn self_target_abilities_apply_heal_and_respect_unlock_gates() {
    let mut world = GameWorld::empty();
    let now = Instant::now();
    let caster: SocketAddr = "127.0.0.1:52301".parse().unwrap();
    let other: SocketAddr = "127.0.0.1:52302".parse().unwrap();
    setup_caster_and_target(&mut world, caster, other, HeroClass::Warrior, 5.0, now);
    let self_target = TargetId {
        kind: TargetKind::Player,
        id: world.players.get(&caster).unwrap().hero.identity.id,
    };
    let w = ability_for_class_slot(HeroClass::Warrior, SkillSlot::W);
    assert_eq!(w.targeting, TargetingMode::SelfTarget);

    // Level 1: W is locked -> cast must be a complete no-op.
    {
        let state = &mut world.players.get_mut(&caster).unwrap().hero;
        state.hp = 40.0;
    }
    cast_slot(&mut world, caster, self_target, 1, now);
    {
        let player = world.players.get(&caster).unwrap();
        let hero = &player.hero;
        assert!((hero.hp - 40.0).abs() < EPSILON, "locked W must not heal");
        assert!((hero.mana - MAX_MANA).abs() < EPSILON);
        assert!(world.projectiles.is_empty());
        assert_eq!(player.hero.last_action.sequence, 0);
    }

    // Level 2 unlocks W: heal appears, mana is drained, still no projectile.
    {
        let player = world.players.get_mut(&caster).unwrap();
        let needed = player.hero.progress.next_level_xp;
        grant_player_xp(&mut player.hero, needed);
        assert_eq!(player.hero.progress.level, 2);
        player.hero.hp = 40.0;
        player.hero.mana = player.hero.max_mana;
    }
    cast_slot(&mut world, caster, self_target, 1, now);
    let player = world.players.get(&caster).unwrap();
    let hero = &player.hero;
    assert!(
        (hero.hp
            - (40.0
                + w.self_heal.unwrap()
                    * shared::hero_balance::ability_power_multiplier(
                        hero.identity.hero_class,
                        player.hero.progress.level
                    )))
        .abs()
            < EPSILON,
        "unlocked W must heal by the kit amount"
    );
    assert!((hero.mana - (hero.max_mana - w.base_mana_cost)).abs() < EPSILON);
    assert_eq!(player.hero.last_action.sequence, 1);
    assert_eq!(player.hero.last_action.kind, PlayerActionKind::Cast);
    assert_eq!(player.hero.last_action.slot, 1);
    assert!(
        world.projectiles.is_empty(),
        "self ability must not spawn a projectile"
    );
    let restored = hero.hp - 40.0;
    let mut log = common::combat_feedback::CombatLog::default();
    common::tick::skills(&mut world, &mut log, now, 0.0);
    let receipts = log.snapshot(now);
    assert_eq!(receipts.len(), 1);
    let receipt = &receipts[0];
    assert_eq!(receipt.source.id, self_target.id);
    assert_eq!(receipt.target.id, self_target.id);
    assert_eq!(receipt.action_slot, Some(1));
    assert_eq!(receipt.amount, 0.0);
    assert!((receipt.healing.unwrap() - restored).abs() < EPSILON);

    let hero = &mut world.players.get_mut(&caster).unwrap().hero;
    hero.hp = hero.max_hp;
    hero.mana = hero.max_mana;
    let later = now + scaled_cooldown(w, 1) + Duration::from_millis(1);
    cast_slot(&mut world, caster, self_target, 1, later);
    let hero = &world.players[&caster].hero;
    assert_eq!(hero.last_action.sequence, 2);
    assert_eq!(hero.hp, hero.max_hp);
    assert!((hero.mana - (hero.max_mana - w.base_mana_cost)).abs() < EPSILON);
    common::tick::skills(&mut world, &mut log, later, 0.0);
    assert!(log.snapshot(later).is_empty());
}

#[test]
fn cleric_renew_heals_the_lowest_health_ally_and_rejects_an_empty_cast() {
    let mut world = GameWorld::empty();
    let now = Instant::now();
    let caster = "127.0.0.1:52311".parse().unwrap();
    let ally = "127.0.0.1:52312".parse().unwrap();
    let other_ally = "127.0.0.1:52313".parse().unwrap();
    let enemy = "127.0.0.1:52314".parse().unwrap();
    setup_caster_and_target(&mut world, caster, ally, HeroClass::Cleric, 2.0, now);
    setup_caster_and_target(&mut world, caster, other_ally, HeroClass::Cleric, 4.0, now);
    setup_caster_and_target(&mut world, caster, enemy, HeroClass::Cleric, 1.0, now);
    for address in [ally, other_ally] {
        world.players.get_mut(&address).unwrap().hero.identity.team = Team::Green;
    }
    let caster_player = world.players.get_mut(&caster).unwrap();
    caster_player.hero.progress.level = 2;
    caster_player.hero.hp = 20.0;
    let mana = caster_player.hero.mana;
    let self_target = TargetId {
        kind: TargetKind::Player,
        id: caster_player.hero.identity.id,
    };
    world.players.get_mut(&enemy).unwrap().hero.hp = 5.0;
    cast_slot(&mut world, caster, self_target, 1, now);
    assert_eq!(world.players[&caster].timers.last_cast_at[1], None);
    assert_eq!(world.players[&caster].hero.mana, mana);
    assert_eq!(world.players[&caster].hero.last_action.sequence, 0);

    let ally_hero = &mut world.players.get_mut(&ally).unwrap().hero;
    ally_hero.hp = 10.0;
    ally_hero.max_hp = 80.0;
    let other_hero = &mut world.players.get_mut(&other_ally).unwrap().hero;
    other_hero.hp = 15.0;
    other_hero.max_hp = 200.0;
    cast_slot(&mut world, caster, self_target, 1, now);
    let caster_player = &world.players[&caster];
    let scale = crate::sim::cast::legacy_effect_scale(caster_player, 1);
    assert!((world.players[&other_ally].hero.hp - (15.0 + 30.0 * scale)).abs() < EPSILON);
    assert_eq!(world.players[&ally].hero.hp, 10.0);
    assert_eq!(world.players[&enemy].hero.hp, 5.0);
    assert_eq!(caster_player.hero.hp, 20.0);
    assert_eq!(caster_player.timers.last_cast_at[1], Some(now));
    assert_eq!(caster_player.hero.mana, mana - 20.0);
    assert_eq!(caster_player.hero.last_action.slot, 1);
}

#[test]
fn cleric_blessing_applies_a_timed_replicated_shield_to_nearby_allies() {
    let mut world = GameWorld::empty();
    let now = Instant::now();
    let caster = "127.0.0.1:52321".parse().unwrap();
    let in_range = "127.0.0.1:52322".parse().unwrap();
    let out_of_range = "127.0.0.1:52323".parse().unwrap();
    let enemy = "127.0.0.1:52324".parse().unwrap();
    setup_caster_and_target(&mut world, caster, in_range, HeroClass::Cleric, 7.9, now);
    setup_caster_and_target(
        &mut world,
        caster,
        out_of_range,
        HeroClass::Cleric,
        8.1,
        now,
    );
    setup_caster_and_target(&mut world, caster, enemy, HeroClass::Cleric, 2.0, now);
    for address in [in_range, out_of_range] {
        world.players.get_mut(&address).unwrap().hero.identity.team = Team::Green;
    }
    let caster_player = world.players.get_mut(&caster).unwrap();
    caster_player.hero.progress.level = 5;
    let self_target = TargetId {
        kind: TargetKind::Player,
        id: caster_player.hero.identity.id,
    };
    cast_slot(&mut world, caster, self_target, 3, now);
    assert_eq!(world.players[&caster].timers.last_cast_at[3], None);

    world.players.get_mut(&caster).unwrap().hero.progress.level = 6;
    cast_slot(&mut world, caster, self_target, 3, now);
    let caster_player = &world.players[&caster];
    let shield = 40.0 * crate::sim::cast::legacy_effect_scale(caster_player, 1);
    let shield_at = |address, time| {
        common::skills::state(&world.players[&address], time).map_or(0.0, |s| s.shield_hp)
    };
    assert_eq!(caster_player.timers.last_cast_at[3], Some(now));
    assert_eq!(shield_at(caster, now), shield);
    assert_eq!(shield_at(in_range, now), shield);
    assert_eq!(shield_at(out_of_range, now), 0.0);
    assert_eq!(shield_at(enemy, now), 0.0);
    assert_eq!(shield_at(in_range, now + Duration::from_secs(3)), 0.0);
    let ally = world.players.get_mut(&in_range).unwrap();
    assert!((ally.hero.skills.absorb(shield + 5.0, now) - 5.0).abs() < EPSILON);
}

#[test]
fn rank_scaling_boosts_damage_and_upgrades_cap_at_max_rank() {
    let mut world = GameWorld::empty();
    let now = Instant::now();
    let caster: SocketAddr = "127.0.0.1:52401".parse().unwrap();
    let victim: SocketAddr = "127.0.0.1:52402".parse().unwrap();
    let q = ability_for_class_slot(HeroClass::Ranger, SkillSlot::Q);
    let victim_id = setup_caster_and_target(
        &mut world,
        caster,
        victim,
        HeroClass::Ranger,
        q.cast_range * 0.5,
        now,
    );

    // Upgrades consume points and cap at the shared max rank (3).
    {
        let player = world.players.get_mut(&caster).unwrap();
        player.hero.progress.skill_points = 5;
        for _ in 0..5 {
            apply_skill_upgrade(player, 0);
        }
        assert_eq!(player.hero.progress.ranks[0], q.max_rank);
        assert_eq!(
            player.hero.progress.skill_points,
            5 - u32::from(q.max_rank - 1),
            "only rank-raising upgrades may consume points"
        );
    }

    cast_slot(
        &mut world,
        caster,
        TargetId {
            kind: TargetKind::Player,
            id: victim_id,
        },
        0,
        now,
    );
    let projectile = world
        .projectiles
        .values()
        .next()
        .expect("rank-3 cast fires");
    let expected = q.projectile_damage.unwrap() * rank_effect_scale(q.max_rank);
    assert!((projectile.damage - expected).abs() < EPSILON);
    let mana_spent = MAX_MANA - world.players.get(&caster).unwrap().hero.mana;
    assert!((mana_spent - scaled_mana_cost(q, q.max_rank)).abs() < EPSILON);
}

#[test]
fn cast_range_validation_covers_target_types_and_rejects_far_targets() {
    let mut world = GameWorld::empty();
    let caster_addr: SocketAddr = "127.0.0.1:53001".parse().unwrap();
    let target_addr: SocketAddr = "127.0.0.1:53002".parse().unwrap();
    let now = Instant::now();
    // Mage Q has the longest basic range; targets below sit at half range.
    let q = ability_for_class_slot(HeroClass::Mage, SkillSlot::Q);
    let cast_range = q.cast_range;
    let cooldown = scaled_cooldown(q, 1);

    world.ensure_connected(caster_addr, now);
    world.ensure_connected(target_addr, now);
    handle_join_request(
        world.players.get_mut(&caster_addr).unwrap(),
        Team::Green,
        CharacterChoice::Ipfs,
        HeroClass::Mage,
        None,
        &world.map_layout,
        now,
    );
    handle_join_request(
        world.players.get_mut(&target_addr).unwrap(),
        Team::Blue,
        CharacterChoice::Wang,
        HeroClass::default(),
        None,
        &world.map_layout,
        now,
    );
    {
        let caster = world.players.get_mut(&caster_addr).unwrap();
        caster.hero.x = 0.0;
        caster.hero.z = 0.0;
    }
    {
        let target = world.players.get_mut(&target_addr).unwrap();
        target.hero.x = cast_range * 0.5;
        target.hero.z = 0.0;
    }

    world.minions.insert(
        10,
        Minion {
            state: MinionState {
                kind: MinionKind::Melee,
                attack_sequence: 0,
                id: 10,
                team: Team::Blue,
                lane: Lane::Mid,
                x: 0.0,
                y: MINION_SPAWN_HEIGHT,
                z: cast_range * 0.5,
                yaw: 0.0,
                hp: MINION_MAX_HP,
                max_hp: MINION_MAX_HP,
                state: MinionBrainState::Marching,
                target_kind: None,
                target_id: None,
            },
            path: Vec::new(),
            next_waypoint: 0,
            last_attack_at: None,
            aggro_target: None,
        },
    );

    let mut structure_id = 20;
    add_structure(
        &mut world.structures,
        &mut structure_id,
        StructureKind::Tower,
        StructureRole::LaneTower { lane: Lane::Mid },
        Team::Blue,
        Vec3f::new(cast_range * 0.5, 3.0, cast_range * 0.25),
    );

    let mut next_neutral_id = 9_001;
    world.neutrals = build_neutral_camps(&mut next_neutral_id);
    let neutral_id = *world.neutrals.keys().next().unwrap();
    {
        let neutral = world.neutrals.get_mut(&neutral_id).unwrap();
        neutral.state.x = cast_range * 0.25;
        neutral.state.z = cast_range * 0.5;
    }

    let target_player_id = world.players.get(&target_addr).unwrap().hero.identity.id;
    let targets = [
        TargetId {
            kind: TargetKind::Player,
            id: target_player_id,
        },
        TargetId {
            kind: TargetKind::Minion,
            id: 10,
        },
        TargetId {
            kind: TargetKind::Structure,
            id: 20,
        },
        TargetId {
            kind: TargetKind::Neutral,
            id: neutral_id,
        },
    ];

    for (index, target) in targets.into_iter().enumerate() {
        world.players.get_mut(&caster_addr).unwrap().hero.mana = MAX_MANA;
        handle_cast_request(
            &mut world,
            caster_addr,
            target,
            0,
            now + (cooldown + Duration::from_millis(1)) * index as u32,
        );
        assert_eq!(world.projectiles.len(), index + 1);
    }

    {
        let target = world.players.get_mut(&target_addr).unwrap();
        target.hero.x = cast_range + PLAYER_HIT_RADIUS + 10.0;
        target.hero.z = 0.0;
    }
    let mana_before = world.players.get(&caster_addr).unwrap().hero.mana;
    let projectile_count = world.projectiles.len();
    handle_cast_request(
        &mut world,
        caster_addr,
        TargetId {
            kind: TargetKind::Player,
            id: target_player_id,
        },
        0,
        now + (cooldown + Duration::from_millis(1)) * 5,
    );

    assert_eq!(world.projectiles.len(), projectile_count);
    assert!((world.players.get(&caster_addr).unwrap().hero.mana - mana_before).abs() < EPSILON);
}

/// O13: casts resolve targets through the same hostile-target resolver as
/// basic attacks, so a tower protected by a living outer tower is rejected
/// (no projectile, no mana) and becomes a legal target once the outer falls.
#[test]
fn cast_on_a_protected_tower_is_rejected() {
    let mut world = GameWorld::empty();
    let caster_addr: SocketAddr = "127.0.0.1:53011".parse().unwrap();
    let now = Instant::now();
    let q = ability_for_class_slot(HeroClass::Mage, SkillSlot::Q);
    world.ensure_connected(caster_addr, now);
    handle_join_request(
        world.players.get_mut(&caster_addr).unwrap(),
        Team::Green,
        CharacterChoice::Ipfs,
        HeroClass::Mage,
        None,
        &world.map_layout,
        now,
    );
    {
        let caster = world.players.get_mut(&caster_addr).unwrap();
        caster.hero.x = 0.0;
        caster.hero.z = 0.0;
    }
    let mut structure_id = 30;
    for (tier, z) in [(1, 20.0), (2, 0.0)] {
        let id = structure_id;
        add_structure(
            &mut world.structures,
            &mut structure_id,
            StructureKind::Tower,
            StructureRole::LaneTower { lane: Lane::Mid },
            Team::Blue,
            Vec3f::new(q.cast_range * 0.5, 3.0, z),
        );
        world.structures.get_mut(&id).unwrap().state.tier = tier;
    }
    let inner = TargetId {
        kind: TargetKind::Structure,
        id: 31,
    };
    assert_eq!(world.structures[&31].state.tier, 2);

    handle_cast_request(&mut world, caster_addr, inner, 0, now);
    assert!(world.projectiles.is_empty(), "protected tower is rejected");
    assert!((world.players[&caster_addr].hero.mana - MAX_MANA).abs() < EPSILON);

    world.structures.get_mut(&30).unwrap().state.hp = 0.0;
    handle_cast_request(&mut world, caster_addr, inner, 0, now);
    assert_eq!(
        world.projectiles.len(),
        1,
        "unprotected once the outer falls"
    );
}
