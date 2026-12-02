//! Accepted ARAM strikes resolve on contact or release, after their windup.
use std::{net::SocketAddr, time::Duration};

use shared::{
    BASIC_ATTACK_ACTION_SLOT, HeroClass,
    clock::Instant,
    combat::{CombatEntityKind, CombatEvent, ProjectileStyle},
    handheld::HandheldSelection,
    loadout::DamageType,
    wire::{GameState, ProjectileState, TargetId},
};

use crate::{
    balance::{CAST_SPAWN_HEIGHT, PROJECTILE_LIFETIME, PROJECTILE_RADIUS},
    basic_attack::{can_attack, resolve_hostile_target},
    combat_feedback::HitSource,
    entities::{Projectile, Vec3f},
    game_world::GameWorld,
};

pub(crate) fn handheld(class: HeroClass, choice: HandheldSelection) -> HandheldSelection {
    if class == HeroClass::Cleric && choice.is_default() {
        HandheldSelection::Item("dawn-scepter".into())
    } else {
        choice
    }
}

pub(crate) struct Strike {
    source: u64,
    sequence: u64,
    slot: u8,
    target: TargetId,
    release: Instant,
    damage: f32,
    reach: f32,
}

pub(crate) fn queue_strike(
    world: &mut GameWorld,
    addr: SocketAddr,
    target: TargetId,
    damage: f32,
    reach: f32,
    now: Instant,
) -> bool {
    if !world.map_layout.is_aram() {
        return false;
    }
    let player = world.players.get_mut(&addr).unwrap();
    let action = &player.hero.last_action;
    let Some(delay) =
        shared::aram::attack_release_secs(player.hero.identity.hero_class, action.slot)
    else {
        return false;
    };
    let release = now + Duration::from_secs_f32(delay);
    player.timers.aram_windup_until = Some(release);
    world.aram_strikes.insert(
        addr,
        Strike {
            source: player.hero.identity.id,
            sequence: action.sequence,
            slot: action.slot,
            target,
            release,
            damage,
            reach,
        },
    );
    true
}

fn still_winding_up(world: &GameWorld, addr: SocketAddr, strike: &Strike, now: Instant) -> bool {
    world.players.get(&addr).is_some_and(|player| {
        can_attack(player, now)
            && player.hero.identity.id == strike.source
            && player.hero.last_action.sequence == strike.sequence
    })
}

pub(crate) fn release_strikes(world: &mut GameWorld, now: Instant) -> Vec<CombatEvent> {
    let mut events = Vec::new();
    let mut due = Vec::new();
    for (addr, strike) in std::mem::take(&mut world.aram_strikes) {
        let live = matches!(world.game_state, GameState::Running)
            && still_winding_up(world, addr, &strike, now);
        if live && now < strike.release {
            world.aram_strikes.insert(addr, strike);
        } else {
            if let Some(player) = world.players.get_mut(&addr) {
                player.timers.aram_windup_until = None;
            }
            if live {
                due.push((addr, strike));
            }
        }
    }
    due.sort_unstable_by_key(|(_, strike)| (strike.release, strike.source));
    for (addr, strike) in due {
        if !matches!(world.game_state, GameState::Running)
            || !still_winding_up(world, addr, &strike, now)
        {
            continue;
        }
        let player = &world.players[&addr];
        let team = player.hero.identity.team;
        if !player.modifiers.bypass_vision
            && !crate::vision::target_visible(team, strike.target, world, now)
        {
            continue;
        }
        let Some((target, radius)) = resolve_hostile_target(
            team,
            strike.target,
            &world.players,
            &world.minions,
            &world.structures,
            &world.neutrals,
        ) else {
            continue;
        };
        let hero = &player.hero;
        let origin = Vec3f::new(hero.x, hero.y + CAST_SPAWN_HEIGHT, hero.z);
        if hero.identity.hero_class == HeroClass::Warrior {
            if !crate::basic_attack::within_reach(origin, target, strike.reach, radius) {
                continue;
            }
            let mut source = HitSource::new(
                CombatEntityKind::Player,
                strike.source,
                ProjectileStyle::Crescent,
            );
            source.action_slot = Some(strike.slot);
            let hits = if strike.slot == BASIC_ATTACK_ACTION_SLOT {
                crate::skills::basic_impact(
                    world,
                    strike.target,
                    strike.damage,
                    source,
                    team,
                    0,
                    now,
                )
            } else {
                crate::skills::apply_hit(
                    world,
                    strike.target,
                    strike.damage,
                    DamageType::Physical,
                    source,
                    team,
                    false,
                    false,
                    false,
                    now,
                )
            };
            events.extend(hits);
        } else {
            let direction = Vec3f::new(
                target.x - origin.x,
                target.y - origin.y,
                target.z - origin.z,
            )
            .normalize_or_zero();
            let speed = shared::aram::arrow_speed(strike.slot);
            let id = world.next_projectile_id;
            world.next_projectile_id += 1;
            world.projectiles.insert(
                id,
                Projectile {
                    state: ProjectileState {
                        id,
                        source_kind: CombatEntityKind::Player,
                        style: ProjectileStyle::Arrow,
                        action_slot: Some(strike.slot),
                        direction: [direction.x, direction.y, direction.z],
                        owner_id: strike.source,
                        owner_team: team,
                        x: origin.x,
                        y: origin.y,
                        z: origin.z,
                    },
                    target: strike.target,
                    velocity: Vec3f::new(
                        direction.x * speed,
                        direction.y * speed,
                        direction.z * speed,
                    ),
                    homing: true,
                    guaranteed_hit: true,
                    damage: strike.damage,
                    radius: PROJECTILE_RADIUS,
                    expires_at: now + PROJECTILE_LIFETIME,
                },
            );
        }
    }
    events
}
