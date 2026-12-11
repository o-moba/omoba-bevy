//! Homing projectile flight and impact resolution.

use shared::combat::{CombatEntityKind, CombatEvent, ProjectileStyle};
use shared::map::Team;
use shared::wire::{GameState, StructureKind, TargetId, TargetKind};

use crate::balance::{
    AIM_HEIGHT, BASE_TOWER_SIZE, MINION_RADIUS, NEUTRAL_RADIUS, PLAYER_HIT_RADIUS,
    PROJECTILE_SPEED, TOWER_SIZE,
};
use crate::combat_feedback::HitSource;
use crate::entities::{Projectile, Vec3f};
use crate::game_world::{GameWorld, TickCtx};

/// Flies every projectile one step and resolves the impacts. The tick still
/// runs the minion-targeted and the other projectiles as two filtered passes
/// at their historical points in the frame; tests exercise the whole path.
#[cfg(any(test, feature = "test-support"))]
pub fn simulate_projectiles(world: &mut GameWorld, tick: TickCtx) -> Vec<CombatEvent> {
    simulate_projectiles_filtered(world, tick, |_| true)
}

/// Flies only the projectiles whose target kind passes `targets`; the others
/// are left untouched. The tick uses it to keep the minion-targeted pass at
/// its historical point in the frame, ahead of the rest of the simulation.
pub fn simulate_projectiles_filtered(
    world: &mut GameWorld,
    tick: TickCtx,
    targets: impl Fn(TargetKind) -> bool,
) -> Vec<CombatEvent> {
    let TickCtx { now, dt } = tick;
    let aram = world.map_layout.is_aram();
    let GameWorld {
        players,
        structures,
        minions,
        neutrals,
        projectiles,
        game_state,
        ..
    } = world;
    if !matches!(game_state, GameState::Running) {
        return Vec::new();
    }
    let mut damage_events: Vec<(u64, TargetId, f32, Team, HitSource)> = Vec::new();

    let mut step = |projectile: &mut Projectile| -> bool {
        if !targets(projectile.target.kind) {
            return true;
        }
        if !projectile.guaranteed_hit && now >= projectile.expires_at {
            return false;
        }

        // A projectile whose target is gone or dead is dropped without impact.
        let (target_pos, target_radius) = match projectile.target.kind {
            TargetKind::Player => {
                let Some(target) = players.values().find(|player| {
                    player.hero.identity.id == projectile.target.id && player.hero.hp > 0.0
                }) else {
                    return false;
                };
                (
                    Vec3f::new(target.hero.x, target.hero.y + AIM_HEIGHT, target.hero.z),
                    PLAYER_HIT_RADIUS,
                )
            }
            TargetKind::Minion => {
                let Some(minion) = minions.get(&projectile.target.id) else {
                    return false;
                };
                if minion.state.hp <= 0.0 {
                    return false;
                }
                (
                    Vec3f::new(
                        minion.state.x,
                        minion.state.y + MINION_RADIUS * 0.8,
                        minion.state.z,
                    ),
                    MINION_RADIUS,
                )
            }
            TargetKind::Structure => {
                let Some(structure) = structures.get(&projectile.target.id) else {
                    return false;
                };
                if structure.state.hp <= 0.0 {
                    return false;
                }
                let target_radius = match structure.state.kind {
                    StructureKind::Tower => TOWER_SIZE * 0.5,
                    StructureKind::BaseTower => BASE_TOWER_SIZE * 0.5,
                };
                (
                    Vec3f::new(structure.state.x, structure.state.y, structure.state.z),
                    target_radius,
                )
            }
            TargetKind::Neutral => {
                let Some(neutral) = neutrals.get(&projectile.target.id) else {
                    return false;
                };
                if neutral.dead_until.is_some() || neutral.state.hp <= 0.0 {
                    return false;
                }
                (
                    Vec3f::new(
                        neutral.state.x,
                        neutral.state.y + NEUTRAL_RADIUS * 0.85,
                        neutral.state.z,
                    ),
                    NEUTRAL_RADIUS,
                )
            }
        };

        let from = [projectile.state.x, projectile.state.z];
        let speed = if aram
            && projectile.state.style == ProjectileStyle::Arrow
            && projectile.state.source_kind == CombatEntityKind::Player
        {
            shared::aram::arrow_speed(projectile.state.action_slot.unwrap_or_default())
        } else {
            PROJECTILE_SPEED
        };
        let impact = step_homing(projectile, target_pos, target_radius, dt, speed);
        let to = [projectile.state.x, projectile.state.z];
        if let Some((holder, factor)) = crate::skills::advanced::intercept_players(
            players,
            projectile.state.owner_team,
            from,
            to,
            projectile.radius,
            now,
        ) {
            damage_events.push((
                projectile.state.id,
                TargetId {
                    kind: TargetKind::Player,
                    id: holder,
                },
                projectile.damage * factor,
                projectile.state.owner_team,
                HitSource::projectile(&projectile.state),
            ));
            return false;
        }
        if impact {
            damage_events.push((
                projectile.state.id,
                projectile.target,
                projectile.damage,
                projectile.state.owner_team,
                HitSource::projectile(&projectile.state),
            ));
            return false;
        }
        true
    };
    // Step in creation order too: an intercept counts the blocks of its
    // holder (`intercept_players`), so with two projectiles blocked in one
    // tick, HashMap order would decide which one the first block takes.
    let mut ids: Vec<u64> = projectiles.keys().copied().collect();
    ids.sort_unstable();
    for id in ids {
        if let Some(projectile) = projectiles.get_mut(&id)
            && !step(projectile)
        {
            projectiles.remove(&id);
        }
    }

    // HashMap traversal must not decide which simultaneous base hit wins.
    // Apply impacts in projectile creation order and retain the final blow receipt.
    damage_events.sort_unstable_by_key(|(id, ..)| *id);
    let mut receipts = Vec::new();
    for (id, target, damage, attacker_team, source) in damage_events {
        if !matches!(world.game_state, GameState::Running) {
            break;
        }
        if source.entity.kind == shared::combat::CombatEntityKind::Player
            && source.action_slot == Some(shared::BASIC_ATTACK_ACTION_SLOT)
        {
            receipts.extend(crate::skills::basic_impact(
                world,
                target,
                damage,
                source,
                attacker_team,
                id,
                now,
            ));
        } else {
            let kind = if source.action_slot.is_some_and(|slot| slot < 4) {
                shared::loadout::DamageType::Magic
            } else {
                shared::loadout::DamageType::Physical
            };
            receipts.extend(crate::skills::apply_hit(
                world,
                target,
                damage,
                kind,
                source,
                attacker_team,
                false,
                false,
                false,
                now,
            ));
        }
    }
    receipts
}

/// Steers a homing projectile at `target_pos`, advances it by `dt` and reports
/// whether its swept sphere reached the target. A homing projectile already
/// sitting on its target counts as a hit.
fn step_homing(
    projectile: &mut Projectile,
    target_pos: Vec3f,
    target_radius: f32,
    dt: f32,
    speed: f32,
) -> bool {
    let start = Vec3f::new(projectile.state.x, projectile.state.y, projectile.state.z);
    if projectile.homing {
        let direction = Vec3f::new(
            target_pos.x - start.x,
            target_pos.y - start.y,
            target_pos.z - start.z,
        )
        .normalize_or_zero();
        if direction.x == 0.0 && direction.y == 0.0 && direction.z == 0.0 {
            return true;
        }
        projectile.state.direction = [direction.x, direction.y, direction.z];
        projectile.velocity = Vec3f::new(
            direction.x * speed,
            direction.y * speed,
            direction.z * speed,
        );
    }
    let end = start.add_scaled(projectile.velocity, dt);
    projectile.state.x = end.x;
    projectile.state.y = end.y;
    projectile.state.z = end.z;

    swept_sphere_intersects_target(start, end, target_pos, projectile.radius + target_radius)
}

pub fn swept_sphere_intersects_target(
    start: Vec3f,
    end: Vec3f,
    target: Vec3f,
    radius: f32,
) -> bool {
    let seg_x = end.x - start.x;
    let seg_y = end.y - start.y;
    let seg_z = end.z - start.z;
    let seg_len_sq = seg_x * seg_x + seg_y * seg_y + seg_z * seg_z;
    if seg_len_sq <= 0.000_001 {
        return start.distance_squared(target) <= radius * radius;
    }

    let to_target_x = target.x - start.x;
    let to_target_y = target.y - start.y;
    let to_target_z = target.z - start.z;
    let t = ((to_target_x * seg_x + to_target_y * seg_y + to_target_z * seg_z) / seg_len_sq)
        .clamp(0.0, 1.0);
    let closest = Vec3f::new(
        start.x + seg_x * t,
        start.y + seg_y * t,
        start.z + seg_z * t,
    );

    closest.distance_squared(target) <= radius * radius
}
