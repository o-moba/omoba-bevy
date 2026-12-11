// i18n-strict
use crate::domain::CombatStats;
use crate::i18n::{LocaleId, data, tr, tr_in, trf, trf_in};
use crate::input_bindings::SKILL_CAST_KEYS;
use crate::input_context::GameplayInputContext;
use crate::net::{
    GameState, GameStateSnapshot, NetworkCommand, NetworkHeroClass, NetworkPlayerId,
    PlayerProgression, TargetId, TargetKind,
};
use crate::player::{MovementTarget, Player};
use crate::team::{Team, TeamSelection};
use bevy::prelude::*;
use shared::{
    AbilityDefinition, SkillSlot, TargetingMode, loadout::EquippedSkills, scaled_cast_range,
    scaled_cooldown, scaled_mana_cost,
};
use std::fmt::Display;

use super::cooldown::{LocalCastCooldown, local_hero_class, recast_sendable};
use super::feedback::ActionFeedback;
use super::selection::TargetState;
use crate::equipped_skills;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct PendingCastRequest {
    pub(super) slot: usize,
    pub(super) target_entity: Option<Entity>,
    pub(super) target: Option<TargetId>,
    pub(super) approach_announced: bool,
}

/// The ground point the mouse aims at for a skill held on the keyboard. The aim lane
/// (`standard::draw_aim`) and the cast read this one source, so what is sent is what
/// was drawn.
#[derive(Resource, Default, Debug, Clone, Copy, PartialEq)]
pub(crate) struct DesktopAim {
    /// The cursor's ground point this frame: `None` when the window is unfocused or the
    /// cursor is outside it.
    pub(crate) cursor: Option<Vec2>,
    /// The last cursor point while a skill key is held. When the cursor leaves the window
    /// mid-hold, the lane stays there and a release casts there.
    pub(crate) held: Option<Vec2>,
}

impl DesktopAim {
    pub(crate) fn aim(&self) -> Option<Vec2> {
        self.cursor.or(self.held)
    }
}

/// The ground point under the cursor of a focused window.
pub(crate) fn cursor_ground_point(
    window: &Window,
    camera: Option<(&Camera, &GlobalTransform)>,
    mode: crate::sprite::PlayerVisualMode,
) -> Option<Vec2> {
    let cursor = window.cursor_position().filter(|_| window.focused)?;
    let (camera, pose) = camera?;
    crate::player::viewport_to_simulation_world(camera, pose, cursor, mode, 0.0).map(|p| p.xz())
}

/// Samples [`DesktopAim`] before the keyboard cast reads it.
pub(super) fn sample_desktop_aim(
    keyboard: Res<ButtonInput<KeyCode>>,
    windows: Query<&Window, With<bevy::window::PrimaryWindow>>,
    camera: Query<(&Camera, &GlobalTransform), With<crate::camera::MainCamera>>,
    mode: Option<Res<crate::sprite::PlayerVisualMode>>,
    mut aim: ResMut<DesktopAim>,
) {
    aim.cursor = windows.single().ok().and_then(|window| {
        cursor_ground_point(
            window,
            camera.single().ok(),
            mode.as_deref()
                .copied()
                .unwrap_or(crate::sprite::PlayerVisualMode::Models3d),
        )
    });
    let holding = SKILL_CAST_KEYS
        .iter()
        .any(|key| keyboard.pressed(*key) || keyboard.just_released(*key));
    aim.held = if holding {
        aim.cursor.or(aim.held)
    } else {
        None
    };
}

#[derive(Resource, Default)]
pub(crate) struct PendingCast {
    pub(super) request: Option<PendingCastRequest>,
    pub(crate) aim: Option<Vec2>,
    /// Where the latest walk into cast range was sent. A move order that still points
    /// there is that walk and not an order of the player; it outlives the request so that
    /// the next cast can still tell the two apart.
    approach_target: Option<Vec3>,
}

impl PendingCast {
    pub(crate) fn is_pending(&self) -> bool {
        self.request.is_some()
    }

    pub(crate) fn cancel(&mut self) {
        self.request = None;
        self.aim = None;
    }

    #[cfg(test)]
    pub(crate) fn queued_for_movement_test() -> Self {
        Self {
            request: Some(PendingCastRequest {
                slot: 0,
                target_entity: None,
                target: None,
                approach_announced: true,
            }),
            aim: None,
            approach_target: None,
        }
    }

    #[cfg(test)]
    pub(crate) fn has_queued_request(&self) -> bool {
        self.request.is_some()
    }
}

/// A cast message about `ability` for the player, in the active language; the
/// log keeps English. `{ability}` is filled from the ability, `args` fill the rest.
fn ability_message(
    key: &'static str,
    ability: &AbilityDefinition,
    args: &[(&str, &dyn Display)],
) -> (String, String) {
    let shown = data::ability_name(ability);
    let mut display: Vec<(&str, &dyn Display)> = vec![("ability", &shown)];
    display.extend_from_slice(args);
    let mut english: Vec<(&str, &dyn Display)> = vec![("ability", &ability.name)];
    english.extend_from_slice(args);
    (trf(key, &display), trf_in(key, LocaleId::ENGLISH, &english))
}

/// Shows `key` about `ability` and logs it in English.
fn report(
    feedback: &mut ActionFeedback,
    key: &'static str,
    ability: &AbilityDefinition,
    args: &[(&str, &dyn Display)],
) {
    let (shown, english) = ability_message(key, ability, args);
    feedback.push_line(shown);
    info!("{english}");
}

/// Shows a fixed message and logs it in English.
fn report_plain(feedback: &mut ActionFeedback, key: &'static str) {
    feedback.push_line(tr(key));
    info!("{}", tr_in(key, LocaleId::ENGLISH));
}

/// Whether a legacy cast, sent or refused, ends the hero's move order. A cast on a unit
/// stops the hero as it always has: the order may be the walk into range that the cast
/// started. A self cast has nobody to stop for, and the server neither stops nor turns its
/// caster (`common/src/sim/cast.rs`), so it ends only such a walk and keeps the order the
/// player gave.
pub(super) fn cast_clears_move_order(
    targeting: TargetingMode,
    order: Option<Vec3>,
    approach: Option<Vec3>,
) -> bool {
    targeting != TargetingMode::SelfTarget || (order.is_some() && order == approach)
}

/// Resolves the target and sends a slot cast for the local player's class kit.
/// Client-side checks (unlock level, local cooldown, target presence) exist for
/// responsive UX only; the server re-validates everything authoritatively.
fn try_cast_slot(
    slot_index: usize,
    skills: &EquippedSkills,
    local: (&CombatStats, PlayerProgression, Option<&NetworkPlayerId>),
    selected_target: Option<TargetId>,
    command_writer: &mut MessageWriter<NetworkCommand>,
    feedback: &mut ActionFeedback,
    cast_cd: &mut LocalCastCooldown,
) -> bool {
    let Some(slot) = SkillSlot::from_index(slot_index as u8) else {
        return false;
    };
    let (stats, prog, net_id) = local;
    if !stats.is_alive() {
        return false;
    }
    let def = skills.ability(slot);
    if !equipped_skills::unlocked(skills, &prog)[slot.index()] {
        report(
            feedback,
            "combat.cast.locked",
            def,
            &[("level", &skills.unlock_level(slot))],
        );
        return false;
    }
    if cast_cd.recovery_secs > 0.0 {
        return false;
    }
    if cast_cd.remaining_secs[slot.index()] > 0.0 {
        let seconds = format!("{:.1}", cast_cd.remaining_secs[slot.index()]);
        report(
            feedback,
            "combat.cast.cooling_down",
            def,
            &[("seconds", &seconds)],
        );
        return false;
    }

    let target = match def.targeting {
        TargetingMode::SelfTarget => net_id.map(|id| TargetId {
            kind: TargetKind::Player,
            id: id.0,
        }),
        TargetingMode::UnitTarget => selected_target,
        TargetingMode::Direction | TargetingMode::Point => None,
    };
    let Some(target) = target else {
        report_plain(
            feedback,
            match def.targeting {
                TargetingMode::UnitTarget | TargetingMode::Direction | TargetingMode::Point => {
                    "combat.cast.no_target"
                }
                TargetingMode::SelfTarget => "combat.cast.not_connected",
            },
        );
        return false;
    };

    let rank = prog.ranks[slot.index()].clamp(1, def.max_rank);
    let mana_cost = scaled_mana_cost(def, rank);
    if stats.mana < mana_cost {
        let (mana, cost) = (format!("{:.0}", stats.mana), format!("{mana_cost:.0}"));
        report(
            feedback,
            "combat.cast.no_mana",
            def,
            &[("mana", &mana), ("cost", &cost)],
        );
        return false;
    }
    cast_cd.remaining_secs[slot.index()] = scaled_cooldown(def, rank).as_secs_f32();
    cast_cd.total_secs[slot.index()] = cast_cd.remaining_secs[slot.index()];
    command_writer.write(NetworkCommand::Cast {
        target,
        slot: slot.index() as u8,
    });
    info!("Casting {}", def.name);
    true
}

pub(crate) fn queue_cast_request(
    slot_index: usize,
    skills: &EquippedSkills,
    target_state: &TargetState,
    pending_cast: &mut PendingCast,
    feedback: &mut ActionFeedback,
) {
    let Some(slot) = SkillSlot::from_index(slot_index as u8) else {
        return;
    };
    let def = skills.ability(slot);
    let (target_entity, target) = match def.targeting {
        TargetingMode::SelfTarget | TargetingMode::Direction | TargetingMode::Point => (None, None),
        TargetingMode::UnitTarget => {
            let (Some(entity), Some(target)) =
                (target_state.selected_entity, target_state.selected_target)
            else {
                report_plain(feedback, "combat.cast.no_target");
                return;
            };
            (Some(entity), Some(target))
        }
    };
    pending_cast.aim = None;
    pending_cast.request = Some(PendingCastRequest {
        slot: slot_index,
        target_entity,
        target,
        approach_announced: false,
    });
}

pub(super) fn cast_spell_system(
    keyboard_input: Res<ButtonInput<KeyCode>>,
    game_state: Option<Res<GameStateSnapshot>>,
    team_selection: Res<TeamSelection>,
    local_player: Query<
        (
            &CombatStats,
            Option<&PlayerProgression>,
            Option<&NetworkPlayerId>,
            Option<&NetworkHeroClass>,
            Option<&crate::net::PlayerLoadout>,
        ),
        With<Player>,
    >,
    target_state: Res<TargetState>,
    mut pending_cast: ResMut<PendingCast>,
    mut feedback: ResMut<ActionFeedback>,
    context: Res<GameplayInputContext>,
    (windows, desktop_aim): (
        Query<&Window, With<bevy::window::PrimaryWindow>>,
        Option<Res<DesktopAim>>,
    ),
    mut aimed: Local<[bool; 4]>,
) {
    // Losing focus mid-hold (alt-tab, the desktop overview) cancels the hold like a
    // modal does. The window is marked unfocused a frame before the window system's
    // synthesized release arrives, so that release casts nothing.
    if !context.gameplay_allowed() || windows.single().is_ok_and(|window| !window.focused) {
        *aimed = [false; 4];
        return;
    }

    if let Some(game_state) = game_state.as_ref() {
        if !matches!(game_state.state, GameState::Running) {
            return;
        }
    }
    let Ok((_stats, _prog, _net_id, class, loadout)) = local_player.single() else {
        return;
    };
    let class = local_hero_class(Some(class), &team_selection);
    let Some(skills) = equipped_skills::resolve(class, loadout) else {
        *aimed = [false; 4];
        pending_cast.cancel();
        return;
    };
    let slot_index = if skills.resolved().is_some() {
        let mut released = None;
        for (slot, key) in SKILL_CAST_KEYS.iter().enumerate() {
            if keyboard_input.just_pressed(*key) {
                aimed[slot] = true;
            }
            // A release with the key down again in the same frame is a key-repeat
            // pair, not the end of the hold.
            if keyboard_input.just_released(*key) && !keyboard_input.pressed(*key) {
                if aimed[slot] {
                    released = Some(slot);
                }
                aimed[slot] = false;
            }
        }
        released
    } else {
        *aimed = [false; 4];
        SKILL_CAST_KEYS
            .iter()
            .position(|key| keyboard_input.just_pressed(*key))
    };
    let Some(slot_index) = slot_index else {
        return;
    };
    queue_cast_request(
        slot_index,
        &skills,
        &target_state,
        &mut pending_cast,
        &mut feedback,
    );
    if skills.resolved().is_some() && pending_cast.is_pending() {
        // The aim at release, so a cast buffered through recovery goes where it was drawn.
        pending_cast.aim = desktop_aim.and_then(|aim| aim.aim());
    }
}

pub(super) fn resolve_pending_cast_system(
    mut commands: Commands,
    team_selection: Res<TeamSelection>,
    local_player: Query<
        (
            Entity,
            &Transform,
            &CombatStats,
            Option<&PlayerProgression>,
            Option<&NetworkPlayerId>,
            Option<&NetworkHeroClass>,
            &Team,
            Option<&MovementTarget>,
        ),
        With<Player>,
    >,
    target_query: Query<(&Transform, &CombatStats), Without<Player>>,
    mut pending_cast: ResMut<PendingCast>,
    mut command_writer: MessageWriter<NetworkCommand>,
    mut feedback: ResMut<ActionFeedback>,
    mut cast_cd: ResMut<LocalCastCooldown>,
    context: Res<GameplayInputContext>,
    protection: Query<&crate::net::NetworkStructureProtected>,
    equipment: Query<&crate::net::PlayerEquipment, With<Player>>,
    sticks: (
        Option<Res<crate::mobile_controls::MobileControls>>,
        Option<Res<crate::gamepad::GamepadControls>>,
        Option<Res<crate::debug::DebugToggles>>,
    ),
    validity: crate::targeting::TargetValidity,
    game: Option<Res<GameStateSnapshot>>,
    loadouts: Query<&crate::net::PlayerLoadout, With<Player>>,
    aim_view: (
        Query<&Window, With<bevy::window::PrimaryWindow>>,
        Query<(&Camera, &GlobalTransform), With<crate::camera::MainCamera>>,
        Option<Res<crate::sprite::PlayerVisualMode>>,
        super::aim_preview::AimWorld,
        super::selection::TargetCandidates,
    ),
) {
    let no_cooldowns = sticks.2.as_ref().is_some_and(|debug| debug.no_cooldowns)
        || game
            .as_ref()
            .and_then(|g| g.sandbox.as_ref())
            .is_some_and(|s| s.config.player.no_cooldowns);
    if no_cooldowns {
        cast_cd.remaining_secs = [0.0; 4];
        cast_cd.recovery_secs = 0.0;
    }
    // Touch and controller casts never walk to an out-of-range target.
    let touch_mode = sticks.0.as_ref().is_some_and(|mobile| mobile.enabled)
        || sticks.1.as_ref().is_some_and(|pad| pad.active);
    if !context.gameplay_allowed() {
        pending_cast.cancel();
        return;
    }

    let Some(request) = pending_cast.request else {
        return;
    };
    let Ok((player_entity, player_transform, stats, progression, net_id, class, team, order)) =
        local_player.single()
    else {
        pending_cast.cancel();
        return;
    };
    let class = local_hero_class(Some(class), &team_selection);
    let Some(slot) = SkillSlot::from_index(request.slot as u8) else {
        pending_cast.cancel();
        return;
    };
    let Some(skills) = equipped_skills::resolve(class, loadouts.single().ok()) else {
        pending_cast.cancel();
        return;
    };
    let definition = skills.ability(slot);
    let prog = progression.copied().unwrap_or_default();
    let rank = prog.ranks[slot.index()].clamp(1, definition.max_rank);
    if let Some(skill) = skills.skill(slot) {
        let state = loadouts.single().ok().and_then(|s| s.0.as_ref());
        // Touch and controller casts always carry their aim and a self cast needs none.
        // A desktop cast without a cursor aim (the cursor never was over the focused
        // window) is dropped rather than sent along the hero's facing.
        let cursor = aim_view.0.single().ok().and_then(|window| {
            cursor_ground_point(
                window,
                aim_view.1.single().ok(),
                aim_view
                    .2
                    .as_deref()
                    .copied()
                    .unwrap_or(crate::sprite::PlayerVisualMode::Models3d),
            )
        });
        // The replicated flag only opens the recast window. A recast with a gate is also
        // refused away from the skill's own effect (Mountain Echo).
        let offered = state.is_some_and(|s| s.slots[slot.index()].can_recast);
        let recast = state.is_some_and(|s| {
            recast_sendable(
                skill,
                &s.slots[slot.index()],
                player_transform.translation.xz(),
                net_id
                    .map(|id| id.0)
                    .or(game.as_ref().map(|game| game.your_id))
                    .unwrap_or(0),
                game.as_ref().map_or(&[], |game| &game.skill_effects),
            )
        });
        if !stats.is_alive() || !equipped_skills::unlocked(&skills, &prog)[slot.index()] {
            pending_cast.cancel();
            return;
        }
        if offered && !recast {
            // The server reads this press as the recast and drops it without a word; a
            // first cast is not possible while the window is open.
            report_plain(&mut feedback, "combat.standard.not_ready");
            pending_cast.cancel();
            return;
        }
        // A recast (a zone detonation, a ride along a hook) keeps the old fallback: most
        // ignore the aim, and the server reads the press either way.
        let origin = player_transform.translation.xz();
        let Some(aim) = pending_cast
            .aim
            .or(cursor)
            .or_else(|| (definition.targeting == TargetingMode::SelfTarget).then_some(origin))
            .or_else(|| {
                (touch_mode || recast).then(|| origin + player_transform.forward().xz() * 10.0)
            })
            .filter(|aim| aim.is_finite())
        else {
            report_plain(&mut feedback, "combat.cast.no_aim");
            pending_cast.cancel();
            return;
        };
        if !recast && cast_cd.recovery_secs > 0.0 {
            return;
        }
        let mana_cost = skills.mana_cost(rank, slot, recast);
        if (!recast && cast_cd.remaining_secs[slot.index()] > 0.0) || stats.mana < mana_cost {
            report_plain(
                &mut feedback,
                if stats.mana < mana_cost {
                    "combat.hotbar.need_mana"
                } else {
                    "combat.standard.not_ready"
                },
            );
            pending_cast.cancel();
            return;
        }
        let origin = player_transform.translation.xz();
        let range = scaled_cast_range(definition, rank);
        let aim = super::standard::sent_aim(
            origin,
            super::standard::bounded_aim(origin, aim, definition.targeting, range),
            &skill.effect,
            range,
        );
        if matches!(
            skill.effect,
            shared::loadout::SkillEffect::Technique {
                action: shared::loadout::Technique::BlinkShot,
                ..
            }
        ) && !aim_view.3.blink_legal(aim, &aim_view.4)
        {
            // The server drops a blink onto a landing it does not allow without a word.
            // Nothing is sent, so no cooldown is predicted and the move order stays.
            report_plain(&mut feedback, "combat.standard.blocked_landing");
            pending_cast.cancel();
            return;
        }
        // A cast on an ally is dropped without a word as well when the server finds no ally
        // it may take at the aim: an allied hero for Orbital Guard, an allied hero or minion
        // for Sheltering Leap, the caster being one of them. What is sent is the unit that
        // was found.
        let needs_ally = crate::skill_presentation::geometry::pick_rule(skill.id)
            .filter(|rule| !recast && rule.ally && !rule.pick_optional);
        let aim = if let Some(rule) = needs_ally {
            let caster = super::aim_preview::Caster {
                position: origin,
                id: net_id.map(|id| id.0),
                team: *team,
                flags: state,
                slot: slot.index(),
            };
            let Some(ally) = aim_view.3.ally_aim(rule, &caster, range, aim, &aim_view.4) else {
                report_plain(&mut feedback, "combat.cast.no_ally");
                pending_cast.cancel();
                return;
            };
            ally
        } else {
            aim
        };
        command_writer.write(NetworkCommand::CastSkill {
            slot: slot.index() as u8,
            aim,
        });
        commands
            .entity(player_entity)
            .remove::<(MovementTarget, crate::player::MovementRoute)>();
        if !recast {
            cast_cd.recovery_secs = if no_cooldowns {
                0.0
            } else {
                skill.windup_secs.max(
                    if matches!(
                        skill.effect,
                        shared::loadout::SkillEffect::WeaponToggle { .. }
                    ) {
                        0.0
                    } else {
                        0.15
                    },
                )
            };
            let bonuses = equipment
                .single()
                .map(|e| e.item_bonuses)
                .unwrap_or_default();
            let duration = if no_cooldowns {
                0.0
            } else {
                equipped_skills::cooldown(
                    &skills,
                    prog.level,
                    rank,
                    slot,
                    bonuses,
                    game.as_ref().is_some_and(|g| g.sandbox.is_some()),
                )
            };
            cast_cd.remaining_secs[slot.index()] = duration;
            cast_cd.total_secs[slot.index()] = duration;
            cast_cd.pending_slot = Some(slot.index());
            cast_cd.prediction_grace_secs = 0.3;
        }
        pending_cast.cancel();
        return;
    }
    let clears_move_order = cast_clears_move_order(
        definition.targeting,
        order.map(|order| order.target),
        pending_cast.approach_target,
    );
    let rejection = if !stats.is_alive() {
        Some(tr("combat.cast.wait_respawn").to_string())
    } else if !equipped_skills::unlocked(&skills, &prog)[slot.index()] {
        Some(
            ability_message(
                "combat.cast.unlocks_at",
                definition,
                &[("level", &skills.unlock_level(slot))],
            )
            .0,
        )
    } else if cast_cd.remaining_secs[slot.index()] > 0.0 {
        let seconds = format!("{:.1}", cast_cd.remaining_secs[slot.index()]);
        Some(ability_message("combat.cast.ready_in", definition, &[("seconds", &seconds)]).0)
    } else if stats.mana < scaled_mana_cost(definition, rank) {
        let mana = format!("{:.0}", stats.mana);
        let cost = format!("{:.0}", scaled_mana_cost(definition, rank));
        Some(
            ability_message(
                "combat.cast.no_mana",
                definition,
                &[("mana", &mana), ("cost", &cost)],
            )
            .0,
        )
    } else if request
        .target_entity
        .and_then(|entity| protection.get(entity).ok())
        .is_some_and(|protected| protected.0)
    {
        Some(tr("combat.cast.protected").to_string())
    } else if definition.targeting == TargetingMode::UnitTarget
        && request
            .target_entity
            .zip(request.target)
            .is_none_or(|(entity, id)| !validity.valid(entity, id, *team))
    {
        Some(tr("combat.cast.target_gone").to_string())
    } else {
        None
    };
    if let Some(message) = rejection {
        feedback.push_line(message);
        pending_cast.cancel();
        if clears_move_order {
            commands
                .entity(player_entity)
                .remove::<(MovementTarget, crate::player::MovementRoute)>();
        }
        return;
    }

    // Buffer the latest skill through the short shared recovery window.
    if cast_cd.recovery_secs > 0.0 {
        return;
    }
    if definition.targeting == TargetingMode::UnitTarget {
        let (Some(target_entity), Some(target)) = (request.target_entity, request.target) else {
            pending_cast.cancel();
            return;
        };
        let Ok((target_transform, target_stats)) = target_query.get(target_entity) else {
            pending_cast.cancel();
            commands
                .entity(player_entity)
                .remove::<(MovementTarget, crate::player::MovementRoute)>();
            return;
        };
        if !target_stats.is_alive() {
            pending_cast.cancel();
            return;
        }
        let progression = progression.copied().unwrap_or_default();
        let rank = progression.ranks[slot.index()].clamp(1, definition.max_rank);
        let aram = game.as_ref().is_some_and(|game| game.is_aram());
        let mut cast_range = shared::scaled_cast_range(definition, rank);
        if aram || shared::aram::is_warrior_contact_skill(definition) {
            cast_range += validity.radius(target_entity, target);
        }
        if !within_cast_range(
            player_transform.translation,
            target_transform.translation,
            cast_range,
        ) {
            if touch_mode {
                feedback.push_line(tr("combat.cast.out_of_range"));
                pending_cast.cancel();
                return;
            }
            commands.entity(player_entity).insert(MovementTarget {
                target: target_transform.translation,
            });
            pending_cast.approach_target = Some(target_transform.translation);
            if !request.approach_announced {
                report(&mut feedback, "combat.cast.approaching", definition, &[]);
                if let Some(request) = pending_cast.request.as_mut() {
                    request.approach_announced = true;
                }
            }
            return;
        }
    }

    if clears_move_order {
        commands.entity(player_entity).remove::<MovementTarget>();
    }
    let sent = try_cast_slot(
        request.slot,
        &skills,
        (stats, progression.copied().unwrap_or_default(), net_id),
        request.target,
        &mut command_writer,
        &mut feedback,
        &mut cast_cd,
    );
    if sent
        && !matches!(
            definition.ally_effect,
            Some(shared::AllyEffect::HealLowest { .. })
        )
    {
        let bonuses = equipment
            .single()
            .map(|equipment| equipment.item_bonuses)
            .unwrap_or_default();
        cast_cd.remaining_secs[slot.index()] = equipped_skills::cooldown(
            &skills,
            prog.level,
            rank,
            slot,
            bonuses,
            game.as_ref().is_some_and(|g| g.sandbox.is_some()),
        );
        cast_cd.total_secs[slot.index()] = cast_cd.remaining_secs[slot.index()];
        if no_cooldowns {
            cast_cd.remaining_secs[slot.index()] = 0.0;
        }
        cast_cd.recovery_secs = if no_cooldowns {
            0.0
        } else {
            shared::hero_balance::skill_recovery_secs(prog.level)
        };
        cast_cd.pending_slot = Some(slot.index());
        cast_cd.prediction_grace_secs = 0.3;
    }
    pending_cast.cancel();
}

pub(super) fn within_cast_range(
    local_position: Vec3,
    target_position: Vec3,
    cast_range: f32,
) -> bool {
    local_position.xz().distance(target_position.xz()) <= cast_range
}
