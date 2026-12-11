use std::collections::HashSet;

use bevy::{
    input::touch::{TouchInput, TouchPhase},
    prelude::*,
    ui::CalculatedClip,
    window::PrimaryWindow,
};

use super::{HeroSelectAction, practice_picker::PracticePreview};
use crate::ui::{Activated, ModalStack, UiPlatform};

const MIN_SWIPE_DISTANCE: f32 = 44.0;
const HORIZONTAL_DOMINANCE: f32 = 1.5;

#[derive(Default)]
pub(super) struct SkinSwipe {
    contacts: HashSet<u64>,
    start: Option<(u64, Vec2)>,
    surface: Option<Entity>,
}

/// The swipe starts on the rendered model, separate from the scrollable roster
/// and skin buttons. A focus change, modal, or second contact cancels the swipe.
pub(super) fn practice_skin_input(
    mut swipe: Local<SkinSwipe>,
    mut touches: MessageReader<TouchInput>,
    keyboard: Option<Res<ButtonInput<KeyCode>>>,
    platform: Option<Res<UiPlatform>>,
    windows: Query<(Entity, &Window), With<PrimaryWindow>>,
    previews: Query<
        (
            Entity,
            &ComputedNode,
            &UiGlobalTransform,
            Option<&CalculatedClip>,
        ),
        With<PracticePreview>,
    >,
    modals: Option<Res<ModalStack>>,
    mut actions: MessageWriter<Activated<HeroSelectAction>>,
) {
    let active_surface = windows.single().ok().zip(previews.single().ok());
    let Some(((window_entity, window), (surface, node, transform, clip))) = active_surface
        .filter(|((_, window), _)| window.focused && modals.is_none_or(|stack| !stack.is_open()))
    else {
        *swipe = SkinSwipe::default();
        touches.clear();
        return;
    };
    if swipe.surface != Some(surface) {
        *swipe = SkinSwipe {
            surface: Some(surface),
            ..default()
        };
    }

    let mut direction = None;
    for touch in touches.read().filter(|touch| touch.window == window_entity) {
        match touch.phase {
            TouchPhase::Started => {
                swipe.contacts.insert(touch.id);
                let point = touch.position * window.scale_factor();
                swipe.start = (swipe.contacts.len() == 1
                    && point.is_finite()
                    && node.contains_point(*transform, point)
                    && clip.is_none_or(|clip| clip.contains_point(point)))
                .then_some((touch.id, touch.position));
            }
            TouchPhase::Ended => {
                swipe.contacts.remove(&touch.id);
                if let Some((id, start)) = swipe.start
                    && id == touch.id
                {
                    swipe.start = None;
                    let delta = touch.position - start;
                    if delta.is_finite()
                        && delta.x.abs() >= MIN_SWIPE_DISTANCE
                        && delta.x.abs() > delta.y.abs() * HORIZONTAL_DOMINANCE
                    {
                        direction = Some(if delta.x < 0.0 { 1 } else { -1 });
                    }
                }
            }
            TouchPhase::Canceled => {
                swipe.contacts.remove(&touch.id);
                swipe.start = None;
            }
            TouchPhase::Moved => {}
        }
    }
    if direction.is_none()
        && platform.is_none_or(|platform| !platform.is_mobile())
        && let Some(keys) = keyboard
    {
        direction = match (
            keys.just_pressed(KeyCode::ArrowLeft),
            keys.just_pressed(KeyCode::ArrowRight),
        ) {
            (true, false) => Some(-1),
            (false, true) => Some(1),
            _ => None,
        };
    }
    if let Some(direction) = direction {
        actions.write(Activated {
            action: HeroSelectAction::PracticeSkin(direction),
            source: surface,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    type Touch = (u64, TouchPhase, f32, f32);

    fn input_app() -> (App, Entity, Entity) {
        let mut app = App::new();
        app.add_message::<TouchInput>()
            .add_message::<Activated<HeroSelectAction>>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ModalStack>()
            .add_systems(Update, practice_skin_input);
        let mut window = Window {
            focused: true,
            ..default()
        };
        window.resolution.set_scale_factor_override(Some(2.0));
        let window = app.world_mut().spawn((window, PrimaryWindow)).id();
        let preview = app
            .world_mut()
            .spawn((
                PracticePreview,
                ComputedNode {
                    size: Vec2::new(400.0, 120.0),
                    ..default()
                },
                UiGlobalTransform::from_translation(Vec2::new(400.0, 200.0)),
            ))
            .id();
        (app, window, preview)
    }

    fn gestures(app: &mut App, window: Entity, events: &[Touch]) -> Vec<HeroSelectAction> {
        for &(id, phase, x, y) in events {
            app.world_mut().write_message(TouchInput {
                window,
                phase,
                position: Vec2::new(x, y),
                id,
                force: None,
            });
        }
        app.update();
        app.world_mut()
            .resource_mut::<Messages<Activated<HeroSelectAction>>>()
            .drain()
            .map(|event| event.action)
            .collect()
    }

    #[test]
    fn practice_swipe_turns_skins_only_from_the_preview_at_retina_scale() {
        use TouchPhase::{Ended, Moved, Started};

        let (mut app, window, _) = input_app();
        for (start, end, expected) in [(250.0, 175.0, 1), (150.0, 235.0, -1)] {
            assert!(gestures(&mut app, window, &[(1, Started, start, 100.0)]).is_empty());
            assert!(gestures(&mut app, window, &[(1, Moved, end, 100.0)]).is_empty());
            assert_eq!(
                gestures(&mut app, window, &[(1, Ended, end, 100.0)]),
                [HeroSelectAction::PracticeSkin(expected)]
            );
            assert!(gestures(&mut app, window, &[(1, Ended, end, 100.0)]).is_empty());
        }
        for (start, end) in [
            ((30.0, 100.0), (180.0, 100.0)),
            ((150.0, 100.0), (185.0, 100.0)),
            ((150.0, 100.0), (230.0, 180.0)),
        ] {
            assert!(
                gestures(
                    &mut app,
                    window,
                    &[(1, Started, start.0, start.1), (1, Ended, end.0, end.1)]
                )
                .is_empty()
            );
        }
    }

    #[test]
    fn practice_swipe_honors_the_active_contact_and_cancel() {
        use TouchPhase::{Canceled, Ended, Started};

        let (mut app, window, _) = input_app();
        assert!(
            gestures(
                &mut app,
                window,
                &[
                    (1, Started, 250.0, 100.0),
                    (2, Ended, 175.0, 100.0),
                    (1, Canceled, 175.0, 100.0),
                    (1, Ended, 175.0, 100.0),
                ],
            )
            .is_empty()
        );
        assert!(
            gestures(
                &mut app,
                window,
                &[
                    (1, Started, 250.0, 100.0),
                    (2, Started, 50.0, 100.0),
                    (2, Ended, 50.0, 100.0),
                    (1, Ended, 175.0, 100.0),
                ],
            )
            .is_empty()
        );
    }

    #[test]
    fn desktop_arrows_send_the_same_actions_as_a_swipe_only_in_practice() {
        let (mut app, window, preview) = input_app();
        let press = |app: &mut App, key| {
            let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keys.reset_all();
            keys.press(key);
        };
        for (key, direction) in [(KeyCode::ArrowLeft, -1), (KeyCode::ArrowRight, 1)] {
            press(&mut app, key);
            assert_eq!(
                gestures(&mut app, window, &[]),
                [HeroSelectAction::PracticeSkin(direction)]
            );
        }
        app.world_mut().despawn(preview);
        press(&mut app, KeyCode::ArrowRight);
        assert!(gestures(&mut app, window, &[]).is_empty());
    }
}
