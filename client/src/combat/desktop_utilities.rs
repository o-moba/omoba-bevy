//! Keyboard utility buttons above the desktop skill bar.
// i18n-strict

use bevy::prelude::*;
use shared::utility::{
    DASH_COOLDOWN_SECS, HASTE_COOLDOWN_SECS, HASTE_DURATION_SECS, RECALL_CHANNEL_SECS,
    UtilityAction,
};

use crate::{
    domain::{CombatStats, MovementRoute, MovementTarget, Player},
    input_bindings::{DASH_BINDING, HASTE_BINDING, RECALL_BINDING},
    input_context::GameplayInputContext,
    mobile_controls::MobileControls,
    net::{NetworkCommand, PlayerUtility},
    ui::{
        Activated, Pressable, UiAction,
        kit_assets::Icon,
        tokens::space,
        widgets::{
            ButtonStyle,
            game::{self, AbilityView},
            surfaces::Tooltip,
        },
    },
};

const CONTROL_SIZE: f32 = 42.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DesktopUtility {
    Recall,
    Dash,
    Haste,
}

pub(super) fn spawn_buttons(hotbar: &mut ChildSpawnerCommands) {
    spawn_row(hotbar, false, &[DesktopUtility::Recall]);
    spawn_row(hotbar, true, &[DesktopUtility::Dash, DesktopUtility::Haste]);
}

fn spawn_row(hotbar: &mut ChildSpawnerCommands, right: bool, actions: &[DesktopUtility]) {
    let edge = Val::Px(space::S4);
    hotbar
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: if right { Val::Auto } else { edge },
                right: if right { edge } else { Val::Auto },
                bottom: Val::Percent(100.0),
                margin: UiRect::bottom(edge),
                column_gap: Val::Px(space::S8),
                ..default()
            },
            Name::new(if right {
                "DesktopMobilityRow"
            } else {
                "DesktopRecallRow"
            }),
            Pickable::IGNORE,
        ))
        .with_children(|row| {
            for &action in actions {
                let (icon, label, id, tooltip) = match action {
                    DesktopUtility::Recall => (
                        Icon::HudRecall,
                        RECALL_BINDING.1,
                        "DesktopRecall",
                        "touch.recall",
                    ),
                    DesktopUtility::Dash => {
                        (Icon::HudDash, DASH_BINDING.1, "DesktopDash", "touch.dash")
                    }
                    DesktopUtility::Haste => (
                        Icon::HudHaste,
                        HASTE_BINDING.1,
                        "DesktopHaste",
                        "touch.haste",
                    ),
                };
                let button = game::ability_button(
                    row,
                    AbilityView {
                        ability: None,
                        icon,
                        key: Some(label),
                        cost: None,
                        rank: 1,
                        cooldown: None,
                        locked: false,
                        unlock_level: None,
                        no_mana: false,
                        pips: false,
                        ring: false,
                    },
                    CONTROL_SIZE,
                    action,
                    id,
                );
                row.commands().entity(button).insert(Tooltip {
                    title: None,
                    body: tooltip,
                });
            }
        });
}

fn dash_direction(
    transform: &Transform,
    target: Option<&MovementTarget>,
    route: Option<&MovementRoute>,
) -> Vec2 {
    target
        .and_then(|target| {
            let next = route
                .and_then(|route| route.waypoints.first().copied())
                .unwrap_or(target.target);
            (next - transform.translation).xz().try_normalize()
        })
        .unwrap_or_else(|| transform.forward().xz().normalize_or_zero())
}

pub(super) fn activate_mobility(
    keys: Res<ButtonInput<KeyCode>>,
    context: Res<GameplayInputContext>,
    mobile: Option<Res<MobileControls>>,
    mut buttons: MessageReader<Activated<DesktopUtility>>,
    player: Query<
        (
            &Transform,
            &CombatStats,
            &PlayerUtility,
            Option<&MovementTarget>,
            Option<&MovementRoute>,
        ),
        With<Player>,
    >,
    mut commands: MessageWriter<NetworkCommand>,
) {
    if !context.gameplay_allowed() || mobile.is_some_and(|controls| controls.enabled) {
        buttons.clear();
        return;
    }
    let mut dash = keys.just_pressed(DASH_BINDING.0);
    let mut haste = keys.just_pressed(HASTE_BINDING.0);
    for button in buttons.read() {
        match button.action {
            DesktopUtility::Dash => dash = true,
            DesktopUtility::Haste => haste = true,
            DesktopUtility::Recall => {}
        }
    }
    if !dash && !haste {
        return;
    }
    let Ok((transform, stats, utility, target, route)) = player.single() else {
        return;
    };
    if !stats.is_alive() {
        return;
    }
    if dash && utility.state.dash_remaining_secs <= 0.0 {
        commands.write(NetworkCommand::Utility {
            action: UtilityAction::Dash,
            direction: dash_direction(transform, target, route),
        });
    }
    if haste && utility.state.haste_remaining_secs <= 0.0 {
        commands.write(NetworkCommand::Utility {
            action: UtilityAction::Haste,
            direction: Vec2::ZERO,
        });
    }
}

pub(super) fn update_buttons(
    player: Query<(&CombatStats, &PlayerUtility), With<Player>>,
    mut buttons: Query<(
        &UiAction<DesktopUtility>,
        &mut AbilityView,
        &mut ButtonStyle,
        &mut Pressable,
    )>,
) {
    let local = player.single().ok();
    let alive = local.is_some_and(|(stats, _)| stats.is_alive());
    let state = local.map(|(_, utility)| utility.state).unwrap_or_default();
    for (action, mut view, mut style, mut pressable) in &mut buttons {
        let (remaining, total, active, unavailable) = match action.0 {
            DesktopUtility::Recall => (
                state.recall_remaining_secs,
                RECALL_CHANNEL_SECS,
                state.recall_remaining_secs > 0.0,
                false,
            ),
            DesktopUtility::Dash => (
                state.dash_remaining_secs,
                DASH_COOLDOWN_SECS,
                false,
                state.dash_remaining_secs > 0.0,
            ),
            DesktopUtility::Haste if state.haste_active_secs > 0.0 => {
                (state.haste_active_secs, HASTE_DURATION_SECS, true, true)
            }
            DesktopUtility::Haste => (
                state.haste_remaining_secs,
                HASTE_COOLDOWN_SECS,
                false,
                state.haste_remaining_secs > 0.0,
            ),
        };
        let cooldown = (remaining > 0.0).then_some((remaining, total));
        let locked = !alive;
        let disabled = locked || unavailable;
        if view.cooldown != cooldown || view.locked != locked {
            view.cooldown = cooldown;
            view.locked = locked;
        }
        ButtonStyle::set_selected(&mut style, active);
        if pressable.disabled != disabled {
            pressable.disabled = disabled;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> (App, Entity) {
        let mut app = App::new();
        app.init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<GameplayInputContext>()
            .add_message::<Activated<DesktopUtility>>()
            .add_message::<NetworkCommand>()
            .add_systems(Update, activate_mobility);
        let hero = app
            .world_mut()
            .spawn((
                Player,
                Transform::default(),
                CombatStats::default(),
                PlayerUtility::default(),
            ))
            .id();
        (app, hero)
    }

    fn click(app: &mut App, hero: Entity, action: DesktopUtility) {
        app.world_mut().write_message(Activated {
            action,
            source: hero,
        });
    }

    fn actions(app: &mut App) -> Vec<(UtilityAction, Vec2)> {
        app.world_mut()
            .resource_mut::<Messages<NetworkCommand>>()
            .drain()
            .filter_map(|command| match command {
                NetworkCommand::Utility { action, direction } => Some((action, direction)),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn desktop_dash_uses_the_next_waypoint_and_falls_back_to_facing() {
        let (mut app, hero) = fixture();
        let target = Vec3::Z * 10.0;
        app.world_mut().entity_mut(hero).insert((
            MovementTarget { target },
            MovementRoute {
                requested_target: target,
                structure_revision: 0,
                destination: target,
                waypoints: vec![Vec3::X * 4.0, target],
            },
        ));
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(DASH_BINDING.0);
        click(&mut app, hero, DesktopUtility::Dash);
        app.update();
        assert_eq!(actions(&mut app), [(UtilityAction::Dash, Vec2::X)]);
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .clear();

        app.world_mut()
            .entity_mut(hero)
            .remove::<(MovementTarget, MovementRoute)>();
        click(&mut app, hero, DesktopUtility::Dash);
        app.update();
        assert_eq!(actions(&mut app), [(UtilityAction::Dash, Vec2::NEG_Y)]);
    }

    #[test]
    fn desktop_mobility_respects_cooldown_and_modal_gates() {
        let (mut app, hero) = fixture();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(HASTE_BINDING.0);
        click(&mut app, hero, DesktopUtility::Haste);
        app.update();
        assert_eq!(actions(&mut app), [(UtilityAction::Haste, Vec2::ZERO)]);
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .clear();

        let mut utility = app.world_mut().get_mut::<PlayerUtility>(hero).unwrap();
        utility.state.dash_remaining_secs = 5.0;
        utility.state.haste_remaining_secs = 5.0;
        click(&mut app, hero, DesktopUtility::Dash);
        click(&mut app, hero, DesktopUtility::Haste);
        app.update();
        assert!(actions(&mut app).is_empty());

        app.world_mut()
            .get_mut::<PlayerUtility>(hero)
            .unwrap()
            .state = Default::default();
        app.world_mut()
            .resource_mut::<GameplayInputContext>()
            .modal_open = true;
        click(&mut app, hero, DesktopUtility::Dash);
        app.update();
        assert!(actions(&mut app).is_empty());
        app.world_mut()
            .resource_mut::<GameplayInputContext>()
            .modal_open = false;
        app.update();
        assert!(
            actions(&mut app).is_empty(),
            "a modal press cannot be replayed"
        );
    }
}
