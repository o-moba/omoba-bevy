use bevy::{
    input::mouse::{MouseMotion, MouseScrollUnit, MouseWheel},
    prelude::*,
    window::{CursorGrabMode, CursorOptions, PrimaryWindow},
};
use serde::{Deserialize, Serialize};
use std::f32::consts::PI;

use crate::input_context::{GameplayInputContext, InputContextSet};
use crate::maps::MapLayout;
use crate::minimap::MinimapNavigationState;
use crate::player::{PLAYER_SIZE, Player};
use crate::sprite::PlayerVisualMode;
use crate::team::Team;
use crate::world2d::simulation_xz_to_render_xy;

/// The follow framing is shared by both teams.
pub const CAMERA_DISTANCE: f32 = 20.4;
pub const CAMERA_HEIGHT: f32 = 23.8;
pub const CAMERA_MIN_ZOOM: f32 = 0.55;
pub const CAMERA_MAX_ZOOM: f32 = 2.25;
const CAMERA_ZOOM_SPEED: f32 = 0.1;
/// Settings-menu step for the follow distance (one wheel notch).
pub const CAMERA_ZOOM_STEP: f32 = 0.1;
/// World-units-per-logical-pixel baseline for the genuine 2D camera.
///
/// At `0.16` the 217-unit arena nearly fit across a 1280px viewport and
/// gameplay actors collapsed to 2–8 occupied pixels. `0.08` gives the default
/// view a lane-scale composition while the existing maximum zoom-out still
/// reaches the whole arena.
pub const CAMERA2D_BASE_SCALE: f32 = 0.08;
const CAMERA_ISO_X: f32 = -1.0;
const CAMERA_ISO_Z: f32 = 0.0;
const CAMERA_FREE_FLY_SPEED: f32 = 18.0;
const CAMERA_FREE_FLY_SPRINT_MULTIPLIER: f32 = 2.2;
const CAMERA2D_FREE_PAN_SPEED: f32 = 85.0;

pub struct CameraPlugin;

impl Plugin for CameraPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<CameraState>()
            .init_resource::<CameraSettings>()
            .init_resource::<AllyCameraFocus>()
            .add_systems(
                Update,
                (
                    toggle_camera_lock,
                    update_cursor_grab,
                    apply_camera_settings,
                    update_camera,
                    store_camera_zoom,
                )
                    .chain()
                    .after(crate::mobile_controls::MobileControlsSet::Input)
                    .after(crate::input_context::WorldMovementInputSet)
                    .in_set(InputContextSet::Actions),
            );
    }
}

/// Persisted follow distance, as a multiplier of the default camera offset.
///
/// `CameraState::zoom` is the live value the wheel edits every frame; this
/// resource is the remembered choice that the settings menu shows and the
/// preferences file stores. The two are kept equal by
/// [`apply_camera_settings`] and [`store_camera_zoom`], so a wheel notch and a
/// settings tap are the same adjustment.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct CameraSettings {
    pub zoom: f32,
    pub(crate) causeway: CausewayCameraSettings,
}

impl Default for CameraSettings {
    fn default() -> Self {
        Self {
            zoom: if crate::platform::ui_profile() == crate::platform::UiProfile::Mobile {
                0.8
            } else {
                1.0
            },
            causeway: Default::default(),
        }
    }
}

impl CameraSettings {
    /// Clamp into the supported zoom range; NaN/infinite values fall back to
    /// the default so a damaged preferences file cannot hide the arena.
    pub fn sanitized(self) -> Self {
        Self {
            zoom: if self.zoom.is_finite() {
                self.zoom.clamp(CAMERA_MIN_ZOOM, CAMERA_MAX_ZOOM)
            } else {
                Self::default().zoom
            },
            causeway: self.causeway.sanitized(),
        }
    }

    /// Step the distance by `delta` (negative brings the camera closer) and
    /// round to whole percent so repeated taps land on stable labels.
    pub fn adjust(&mut self, delta: f32) {
        let next = (self.sanitized().zoom + delta) * 100.0;
        self.zoom = (next.round() / 100.0).clamp(CAMERA_MIN_ZOOM, CAMERA_MAX_ZOOM);
    }

    /// Distance as shown in the settings menu (`100%` is the default view).
    pub fn percent_label(self) -> String {
        format!("{:.0}%", self.sanitized().zoom * 100.0)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum CausewayCameraPreset {
    Classic,
    Bridge,
}

impl CausewayCameraPreset {
    fn framing(self) -> (Vec3, f32) {
        match self {
            Self::Classic => (Vec3::new(-16.8, 27.0, 13.2), 45.0),
            Self::Bridge => (Vec3::new(-31.0, 33.0, 25.0), 31.0),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum CausewayCameraControl {
    Pitch,
    Yaw,
    Fov,
}

impl CausewayCameraControl {
    fn bounds(self) -> (f32, f32) {
        match self {
            Self::Pitch => (32.0, 60.0),
            Self::Yaw => (24.0, 56.0),
            Self::Fov => (28.0, 48.0),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct CausewayCameraSettings {
    pitch_degrees: f32,
    yaw_degrees: f32,
    fov_degrees: f32,
}

impl Default for CausewayCameraSettings {
    fn default() -> Self {
        Self::from_preset(CausewayCameraPreset::Bridge)
    }
}

impl CausewayCameraSettings {
    pub(crate) fn from_preset(preset: CausewayCameraPreset) -> Self {
        let (offset, fov_degrees) = preset.framing();
        Self {
            pitch_degrees: offset.y.atan2(offset.x.hypot(offset.z)).to_degrees(),
            yaw_degrees: offset.z.atan2(-offset.x).to_degrees(),
            fov_degrees,
        }
    }

    pub(crate) fn preset(self) -> Option<CausewayCameraPreset> {
        [CausewayCameraPreset::Classic, CausewayCameraPreset::Bridge]
            .into_iter()
            .find(|&preset| self == Self::from_preset(preset))
    }

    fn value_mut(&mut self, control: CausewayCameraControl) -> &mut f32 {
        match control {
            CausewayCameraControl::Pitch => &mut self.pitch_degrees,
            CausewayCameraControl::Yaw => &mut self.yaw_degrees,
            CausewayCameraControl::Fov => &mut self.fov_degrees,
        }
    }

    pub(crate) fn sanitized(mut self) -> Self {
        let mut defaults = Self::default();
        for control in [
            CausewayCameraControl::Pitch,
            CausewayCameraControl::Yaw,
            CausewayCameraControl::Fov,
        ] {
            let (low, high) = control.bounds();
            let value = self.value_mut(control);
            *value = if value.is_finite() {
                value.clamp(low, high)
            } else {
                *defaults.value_mut(control)
            };
        }
        self
    }

    pub(crate) fn adjust(&mut self, control: CausewayCameraControl, direction: i8) {
        let (low, high) = control.bounds();
        let value = self.value_mut(control);
        *value = (*value + f32::from(direction.signum())).clamp(low, high);
    }

    pub(crate) fn label(mut self, control: CausewayCameraControl) -> String {
        let value = *self.value_mut(control);
        if value.fract() == 0.0 {
            format!("{value:.0}°")
        } else {
            format!("{value:.1}°")
        }
    }

    fn offset(self) -> Vec3 {
        if let Some(preset) = self.preset() {
            return preset.framing().0;
        }
        // Compensate a lens adjustment with distance so it changes perspective
        // without also acting as the separate distance control.
        let (anchor, anchor_fov) = CausewayCameraPreset::Bridge.framing();
        let half_view_height = anchor.length() * (anchor_fov.to_radians() * 0.5).tan();
        let radius = half_view_height / (self.fov_degrees.to_radians() * 0.5).tan();
        let (sin_pitch, cos_pitch) = self.pitch_degrees.to_radians().sin_cos();
        let (sin_yaw, cos_yaw) = self.yaw_degrees.to_radians().sin_cos();
        Vec3::new(-cos_pitch * cos_yaw, sin_pitch, cos_pitch * sin_yaw) * radius
    }
}

/// A loaded or menu-edited preference drives the live camera.
fn apply_camera_settings(
    settings: Res<CameraSettings>,
    layout: Option<Res<MapLayout>>,
    mode: Option<Res<PlayerVisualMode>>,
    mut cam_state: ResMut<CameraState>,
) {
    if !settings.is_changed() {
        return;
    }
    let settings = settings.sanitized();
    let aram = layout.is_some_and(|layout| layout.is_aram())
        && mode.as_deref() == Some(&PlayerVisualMode::Models3d);
    if (cam_state.zoom - settings.zoom).abs() > 1e-4 {
        cam_state.zoom = settings.zoom;
        if aram && cam_state.locked {
            cam_state.causeway_preview = true;
        }
    }
    if cam_state.causeway != settings.causeway {
        cam_state.causeway = settings.causeway;
        if aram {
            cam_state.preview_causeway_settings();
        }
    }
}

/// Wheel zoom becomes the remembered setting, so it survives a restart and the
/// settings menu shows what the player is actually looking through.
fn store_camera_zoom(cam_state: Res<CameraState>, mut settings: ResMut<CameraSettings>) {
    if (cam_state.zoom - settings.zoom).abs() > 1e-4 {
        settings.zoom = cam_state.zoom;
    }
}

#[derive(Component)]
pub struct MainCamera;

/// A friendly portrait selects a live actor, rather than a one-time map point.
#[derive(Resource, Default)]
pub(crate) struct AllyCameraFocus {
    pub player_id: Option<u64>,
}

/// Frame-rate-independent follow. A confirmed dash/teleport catches up in the
/// same frame; normal movement stays smooth with a short, bounded lag.
fn follow_factor(delta: f32, discontinuity: bool) -> f32 {
    if discontinuity {
        1.0
    } else {
        1.0 - (-12.0 * delta.max(0.0)).exp()
    }
}

#[derive(Resource)]
pub struct CameraState {
    pub locked: bool,
    pub pitch: f32,
    pub yaw: f32,
    pub zoom: f32,
    pub orbit_yaw: f32,
    pub orbit_height: f32,
    pub(crate) causeway: CausewayCameraSettings,
    pub(crate) causeway_preview: bool,
}

impl Default for CameraState {
    fn default() -> Self {
        Self {
            locked: true,
            pitch: 0.0,
            yaw: 0.0,
            zoom: 1.0,
            orbit_yaw: 0.0,
            orbit_height: 1.0,
            causeway: Default::default(),
            causeway_preview: false,
        }
    }
}

impl CameraState {
    pub(crate) fn reset_follow(&mut self) {
        self.locked = true;
        self.orbit_yaw = 0.0;
        self.orbit_height = 1.0;
    }

    pub(crate) fn preview_causeway_settings(&mut self) {
        self.reset_follow();
        self.causeway_preview = true;
    }

    fn follow_offset(&self, layout: MapLayout, team: Team) -> Vec3 {
        let mut offset = Quat::from_rotation_y(self.orbit_yaw)
            * battlefield_offset(layout, self.zoom, team, self.causeway);
        offset.y *= self.orbit_height;
        offset
    }
}

pub fn locked_camera_offset(zoom: f32) -> Vec3 {
    let iso_dir = Vec2::new(CAMERA_ISO_X, CAMERA_ISO_Z).normalize_or_zero();
    Vec3::new(
        iso_dir.x * CAMERA_DISTANCE * zoom,
        CAMERA_HEIGHT * zoom,
        iso_dir.y * CAMERA_DISTANCE * zoom,
    )
}

/// Turn the away side around the vertical axis, keeping the same pitch and zoom.
fn team_relative_offset(offset: Vec3, team: Team) -> Vec3 {
    match team {
        Team::Green => offset,
        Team::Blue => Vec3::new(-offset.x, offset.y, -offset.z),
    }
}

pub fn locked_camera_offset_for_team(zoom: f32, team: Team) -> Vec3 {
    team_relative_offset(locked_camera_offset(zoom), team)
}

pub(crate) fn battlefield_offset(
    layout: MapLayout,
    zoom: f32,
    team: Team,
    causeway: CausewayCameraSettings,
) -> Vec3 {
    if layout.is_aram() {
        team_relative_offset(causeway.offset() * zoom, team)
    } else {
        locked_camera_offset_for_team(zoom, team)
    }
}

fn battlefield_fov(layout: MapLayout, causeway: CausewayCameraSettings) -> f32 {
    if layout.is_aram() {
        causeway.fov_degrees.to_radians()
    } else {
        PerspectiveProjection::default().fov
    }
}

fn toggle_camera_lock(
    keyboard_input: Res<ButtonInput<KeyCode>>,
    context: Res<GameplayInputContext>,
    mut cam_state: ResMut<CameraState>,
    mut minimap_nav: Option<ResMut<MinimapNavigationState>>,
) {
    if !context.camera_allowed() {
        return;
    }
    if keyboard_input.just_pressed(KeyCode::Space) {
        cam_state.reset_follow();
        if let Some(nav) = minimap_nav.as_deref_mut() {
            nav.focus_target = None;
        }
    } else if context.debug_flight {
        cam_state.locked = false;
    } else if keyboard_input.just_pressed(KeyCode::F8) {
        // Exiting debug flight always restores a useful gameplay view.
        cam_state.locked = true;
    } else if keyboard_input.just_pressed(KeyCode::KeyY) {
        let had_focus_override = minimap_nav
            .as_deref()
            .is_some_and(|nav| nav.focus_target.is_some());
        cam_state.locked = y_follow_state(cam_state.locked, had_focus_override);
        if cam_state.locked {
            if let Some(nav) = minimap_nav.as_deref_mut() {
                nav.focus_target = None;
            }
        }
    }
}

const fn y_follow_state(currently_locked: bool, has_focus_override: bool) -> bool {
    has_focus_override || !currently_locked
}

fn should_capture_cursor(
    mode: PlayerVisualMode,
    right_held: bool,
    alt_held: bool,
    allowed: bool,
) -> bool {
    mode == PlayerVisualMode::Models3d && right_held && alt_held && allowed
}

fn update_cursor_grab(
    mouse_button_input: Res<ButtonInput<MouseButton>>,
    mode: Res<PlayerVisualMode>,
    keyboard: Res<ButtonInput<KeyCode>>,
    context: Res<GameplayInputContext>,
    mut cursor_query: Query<&mut CursorOptions, With<PrimaryWindow>>,
) {
    let Ok(mut cursor_options) = cursor_query.single_mut() else {
        return;
    };

    let should_grab = should_capture_cursor(
        *mode,
        mouse_button_input.pressed(MouseButton::Right),
        keyboard.pressed(KeyCode::AltLeft) || keyboard.pressed(KeyCode::AltRight),
        context.camera_allowed(),
    );
    let target_grab_mode = if should_grab {
        CursorGrabMode::Locked
    } else {
        CursorGrabMode::None
    };
    let target_visibility = !should_grab;

    if cursor_options.grab_mode != target_grab_mode {
        cursor_options.grab_mode = target_grab_mode;
    }
    if cursor_options.visible != target_visibility {
        cursor_options.visible = target_visibility;
    }
}

fn update_camera(
    time: Res<Time>,
    mut camera_query: Query<
        (&Camera, &mut Projection, &mut Transform),
        (With<MainCamera>, Without<Player>),
    >,
    player_query: Query<&Transform, (With<Player>, Without<MainCamera>)>,
    player_team: Query<&Team, With<Player>>,
    mut cam_state: ResMut<CameraState>,
    mode: Res<PlayerVisualMode>,
    map_layout: Res<MapLayout>,
    mut minimap_nav: Option<ResMut<MinimapNavigationState>>,
    mut mouse_motion_events: MessageReader<MouseMotion>,
    mut mouse_wheel_events: MessageReader<MouseWheel>,
    keyboard_input: Res<ButtonInput<KeyCode>>,
    mouse_input: Res<ButtonInput<MouseButton>>,
    context: Res<GameplayInputContext>,
    sticks: (
        Option<Res<crate::mobile_controls::MobileControls>>,
        Option<Res<crate::gamepad::GamepadControls>>,
    ),
    sandbox: Option<Res<crate::sandbox::SandboxClient>>,
    follow: (
        Option<ResMut<AllyCameraFocus>>,
        Query<
            (
                &Transform,
                &crate::net::NetworkPlayerId,
                &Team,
                &crate::domain::CombatStats,
            ),
            (Without<Player>, Without<MainCamera>),
        >,
        Query<(Entity, &crate::net::PlayerUtility), With<Player>>,
        Local<Option<(Entity, u64)>>,
    ),
) {
    let (mut ally_focus, allies, utilities, mut last_dash) = follow;
    let (mobile, gamepad) = sticks;
    let dash = utilities
        .single()
        .ok()
        .map(|(entity, utility)| (entity, utility.state.dash_sequence));
    let dashed = dash
        .zip(*last_dash)
        .is_some_and(|(next, old)| next.0 == old.0 && next.1 != old.1);
    *last_dash = dash;
    if dashed {
        if let Some(nav) = minimap_nav.as_deref_mut() {
            nav.focus_target = None;
        }
    }
    let moved = mobile
        .as_ref()
        .is_some_and(|m| m.movement.length_squared() > 0.001)
        || gamepad
            .as_ref()
            .is_some_and(|pad| pad.active && pad.movement.length_squared() > 0.001);
    if let Some(focus) = ally_focus.as_deref_mut() {
        if moved
            || dashed
            || keyboard_input.just_pressed(KeyCode::Space)
            || keyboard_input.just_pressed(KeyCode::KeyY)
            || minimap_nav
                .as_deref()
                .is_some_and(|nav| nav.focus_target.is_some())
        {
            focus.player_id = None;
        }
    }
    let ally_target = ally_focus
        .as_deref()
        .and_then(|focus| focus.player_id)
        .and_then(|id| {
            let local_team = player_team.single().ok()?;
            allies
                .iter()
                .find(|(_, player, team, stats)| {
                    player.0 == id && *team == local_team && stats.is_alive()
                })
                .map(|(pose, ..)| pose.translation)
        });
    if ally_target.is_some() {
        cam_state.locked = true;
    }
    if ally_target.is_none() {
        if let Some(focus) = ally_focus.as_deref_mut() {
            focus.player_id = None;
        }
    }
    let Ok((camera, mut projection, mut camera_transform)) = camera_query.single_mut() else {
        return;
    };

    let aram = map_layout.is_aram() && *mode == PlayerVisualMode::Models3d;
    if *mode == PlayerVisualMode::Models3d
        && (aram || map_layout.is_changed() || projection.is_added())
    {
        let fov = battlefield_fov(*map_layout, cam_state.causeway);
        if matches!(&*projection, Projection::Perspective(lens) if lens.fov != fov)
            && let Projection::Perspective(lens) = &mut *projection
        {
            lens.fov = fov;
        }
    }
    let aram_preview = aram && cam_state.causeway_preview;
    if cam_state.causeway_preview {
        cam_state.causeway_preview = false;
    }

    // Always drain mouse motion events to avoid delta bursts after mode switches.
    let mut delta_xy = Vec2::ZERO;
    for event in mouse_motion_events.read() {
        delta_xy += event.delta;
    }

    if !context.camera_allowed() {
        mouse_wheel_events.clear();
        // Preview an explicit camera setting while the menu is open. Sandbox
        // commands can also relocate the hero while the panel is modal.
        if (aram_preview || sandbox.as_ref().is_some_and(|s| s.enabled && s.open))
            && let Ok(player) = player_query.single()
        {
            let target = if aram_preview {
                ally_target
                    .or_else(|| minimap_nav.as_ref().and_then(|nav| nav.focus_target))
                    .unwrap_or(player.translation)
            } else {
                player.translation
            };
            if *mode == PlayerVisualMode::Sprite2d {
                let xy = crate::world2d::simulation_xz_to_render_xy(target);
                camera_transform.translation.x = xy.x;
                camera_transform.translation.y = xy.y;
            } else {
                let team = player_team.single().copied().unwrap_or(Team::Green);
                let offset = cam_state.follow_offset(*map_layout, team);
                *camera_transform = Transform::from_translation(target + offset)
                    .looking_at(Vec3::new(target.x, PLAYER_SIZE / 2.0, target.z), Vec3::Y);
            }
        }
        return;
    }
    // Stick movement is camera-relative, so a phone or a controller that owns
    // input keeps the camera locked on the hero with no orbit.
    let controller = gamepad.as_ref().filter(|pad| pad.active);
    if mobile.as_ref().is_some_and(|mobile| mobile.enabled) || controller.is_some() {
        cam_state.reset_follow();
        if mobile
            .as_ref()
            .is_some_and(|mobile| mobile.movement.length_squared() > 0.001)
            || controller.is_some_and(|pad| pad.movement.length_squared() > 0.001)
        {
            if let Some(nav) = minimap_nav.as_deref_mut() {
                nav.focus_target = None;
            }
        }
    }
    let rotating = should_capture_cursor(
        *mode,
        mouse_input.pressed(MouseButton::Right),
        keyboard_input.pressed(KeyCode::AltLeft) || keyboard_input.pressed(KeyCode::AltRight),
        true,
    );
    if !rotating {
        delta_xy = Vec2::ZERO;
    }
    if *mode == PlayerVisualMode::Sprite2d {
        update_camera_2d(
            &time,
            camera,
            &mut projection,
            &mut camera_transform,
            &player_query,
            &mut cam_state,
            &map_layout,
            minimap_nav.as_deref_mut(),
            &mut mouse_wheel_events,
            &keyboard_input,
            ally_target,
            dashed,
        );
        return;
    }

    if cam_state.locked {
        cam_state.orbit_yaw -= delta_xy.x * 0.004;
        cam_state.orbit_height = (cam_state.orbit_height + delta_xy.y * 0.003).clamp(0.4, 2.2);
        let focus_override = if let Some(nav_state) = minimap_nav.as_deref_mut() {
            if keyboard_input.just_pressed(KeyCode::Space) {
                nav_state.focus_target = None;
            }
            nav_state.focus_target
        } else {
            None
        };

        let mut scroll_delta: f32 = 0.0;
        for event in mouse_wheel_events.read() {
            let scale = match event.unit {
                MouseScrollUnit::Line => 1.0,
                MouseScrollUnit::Pixel => 0.02,
            };
            scroll_delta += event.y * scale;
        }
        if scroll_delta.abs() > 0.001 {
            cam_state.zoom = (cam_state.zoom - scroll_delta * CAMERA_ZOOM_SPEED)
                .clamp(CAMERA_MIN_ZOOM, CAMERA_MAX_ZOOM);
        }
        let follow_target = if let Some(ally) = ally_target {
            Some(ally)
        } else if let Some(override_target) = focus_override {
            Some(override_target)
        } else {
            player_query
                .single()
                .ok()
                .map(|transform| transform.translation)
        };
        if let Some(target) = follow_target {
            let team = player_team.single().copied().unwrap_or(Team::Green);
            let offset = cam_state.follow_offset(*map_layout, team);
            let mut target_position = target + offset;
            // A small travel lift preserves the overview without turning towards movement.
            if focus_override.is_some() {
                target_position.y += ((target_position - camera_transform.translation)
                    .xz()
                    .length()
                    * 0.08)
                    .min(2.5);
            }
            let catch_up = dashed
                || (focus_override.is_none()
                    && ally_target.is_none()
                    && camera_transform
                        .translation
                        .xz()
                        .distance(target_position.xz())
                        > 7.0);
            let lerp_factor = follow_factor(time.delta_secs(), catch_up);
            camera_transform.translation = camera_transform
                .translation
                .lerp(target_position, lerp_factor);
            let look_target = Vec3::new(target.x, PLAYER_SIZE / 2.0, target.z);
            let look_direction = look_target - target_position;
            if look_direction.length_squared() > 0.0001 {
                // Orient from the ideal offset, not the lagging position.
                let target_transform =
                    Transform::from_translation(target_position).looking_at(look_target, Vec3::Y);
                camera_transform.rotation = camera_transform
                    .rotation
                    .slerp(target_transform.rotation, lerp_factor);
            }
            cam_state.yaw = camera_transform.rotation.to_euler(EulerRot::YXZ).0;
            cam_state.pitch = camera_transform.rotation.to_euler(EulerRot::YXZ).1;
        }
    } else if context.debug_flight {
        let sensitivity = 0.002;
        cam_state.yaw -= delta_xy.x * sensitivity;
        cam_state.pitch -= delta_xy.y * sensitivity;
        cam_state.pitch = cam_state.pitch.clamp(-PI / 2.0 + 0.01, PI / 2.0 - 0.01);
        camera_transform.rotation = Quat::from_axis_angle(Vec3::Y, cam_state.yaw)
            * Quat::from_axis_angle(Vec3::X, cam_state.pitch);
        let mut move_direction = Vec3::ZERO;
        let camera_forward = *camera_transform.forward();
        let camera_right = *camera_transform.right();
        let camera_up = Vec3::Y;
        if keyboard_input.pressed(KeyCode::KeyW) {
            move_direction += camera_forward;
        }
        if keyboard_input.pressed(KeyCode::KeyS) {
            move_direction -= camera_forward;
        }
        if keyboard_input.pressed(KeyCode::KeyA) {
            move_direction -= camera_right;
        }
        if keyboard_input.pressed(KeyCode::KeyD) {
            move_direction += camera_right;
        }
        if keyboard_input.pressed(KeyCode::KeyE) {
            move_direction += camera_up;
        }
        if keyboard_input.pressed(KeyCode::KeyQ) || keyboard_input.pressed(KeyCode::ShiftLeft) {
            move_direction -= camera_up;
        }
        let sprinting = keyboard_input.pressed(KeyCode::ShiftLeft)
            || keyboard_input.pressed(KeyCode::ShiftRight);
        let move_speed = if sprinting {
            CAMERA_FREE_FLY_SPEED * CAMERA_FREE_FLY_SPRINT_MULTIPLIER
        } else {
            CAMERA_FREE_FLY_SPEED
        };
        camera_transform.translation +=
            move_direction.normalize_or_zero() * move_speed * time.delta_secs();
    }
}

fn clamp_2d_camera_center(
    desired: Vec2,
    map_layout: &MapLayout,
    viewport_size: Vec2,
    projection_scale: f32,
) -> Vec2 {
    let half = viewport_size * projection_scale * 0.5;
    let min = map_layout.min + half;
    let max = map_layout.max - half;
    Vec2::new(
        if min.x <= max.x {
            desired.x.clamp(min.x, max.x)
        } else {
            (map_layout.min.x + map_layout.max.x) * 0.5
        },
        if min.y <= max.y {
            desired.y.clamp(min.y, max.y)
        } else {
            (map_layout.min.y + map_layout.max.y) * 0.5
        },
    )
}

fn update_camera_2d(
    time: &Time,
    camera: &Camera,
    projection: &mut Projection,
    camera_transform: &mut Transform,
    player_query: &Query<&Transform, (With<Player>, Without<MainCamera>)>,
    cam_state: &mut CameraState,
    map_layout: &MapLayout,
    mut minimap_nav: Option<&mut MinimapNavigationState>,
    mouse_wheel_events: &mut MessageReader<MouseWheel>,
    keyboard_input: &ButtonInput<KeyCode>,
    ally_target: Option<Vec3>,
    dashed: bool,
) {
    let Projection::Orthographic(orthographic) = projection else {
        return;
    };

    let mut scroll_delta = 0.0;
    for event in mouse_wheel_events.read() {
        let scale = match event.unit {
            MouseScrollUnit::Line => 1.0,
            MouseScrollUnit::Pixel => 0.02,
        };
        scroll_delta += event.y * scale;
    }
    if scroll_delta.abs() > 0.001 {
        cam_state.zoom = (cam_state.zoom - scroll_delta * CAMERA_ZOOM_SPEED)
            .clamp(CAMERA_MIN_ZOOM, CAMERA_MAX_ZOOM);
    }
    orthographic.scale = CAMERA2D_BASE_SCALE * cam_state.zoom;

    if keyboard_input.just_pressed(KeyCode::Space) {
        cam_state.locked = true;
        if let Some(nav) = minimap_nav.as_deref_mut() {
            nav.focus_target = None;
        }
    }

    let mut desired = camera_transform.translation.xy();
    if cam_state.locked {
        let focus = ally_target
            .or_else(|| minimap_nav.as_deref().and_then(|nav| nav.focus_target))
            .or_else(|| {
                player_query
                    .single()
                    .ok()
                    .map(|transform| transform.translation)
            });
        if let Some(simulation_focus) = focus {
            let target = simulation_xz_to_render_xy(simulation_focus);
            let factor = follow_factor(time.delta_secs(), dashed);
            desired = desired.lerp(target, factor);
        }
    } else {
        let mut direction = Vec2::ZERO;
        if keyboard_input.pressed(KeyCode::ArrowUp) {
            direction.y += 1.0;
        }
        if keyboard_input.pressed(KeyCode::ArrowDown) {
            direction.y -= 1.0;
        }
        if keyboard_input.pressed(KeyCode::ArrowLeft) {
            direction.x -= 1.0;
        }
        if keyboard_input.pressed(KeyCode::ArrowRight) {
            direction.x += 1.0;
        }
        desired += direction.normalize_or_zero()
            * CAMERA2D_FREE_PAN_SPEED
            * cam_state.zoom
            * time.delta_secs();
    }

    let viewport = camera
        .logical_viewport_size()
        .unwrap_or(Vec2::new(1280.0, 720.0));
    let clamped = clamp_2d_camera_center(desired, map_layout, viewport, orthographic.scale);
    camera_transform.translation.x = clamped.x;
    camera_transform.translation.y = clamped.y;
    camera_transform.rotation = Quat::IDENTITY;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follow_is_frame_rate_independent_and_dash_snaps_immediately() {
        let remaining60 = (1.0 - follow_factor(1.0 / 60.0, false)).powi(60);
        let remaining120 = (1.0 - follow_factor(1.0 / 120.0, false)).powi(120);
        assert!((remaining60 - remaining120).abs() < 0.0001);
        assert!(remaining60 < 0.0001);
        assert_eq!(follow_factor(1.0 / 120.0, true), 1.0);
    }

    #[test]
    fn accepted_dash_recenters_a_panned_phone_camera_without_stick_movement() {
        for mode in [PlayerVisualMode::Models3d, PlayerVisualMode::Sprite2d] {
            let mut app = App::new();
            let mut mobile = crate::mobile_controls::MobileControls::default();
            mobile.enabled = true;
            let panned = Vec3::new(40.0, 0.5, 40.0);
            app.init_resource::<Time>()
                .init_resource::<CameraState>()
                .init_resource::<AllyCameraFocus>()
                .init_resource::<MapLayout>()
                .init_resource::<MinimapNavigationState>()
                .init_resource::<GameplayInputContext>()
                .init_resource::<ButtonInput<KeyCode>>()
                .init_resource::<ButtonInput<MouseButton>>()
                .insert_resource(mode)
                .insert_resource(mobile)
                .add_message::<MouseMotion>()
                .add_message::<MouseWheel>()
                .add_systems(Update, update_camera);
            app.world_mut()
                .resource_mut::<Time>()
                .advance_by(std::time::Duration::from_secs_f64(1.0 / 60.0));
            app.world_mut()
                .resource_mut::<MinimapNavigationState>()
                .focus_target = Some(panned);
            let projection = if mode == PlayerVisualMode::Sprite2d {
                Projection::Orthographic(OrthographicProjection::default_2d())
            } else {
                Projection::Perspective(default())
            };
            let camera = app
                .world_mut()
                .spawn((
                    Camera::default(),
                    projection,
                    MainCamera,
                    Transform::from_xyz(40.0, 40.0, 40.0),
                ))
                .id();
            let hero = app
                .world_mut()
                .spawn((
                    Player,
                    Team::Blue,
                    crate::net::PlayerUtility::default(),
                    Transform::from_xyz(0.0, 0.5, 0.0),
                ))
                .id();
            app.update();
            assert_eq!(
                app.world()
                    .resource::<MinimapNavigationState>()
                    .focus_target,
                Some(panned)
            );
            // Model an accepted server relocation, with no joystick input that
            // could incidentally clear the remote camera target for us.
            let landed = Vec3::new(6.0, 0.5, 4.0);
            app.world_mut()
                .get_mut::<Transform>(hero)
                .unwrap()
                .translation = landed;
            app.world_mut()
                .get_mut::<crate::net::PlayerUtility>(hero)
                .unwrap()
                .state
                .dash_sequence = 1;
            app.update();
            assert_eq!(
                app.world()
                    .resource::<MinimapNavigationState>()
                    .focus_target,
                None
            );
            assert_eq!(
                app.world()
                    .resource::<crate::mobile_controls::MobileControls>()
                    .movement,
                Vec2::ZERO
            );
            let actual = app.world().get::<Transform>(camera).unwrap().translation;
            if mode == PlayerVisualMode::Sprite2d {
                assert!((actual.xy() - simulation_xz_to_render_xy(landed)).length() < 0.001);
            } else {
                assert!(
                    (actual - (landed + locked_camera_offset_for_team(1.0, Team::Blue))).length()
                        < 0.001
                );
            }
            // With no second sequence change, manual panning remains available.
            app.world_mut()
                .resource_mut::<MinimapNavigationState>()
                .focus_target = Some(panned);
            app.update();
            assert_eq!(
                app.world()
                    .resource::<MinimapNavigationState>()
                    .focus_target,
                Some(panned)
            );
            if mode == PlayerVisualMode::Models3d {
                let view = app.world().get::<Transform>(camera).unwrap();
                assert!(view.forward().dot(Vec3::NEG_X) > 0.6);
            }
        }
    }

    #[test]
    fn camera_settings_clamp_round_and_follow_the_wheel() {
        let mut settings = CameraSettings {
            zoom: f32::NAN,
            ..default()
        }
        .sanitized();
        assert_eq!(settings, CameraSettings::default());
        settings.adjust(-CAMERA_ZOOM_STEP * 40.0);
        assert_eq!(settings.zoom, CAMERA_MIN_ZOOM);
        settings.adjust(CAMERA_ZOOM_STEP * 40.0);
        assert_eq!(settings.zoom, CAMERA_MAX_ZOOM);
        settings = CameraSettings::default();
        settings.adjust(CAMERA_ZOOM_STEP);
        assert_eq!(settings.percent_label(), "110%");
        settings.adjust(-CAMERA_ZOOM_STEP * 3.0);
        assert_eq!(settings.percent_label(), "80%");

        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<CameraState>()
            .init_resource::<CameraSettings>()
            .init_resource::<AllyCameraFocus>()
            .add_systems(Update, (apply_camera_settings, store_camera_zoom).chain());
        app.world_mut().resource_mut::<CameraSettings>().zoom = 0.7;
        app.update();
        assert!((app.world().resource::<CameraState>().zoom - 0.7).abs() < 1e-5);
        // A wheel notch edits the live state; the setting follows it.
        app.world_mut().resource_mut::<CameraState>().zoom = 1.3;
        app.update();
        assert!((app.world().resource::<CameraSettings>().zoom - 1.3).abs() < 1e-5);
    }

    #[test]
    fn causeway_presets_reproduce_both_previous_views() {
        let layout = MapLayout::aram();
        let verdant = MapLayout::default();
        for (preset, expected, degrees) in [
            (
                CausewayCameraPreset::Classic,
                Vec3::new(-16.8, 27.0, 13.2),
                45.0_f32,
            ),
            (
                CausewayCameraPreset::Bridge,
                Vec3::new(-31.0, 33.0, 25.0),
                31.0_f32,
            ),
        ] {
            let settings = CausewayCameraSettings::from_preset(preset);
            assert_eq!(settings.preset(), Some(preset));
            assert_eq!(battlefield_fov(layout, settings), degrees.to_radians());
            assert_eq!(battlefield_fov(verdant, settings), 45.0_f32.to_radians());
            for zoom in [CAMERA_MIN_ZOOM, 1.0, CAMERA_MAX_ZOOM] {
                assert_eq!(
                    battlefield_offset(layout, zoom, Team::Green, settings),
                    expected * zoom
                );
                assert_eq!(
                    battlefield_offset(layout, zoom, Team::Blue, settings),
                    Vec3::new(-expected.x, expected.y, -expected.z) * zoom
                );
                assert_eq!(
                    battlefield_offset(verdant, zoom, Team::Green, settings),
                    locked_camera_offset(zoom)
                );
            }
        }
    }

    #[test]
    fn causeway_custom_angles_clamp_and_keep_distance_independent_of_lens() {
        let mut settings = CausewayCameraSettings {
            pitch_degrees: f32::NAN,
            yaw_degrees: -40.0,
            fov_degrees: 100.0,
        }
        .sanitized();
        assert_eq!(
            settings.pitch_degrees,
            CausewayCameraSettings::default().pitch_degrees
        );
        assert_eq!(settings.yaw_degrees, 24.0);
        assert_eq!(settings.fov_degrees, 48.0);
        let framing = |camera: CausewayCameraSettings| {
            camera.offset().length() * (camera.fov_degrees.to_radians() * 0.5).tan()
        };
        let original = framing(settings);
        for control in [
            CausewayCameraControl::Pitch,
            CausewayCameraControl::Yaw,
            CausewayCameraControl::Fov,
        ] {
            let (low, high) = control.bounds();
            for _ in 0..80 {
                settings.adjust(control, -1);
            }
            assert_eq!(*settings.value_mut(control), low);
            for _ in 0..80 {
                settings.adjust(control, 1);
            }
            assert_eq!(*settings.value_mut(control), high);
        }
        assert!(settings.preset().is_none());
        assert!((framing(settings) - original).abs() < 1e-4);
        // Even the widest allowed lens sees below the horizon at minimum pitch.
        assert!(
            CausewayCameraControl::Pitch.bounds().0 > CausewayCameraControl::Fov.bounds().1 / 2.0
        );
    }

    #[test]
    fn causeway_camera_previews_preferences_while_settings_are_modal() {
        let layout = MapLayout::aram();
        let mut app = App::new();
        app.init_resource::<Time>()
            .init_resource::<CameraState>()
            .init_resource::<CameraSettings>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .insert_resource(PlayerVisualMode::Models3d)
            .insert_resource(layout)
            .insert_resource(GameplayInputContext {
                modal_open: true,
                ..default()
            })
            .add_message::<MouseMotion>()
            .add_message::<MouseWheel>()
            .add_systems(Update, (apply_camera_settings, update_camera).chain());
        let hero = Vec3::new(-10.0, 0.5, 0.0);
        app.world_mut().spawn((
            Player,
            Team::Green,
            crate::net::PlayerUtility::default(),
            Transform::from_translation(hero),
        ));
        let camera = app
            .world_mut()
            .spawn((
                MainCamera,
                Camera::default(),
                Projection::Perspective(default()),
                Transform::default(),
            ))
            .id();
        app.update();

        let settings = CausewayCameraSettings::from_preset(CausewayCameraPreset::Classic);
        app.world_mut().resource_mut::<CameraState>().orbit_yaw = 1.0;
        app.world_mut().resource_mut::<CameraSettings>().causeway = settings;
        app.update();
        let expected = hero + battlefield_offset(layout, 1.0, Team::Green, settings);
        let transform = app.world().get::<Transform>(camera).unwrap();
        assert!(transform.translation.abs_diff_eq(expected, 1e-4));
        assert_eq!(app.world().resource::<CameraState>().orbit_yaw, 0.0);
        let lens = app.world().get::<Projection>(camera).unwrap();
        assert!(matches!(lens, Projection::Perspective(lens) if lens.fov == 45.0_f32.to_radians()));

        app.world_mut().resource_mut::<CameraSettings>().causeway =
            CausewayCameraSettings::default();
        app.update();
        let lens = app.world().get::<Projection>(camera).unwrap();
        assert!(matches!(lens, Projection::Perspective(lens) if lens.fov == 31.0_f32.to_radians()));

        app.insert_resource(MapLayout::default());
        app.update();
        let lens = app.world().get::<Projection>(camera).unwrap();
        assert!(matches!(lens, Projection::Perspective(lens) if
            lens.fov == PerspectiveProjection::default().fov));

        app.insert_resource(layout)
            .insert_resource(PlayerVisualMode::Sprite2d);
        app.world_mut().resource_mut::<CameraState>().locked = false;
        app.world_mut().resource_mut::<CameraSettings>().causeway = settings;
        app.update();
        let state = app.world().resource::<CameraState>();
        assert_eq!(state.causeway, settings);
        assert!(!state.locked);
    }

    #[test]
    fn sandbox_modal_follows_relocated_hero_without_camera_gestures() {
        let mut app = App::new();
        let mut sandbox = crate::sandbox::SandboxClient::default();
        sandbox.enabled = true;
        sandbox.open = true;
        app.init_resource::<Time>()
            .init_resource::<CameraState>()
            .init_resource::<MapLayout>()
            .insert_resource(PlayerVisualMode::Models3d)
            .insert_resource(sandbox)
            .insert_resource(GameplayInputContext {
                modal_open: true,
                ..default()
            })
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .add_message::<MouseMotion>()
            .add_message::<MouseWheel>()
            .add_systems(Update, update_camera);
        let camera = app
            .world_mut()
            .spawn((
                Camera::default(),
                Projection::Perspective(default()),
                Transform::default(),
                MainCamera,
            ))
            .id();
        let hero = app
            .world_mut()
            .spawn((Player, Team::Green, Transform::from_xyz(-3.0, 0.5, 0.0)))
            .id();
        app.update();
        let offset = locked_camera_offset_for_team(1.0, Team::Green);
        assert_eq!(
            app.world().get::<Transform>(camera).unwrap().translation,
            Vec3::new(-3.0, 0.5, 0.0) + offset
        );
        app.world_mut()
            .get_mut::<Transform>(hero)
            .unwrap()
            .translation = Vec3::new(10.0, 0.5, 4.0);
        app.world_mut()
            .resource_mut::<Messages<MouseMotion>>()
            .write(MouseMotion {
                delta: Vec2::splat(100.0),
            });
        app.update();
        assert_eq!(
            app.world().get::<Transform>(camera).unwrap().translation,
            Vec3::new(10.0, 0.5, 4.0) + offset
        );
        assert_eq!(app.world().resource::<CameraState>().orbit_yaw, 0.0);
    }

    #[test]
    fn zoom_limits_are_ordered_and_usable() {
        const {
            assert!(CAMERA_MIN_ZOOM > 0.0);
            assert!(CAMERA_MAX_ZOOM > CAMERA_MIN_ZOOM);
            assert!(CAMERA2D_BASE_SCALE * CAMERA_MAX_ZOOM < 1.0);
            assert!(CAMERA2D_BASE_SCALE * CAMERA_MAX_ZOOM <= 0.18);
        }
    }

    #[test]
    fn clamp_accounts_for_zoom_and_aspect_ratio() {
        let layout = MapLayout::default();
        let viewport = Vec2::new(1600.0, 900.0);
        let scale = CAMERA2D_BASE_SCALE * CAMERA_MIN_ZOOM;
        let clamped = clamp_2d_camera_center(Vec2::splat(10_000.0), &layout, viewport, scale);
        let half = viewport * scale * 0.5;
        assert!(clamped.x <= layout.max.x - half.x + 0.001);
        assert!(clamped.y <= layout.max.y - half.y + 0.001);

        let zoomed_out = clamp_2d_camera_center(
            Vec2::splat(-10_000.0),
            &layout,
            Vec2::new(900.0, 1600.0),
            CAMERA2D_BASE_SCALE * CAMERA_MAX_ZOOM,
        );
        assert!(zoomed_out.x >= layout.min.x - 0.001);
        assert!(zoomed_out.y >= layout.min.y - 0.001);
    }

    #[test]
    fn y_toggles_follow_and_recenters_a_minimap_override() {
        assert!(y_follow_state(false, false));
        assert!(!y_follow_state(true, false));
        assert!(y_follow_state(true, true));
        assert!(y_follow_state(false, true));
    }

    #[test]
    fn verdant_follow_places_own_base_below_mid_and_swaps_the_dragon_side() {
        let layout = MapLayout::default();
        let center = (layout.home_spawn + layout.away_spawn) / 2.0;
        let dragon = layout.boss_pit_centers()[1];
        let dragon = Vec3::new(dragon.x, center.y, dragon.y);
        for zoom in [CAMERA_MIN_ZOOM, 1.0, CAMERA_MAX_ZOOM] {
            let green =
                battlefield_offset(layout, zoom, Team::Green, CausewayCameraSettings::default());
            let blue =
                battlefield_offset(layout, zoom, Team::Blue, CausewayCameraSettings::default());
            assert_eq!(green, locked_camera_offset(zoom));
            assert_eq!(blue, Vec3::new(-green.x, green.y, -green.z));
            for (team, offset, dragon_side) in [(Team::Green, green, -1.0), (Team::Blue, blue, 1.0)]
            {
                let spawn = layout.team_spawn(team);
                let view = Transform::from_translation(center + offset).looking_at(center, Vec3::Y);
                let toward_mid = (center - spawn).normalize();
                assert!(view.right().dot(toward_mid) > 0.5);
                assert!(view.up().dot(toward_mid) > 0.4);
                assert!(view.up().dot(dragon - center) * dragon_side > 0.0);
                let screen_up = crate::player::mobile_screen_direction(
                    Vec2::NEG_Y,
                    &GlobalTransform::from(view),
                    PlayerVisualMode::Models3d,
                );
                assert!(screen_up.dot(toward_mid) > 0.6);
            }
        }
    }

    #[test]
    fn aram_follow_projects_the_bridge_up_to_the_right_from_both_bases() {
        let layout = MapLayout::aram();
        let center = (layout.home_spawn + layout.away_spawn) / 2.0;
        let lens_height_at_target =
            |offset: Vec3, fov: f32| 2.0 * offset.length() * (fov * 0.5).tan();
        // Compare with the previous Causeway view at its default zoom.
        let previous_height = lens_height_at_target(
            Vec3::new(-16.8, 27.0, 13.2),
            PerspectiveProjection::default().fov,
        );
        for zoom in [CAMERA_MIN_ZOOM, 1.0, CAMERA_MAX_ZOOM] {
            let green =
                battlefield_offset(layout, zoom, Team::Green, CausewayCameraSettings::default());
            let blue =
                battlefield_offset(layout, zoom, Team::Blue, CausewayCameraSettings::default());
            assert_eq!(blue, Vec3::new(-green.x, green.y, -green.z));
            let aram_height = lens_height_at_target(
                green,
                battlefield_fov(layout, CausewayCameraSettings::default()),
            ) / zoom;
            assert!((0.96..=1.04).contains(&(aram_height / previous_height)));

            for (team, offset) in [(Team::Green, green), (Team::Blue, blue)] {
                let spawn = layout.team_spawn(team);
                let lane = (center - spawn).normalize();
                let view = Transform::from_translation(spawn + offset).looking_at(spawn, Vec3::Y);
                let run = view.right().dot(lane);
                let rise = view.up().dot(lane);
                let angle = rise.atan2(run).to_degrees();
                assert!(
                    (37.0..=40.0).contains(&angle),
                    "{team:?} bridge angle {angle:.1}°"
                );
            }
        }
    }

    #[test]
    fn camera_gesture_and_recenter_are_explicit() {
        assert!(!should_capture_cursor(
            PlayerVisualMode::Models3d,
            true,
            false,
            true
        ));
        assert!(!should_capture_cursor(
            PlayerVisualMode::Models3d,
            true,
            true,
            false
        ));
        assert!(should_capture_cursor(
            PlayerVisualMode::Models3d,
            true,
            true,
            true
        ));
        let mut app = App::new();
        app.init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<GameplayInputContext>()
            .init_resource::<CameraState>()
            .init_resource::<MinimapNavigationState>()
            .add_systems(Update, toggle_camera_lock);
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Right);
        app.update();
        assert!(app.world().resource::<CameraState>().locked);
        app.world_mut().resource_mut::<CameraState>().locked = false;
        app.world_mut()
            .resource_mut::<MinimapNavigationState>()
            .focus_target = Some(Vec3::X);
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Space);
        app.update();
        assert!(app.world().resource::<CameraState>().locked);
        assert!(
            app.world()
                .resource::<MinimapNavigationState>()
                .focus_target
                .is_none()
        );
    }
    #[test]
    fn minimap_pan_reversal_keeps_heading_while_position_interpolates() {
        let mut app = App::new();
        app.init_resource::<Time>()
            .init_resource::<CameraState>()
            .init_resource::<MapLayout>()
            .init_resource::<MinimapNavigationState>()
            .init_resource::<GameplayInputContext>()
            .insert_resource(PlayerVisualMode::Models3d)
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .add_message::<MouseMotion>()
            .add_message::<MouseWheel>()
            .add_systems(Update, update_camera);
        let offset = locked_camera_offset_for_team(1.0, Team::Blue);
        let initial = Transform::from_translation(offset)
            .looking_at(Vec3::new(0.0, PLAYER_SIZE / 2.0, 0.0), Vec3::Y);
        let camera = app
            .world_mut()
            .spawn((
                MainCamera,
                Camera::default(),
                Projection::Perspective(default()),
                initial,
            ))
            .id();
        app.world_mut()
            .spawn((Player, Team::Blue, Transform::default()));
        for target in [Vec3::new(80.0, 0.0, 80.0), Vec3::new(-80.0, 0.0, -80.0)] {
            app.world_mut()
                .resource_mut::<MinimapNavigationState>()
                .focus_target = Some(target);
            app.world_mut()
                .resource_mut::<Time>()
                .advance_by(std::time::Duration::from_millis(50));
            app.update();
            let pose = app.world().get::<Transform>(camera).unwrap();
            let heading = pose.forward().xz().normalize();
            let original_heading = initial.forward().xz().normalize();
            assert!(heading.distance(original_heading) < 0.001);
            assert!(pose.translation.y > initial.translation.y);
            assert!(pose.translation.distance(initial.translation) > 0.1);
        }
    }
}
