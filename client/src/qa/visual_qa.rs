//! Bounded, explicit native-renderer QA capture. Disabled unless an output
//! directory is supplied. Bevy captures the game renderer directly, with the
//! normal window or the opt-in offscreen target for the scenery pass.

use bevy::ecs::system::{NonSendMarker, SystemParam};
use bevy::{
    app::AppExit,
    asset::RecursiveDependencyLoadState,
    camera::{CameraUpdateSystems, ScalingMode},
    light::CascadeShadowConfig,
    prelude::*,
    render::view::screenshot::{ScreenshotCaptured, save_to_disk},
    window::PrimaryWindow,
    winit::{WINIT_WINDOWS, WinitSettings},
    world_serialization::{WorldInstance, WorldInstanceSpawner},
};
use std::{
    collections::HashMap,
    path::PathBuf,
    time::{Duration, Instant},
};

use crate::{
    bosses::BossVisual,
    camera::MainCamera,
    combat::CombatStats,
    help_overlay::HelpOverlayVisible,
    maps::MapLayout,
    model_scale::NormalizeModelScale,
    net::{
        ClientSession, GameState, GameStateSnapshot, MinionBrainState, NetworkCommand,
        NetworkMinion, NetworkMinionBrainState, NetworkNeutral, NetworkNeutralCampType,
        NetworkNeutralId, NetworkPlayerId, NetworkStructure, NeutralAiState, NeutralAiStateTag,
        NeutralCampType,
    },
    pause_menu::PauseMenuState,
    player::{MovementTarget, Player},
    sprite::PlayerVisualMode,
    team::{CharacterChoice, Team, TeamSelectRoot, TeamSelection},
    verdant3d::{VerdantEnvironment, VerdantFoliage, VerdantStructureVisual},
};

const SETTLE_FRAMES: u32 = 45;
const MAX_SECONDS: u64 = 240;
const QA_DESTINATION: Vec3 = Vec3::new(2.0, 0.0, 1.0);
const MOBILE_PRIMARY_CONTROLS: [&str; 6] = [
    "MobileJoystick",
    "MobileAttack",
    "MobileAbility-0",
    "MobileAbility-1",
    "MobileAbility-2",
    "MobileAbility-3",
];

pub struct VisualQaPlugin;

impl Plugin for VisualQaPlugin {
    fn build(&self, app: &mut App) {
        let Some(directory) = qa_output(std::env::var_os("OMOBA_VISUAL_QA_DIR")) else {
            return;
        };
        if std::env::var("OMOBA_VISUAL_QA_SCENARIO").is_ok_and(|value| value == "beta-ui") {
            app.add_plugins(super::beta_ui_qa::BetaUiQaPlugin);
            return;
        }
        if std::env::var("OMOBA_VISUAL_QA_SCENARIO").is_ok_and(|value| value == "navigation") {
            app.add_plugins(super::navigation_qa::NavigationQaPlugin);
            return;
        }
        if std::env::var("OMOBA_VISUAL_QA_SCENARIO").is_ok_and(|value| {
            value == "targeting"
                || value == "combat"
                || value == "map"
                || value == "forest-pickups"
                || value == "team-vision"
        }) {
            return; // Dedicated production-input scenario registered by the client.
        }
        let max_seconds = bounded_timeout(std::env::var("OMOBA_VISUAL_QA_TIMEOUT").ok().as_deref());
        // Only an explicitly requested, short-lived capture gets a continuous
        // render loop. Native focus remains observed state owned by the OS.
        app.insert_resource(WinitSettings::continuous())
            .insert_resource(QaState::new(directory, max_seconds))
            .add_systems(PreUpdate, focus_qa_window)
            .add_systems(
                Update,
                prepare_qa.after(crate::input_context::InputContextSet::Actions),
            )
            .add_systems(
                PostUpdate,
                capture_qa
                    .after(crate::jungle::ground_jungle_creatures)
                    .before(bevy::transform::TransformSystems::Propagate)
                    .before(CameraUpdateSystems)
                    .before(bevy::ui::UiSystems::Layout),
            );
    }
}

fn qa_output(raw: Option<std::ffi::OsString>) -> Option<PathBuf> {
    raw.filter(|path| !path.is_empty()).map(PathBuf::from)
}

fn bounded_timeout(raw: Option<&str>) -> u64 {
    raw.and_then(|value| value.parse().ok())
        .unwrap_or(MAX_SECONDS)
        .clamp(30, 600)
}

#[derive(Clone, Copy)]
struct View {
    file: &'static str,
    position: Vec3,
    target: Vec3,
    width: f32,
    pixels: UVec2,
    hud: bool,
    perspective: bool,
    orbit_yaw: f32,
    zoom: f32,
}

fn views() -> [View; 5] {
    // Exact art-script cameras mapped once: Blender (x,y,z) -> Bevy (x,z,-y).
    let base = -225.0_f32 / 2.0_f32.sqrt() / 2.0;
    [
        View {
            file: "01-overview.png",
            position: Vec3::new(230.0, 290.0, 300.0),
            target: Vec3::new(0.0, -1.0, 0.0),
            width: 315.0,
            pixels: UVec2::new(1600, 1400),
            hud: false,
            perspective: false,
            orbit_yaw: 0.0,
            zoom: 1.0,
        },
        View {
            file: "03-river-gameplay.png",
            position: Vec3::new(44.0, 49.0, 55.0),
            target: Vec3::new(2.0, 1.0, 1.0),
            width: 79.0,
            pixels: UVec2::new(1600, 1200),
            hud: true,
            perspective: false,
            orbit_yaw: 0.0,
            zoom: 1.0,
        },
        View {
            file: "02-sanctuary.png",
            position: Vec3::new(base - 12.0, 44.0, base - 68.0),
            target: Vec3::new(base, 5.0, base),
            width: 64.0,
            pixels: UVec2::new(1400, 1400),
            hud: false,
            perspective: false,
            orbit_yaw: 0.0,
            zoom: 1.0,
        },
        View {
            file: "04-follow-gameplay.png",
            position: QA_DESTINATION
                + crate::camera::locked_camera_offset_for_team(1.0, Team::Green),
            target: QA_DESTINATION,
            width: 0.0,
            pixels: UVec2::new(1600, 1000),
            hud: true,
            perspective: true,
            orbit_yaw: 0.0,
            zoom: 1.0,
        },
        View {
            file: "05-orbit-zoom-gameplay.png",
            position: QA_DESTINATION,
            target: QA_DESTINATION,
            width: 0.0,
            pixels: UVec2::new(1600, 1000),
            hud: true,
            perspective: true,
            orbit_yaw: 0.6,
            zoom: 1.5,
        },
    ]
}

fn jungle_views() -> [View; 4] {
    let forest = std::env::var("OMOBA_VISUAL_QA_SCENARIO").as_deref() == Ok("forest-vfx");
    let anchors = if forest {
        shared::forest_pickups::pickup_layout()
            .map(Vec2::from_array)
            .to_vec()
    } else {
        MapLayout::default().camp_centers().to_vec()
    };
    let dimension = |key, fallback, min, max| {
        std::env::var(key)
            .ok()
            .and_then(|value| value.parse::<u32>().ok())
            .unwrap_or(fallback)
            .clamp(min, max)
    };
    let pixels = UVec2::new(
        dimension("OMOBA_QA_WIDTH", 1280, 320, 3840),
        dimension("OMOBA_QA_HEIGHT", 720, 180, 2160),
    );
    let mut overview = views()[0];
    overview.file = "01-jungle-overview.png";
    overview.hud = true;
    overview.pixels = pixels;
    // Keep the entire board in frame even on a landscape phone viewport.
    overview.width = 315.0_f32.max(260.0 * pixels.x as f32 / pixels.y as f32);
    let closeup = |index: usize, file| {
        let target = Vec3::new(anchors[index].x, 0.8, anchors[index].y);
        View {
            file,
            position: target + Vec3::new(9.0, 15.0, 13.0),
            target,
            width: 20.0,
            pixels,
            hud: true,
            perspective: false,
            orbit_yaw: 0.0,
            zoom: 1.0,
        }
    };
    if forest {
        let first = closeup(0, "01-forest-wings.png");
        [
            first,
            View {
                file: "02-forest-motion.png",
                ..first
            },
            closeup(1, "03-forest-clearing.png"),
            closeup(2, "04-forest-path.png"),
        ]
    } else {
        [
            overview,
            closeup(0, "02-jungle-skirmisher.png"),
            closeup(2, "03-jungle-bruiser.png"),
            closeup(4, "04-jungle-spitter.png"),
        ]
    }
}

fn quality_views() -> [View; 2] {
    let layout = MapLayout::default();
    let pixels = jungle_views()[0].pixels;
    let dragon = layout.boss_pit_centers()[1];
    let dragon_target = Vec3::new(dragon.x, 1.2, dragon.y);
    // Include the mid inner guard beside the base's orbiting rings.
    let base_target = layout.home_spawn + Vec3::new(5.0, 3.5, 5.0);
    [
        View {
            file: "01-quality-dragon-river.png",
            position: dragon_target + Vec3::new(22.0, 28.0, 32.0),
            target: dragon_target,
            width: 52.0,
            pixels,
            hud: true,
            perspective: false,
            orbit_yaw: 0.0,
            zoom: 1.0,
        },
        View {
            file: "02-quality-nexus-inner.png",
            position: base_target + Vec3::new(-20.0, 35.0, -40.0),
            target: base_target,
            width: 56.0,
            pixels,
            hud: true,
            perspective: false,
            orbit_yaw: 0.0,
            zoom: 1.0,
        },
    ]
}

fn art_views() -> [View; 2] {
    let mut base = quality_views()[1];
    base.file = "02-art-sanctuary.png";
    let target = Vec3::new(-4.5, 0.65, -4.5);
    [
        View {
            file: "01-art-mid-bridge.png",
            position: target + Vec3::new(-36.0, 43.0, 3.0),
            target,
            width: 61.0,
            ..base
        },
        base,
    ]
}

fn art_destination(layout: &MapLayout, view: usize) -> Vec3 {
    if view == 0 {
        Vec3::new(-9.0, 0.0, -8.0)
    } else {
        layout.team_spawn(Team::Green)
    }
}

fn quality_destination(layout: &MapLayout, view: usize) -> Vec3 {
    if view == 0 {
        let pit = layout.boss_pit_centers()[1];
        // Normal movement brings the real boss into team sight while keeping
        // the observer outside the boss and nearby camp aggro radius.
        Vec3::new(pit.x - 12.0, 0.5, pit.y - 14.0)
    } else {
        layout.team_spawn(Team::Green)
    }
}

#[derive(Resource)]
struct QaState {
    directory: PathBuf,
    jungle: bool,
    quality: bool,
    art: bool,
    views: Vec<View>,
    started: Instant,
    timeout: Duration,
    joined: bool,
    focus_request_count: u8,
    last_focus_request: Option<Instant>,
    native_focused: Option<bool>,
    diagnostic: serde_json::Value,
    fixtures_spawned: bool,
    view: usize,
    stable_frames: u32,
    in_flight: bool,
    finished_readbacks: Vec<usize>,
    hidden_ui: HashMap<Entity, Display>,
    captures: Vec<serde_json::Value>,
    last_diagnostic: u32,
}

impl QaState {
    fn new(directory: PathBuf, max_seconds: u64) -> Self {
        let scenario = std::env::var("OMOBA_VISUAL_QA_SCENARIO").ok();
        let quality = scenario.as_deref() == Some("quality");
        let art = scenario.as_deref() == Some("art");
        let jungle = quality || matches!(scenario.as_deref(), Some("jungle" | "forest-vfx"));
        Self {
            directory,
            jungle,
            quality,
            art,
            views: if art {
                art_views().to_vec()
            } else if quality {
                quality_views().to_vec()
            } else if jungle {
                jungle_views().to_vec()
            } else {
                views().to_vec()
            },
            started: Instant::now(),
            timeout: Duration::from_secs(max_seconds),
            joined: false,
            focus_request_count: 0,
            last_focus_request: None,
            native_focused: None,
            diagnostic: serde_json::Value::Null,
            fixtures_spawned: false,
            view: 0,
            stable_frames: 0,
            in_flight: false,
            finished_readbacks: Vec::new(),
            hidden_ui: HashMap::new(),
            captures: Vec::new(),
            last_diagnostic: 0,
        }
    }
}

#[derive(Component)]
struct QaActor;
#[derive(Component)]
struct QaShot(usize);

fn focus_retry_due(native: Option<bool>, count: u8, elapsed: Option<Duration>) -> bool {
    native == Some(false)
        && count < 3
        && elapsed.is_none_or(|elapsed| elapsed >= Duration::from_secs(2))
}

fn focus_qa_window(
    mut qa: ResMut<QaState>,
    windows: Query<Entity, With<PrimaryWindow>>,
    _main_thread: NonSendMarker,
) {
    let Ok(entity) = windows.single() else {
        return;
    };
    qa.native_focused = WINIT_WINDOWS
        .with_borrow(|windows| windows.get_window(entity).map(|window| window.has_focus()));
    if focus_retry_due(
        qa.native_focused,
        qa.focus_request_count,
        qa.last_focus_request.map(|at| at.elapsed()),
    ) {
        WINIT_WINDOWS.with_borrow(|windows| {
            if let Some(window) = windows.get_window(entity) {
                window.focus_window();
            }
        });
        qa.focus_request_count += 1;
        qa.last_focus_request = Some(Instant::now());
    }
}

fn prepare_qa(
    mut commands: Commands,
    mut qa: ResMut<QaState>,
    session: Res<ClientSession>,
    mut selection: ResMut<TeamSelection>,
    mut writer: MessageWriter<NetworkCommand>,
    layout: Res<MapLayout>,
    mut help: ResMut<HelpOverlayVisible>,
    mut pause: ResMut<PauseMenuState>,
    players: Query<(Entity, &Transform, &CombatStats, Option<&MovementTarget>), With<Player>>,
    join_ui: Query<Entity, With<TeamSelectRoot>>,
) {
    help.0 = false;
    pause.open = false;
    if !qa.joined && session.is_connected() {
        let avatar = std::env::var("OMOBA_VISUAL_QA_AVATAR")
            .ok()
            .and_then(|slug| {
                omoba_passport::avatars::normalize_avatar_slug(Some(&slug)).map(str::to_owned)
            })
            .unwrap_or_else(|| "agnes".to_owned());
        qa.joined = true;
        selection.team = Some(Team::Green);
        selection.character = CharacterChoice::Cube;
        selection.hero_class = shared::HeroClass::Warrior;
        selection.avatar = Some(avatar.clone());
        writer.write(NetworkCommand::Join {
            handheld: Default::default(),
            team: Team::Green,
            character: CharacterChoice::Cube,
            hero_class: shared::HeroClass::Warrior,
            avatar: Some(avatar.clone()),
            sprite_character: None,
        });
        for entity in &join_ui {
            commands
                .entity(entity)
                .despawn_related::<Children>()
                .despawn();
        }
        info!("VERDANT_QA autojoin={avatar} team=green method=normal_network_command");
    }
    if (qa.quality || qa.art)
        && session.join_confirmed()
        && let Ok((entity, transform, stats, target)) = players.single()
    {
        let destination = if qa.art {
            art_destination(&layout, qa.view)
        } else {
            quality_destination(&layout, qa.view)
        };
        if stats.is_alive()
            && transform.translation.xz().distance(destination.xz()) > 3.0
            && target.is_none_or(|target| target.target.xz().distance(destination.xz()) > 0.1)
        {
            commands.entity(entity).insert(MovementTarget {
                target: destination,
            });
        }
    }
    if !qa.jungle
        && !qa.art
        && session.join_confirmed()
        && let Ok((entity, transform, stats, target)) = players.single()
        && stats.is_alive()
        && target.is_none()
        && transform.translation.xz().distance(QA_DESTINATION.xz()) > 3.0
    {
        commands.entity(entity).insert(MovementTarget {
            target: QA_DESTINATION,
        });
        info!("VERDANT_QA movement=production_local_path destination={QA_DESTINATION:?}");
    }
    if !qa.jungle && !qa.art && session.join_confirmed() && !qa.fixtures_spawned {
        qa.fixtures_spawned = true;
        // Explicit render fixtures exercise the exact production factories.
        // They have no server identity and are counted separately in evidence.
        for (index, (team, x, z)) in [
            (Team::Green, -8.0, -5.0),
            (Team::Green, -10.0, -6.0),
            (Team::Blue, 8.0, 4.0),
            (Team::Blue, 10.0, 5.0),
        ]
        .into_iter()
        .enumerate()
        {
            commands.spawn((
                QaActor,
                NetworkMinion,
                team,
                NetworkMinionBrainState(MinionBrainState::Marching),
                CombatStats::default(),
                NormalizeModelScale::scaled_by(0.6),
                Transform::from_xyz(x, layout.terrain_height_3d(x, z), z),
                Visibility::default(),
                Name::new(format!("QA production minion fixture {index}")),
            ));
        }
        let (x, z) = (12.0, 8.0); // Clear stone approach, outside the river water.
        commands.spawn((
            QaActor,
            NetworkNeutral,
            BossVisual {
                camp_type: NeutralCampType::WendigoBoss,
            },
            NeutralAiStateTag(NeutralAiState::Idle),
            CombatStats::default(),
            Transform::from_xyz(x, layout.terrain_height_3d(x, z), z),
            Visibility::default(),
            Name::new("QA production stone sentinel fixture"),
        ));
        info!(
            "VERDANT_QA fixtures=5 source=production_minion_and_boss_factories authoritative=false bounded=true"
        );
    }
}

#[derive(Default, Debug, Clone, Copy, serde::Serialize)]
struct Readiness {
    admitted: bool,
    running: bool,
    environments: usize,
    foliage: usize,
    structures: usize,
    styled_structures: usize,
    scenes: usize,
    ready_scenes: usize,
    loaded_scenes: usize,
    local_at_river: bool,
    peers_at_river: bool,
    meshes: usize,
}

fn ready_for_capture(ready: Readiness) -> bool {
    static STRUCTURES: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    let expected = *STRUCTURES.get_or_init(|| shared::map::ResolvedMap::default().structures.len());
    ready.admitted
        && ready.running
        && ready.environments == 1
        && ready.foliage == 1
        && ready.structures == expected
        && ready.styled_structures == expected
        && ready.scenes >= 10
        && ready.ready_scenes == ready.scenes
        && ready.loaded_scenes == ready.scenes
        && ready.meshes > 100
        && ready.local_at_river
        && ready.peers_at_river
}

fn advance_stability(stable: u32, ready: bool) -> u32 {
    if ready {
        stable.saturating_add(1).min(SETTLE_FRAMES)
    } else {
        0
    }
}

#[derive(SystemParam)]
struct CaptureWorld<'w, 's> {
    wings: Query<
        'w,
        's,
        (&'static GlobalTransform, &'static InheritedVisibility),
        (With<crate::game_vfx::ButterflyWing>, Without<MainCamera>),
    >,
    scenes: Query<'w, 's, (&'static WorldAssetRoot, Option<&'static WorldInstance>)>,
    environment: Query<'w, 's, (), With<VerdantEnvironment>>,
    foliage: Query<'w, 's, (), With<VerdantFoliage>>,
    structures: Query<'w, 's, (), With<NetworkStructure>>,
    styled: Query<'w, 's, (), With<VerdantStructureVisual>>,
    actors: Query<'w, 's, &'static Transform, (With<NetworkPlayerId>, Without<MainCamera>)>,
    local_avatar: Query<'w, 's, &'static crate::net::NetworkAvatar, With<Player>>,
    animations: Query<'w, 's, &'static AnimationPlayer>,
    fixtures: Query<'w, 's, (), With<QaActor>>,
    neutrals: Query<
        'w,
        's,
        (
            &'static NetworkNeutralId,
            &'static NetworkNeutralCampType,
            &'static CombatStats,
            &'static NormalizeModelScale,
            &'static Transform,
        ),
        (With<NetworkNeutral>, Without<MainCamera>),
    >,
    rings: Query<'w, 's, (&'static Name, &'static Transform), Without<MainCamera>>,
    meshes: Query<'w, 's, (), With<Mesh3d>>,
    materials: Res<'w, Assets<StandardMaterial>>,
    local: Query<
        'w,
        's,
        (&'static Transform, &'static CombatStats),
        (With<Player>, Without<MainCamera>),
    >,
    camera: Query<
        'w,
        's,
        (
            &'static mut Transform,
            &'static mut GlobalTransform,
            &'static mut Projection,
        ),
        (With<MainCamera>, Without<Player>),
    >,
    shadows: Query<'w, 's, &'static mut CascadeShadowConfig, With<DirectionalLight>>,
    windows: Query<'w, 's, (Entity, &'static mut Window), With<PrimaryWindow>>,
    ui: Query<
        'w,
        's,
        (
            Entity,
            &'static mut Node,
            Option<&'static Name>,
            Option<&'static ComputedNode>,
            Option<&'static UiGlobalTransform>,
            Option<&'static InheritedVisibility>,
        ),
        Without<ChildOf>,
    >,
}

fn primary_mobile_controls_fit(nodes: &[serde_json::Value]) -> bool {
    MOBILE_PRIMARY_CONTROLS.iter().all(|name| {
        nodes.iter().any(|node| {
            node["name"] == *name && node["visible"] == true && node["fits_viewport"] == true
        })
    })
}

fn capture_qa(
    mut commands: Commands,
    mut qa: ResMut<QaState>,
    mode: Res<PlayerVisualMode>,
    session: Res<ClientSession>,
    game: Res<GameStateSnapshot>,
    context: Res<crate::input_context::GameplayInputContext>,
    mobile: Res<crate::mobile_controls::MobileControls>,
    asset_server: Res<AssetServer>,
    spawner: Res<WorldInstanceSpawner>,
    offscreen: Option<Res<super::offscreen::Surface>>,
    mut scenes: ParamSet<(CaptureWorld, crate::minimap::MinimapQaScene)>,
    mut exit: MessageWriter<AppExit>,
) {
    // Inspect the previous settled layout before temporarily changing root
    // visibility for this explicitly requested view; avoid overlapping UI borrows.
    let minimap_summary = scenes.p1().diagnostics();
    let mut world = scenes.p0();
    if *mode != PlayerVisualMode::Models3d || qa.started.elapsed() >= qa.timeout {
        error!(
            "VERDANT_QA failed: 3D-only capture did not finish within {:?}; captures={}",
            qa.timeout,
            qa.captures.len()
        );
        let _ = std::fs::create_dir_all(&qa.directory);
        let _ = std::fs::write(
            qa.directory.join("qa-failure.json"),
            serde_json::json!({
                "reason":"wrong render mode or readiness/readback timeout", "captures":qa.captures,
                "elapsed_seconds":qa.started.elapsed().as_secs_f64(),
                "diagnostic":qa.diagnostic, "native_focused":qa.native_focused,
                "focus_request_count":qa.focus_request_count,
                "window_focused":world.windows.single().ok().map(|(_, window)| window.focused),
            })
            .to_string(),
        );
        exit.write(AppExit::error());
        return;
    }
    if qa.view >= qa.views.len() {
        return;
    }
    let mut view = qa.views[qa.view];
    if view.perspective
        && let Ok((local, _)) = world.local.single()
    {
        view.position = local.translation
            + Quat::from_rotation_y(view.orbit_yaw)
                * crate::camera::locked_camera_offset_for_team(view.zoom, Team::Green);
        view.target = Vec3::new(
            local.translation.x,
            crate::player::PLAYER_SIZE / 2.0,
            local.translation.z,
        );
    }
    // Only the distant overview needs more range than the live battlefield.
    let mut cascades = crate::world::battlefield_cascade_builder(false);
    let overview_shadow_range_override =
        view.position.distance(view.target) > cascades.maximum_distance;
    if overview_shadow_range_override {
        cascades.maximum_distance = 650.0;
    }
    for mut shadow in &mut world.shadows {
        if shadow
            .bounds
            .last()
            .is_none_or(|last| (*last - cascades.maximum_distance).abs() > 0.1)
        {
            *shadow = cascades.build();
        }
    }
    let Ok((mut transform, mut global, mut projection)) = world.camera.single_mut() else {
        return;
    };
    *transform = Transform::from_translation(view.position).looking_at(view.target, Vec3::Y);
    *global = GlobalTransform::from(*transform);
    *projection = if view.perspective {
        Projection::Perspective(PerspectiveProjection::default())
    } else {
        Projection::Orthographic(OrthographicProjection {
            scaling_mode: ScalingMode::FixedHorizontal {
                viewport_width: view.width,
            },
            near: 0.1,
            far: 1500.0,
            ..OrthographicProjection::default_3d()
        })
    };
    if let Ok((_, mut window)) = world.windows.single_mut() {
        if window.physical_width() != view.pixels.x || window.physical_height() != view.pixels.y {
            window.resolution.set_scale_factor_override(Some(1.0));
            window
                .resolution
                .set_physical_resolution(view.pixels.x, view.pixels.y);
        }
    }
    let window_focused = world
        .windows
        .single()
        .is_ok_and(|(_, window)| window.focused);
    let mut primary_nodes = Vec::new();
    for (entity, mut node, name, computed, transform, visibility) in &mut world.ui {
        let overlay = name.is_some_and(|name| {
            matches!(
                name.as_str(),
                "HelpOverlayRoot" | "PauseMenuRoot" | "TeamSelectRoot" | "GameStateOverlay"
            )
        });
        if !view.hud || overlay {
            qa.hidden_ui.entry(entity).or_insert(node.display);
            node.display = Display::None;
        } else if let Some(display) = qa.hidden_ui.remove(&entity) {
            node.display = display;
        }
        if let (Some(name), Some(computed), Some(transform)) = (name, computed, transform)
            && MOBILE_PRIMARY_CONTROLS.contains(&name.as_str())
        {
            let center = transform.translation * computed.inverse_scale_factor();
            let size = computed.size()
                * transform.to_scale_angle_translation().0.abs()
                * computed.inverse_scale_factor();
            let minimum = center - size * 0.5;
            let maximum = center + size * 0.5;
            let visible = node.display != Display::None
                && visibility.is_none_or(|value| value.get())
                && size.is_finite()
                && size.x > 0.0
                && size.y > 0.0;
            primary_nodes.push(serde_json::json!({
                "name":name.as_str(), "visible":visible,
                "logical_min":minimum.to_array(), "logical_size":size.to_array(),
                "fits_viewport":minimum.is_finite() && maximum.is_finite()
                    && minimum.x >= -1.0 && minimum.y >= -1.0
                    && maximum.x <= view.pixels.x as f32 + 1.0
                    && maximum.y <= view.pixels.y as f32 + 1.0,
            }));
        }
    }
    let primary_controls_fit = primary_mobile_controls_fit(&primary_nodes);
    let mobile_ready =
        !mobile.enabled || (context.gameplay_allowed() && window_focused && primary_controls_fit);
    if qa.in_flight {
        if qa.finished_readbacks.contains(&qa.view)
            && qa
                .directory
                .join(view.file)
                .metadata()
                .is_ok_and(|file| file.len() > 32)
        {
            qa.view += 1;
            qa.in_flight = false;
            qa.stable_frames = 0;
            if qa.view == qa.views.len() {
                let summary = serde_json::json!({ "version":env!("CARGO_PKG_VERSION"),
                    "method":if offscreen.is_some() {"Bevy Screenshot::image + save_to_disk"} else {"Bevy Screenshot::primary_window + save_to_disk"}, "captures":qa.captures,
                    "elapsed_seconds":qa.started.elapsed().as_secs_f64(), "authoritative_structures":world.structures.iter().count(),
                    "qa_fixtures":world.fixtures.iter().count(), "manual_interaction_verified":false });
                let result = std::fs::write(
                    qa.directory.join("qa-summary.json"),
                    serde_json::to_vec_pretty(&summary).unwrap(),
                );
                info!(
                    "VERDANT_QA completed images={} summary={summary}",
                    qa.views.len()
                );
                // Use the production Exit-button window cleanup before AppExit.
                if let Ok((window, _)) = world.windows.single() {
                    commands.entity(window).despawn();
                }
                exit.write(if result.is_ok() {
                    AppExit::Success
                } else {
                    AppExit::error()
                });
            }
        }
        return;
    }
    let local_destination = if qa.art {
        art_destination(&MapLayout::default(), qa.view)
    } else {
        QA_DESTINATION
    };
    let ready = Readiness {
        admitted: session.join_confirmed(),
        running: matches!(game.state, GameState::Running),
        environments: world.environment.iter().count(),
        foliage: world.foliage.iter().count(),
        structures: world.structures.iter().count(),
        styled_structures: world.styled.iter().count(),
        scenes: world.scenes.iter().count(),
        ready_scenes: world
            .scenes
            .iter()
            .filter(|(_, instance)| {
                instance.is_some_and(|instance| spawner.instance_is_ready(**instance))
            })
            .count(),
        loaded_scenes: world
            .scenes
            .iter()
            .filter(|(scene, _)| {
                matches!(
                    asset_server.recursive_dependency_load_state(scene.0.id()),
                    RecursiveDependencyLoadState::Loaded
                )
            })
            .count(),
        local_at_river: qa.jungle
            || world.local.single().is_ok_and(|(transform, stats)| {
                stats.is_alive()
                    && transform.translation.xz().distance(local_destination.xz()) < 3.0
            }),
        peers_at_river: qa.jungle
            || qa.art
            || world
                .actors
                .iter()
                .all(|actor| actor.translation.xz().distance(QA_DESTINATION.xz()) < 12.0),
        meshes: world.meshes.iter().count(),
    };
    let jungle_mobs = world
        .neutrals
        .iter()
        .filter(|(_, kind, stats, scale, _)| {
            !kind.0.is_boss() && stats.is_alive() && scale.head_local_y.is_some()
        })
        .count();
    let quality_ready = if qa.view == 0 {
        world.neutrals.iter().any(|(_, kind, stats, scale, _)| {
            kind.0 == NeutralCampType::KingMutatioBoss
                && stats.is_alive()
                && scale.head_local_y.is_some()
        })
    } else {
        world.local.single().is_ok_and(|(pose, stats)| {
            stats.is_alive()
                && pose
                    .translation
                    .xz()
                    .distance(quality_destination(&MapLayout::default(), qa.view).xz())
                    < 3.0
        })
    };
    qa.stable_frames = advance_stability(
        qa.stable_frames,
        ready_for_capture(ready)
            && if qa.quality {
                quality_ready && mobile_ready
            } else {
                !qa.jungle || (jungle_mobs == shared::jungle::CAMP_COUNT && mobile_ready)
            },
    );
    qa.diagnostic = serde_json::json!({
        "elapsed_seconds":qa.started.elapsed().as_secs_f64(), "view":qa.view,
        "readiness":ready, "stable_frames":qa.stable_frames,
        "gameplay_allowed":context.gameplay_allowed(), "window_focused":window_focused,
        "native_focused":qa.native_focused, "focus_request_count":qa.focus_request_count,
        "primary_controls_fit":primary_controls_fit, "jungle_mobs":jungle_mobs,
        "local_position":world.local.single().ok().map(|(pose, _)| pose.translation.to_array()),
        "player_positions":world.actors.iter().map(|pose| pose.translation.to_array()).collect::<Vec<_>>(),
        "connection_state":format!("{:?}",session.state()), "game_state":format!("{:?}",game.state),
    });
    let diagnostic = qa.started.elapsed().as_secs() as u32 / 5;
    if diagnostic > qa.last_diagnostic {
        qa.last_diagnostic = diagnostic;
        let _ = std::fs::create_dir_all(&qa.directory);
        let _ = std::fs::write(
            qa.directory.join("qa-diagnostics.json"),
            serde_json::to_vec_pretty(&qa.diagnostic).unwrap(),
        );
        info!(
            "VERDANT_QA readiness={ready:?} stable_frames={} view={} gameplay_allowed={} window_focused={} primary_controls_fit={}",
            qa.stable_frames,
            qa.view,
            context.gameplay_allowed(),
            window_focused,
            primary_controls_fit
        );
    }
    if qa.stable_frames < SETTLE_FRAMES {
        return;
    }
    if let Err(error) = std::fs::create_dir_all(&qa.directory) {
        error!("VERDANT_QA cannot create output directory: {error}");
        exit.write(AppExit::error());
        return;
    }
    let index = qa.view;
    let path = qa.directory.join(view.file);
    let mut capture = serde_json::json!({ "file":view.file, "position":view.position.to_array(),
        "target":view.target.to_array(),"orthographic_width":view.width,"pixels":view.pixels.to_array(),
        "ui_profile":format!("{:?}", crate::platform::ui_profile()),
        "hud":view.hud,"projection":if view.perspective {"production_default_perspective"} else {"source_orthographic"},
        "shadow_maximum_distance":cascades.maximum_distance,"overview_shadow_range_override":overview_shadow_range_override,"ready_scenes":ready.ready_scenes,"scenes":ready.scenes,
        "environment_roots":ready.environments,"foliage_roots":ready.foliage,"authoritative_structures":ready.structures,
        "styled_structure_visuals":ready.styled_structures,"network_player_entities":world.actors.iter().count(),
        "qa_render_fixtures":world.fixtures.iter().count(),"render_mesh_entities":ready.meshes,
        "shared_material_assets":world.materials.len(),"snapshot_tick":game.meta.snapshot_tick,
        "local_avatar":world.local_avatar.single().ok().and_then(|avatar| avatar.0.clone()),
        "animation_players":world.animations.iter().count(),
        "playing_animation_nodes":world.animations.iter().map(|player| player.playing_animations().count()).sum::<usize>(),
        "asset_root":omoba_passport::assets::client_asset_root(),"version":env!("CARGO_PKG_VERSION"),
        "source_camera":if qa.art {"scenery cameras at the center crossing and allied sanctuary"} else if qa.quality {"two shared-map quality cameras; authoritative dragon and live base structures"} else if qa.jungle {"shared jungle camp anchors and bounded QA closeup offsets"} else if view.perspective {"production follow offset with declared QA orbit/zoom"} else {"art/verdant-confluence/scripts/build_scene.py"},"stable_frames":qa.stable_frames,
        "orbit_yaw_radians":view.orbit_yaw,"zoom":view.zoom,"minimap":minimap_summary,
        "butterfly_wings":world.wings.iter().filter(|(_, v)| v.get()).map(|(p, _)| p.translation().to_array()).collect::<Vec<_>>(),
        "forest_vfx_camera":std::env::var("OMOBA_VISUAL_QA_SCENARIO").as_deref() == Ok("forest-vfx"),
        "jungle_mobs":world.neutrals.iter().filter(|(_, kind, _, _, _)| !kind.0.is_boss()).map(|(id, kind, stats, scale, transform)|
            serde_json::json!({"id":id.0,"kind":format!("{:?}",kind.0),"hp":stats.hp,
                "position":transform.translation.to_array(),"foot_local_y":scale.foot_local_y(),"head_local_y":scale.head_local_y})).collect::<Vec<_>>(),
        "setup":if qa.art {"ordinary movement and network entities with the scripted scenery camera"} else if qa.quality {"ordinary hero movement; scheduled authoritative boss; no render fixtures"} else if qa.jungle {"all authoritative server camp creatures; no render fixtures"} else {"authoritative server structures and selected local avatar; five tagged render-only production creature fixtures"} });
    if qa.quality {
        capture["authoritative_bosses"] = serde_json::json!(world.neutrals.iter()
            .filter(|(_, kind, _, _, _)| kind.0.is_boss())
            .map(|(id, kind, stats, _, pose)| serde_json::json!({
                "id":id.0, "kind":format!("{:?}",kind.0), "hp":stats.hp, "position":pose.translation.to_array()
            })).collect::<Vec<_>>());
        capture["nexus_rings"] = serde_json::json!(world.rings.iter()
            .filter(|(name, _)| name.as_str().starts_with("NexusOrbit-"))
            .map(|(name, pose)| serde_json::json!({"name":name.as_str(), "rotation":pose.rotation.to_array()}))
            .collect::<Vec<_>>());
    }
    capture["mobile_controls"] = mobile.enabled.into();
    capture["gameplay_allowed"] = context.gameplay_allowed().into();
    capture["window_focused"] = window_focused.into();
    capture["primary_controls_fit"] = primary_controls_fit.into();
    capture["primary_nodes"] = primary_nodes.into();
    info!("VERDANT_QA capture_request={capture}");
    qa.captures.push(capture);
    qa.in_flight = true;
    let target = offscreen.as_ref().map(|surface| &surface.image);
    commands
        .spawn((super::offscreen::screenshot(target), QaShot(index)))
        .observe(save_to_disk(path))
        .observe(record_readback);
}

fn record_readback(
    captured: On<ScreenshotCaptured>,
    shots: Query<&QaShot>,
    mut qa: ResMut<QaState>,
) {
    if let Ok(shot) = shots.get(captured.entity) {
        qa.finished_readbacks.push(shot.0);
        info!(
            "VERDANT_QA readback_complete view={} dimensions={}x{}",
            shot.0,
            captured.image.width(),
            captured.image.height()
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_focus_retries_are_bounded_and_never_infer_focus_from_missing_window() {
        assert!(focus_retry_due(Some(false), 0, None));
        assert!(!focus_retry_due(
            Some(false),
            1,
            Some(Duration::from_secs(1))
        ));
        assert!(focus_retry_due(
            Some(false),
            2,
            Some(Duration::from_secs(2))
        ));
        assert!(!focus_retry_due(
            Some(false),
            3,
            Some(Duration::from_secs(10))
        ));
        assert!(!focus_retry_due(Some(true), 0, None));
        assert!(!focus_retry_due(None, 0, None));
    }

    #[test]
    fn capture_queries_keep_neutral_transforms_disjoint_from_camera_mutation() {
        let mut world = World::new();
        world.init_resource::<Assets<StandardMaterial>>();
        let mut parameters = bevy::ecs::system::SystemState::<CaptureWorld>::new(&mut world);
        let _ = parameters.get_mut(&mut world);
    }

    #[test]
    fn output_is_strictly_opt_in_and_time_budget_is_bounded() {
        assert!(qa_output(None).is_none());
        assert!(qa_output(Some("".into())).is_none());
        assert_eq!(
            qa_output(Some("/tmp/qa".into())),
            Some(PathBuf::from("/tmp/qa"))
        );
        assert_eq!(bounded_timeout(None), 240);
        assert_eq!(bounded_timeout(Some("0")), 30);
        assert_eq!(bounded_timeout(Some("99999")), 600);
    }

    #[test]
    fn screenshot_waits_for_authoritative_structures_scene_instances_assets_and_actor() {
        let count = shared::map::ResolvedMap::default().structures.len();
        let ready = Readiness {
            admitted: true,
            running: true,
            environments: 1,
            foliage: 1,
            structures: count,
            styled_structures: count,
            scenes: count + 3,
            ready_scenes: count + 3,
            loaded_scenes: count + 3,
            local_at_river: true,
            peers_at_river: true,
            meshes: 200,
        };
        assert!(ready_for_capture(ready));
        for changed in [
            Readiness {
                peers_at_river: false,
                ..ready
            },
            Readiness {
                ready_scenes: count + 2,
                ..ready
            },
            Readiness {
                loaded_scenes: count + 2,
                ..ready
            },
            Readiness {
                styled_structures: count - 1,
                ..ready
            },
            Readiness {
                structures: count + 1,
                ..ready
            },
            Readiness {
                environments: 2,
                ..ready
            },
            Readiness {
                local_at_river: false,
                ..ready
            },
            Readiness {
                admitted: false,
                ..ready
            },
        ] {
            assert!(!ready_for_capture(changed));
        }
        assert_eq!(advance_stability(44, true), 45);
        assert_eq!(advance_stability(45, true), 45);
        assert_eq!(advance_stability(44, false), 0);
    }

    #[test]
    fn quality_views_use_real_boss_and_base_anchors_in_exactly_two_frames() {
        let layout = MapLayout::default();
        let plan = quality_views();
        assert_eq!(plan.len(), 2);
        assert_eq!(plan[0].target.xz(), layout.boss_pit_centers()[1]);
        assert!(plan[1].target.xz().distance(layout.home_spawn.xz()) < 8.0);
        assert_ne!(plan[0].file, plan[1].file);
        let destination = quality_destination(&layout, 0);
        assert!(destination.xz().distance(plan[0].target.xz()) > 15.0);
        assert!(destination.xz().distance(plan[0].target.xz()) < shared::vision::HERO_SIGHT_RADIUS);
        let route = shared::navigation::world_navigation()
            .plan_route(
                layout.team_spawn(Team::Green).xz().to_array(),
                destination.xz().to_array(),
                &[],
            )
            .unwrap();
        assert!(Vec2::from_array(*route.last().unwrap()).distance(destination.xz()) < 3.0);
    }

    #[test]
    fn cameras_match_art_axis_conversion_and_capture_set_is_finite() {
        let plan = views();
        assert_eq!(plan.len(), 5);
        assert!(plan[3].perspective && plan[3].hud);
        assert!(plan[4].perspective && plan[4].hud && plan[4].zoom > plan[3].zoom);
        assert!(plan[4].orbit_yaw > 0.0);
        assert_eq!(plan[0].position, Vec3::new(230.0, 290.0, 300.0));
        assert_eq!(plan[1].position, Vec3::new(44.0, 49.0, 55.0));
        assert!(plan[1].hud);
        assert!(!plan[0].hud);
        assert!((plan[2].target.x - plan[2].target.z).abs() < 0.001);
    }
}
