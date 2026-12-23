//! Display-paced rendering and a small measured frame-rate readout.
//! The preference is a ceiling; thermal, low-power and GPU limits still apply.
// i18n-strict
use std::{
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};

use bevy::{
    prelude::*,
    winit::{UpdateMode, WinitSettings},
};
use serde::{Deserialize, Serialize};

#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct RenderSettings {
    pub(crate) fps_limit: u16,
    pub(crate) show_fps: bool,
}

impl Default for RenderSettings {
    fn default() -> Self {
        Self {
            fps_limit: 60,
            show_fps: true,
        }
    }
}

impl RenderSettings {
    pub(crate) fn sanitized(self) -> Self {
        Self {
            fps_limit: if self.fps_limit == 120 { 120 } else { 60 },
            show_fps: self.show_fps,
        }
    }
}

pub(crate) struct RenderSettingsPlugin;

impl Plugin for RenderSettingsPlugin {
    fn build(&self, app: &mut App) {
        // Count render submissions independently from the simulation clock.
        // Bevy's pipelined Time<Real> can be fed by delayed render timestamps.
        let counter = RenderFrameCounter::default();
        if let Some(render) = app.get_sub_app_mut(bevy::render::RenderApp) {
            render.insert_resource(counter.clone()).add_systems(
                bevy::render::Render,
                count_rendered_frame.in_set(bevy::render::RenderSystems::Cleanup),
            );
            app.insert_resource(counter);
        }
        app.init_resource::<RenderSettings>()
            .init_resource::<MeasuredFps>()
            .init_resource::<FramePacingDiagnostics>()
            .add_systems(Startup, spawn_fps_readout)
            .add_systems(
                Update,
                (measure_fps, collect_pacing_diagnostics, update_fps_readout).chain(),
            );
        #[cfg(target_os = "ios")]
        app.add_systems(
            Update,
            (apply_ios_pacing, apply_editor_pacing)
                .chain()
                .after(crate::input_context::InputContextSet::Modal),
        );
        #[cfg(not(target_os = "ios"))]
        app.add_systems(
            Update,
            (apply_timer_pacing, apply_editor_pacing)
                .chain()
                .after(crate::input_context::InputContextSet::Modal),
        );
    }
}

/// Native text entry can temporarily interrupt display-link/focus delivery.
/// Keep IME events responsive with a bounded timer while an editor owns the
/// keyboard; leaving it restores the user's normal display-driven pacing.
fn editor_pacing(settings: RenderSettings) -> UpdateMode {
    UpdateMode::Reactive {
        wait: Duration::from_secs_f64(1.0 / f64::from(settings.sanitized().fps_limit)),
        react_to_device_events: false,
        react_to_window_events: true,
        react_to_user_events: true,
    }
}

fn apply_editor_pacing(
    settings: Res<RenderSettings>,
    windows: Query<&Window, With<bevy::window::PrimaryWindow>>,
    pacing: Option<ResMut<WinitSettings>>,
    mut was_active: Local<bool>,
) {
    let active = windows.single().is_ok_and(|window| window.ime_enabled);
    if active == *was_active && (!active || !settings.is_changed()) {
        return;
    }
    let Some(mut pacing) = pacing else { return };
    if active {
        pacing.focused_mode = editor_pacing(*settings);
        pacing.unfocused_mode = editor_pacing(*settings);
    } else {
        pacing.focused_mode = focused_pacing(*settings, cfg!(target_os = "ios"));
        pacing.unfocused_mode = UpdateMode::reactive_low_power(Duration::from_secs(1));
    }
    *was_active = active;
}

/// Input events are queued for the next frame; touch sampling must not bypass
/// the chosen cap. The display link owns iOS wake-ups; other platforms use
/// Winit's supported deadline loop. Neither path sleeps a render worker.
fn focused_pacing(settings: RenderSettings, native_display_link: bool) -> UpdateMode {
    UpdateMode::Reactive {
        wait: if native_display_link {
            // A one-second watchdog handles lifecycle transitions if the native
            // link is temporarily paused. Duration::MAX overflows Winit's
            // deadline arithmetic and can leave an old timer active.
            Duration::from_secs(1)
        } else {
            Duration::from_secs_f64(1.0 / f64::from(settings.sanitized().fps_limit))
        },
        react_to_device_events: false,
        react_to_window_events: false,
        react_to_user_events: native_display_link,
    }
}

#[cfg(not(target_os = "ios"))]
fn apply_timer_pacing(settings: Res<RenderSettings>, pacing: Option<ResMut<WinitSettings>>) {
    if !settings.is_changed() {
        return;
    }
    if let Some(mut pacing) = pacing {
        pacing.focused_mode = focused_pacing(*settings, false);
        pacing.unfocused_mode = UpdateMode::reactive_low_power(Duration::from_secs(1));
    }
}

#[cfg(any(target_os = "ios", test))]
static DISPLAY_PROXY: std::sync::OnceLock<
    winit::event_loop::EventLoopProxy<bevy::winit::WinitUserEvent>,
> = std::sync::OnceLock::new();

#[cfg(any(target_os = "ios", test))]
extern "C" fn display_tick() {
    if let Some(proxy) = DISPLAY_PROXY.get() {
        let _ = proxy.send_event(bevy::winit::WinitUserEvent::WakeUp);
    }
}

#[cfg(any(target_os = "ios", test))]
fn apply_ios_pacing(
    _main_thread: bevy::ecs::system::NonSendMarker,
    settings: Res<RenderSettings>,
    proxy: Option<Res<bevy::winit::EventLoopProxyWrapper>>,
    pacing: Option<ResMut<WinitSettings>>,
    mut applied: Local<Option<u16>>,
) {
    let limit = settings.sanitized().fps_limit;
    if *applied == Some(limit) {
        return;
    }
    let (Some(proxy), Some(mut pacing)) = (proxy, pacing) else {
        return;
    };
    DISPLAY_PROXY.get_or_init(|| (**proxy).clone());
    #[cfg(target_os = "ios")]
    unsafe extern "C" {
        fn omoba_frame_pacing_set(fps: i32, callback: extern "C" fn());
    }
    #[cfg(all(test, not(target_os = "ios")))]
    unsafe fn omoba_frame_pacing_set(_: i32, _: extern "C" fn()) {}
    // This system and the UIKit bridge both enforce main-thread execution.
    unsafe { omoba_frame_pacing_set(i32::from(limit), display_tick) };
    pacing.focused_mode = focused_pacing(*settings, true);
    pacing.unfocused_mode = UpdateMode::reactive_low_power(Duration::from_secs(1));
    *applied = Some(limit);
}

/// Diagnostics separate the requested ceiling, native callback delivery and
/// measured render submissions. They do not claim to measure GPU completion/scanout.
#[derive(Resource, Default, Debug, Clone, Serialize)]
pub(crate) struct FramePacingDiagnostics {
    pub requested_limit: u16,
    pub measured_render_hz: Option<f64>,
    pub display_max_hz: Option<u16>,
    pub display_link_hz: Option<f64>,
}

fn collect_pacing_diagnostics(
    _main_thread: bevy::ecs::system::NonSendMarker,
    settings: Res<RenderSettings>,
    measured: Res<MeasuredFps>,
    mut diagnostics: ResMut<FramePacingDiagnostics>,
) {
    diagnostics.requested_limit = settings.sanitized().fps_limit;
    diagnostics.measured_render_hz = measured.value;
    #[cfg(target_os = "ios")]
    {
        unsafe extern "C" {
            fn omoba_frame_pacing_max_fps() -> i32;
            fn omoba_frame_pacing_hz() -> f64;
        }
        let maximum = unsafe { omoba_frame_pacing_max_fps() };
        let callbacks = unsafe { omoba_frame_pacing_hz() };
        diagnostics.display_max_hz = u16::try_from(maximum).ok().filter(|value| *value > 0);
        diagnostics.display_link_hz =
            (callbacks.is_finite() && callbacks > 0.0).then_some(callbacks);
    }
}

#[derive(Resource, Clone, Default)]
struct RenderFrameCounter(Arc<AtomicU64>);
fn count_rendered_frame(counter: Res<RenderFrameCounter>) {
    counter.0.fetch_add(1, Ordering::Relaxed);
}

/// Observed render submissions over monotonic wall time. This is not the
/// requested refresh rate, nor a GPU-completion or physical scanout counter.
#[derive(Resource, Default)]
struct MeasuredFps {
    seconds: f64,
    frames: u32,
    value: Option<f64>,
}

impl MeasuredFps {
    fn sample(&mut self, delta: f64) {
        self.sample_frames(delta, 1);
    }
    fn sample_frames(&mut self, delta: f64, frames: u32) {
        if !delta.is_finite() || delta <= 0.0 || delta > 1.0 {
            self.seconds = 0.0;
            self.frames = 0;
            self.value = None;
            return;
        }
        self.seconds += delta;
        self.frames += frames;
        if self.seconds >= 0.5 {
            let observed = f64::from(self.frames) / self.seconds;
            self.value = Some(
                self.value
                    .map_or(observed, |old| old * 0.4 + observed * 0.6),
            );
            self.seconds = 0.0;
            self.frames = 0;
        }
    }
}

#[derive(Component)]
struct FpsReadout;

fn spawn_fps_readout(mut commands: Commands) {
    commands.spawn((
        FpsReadout,
        Name::new("MeasuredFps"),
        crate::ui::TestId::from("MeasuredFps"),
        Text::new(crate::i18n::trf("hud.fps", &[("value", &"—")])),
        TextFont {
            font_size: (9.0).into(),
            ..default()
        },
        TextColor(Color::srgba(0.78, 0.85, 0.84, 0.85)),
        Node {
            position_type: PositionType::Absolute,
            right: Val::Px(8.0),
            top: Val::Px(4.0),
            ..default()
        },
        GlobalZIndex(60),
        bevy::ui::FocusPolicy::Pass,
        Pickable::IGNORE,
    ));
}

fn measure_fps(
    time: Res<Time<Real>>,
    counter: Option<Res<RenderFrameCounter>>,
    mut previous: Local<Option<(Instant, u64)>>,
    mut measured: ResMut<MeasuredFps>,
) {
    if let Some(counter) = counter {
        let now = Instant::now();
        let frames = counter.0.load(Ordering::Relaxed);
        if let Some((at, before)) = previous.replace((now, frames)) {
            measured.sample_frames(
                now.duration_since(at).as_secs_f64(),
                frames.saturating_sub(before).min(u64::from(u32::MAX)) as u32,
            );
        }
    } else {
        // Minimal/headless applications do not own a renderer.
        measured.sample(time.delta_secs_f64());
    }
}

fn update_fps_readout(
    social: Option<Res<crate::social::SocialClient>>,
    stack: Option<Res<crate::ui::ModalStack>>,
    score: Option<Res<crate::edge_hud::ScoreboardState>>,
    measured: Res<MeasuredFps>,
    settings: Res<RenderSettings>,
    mobile: Option<Res<crate::mobile_controls::MobileControls>>,
    screen: Option<Res<State<crate::frontend::AppScreen>>>,
    mut readout: Query<(&mut Text, &mut Node), With<FpsReadout>>,
) {
    for (mut text, mut node) in &mut readout {
        node.display = if settings.show_fps
            && !social.as_ref().is_some_and(|s| s.blocks_gameplay())
            && screen
                .as_ref()
                .is_none_or(|screen| *screen.get() == crate::frontend::AppScreen::InMatch)
            && !stack.as_ref().is_some_and(|s| s.is_open())
            && !score.as_ref().is_some_and(|s| s.open)
        {
            Display::Flex
        } else {
            Display::None
        };
        let value = measured
            .value
            .map_or_else(|| "—".to_owned(), |value| format!("{value:.0}"));
        let label = crate::i18n::trf("hud.fps", &[("value", &value)]);
        if text.0 != label {
            text.0 = label;
        }
        let safe = mobile
            .as_ref()
            .filter(|mobile| mobile.enabled)
            .map(|mobile| mobile.safe);
        let right = Val::Px(safe.map_or(8.0, |safe| safe.right + 8.0));
        let in_match = screen
            .as_ref()
            .is_some_and(|screen| *screen.get() == crate::frontend::AppScreen::InMatch);
        let top = Val::Px(match safe {
            Some(safe) if in_match => {
                safe.top.max(4.0) + crate::hud_layout::plate::SCORE_STRIP_PHONE.y + 2.0
            }
            Some(_) => 2.0,
            None => 4.0,
        });
        if node.right != right {
            node.right = right;
        }
        if node.top != top {
            node.top = top;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn render_counter_samples_submissions_instead_of_simulation_ticks() {
        let mut measured = MeasuredFps::default();
        // Thirty UI updates observe sixty render submissions in half a second.
        for _ in 0..30 {
            measured.sample_frames(1.0 / 60.0, 2);
        }
        measured.sample_frames(1.0 / 60.0, 2);
        assert!((measured.value.unwrap() - 120.0).abs() < 0.01);
        measured.sample_frames(2.0, 1);
        assert_eq!(measured.value, None, "suspension resets the display");
    }

    #[test]
    fn editor_events_keep_updates_alive_and_closing_restores_pacing() {
        let mut app = App::new();
        app.init_resource::<RenderSettings>()
            .insert_resource(WinitSettings::mobile())
            .add_systems(Update, apply_editor_pacing);
        let window = app
            .world_mut()
            .spawn((
                Window {
                    ime_enabled: true,
                    ..default()
                },
                bevy::window::PrimaryWindow,
            ))
            .id();
        app.update();
        let pacing = app.world().resource::<WinitSettings>();
        for mode in [pacing.focused_mode, pacing.unfocused_mode] {
            let UpdateMode::Reactive {
                wait,
                react_to_window_events,
                react_to_user_events,
                ..
            } = mode
            else {
                panic!()
            };
            assert!(react_to_window_events && react_to_user_events);
            assert!(wait <= Duration::from_millis(17));
        }
        app.world_mut()
            .get_mut::<Window>(window)
            .unwrap()
            .ime_enabled = false;
        app.update();
        assert_eq!(
            app.world().resource::<WinitSettings>().focused_mode,
            focused_pacing(RenderSettings::default(), cfg!(target_os = "ios"))
        );
    }

    #[test]
    fn native_bridge_waits_for_a_window_event_loop_before_switching_pacing() {
        let mut app = App::new();
        app.init_resource::<RenderSettings>()
            .insert_resource(WinitSettings::mobile())
            .add_systems(Update, apply_ios_pacing);
        app.update();
        // No proxy in a headless world: retain the existing loop, do not wait
        // forever for native callbacks that were never installed.
        assert_eq!(
            app.world().resource::<WinitSettings>().focused_mode,
            WinitSettings::mobile().focused_mode
        );
    }

    #[test]
    fn legacy_preferences_default_to_sixty_and_unknown_caps_are_safe() {
        let legacy: RenderSettings = serde_json::from_str("{}").unwrap();
        assert_eq!(legacy.fps_limit, 60);
        for value in [0, 1, 59, 61, 144, u16::MAX] {
            assert_eq!(
                RenderSettings {
                    fps_limit: value,
                    ..default()
                }
                .sanitized(),
                legacy
            );
        }
        let settings = RenderSettings {
            fps_limit: 120,
            show_fps: false,
        };
        assert_eq!(
            serde_json::from_str::<RenderSettings>(&serde_json::to_string(&settings).unwrap())
                .unwrap(),
            settings
        );
    }

    #[test]
    fn touch_events_do_not_remove_cap_and_ios_is_display_driven() {
        let UpdateMode::Reactive {
            wait,
            react_to_device_events,
            react_to_window_events,
            react_to_user_events,
        } = focused_pacing(RenderSettings::default(), false)
        else {
            panic!()
        };
        assert_eq!(wait, Duration::from_secs_f64(1.0 / 60.0));
        assert!(!react_to_device_events && !react_to_window_events && !react_to_user_events);
        let UpdateMode::Reactive {
            wait,
            react_to_user_events,
            ..
        } = focused_pacing(
            RenderSettings {
                fps_limit: 120,
                ..default()
            },
            true,
        )
        else {
            panic!()
        };
        assert_eq!(wait, Duration::from_secs(1));
        assert!(react_to_user_events);
    }

    #[test]
    fn hiding_readout_keeps_measuring_and_preserves_the_selected_ceiling() {
        let mut app = App::new();
        app.init_resource::<Time<Real>>()
            .init_resource::<MeasuredFps>()
            .init_resource::<FramePacingDiagnostics>()
            .insert_resource(RenderSettings {
                fps_limit: 120,
                show_fps: false,
            })
            .add_systems(
                Update,
                (measure_fps, collect_pacing_diagnostics, update_fps_readout).chain(),
            );
        let readout = app
            .world_mut()
            .spawn((Text::new(""), Node::default(), FpsReadout))
            .id();
        for _ in 0..60 {
            app.world_mut()
                .resource_mut::<Time<Real>>()
                .advance_by(Duration::from_secs_f64(1.0 / 30.0));
            app.update();
        }
        assert_eq!(
            app.world().get::<Node>(readout).unwrap().display,
            Display::None
        );
        let diagnostics = app.world().resource::<FramePacingDiagnostics>();
        assert_eq!(diagnostics.requested_limit, 120);
        assert!((diagnostics.measured_render_hz.unwrap() - 30.0).abs() < 0.1);
        assert_eq!(
            diagnostics.display_max_hz, None,
            "desktop cannot certify an iOS display"
        );
        app.world_mut().resource_mut::<RenderSettings>().show_fps = true;
        app.update();
        assert_eq!(
            app.world().get::<Node>(readout).unwrap().display,
            Display::Flex
        );
        assert_eq!(app.world().get::<Text>(readout).unwrap().0, "30 FPS");
        assert_eq!(app.world().resource::<RenderSettings>().fps_limit, 120);
    }

    #[test]
    fn readout_measures_cadence_and_discards_suspend_gap() {
        let mut measured = MeasuredFps::default();
        for _ in 0..60 {
            measured.sample(1.0 / 60.0);
        }
        assert!((measured.value.unwrap() - 60.0).abs() < 0.01);
        measured.sample(10.0);
        assert_eq!(measured.value, None);
        for _ in 0..120 {
            measured.sample(1.0 / 120.0);
        }
        assert!((measured.value.unwrap() - 120.0).abs() < 0.01);
    }
    #[test]
    fn phone_fps_clears_the_score_ribbon_and_hides_behind_menus() {
        let mut app = App::new();
        let mut mobile = crate::mobile_controls::MobileControls::default();
        mobile.enabled = true;
        let ribbon = crate::hud_layout::HudLayout::phone(&mobile).score_strip;
        app.insert_resource(mobile)
            .init_resource::<MeasuredFps>()
            .init_resource::<RenderSettings>()
            .insert_resource(State::new(crate::frontend::AppScreen::InMatch))
            .add_systems(Update, update_fps_readout);
        let readout = app
            .world_mut()
            .spawn((Text::new(""), Node::default(), FpsReadout))
            .id();
        app.update();
        let Val::Px(top) = app.world().get::<Node>(readout).unwrap().top else {
            panic!()
        };
        assert!(top > ribbon.max.y);
        app.insert_resource(State::new(crate::frontend::AppScreen::Home));
        app.update();
        assert_eq!(
            app.world().get::<Node>(readout).unwrap().display,
            Display::None
        );
    }

    #[test]
    fn readout_counts_real_frames_not_fixed_simulation_ticks_or_requested_cap() {
        let mut app = App::new();
        app.init_resource::<Time<Real>>()
            .init_resource::<Time<Virtual>>()
            .init_resource::<MeasuredFps>()
            .insert_resource(RenderSettings {
                fps_limit: 120,
                ..default()
            })
            .add_systems(Update, measure_fps);
        for _ in 0..120 {
            app.world_mut()
                .resource_mut::<Time<Real>>()
                .advance_by(Duration::from_secs_f64(1.0 / 120.0));
            app.world_mut()
                .resource_mut::<Time<Virtual>>()
                .advance_by(Duration::from_secs_f64(1.0 / 30.0));
            app.update();
        }
        assert!((app.world().resource::<MeasuredFps>().value.unwrap() - 120.0).abs() < 0.1);
        // A genuine slow renderer must still report its measured rate, not 120.
        for _ in 0..150 {
            app.world_mut()
                .resource_mut::<Time<Real>>()
                .advance_by(Duration::from_secs_f64(1.0 / 30.0));
            app.update();
        }
        assert!((app.world().resource::<MeasuredFps>().value.unwrap() - 30.0).abs() < 0.1);
    }
}
