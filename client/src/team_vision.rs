//! Presentation of server-owned team sight and brush. This module never grants vision.
// i18n-strict
use crate::{
    camera::MainCamera,
    maps::MapLayout,
    minimap::{MinimapProjection, MinimapProjectionSet},
    net::{GameState, GameStateSnapshot},
    sprite::PlayerVisualMode,
};
use bevy::{
    asset::RenderAssetUsages,
    image::ImageSampler,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
    ui::FocusPolicy,
};
use shared::vision::{VisionSource, brush_at, brush_layout};

const MASK_WIDTH: u32 = 160;
const MASK_HEIGHT: u32 = 96;
const MAP_SIZE: u32 = 80;
const MAX_RENDER_SOURCES: usize = 256;
const UPDATE_SECS: f32 = 0.075;
const DARK_ALPHA: f32 = 0.64;

#[cfg(feature = "qa")]
mod coverage_qa;

pub(crate) struct TeamVisionPlugin;
impl Plugin for TeamVisionPlugin {
    fn build(&self, app: &mut App) {
        #[cfg(feature = "qa")]
        coverage_qa::install(app);
        app.add_systems(Startup, setup)
            .add_systems(
                Update,
                (
                    sync_visibility.after(crate::input_context::InputContextSet::Resolve),
                    attach_minimap_mask,
                    animate_brush,
                ),
            )
            .add_systems(
                PostUpdate,
                sync_concealed_materials.after(crate::world::FaceMaterialSystems),
            )
            .add_systems(
                PostUpdate,
                update_hidden_icon
                    .after(crate::net::NetworkGroundingSet)
                    .after(bevy::camera::CameraUpdateSystems)
                    .before(bevy::ui::UiSystems::Prepare)
                    .before(bevy::transform::TransformSystems::Propagate),
            )
            .add_systems(
                PostUpdate,
                (
                    update_world_mask
                        .after(bevy::camera::CameraUpdateSystems)
                        .after(bevy::transform::TransformSystems::Propagate),
                    update_minimap_mask
                        .after(MinimapProjectionSet)
                        .before(bevy::ui::UiSystems::Layout),
                ),
            );
    }
}
#[derive(Resource)]
pub(crate) struct VisionPresentation {
    pub active: bool,
    pub texture: Handle<Image>,
    pub updates: u64,
    pub darkest: u8,
    pub clearest: u8,
    minimap: Handle<Image>,
    elapsed: f32,
    identity: Option<(u64, u64)>,
    camera_matrix: Option<Mat4>,
    minimap_elapsed: f32,
    minimap_identity: Option<(u64, u64)>,
    minimap_bounds: Option<(Vec2, Vec2)>,
    minimap_projection: MinimapProjection,
}
#[derive(Component)]
struct FogOverlay;
#[derive(Component)]
struct MinimapFog;
#[derive(Component)]
struct BrushStatus;
#[derive(Component)]
struct HiddenOverheadIcon;

fn update_hidden_icon(
    game: Option<Res<GameStateSnapshot>>,
    context: Option<Res<crate::input_context::GameplayInputContext>>,
    pause: Option<Res<crate::pause_menu::PauseMenuState>>,
    mode: Res<PlayerVisualMode>,
    local: Query<
        (
            Entity,
            &crate::domain::CombatStats,
            Option<&crate::model_scale::NormalizeModelScale>,
        ),
        With<crate::player::Player>,
    >,
    camera: Query<(Entity, &Camera), With<MainCamera>>,
    transforms: bevy::transform::helper::TransformHelper,
    ui_scale: Option<Res<UiScale>>,
    mut icons: Query<&mut Node, With<HiddenOverheadIcon>>,
) {
    for mut node in &mut icons {
        node.display = Display::None;
        if !gameplay_badges_visible(context.as_deref(), pause.as_deref())
            || !game.as_ref().is_some_and(|g| {
                matches!(g.state, GameState::Running)
                    && g.vision.as_ref().is_some_and(|v| v.local_hidden)
            })
        {
            continue;
        }
        let (Ok((player, stats, scale)), Ok((camera_entity, camera))) =
            (local.single(), camera.single())
        else {
            continue;
        };
        if !stats.is_alive() {
            continue;
        }
        let (Ok(hero), Ok(camera_pose)) = (
            transforms.compute_global_transform(player),
            transforms.compute_global_transform(camera_entity),
        ) else {
            continue;
        };
        let position = hero.translation();
        let anchor = if *mode == PlayerVisualMode::Models3d {
            position + Vec3::Y * (scale.and_then(|s| s.head_local_y).unwrap_or(2.1) + 0.2)
        } else {
            (crate::world2d::simulation_xz_to_render_xy(position) + Vec2::Y * 2.5).extend(0.0)
        };
        let Ok(point) = camera.world_to_viewport(&camera_pose, anchor) else {
            continue;
        };
        let point = crate::hud_layout::world_to_ui(point, ui_scale.as_deref());
        node.left = Val::Px(point.x + 35.0);
        node.top = Val::Px(point.y - 23.0);
        node.display = Display::Flex;
    }
}
#[derive(Component)]
pub(crate) struct BrushArt {
    #[cfg(any(test, feature = "qa"))]
    pub id: u16,
    mode: PlayerVisualMode,
}
#[derive(Component)]
struct BrushFootprint2d;
#[derive(Component)]
struct GrassTuft {
    phase: f32,
    yaw: f32,
}

/// Per-mesh overrides keep shared avatar/weapon assets untouched. Dropping the
/// override on reveal lets Bevy reclaim the temporary material with the handle.
#[derive(Component)]
pub(crate) struct ConcealedMaterial {
    original: Handle<StandardMaterial>,
    faded: Handle<StandardMaterial>,
}

impl ConcealedMaterial {
    pub(crate) fn unfaded<'a>(
        &'a self,
        visible: &'a Handle<StandardMaterial>,
    ) -> &'a Handle<StandardMaterial> {
        if *visible == self.faded {
            &self.original
        } else {
            visible
        }
    }
}

fn sync_concealed_materials(
    mut commands: Commands,
    game: Option<Res<GameStateSnapshot>>,
    mode: Res<PlayerVisualMode>,
    players: Query<(), With<crate::player::Player>>,
    parents: Query<&ChildOf>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut meshes: Query<(
        Entity,
        &mut MeshMaterial3d<StandardMaterial>,
        Option<&ConcealedMaterial>,
    )>,
) {
    let hidden = *mode == PlayerVisualMode::Models3d
        && game.as_ref().is_some_and(|game| {
            matches!(game.state, GameState::Running)
                && game
                    .vision
                    .as_ref()
                    .is_some_and(|vision| vision.local_hidden)
        });
    for (entity, mut binding, previous) in &mut meshes {
        let local = hidden
            && (players.contains(entity)
                || parents
                    .iter_ancestors(entity)
                    .any(|ancestor| players.contains(ancestor)));
        if let Some(previous) = previous {
            if binding.0 == previous.faded {
                if local {
                    continue;
                }
                binding.0 = previous.original.clone();
            }
            // A new scene/equipment binding must never restore a stale asset.
            commands.entity(entity).remove::<ConcealedMaterial>();
        }
        if !local {
            continue;
        }
        // Retry unloaded assets next frame; new scene descendants are covered too.
        let Some(source) = materials.get(&binding.0) else {
            continue;
        };
        let mut faded = source.clone();
        // Preserve depth and cutouts: per-mesh blending exposes eyes, teeth and
        // clothing underneath a VRM. A cool, muted surface plus the eye-off HUD
        // communicates concealment without changing the model's opacity contract.
        let color = faded.base_color.to_linear();
        let luma = color.red * 0.2126 + color.green * 0.7152 + color.blue * 0.0722;
        faded.base_color = Color::linear_rgba(
            color.red * 0.55 + luma * 0.30,
            color.green * 0.55 + luma * 0.38,
            color.blue * 0.55 + luma * 0.45,
            color.alpha,
        );
        let faded = materials.add(faded);
        commands.entity(entity).insert(ConcealedMaterial {
            original: binding.0.clone(),
            faded: faded.clone(),
        });
        binding.0 = faded;
    }
}

fn mask_image(width: u32, height: u32) -> Image {
    let mut image = Image::new(
        Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        vec![0; (width * height * 4) as usize],
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    image.sampler = ImageSampler::linear();
    image
}
fn setup(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut flat_materials: ResMut<Assets<ColorMaterial>>,
    mode: Res<PlayerVisualMode>,
    layout: Res<MapLayout>,
) {
    let texture = images.add(mask_image(MASK_WIDTH, MASK_HEIGHT));
    let minimap = images.add(mask_image(MAP_SIZE, MAP_SIZE));
    commands.insert_resource(VisionPresentation {
        active: false,
        texture: texture.clone(),
        minimap,
        updates: 0,
        darkest: 0,
        clearest: 0,
        elapsed: UPDATE_SECS,
        identity: None,
        camera_matrix: None,
        minimap_elapsed: UPDATE_SECS,
        minimap_identity: None,
        minimap_bounds: None,
        minimap_projection: MinimapProjection::default(),
    });
    commands.spawn((
        Name::new("Team fog of war"),
        FogOverlay,
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(0.),
            top: Val::Px(0.),
            width: Val::Percent(100.),
            height: Val::Percent(100.),
            display: Display::None,
            ..default()
        },
        // The mask is projected in viewport UVs. Auto preserves the source
        // aspect ratio in Bevy 0.19, leaving bright strips outside the image.
        ImageNode::new(texture).with_mode(NodeImageMode::Stretch),
        GlobalZIndex(-90),
        FocusPolicy::Pass,
        Pickable::IGNORE,
    ));
    commands.spawn((
        HiddenOverheadIcon,
        crate::ui::kit_assets::KitImage::icon(
            crate::ui::kit_assets::Icon::NavEyeOff,
            Color::srgb(0.60, 0.95, 0.76),
        ),
        Node {
            position_type: PositionType::Absolute,
            width: Val::Px(22.0),
            height: Val::Px(22.0),
            display: Display::None,
            ..default()
        },
        GlobalZIndex(12),
        FocusPolicy::Pass,
        Pickable::IGNORE,
        Name::new("HiddenOverheadIcon"),
    ));
    // hud.md `brush-chip`: a badge centred under the target frame, muted
    // while concealed, danger while revealed; `type.caption` semibold.
    commands.spawn((
        Name::new("BrushStatus"),
        BrushStatus,
        Text::new(""),
        crate::ui::theme::styled_text(
            crate::ui::theme::TextStyle::keep_case(crate::ui::tokens::TextRole::Label)
                .sized(crate::ui::tokens::TextRole::Caption.style().size),
        ),
        TextColor(crate::ui::tokens::color::TEXT_SECONDARY),
        TextLayout::no_wrap(),
        Node {
            position_type: PositionType::Absolute,
            padding: UiRect::axes(
                Val::Px(crate::ui::tokens::space::S8),
                Val::Px(crate::ui::tokens::space::S4),
            ),
            border_radius: BorderRadius::all(Val::Px(crate::ui::tokens::radius::PILL)),
            display: Display::None,
            ..default()
        },
        UiTransform::from_translation(Val2::new(Val::Percent(-50.), Val::Px(0.))),
        crate::hud_layout::HudRegion::BrushChip,
        BackgroundColor(crate::ui::tokens::color::SURFACE_3),
        GlobalZIndex(25),
        FocusPolicy::Pass,
        Pickable::IGNORE,
    ));
    if *mode != PlayerVisualMode::Models3d {
        setup_brush_2d(&mut commands, &mut meshes, &mut flat_materials);
        return;
    }
    let tuft = meshes.add(grass_mesh());
    let tints = [
        Color::srgb(0.22, 0.40, 0.22),
        Color::srgb(0.32, 0.49, 0.27),
        Color::srgb(0.43, 0.56, 0.30),
    ];
    let grass = tints.map(|base_color| {
        materials.add(StandardMaterial {
            base_color,
            perceptual_roughness: 1.,
            cull_mode: None,
            double_sided: true,
            ..default()
        })
    });
    let floor = materials.add(StandardMaterial {
        // A single opaque ground patch writes depth consistently; hundreds of
        // animated alpha/shadow layers previously shimmered over the paving.
        base_color: Color::srgb(0.16, 0.29, 0.17),
        alpha_mode: AlphaMode::Opaque,
        unlit: true,
        cull_mode: None,
        ..default()
    });
    let disc = meshes.add(Circle::new(1.));
    for zone in brush_layout() {
        let y = layout.terrain_height_3d(zone.center[0], zone.center[1]);
        commands
            .spawn((
                Name::new(format!("Gameplay brush {}", zone.id)), // i18n-allow
                BrushArt {
                    #[cfg(any(test, feature = "qa"))]
                    id: zone.id,
                    mode: *mode,
                },
                Transform::from_xyz(zone.center[0], y, zone.center[1]),
                Visibility::Visible,
            ))
            .with_children(|parent| {
                parent.spawn((
                    Mesh3d(disc.clone()),
                    MeshMaterial3d(floor.clone()),
                    Transform::from_xyz(0., 0.065, 0.)
                        .with_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2))
                        .with_scale(Vec3::splat(zone.radius)),
                    bevy::light::NotShadowCaster,
                    bevy::light::NotShadowReceiver,
                    Pickable::IGNORE,
                ));
                for i in 0..31 {
                    let phase = i as f32 * 2.39996 + zone.id as f32;
                    let distance = (i as f32 / 30.).sqrt() * (zone.radius - 0.45);
                    let yaw = phase * 1.7;
                    parent.spawn((
                        Mesh3d(tuft.clone()),
                        MeshMaterial3d(grass[i % 3].clone()),
                        Transform::from_xyz(phase.cos() * distance, 0., phase.sin() * distance)
                            .with_rotation(Quat::from_rotation_y(yaw))
                            .with_scale(Vec3::splat(0.85 + (i % 4) as f32 * 0.06)),
                        GrassTuft { phase, yaw },
                        // The footprint supplies the soft contact shade. Thin
                        // crossing blades must not self-shadow or cast noisy
                        // cascaded shadows over a concealed hero.
                        bevy::light::NotShadowCaster,
                        bevy::light::NotShadowReceiver,
                        Pickable::IGNORE,
                    ));
                }
            });
    }
}

fn setup_brush_2d(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<ColorMaterial>,
) {
    let disc = meshes.add(Circle::new(1.));
    let tuft = meshes.add(Triangle2d::new(
        Vec2::new(-0.30, -0.30),
        Vec2::new(0.30, -0.30),
        Vec2::new(0.10, 0.55),
    ));
    let floor = materials.add(Color::srgba(0.12, 0.28, 0.16, 0.72));
    let grass = [
        Color::srgb(0.30, 0.48, 0.25),
        Color::srgb(0.40, 0.58, 0.30),
        Color::srgb(0.52, 0.66, 0.35),
    ]
    .map(|color| materials.add(color));
    for zone in brush_layout() {
        // The circular footprint is the exact shared concealment boundary;
        // every decorative blade remains inside it and below actor sprites.
        commands
            .spawn((
                Name::new(format!("Gameplay brush {}", zone.id)), // i18n-allow
                BrushArt {
                    #[cfg(any(test, feature = "qa"))]
                    id: zone.id,
                    mode: PlayerVisualMode::Sprite2d,
                },
                Transform::from_xyz(
                    zone.center[0],
                    zone.center[1],
                    crate::world2d::layer::LOW_PROP - 1.,
                ),
                Visibility::Visible,
                Pickable::IGNORE,
            ))
            .with_children(|parent| {
                parent.spawn((
                    BrushFootprint2d,
                    Mesh2d(disc.clone()),
                    MeshMaterial2d(floor.clone()),
                    Transform::from_scale(Vec3::new(zone.radius, zone.radius, 1.)),
                    Pickable::IGNORE,
                ));
                for i in 0..19 {
                    let phase = i as f32 * 2.39996 + zone.id as f32;
                    let distance = (i as f32 / 18.).sqrt() * (zone.radius - 0.65);
                    parent.spawn((
                        Mesh2d(tuft.clone()),
                        MeshMaterial2d(grass[i % 3].clone()),
                        Transform::from_xyz(phase.cos() * distance, phase.sin() * distance, 0.1)
                            .with_rotation(Quat::from_rotation_z(phase)),
                        Pickable::IGNORE,
                    ));
                }
            });
    }
}
fn grass_mesh() -> Mesh {
    let mut positions = Vec::new();
    let mut indices = Vec::new();
    for leaf in 0..11 {
        let angle = leaf as f32 * 2.39996;
        let side = Vec3::new(angle.cos(), 0., angle.sin());
        let lean = Vec3::new(-angle.sin(), 0., angle.cos());
        let height = 0.85 + (leaf % 4) as f32 * 0.10;
        let base = positions.len() as u32;
        for p in [
            -side * 0.06,
            side * 0.06,
            Vec3::Y * height * 0.6 + lean * 0.2 - side * 0.10,
            Vec3::Y * height * 0.6 + lean * 0.2 + side * 0.10,
            Vec3::Y * height + lean * 0.48,
        ] {
            positions.push(p.to_array());
        }
        indices.extend([
            base,
            base + 1,
            base + 2,
            base + 1,
            base + 3,
            base + 2,
            base + 2,
            base + 3,
            base + 4,
        ]);
    }
    let count = positions.len();
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0., 1., 0.]; count])
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0., 0.]; count])
    .with_inserted_indices(Indices::U32(indices))
}
fn animate_brush(time: Res<Time>, mut tufts: Query<(&GrassTuft, &mut Transform)>) {
    for (tuft, mut pose) in &mut tufts {
        pose.rotation = Quat::from_rotation_y(tuft.yaw)
            * Quat::from_rotation_z((time.elapsed_secs() * 0.8 + tuft.phase).sin() * 0.025);
    }
}
fn attach_minimap_mask(
    mut commands: Commands,
    art: Res<VisionPresentation>,
    container: Query<Entity, With<crate::minimap::MinimapContainer>>,
    existing: Query<(), With<MinimapFog>>,
) {
    if !existing.is_empty() {
        return;
    }
    let Ok(container) = container.single() else {
        return;
    };
    commands.spawn((
        Name::new("Minimap team fog"),
        MinimapFog,
        ChildOf(container),
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(0.),
            top: Val::Px(0.),
            width: Val::Percent(100.),
            height: Val::Percent(100.),
            ..default()
        },
        ImageNode::new(art.minimap.clone()).with_mode(NodeImageMode::Stretch),
        ZIndex(1),
        FocusPolicy::Pass,
        Pickable::IGNORE,
    ));
}
/// Modal panels own the overlay plane, while the underlying world keeps its
/// authoritative fog and concealed materials unchanged.
fn gameplay_badges_visible(
    context: Option<&crate::input_context::GameplayInputContext>,
    pause: Option<&crate::pause_menu::PauseMenuState>,
) -> bool {
    context.is_none_or(|context| context.gameplay_allowed())
        && pause.is_none_or(|pause| !pause.open)
}
fn sync_visibility(
    game: Option<Res<GameStateSnapshot>>,
    context: Option<Res<crate::input_context::GameplayInputContext>>,
    pause: Option<Res<crate::pause_menu::PauseMenuState>>,
    mode: Res<PlayerVisualMode>,
    mut art: ResMut<VisionPresentation>,
    mut overlay: Query<
        &mut Node,
        (
            Or<(With<FogOverlay>, With<MinimapFog>)>,
            Without<BrushStatus>,
        ),
    >,
    mut status: Query<
        (&mut Text, &mut Node, &mut TextColor, &mut BackgroundColor),
        With<BrushStatus>,
    >,
    mut brush: Query<(&BrushArt, &mut Visibility)>,
) {
    let vision_active = game
        .as_ref()
        .is_some_and(|g| matches!(g.state, GameState::Running) && g.vision.is_some());
    let aram = game
        .as_ref()
        .is_some_and(|g| g.geometry_id == shared::map::ARAM_GEOMETRY_ID);
    art.active = *mode == PlayerVisualMode::Models3d && vision_active;
    for mut node in &mut overlay {
        node.display = if art.active {
            Display::Flex
        } else {
            Display::None
        };
    }
    for (brush, mut visible) in &mut brush {
        *visible = if brush.mode == *mode && !aram {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
    }
    for (mut text, mut node, mut color, mut fill) in &mut status {
        let vision = game.as_ref().and_then(|g| g.vision.as_ref());
        let show = vision_active
            && gameplay_badges_visible(context.as_deref(), pause.as_deref())
            && vision.is_some_and(|v| v.local_brush.is_some());
        node.display = if show { Display::Flex } else { Display::None };
        if let Some(vision) = vision.filter(|_| show) {
            let line = crate::i18n::tr(if vision.local_hidden {
                "hud.brush.concealed"
            } else {
                "hud.brush.revealed"
            });
            if text.0 != line {
                text.0 = line.into();
            }
            let (ink, badge) = if vision.local_hidden {
                (
                    crate::ui::tokens::color::TEXT_SECONDARY,
                    crate::ui::tokens::color::SURFACE_3,
                )
            } else {
                (
                    crate::ui::tokens::color::TEXT_PRIMARY,
                    crate::ui::tokens::color::STATE_DANGER,
                )
            };
            color.0 = ink;
            fill.0 = badge;
        }
    }
    if !art.active {
        art.identity = None;
        art.elapsed = UPDATE_SECS;
        art.minimap_identity = None;
        art.minimap_elapsed = UPDATE_SECS;
    }
}
/// Only presentation feathers the hard authoritative boundary; hidden enemies
/// have already been removed from the recipient snapshot.
fn prepare_fog_sources(
    sources: &[VisionSource],
    include_brush: bool,
) -> Vec<(VisionSource, Option<u16>)> {
    sources
        .iter()
        .take(MAX_RENDER_SOURCES)
        .filter(|source| {
            source.radius.is_finite()
                && source.radius > 0.0
                && source.position.iter().all(|value| value.is_finite())
        })
        .map(|source| {
            (
                *source,
                include_brush.then(|| brush_at(source.position)).flatten(),
            )
        })
        .collect()
}

#[cfg(test)]
fn fog_alpha(sources: &[VisionSource], point: [f32; 2]) -> u8 {
    fog_alpha_with_brush(&prepare_fog_sources(sources, true), point, true)
}

fn fog_alpha_with_brush(
    sources: &[(VisionSource, Option<u16>)],
    point: [f32; 2],
    include_brush: bool,
) -> u8 {
    if !point.iter().all(|x| x.is_finite()) {
        return (DARK_ALPHA * 255.) as u8;
    }
    let brush = include_brush.then(|| brush_at(point)).flatten();
    let mut light = 0.0_f32;
    for (source, source_brush) in sources {
        let distance = (point[0] - source.position[0]).hypot(point[1] - source.position[1]);
        let t = ((source.radius + 1.5 - distance) / 3.).clamp(0., 1.);
        let mut strength = t * t * (3. - 2. * t);
        if brush.is_some() && *source_brush != brush {
            strength *= 0.35;
        }
        light = light.max(strength);
        if light >= 1. {
            break;
        }
    }
    ((1. - light) * DARK_ALPHA * 255.).round() as u8
}
fn ground_point(view_from_clip: Mat4, world_from_view: Mat4, uv: Vec2) -> Option<[f32; 2]> {
    let ndc = Vec2::new(uv.x * 2. - 1., 1. - uv.y * 2.);
    let near = view_from_clip.project_point3(ndc.extend(1.));
    let far = view_from_clip.project_point3(ndc.extend(f32::EPSILON));
    let origin = world_from_view.transform_point3(near);
    let direction = world_from_view.transform_vector3(far - near);
    if !origin.is_finite() || !direction.is_finite() || direction.y.abs() < 0.0001 {
        return None;
    }
    let t = -origin.y / direction.y;
    (t >= 0.).then(|| (origin + direction * t).xz().to_array())
}
fn update_world_mask(
    time: Res<Time>,
    game: Option<Res<GameStateSnapshot>>,
    mut art: ResMut<VisionPresentation>,
    cameras: Query<(&Camera, &GlobalTransform), With<MainCamera>>,
    mut images: ResMut<Assets<Image>>,
) {
    if !art.active {
        return;
    }
    let Some(game) = game else {
        return;
    };
    let Some(vision) = game.vision.as_ref() else {
        return;
    };
    art.elapsed += time.delta_secs();
    let identity = (game.meta.server_epoch, game.meta.match_id);
    let Ok((camera, pose)) = cameras.single() else {
        return;
    };
    if camera.logical_viewport_size().is_none() {
        return;
    }
    let view = camera.clip_from_view().inverse();
    let world = pose.to_matrix();
    if !view.is_finite() || !world.is_finite() {
        return;
    }
    let camera_matrix = world * view;
    if art.elapsed < UPDATE_SECS
        && art.identity == Some(identity)
        && art.camera_matrix == Some(camera_matrix)
    {
        return;
    }
    art.camera_matrix = Some(camera_matrix);
    art.elapsed = 0.;
    art.identity = Some(identity);
    let sources = prepare_fog_sources(&vision.sources, false);
    let mut darkest = 0;
    let mut clearest = 255;
    if let Some(mut image) = images.get_mut(&art.texture)
        && let Some(data) = image.data.as_mut()
    {
        for y in 0..MASK_HEIGHT {
            for x in 0..MASK_WIDTH {
                let uv = Vec2::new(
                    (x as f32 + 0.5) / MASK_WIDTH as f32,
                    (y as f32 + 0.5) / MASK_HEIGHT as f32,
                );
                let alpha = ground_point(view, world, uv).map_or((DARK_ALPHA * 255.) as u8, |p| {
                    fog_alpha_with_brush(&sources, p, false)
                });
                let i = ((y * MASK_WIDTH + x) * 4) as usize;
                data[i..i + 4].copy_from_slice(&[8, 18, 24, alpha]);
                darkest = darkest.max(alpha);
                clearest = clearest.min(alpha);
            }
        }
    }
    art.darkest = darkest;
    art.clearest = clearest;
    art.updates += 1;
}

fn update_minimap_mask(
    time: Res<Time>,
    game: Option<Res<GameStateSnapshot>>,
    mut art: ResMut<VisionPresentation>,
    layout: Res<MapLayout>,
    projection: Option<Res<MinimapProjection>>,
    mut images: ResMut<Assets<Image>>,
) {
    if !art.active {
        return;
    }
    let Some(game) = game else { return };
    let Some(vision) = game.vision.as_ref() else {
        return;
    };
    art.minimap_elapsed += time.delta_secs();
    let identity = (game.meta.server_epoch, game.meta.match_id);
    let bounds = (layout.min, layout.max);
    let projection = projection.as_deref().copied().unwrap_or_default();
    if art.minimap_elapsed < UPDATE_SECS
        && art.minimap_identity == Some(identity)
        && art.minimap_bounds == Some(bounds)
        && art.minimap_projection == projection
    {
        return;
    }
    let Some(mut image) = images.get_mut(&art.minimap) else {
        return;
    };
    let Some(data) = image.data.as_mut() else {
        return;
    };
    let include_brush = !layout.is_aram();
    let sources = prepare_fog_sources(&vision.sources, include_brush);
    for y in 0..MAP_SIZE {
        for x in 0..MAP_SIZE {
            let uv = Vec2::new(
                (x as f32 + 0.5) / MAP_SIZE as f32,
                (y as f32 + 0.5) / MAP_SIZE as f32,
            );
            let p = projection.world_xz(*layout, uv);
            let i = ((y * MAP_SIZE + x) * 4) as usize;
            data[i..i + 4].copy_from_slice(&[
                4,
                10,
                16,
                fog_alpha_with_brush(&sources, p.to_array(), include_brush),
            ]);
        }
    }
    art.minimap_elapsed = 0.;
    art.minimap_identity = Some(identity);
    art.minimap_bounds = Some(bounds);
    art.minimap_projection = projection;
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn world_fog_does_not_project_brush_shapes_over_tree_canopies() {
        let brush = brush_layout()[0];
        let source = VisionSource {
            position: [brush.center[0] + brush.radius + 0.2, brush.center[1]],
            radius: 40.0,
        };
        assert!(fog_alpha(&[source], brush.center) > 0);
        assert_eq!(
            fog_alpha_with_brush(&prepare_fog_sources(&[source], false), brush.center, false),
            0
        );
    }

    #[test]
    fn concealment_is_local_restores_bindings_and_handles_late_weapon_meshes() {
        let mut app = App::new();
        app.init_resource::<Assets<StandardMaterial>>()
            .insert_resource(PlayerVisualMode::Models3d)
            .insert_resource(GameStateSnapshot {
                state: GameState::Running,
                vision: Some(shared::vision::TeamVision {
                    local_hidden: true,
                    local_brush: Some(1),
                    ..default()
                }),
                ..default()
            })
            .add_systems(Update, sync_concealed_materials);
        let source = app
            .world_mut()
            .resource_mut::<Assets<StandardMaterial>>()
            .add(StandardMaterial {
                base_color: Color::srgba(0.3, 0.5, 0.8, 0.8),
                alpha_mode: AlphaMode::Mask(0.3),
                ..default()
            });
        let root = app.world_mut().spawn(crate::player::Player).id();
        let joint = app.world_mut().spawn(ChildOf(root)).id();
        let body = app
            .world_mut()
            .spawn((MeshMaterial3d(source.clone()), ChildOf(joint)))
            .id();
        let other = app.world_mut().spawn(MeshMaterial3d(source.clone())).id();
        app.update();
        let faded = app
            .world()
            .get::<MeshMaterial3d<StandardMaterial>>(body)
            .unwrap()
            .0
            .clone();
        assert_ne!(faded, source);
        assert_eq!(
            app.world()
                .get::<MeshMaterial3d<StandardMaterial>>(other)
                .unwrap()
                .0,
            source
        );
        let materials = app.world().resource::<Assets<StandardMaterial>>();
        assert_eq!(
            materials.get(&source).unwrap().alpha_mode,
            AlphaMode::Mask(0.3)
        );
        assert_eq!(materials.get(&source).unwrap().base_color.alpha(), 0.8);
        assert_eq!(
            materials.get(&faded).unwrap().alpha_mode,
            AlphaMode::Mask(0.3)
        );
        assert!((materials.get(&faded).unwrap().base_color.alpha() - 0.8).abs() < 0.001);
        let weapon = app
            .world_mut()
            .spawn((MeshMaterial3d(source.clone()), ChildOf(joint)))
            .id();
        app.update();
        assert_eq!(
            app.world()
                .get::<MeshMaterial3d<StandardMaterial>>(body)
                .unwrap()
                .0,
            faded
        );
        assert_ne!(
            app.world()
                .get::<MeshMaterial3d<StandardMaterial>>(weapon)
                .unwrap()
                .0,
            source
        );
        // Being in grass is insufficient when the server reports revealed.
        app.world_mut()
            .resource_mut::<GameStateSnapshot>()
            .vision
            .as_mut()
            .unwrap()
            .local_hidden = false;
        app.update();
        for entity in [body, weapon] {
            assert_eq!(
                app.world()
                    .get::<MeshMaterial3d<StandardMaterial>>(entity)
                    .unwrap()
                    .0,
                source
            );
            assert!(app.world().get::<ConcealedMaterial>(entity).is_none());
        }
        app.world_mut()
            .resource_mut::<GameStateSnapshot>()
            .vision
            .as_mut()
            .unwrap()
            .local_hidden = true;
        app.update();
        // Replacing equipment while hidden uses the new source and restores it.
        let replacement = app
            .world_mut()
            .resource_mut::<Assets<StandardMaterial>>()
            .add(StandardMaterial::default());
        app.world_mut()
            .entity_mut(weapon)
            .insert(MeshMaterial3d(replacement.clone()));
        app.update();
        assert_eq!(
            app.world()
                .get::<ConcealedMaterial>(weapon)
                .unwrap()
                .original,
            replacement
        );
        app.world_mut().resource_mut::<GameStateSnapshot>().vision = None;
        app.update();
        assert_eq!(
            app.world()
                .get::<MeshMaterial3d<StandardMaterial>>(weapon)
                .unwrap()
                .0,
            replacement
        );
        assert_eq!(
            app.world()
                .get::<MeshMaterial3d<StandardMaterial>>(body)
                .unwrap()
                .0,
            source
        );
    }

    #[test]
    fn feathered_fog_tracks_radial_sight_and_brush_without_invalid_pixels() {
        let brush = brush_layout()[0];
        let outside = [brush.center[0] + brush.radius + 2., brush.center[1]];
        let source = VisionSource {
            position: outside,
            radius: 32.,
        };
        assert!(fog_alpha(std::slice::from_ref(&source), brush.center) > 80);
        assert_eq!(fog_alpha(&[source], outside), 0);
        let inside = VisionSource {
            position: brush.center,
            radius: 32.,
        };
        assert_eq!(fog_alpha(&[inside], brush.center), 0);
        assert!(fog_alpha(&[], outside) > 150);
        assert!(fog_alpha(&[], [f32::NAN, 0.]) > 150);
        let source = VisionSource {
            position: [0., 0.],
            radius: 32.,
        };
        let alphas: Vec<_> = (30..=35)
            .map(|x| fog_alpha(std::slice::from_ref(&source), [x as f32, 0.]))
            .collect();
        assert!(alphas.windows(2).all(|p| p[0] <= p[1]));
    }
    #[test]
    fn minimap_fog_refreshes_on_rotation_without_waiting_for_the_next_update() {
        use bevy::camera::{ComputedCameraValues, RenderTargetInfo};

        let mut app = App::new();
        app.init_resource::<Time>()
            .init_resource::<Assets<Image>>()
            .init_resource::<MapLayout>()
            .insert_resource(GameStateSnapshot {
                state: GameState::Running,
                vision: Some(shared::vision::TeamVision {
                    sources: vec![VisionSource {
                        position: [0.0, 0.0],
                        radius: 32.0,
                    }],
                    ..default()
                }),
                ..default()
            })
            .add_systems(Update, (update_world_mask, update_minimap_mask));
        let world = app.world_mut();
        let layout = *world.resource::<MapLayout>();
        let mid = (MAP_SIZE as f32 * 0.5 + 0.5) / MAP_SIZE as f32;
        world
            .resource_mut::<GameStateSnapshot>()
            .vision
            .as_mut()
            .unwrap()
            .sources[0]
            .position = (layout.min + Vec2::new(1.0 - mid, mid) * layout.size()).to_array();
        let mut images = world.resource_mut::<Assets<Image>>();
        let texture = images.add(mask_image(MASK_WIDTH, MASK_HEIGHT));
        let minimap = images.add(mask_image(MAP_SIZE, MAP_SIZE));
        world.insert_resource(VisionPresentation {
            active: true,
            texture,
            minimap: minimap.clone(),
            updates: 0,
            darkest: 0,
            clearest: 0,
            elapsed: UPDATE_SECS,
            identity: None,
            camera_matrix: None,
            minimap_elapsed: UPDATE_SECS,
            minimap_identity: None,
            minimap_bounds: None,
            minimap_projection: MinimapProjection::default(),
        });
        let camera = world
            .spawn((
                MainCamera,
                Camera {
                    computed: ComputedCameraValues {
                        clip_from_view: Mat4::perspective_infinite_reverse_rh(0.8, 1.6, 0.1),
                        target_info: Some(RenderTargetInfo {
                            physical_size: UVec2::new(852, 393),
                            scale_factor: 1.0,
                        }),
                        ..default()
                    },
                    ..default()
                },
                GlobalTransform::from(
                    Transform::from_xyz(0.0, 30.0, 30.0).looking_at(Vec3::ZERO, Vec3::Y),
                ),
            ))
            .id();

        app.update();
        let pixel = ((MAP_SIZE / 2 * MAP_SIZE + MAP_SIZE / 2) * 4 + 3) as usize;
        let alpha = |app: &App, pixel: usize| {
            app.world()
                .resource::<Assets<Image>>()
                .get(&minimap)
                .unwrap()
                .data
                .as_ref()
                .unwrap()[pixel]
        };
        assert_eq!(alpha(&app, pixel), 0);
        app.world_mut()
            .resource_mut::<GameStateSnapshot>()
            .vision
            .as_mut()
            .unwrap()
            .sources
            .clear();
        app.world_mut()
            .entity_mut(camera)
            .insert(GlobalTransform::from(
                Transform::from_xyz(10.0, 30.0, 30.0).looking_at(Vec3::ZERO, Vec3::Y),
            ));
        let original_alpha = alpha(&app, pixel);
        app.update();
        assert_eq!(app.world().resource::<VisionPresentation>().updates, 2);
        assert_eq!(alpha(&app, pixel), original_alpha);

        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(std::time::Duration::from_millis(80));
        app.update();
        assert!(alpha(&app, pixel) > 150);

        let layout = MapLayout::aram();
        let camera = GlobalTransform::from(
            Transform::from_xyz(-31.0, 33.0, 25.0).looking_at(Vec3::ZERO, Vec3::Y),
        );
        let projection = MinimapProjection::from_camera(&camera);
        let (x, y) = (MAP_SIZE * 3 / 4, MAP_SIZE * 3 / 10);
        let uv = (Vec2::new(x as f32, y as f32) + Vec2::splat(0.5)) / MAP_SIZE as f32;
        let pixel = ((y * MAP_SIZE + x) * 4 + 3) as usize;
        app.insert_resource(layout)
            .world_mut()
            .resource_mut::<GameStateSnapshot>()
            .vision
            .as_mut()
            .unwrap()
            .sources
            .push(VisionSource {
                position: projection.world_xz(layout, uv).to_array(),
                radius: 4.0,
            });
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(std::time::Duration::ZERO);
        app.update();
        assert!(alpha(&app, pixel) > 150);

        // The pixel follows the same sight source immediately as the minimap
        // rotates, even without a new snapshot or a periodic refresh.
        app.insert_resource(projection);
        app.update();
        assert_eq!(alpha(&app, pixel), 0);
    }
    #[test]
    fn projected_ground_roundtrip_matches_camera_ray_and_orbit() {
        let projection = Mat4::perspective_infinite_reverse_rh(0.8, 1.6, 0.1);
        for eye in [Vec3::new(0., 40., 40.), Vec3::new(40., 50., 0.)] {
            let camera = Transform::from_translation(eye)
                .looking_at(Vec3::ZERO, Vec3::Y)
                .to_matrix();
            let p = ground_point(projection.inverse(), camera, Vec2::splat(0.5)).unwrap();
            assert!(Vec2::from_array(p).length() < 0.001);
        }
    }
    #[test]
    fn sprite_brush_uses_shared_footprints_and_stays_bounded_across_match_reset() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<Assets<Image>>()
            .init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StandardMaterial>>()
            .init_resource::<Assets<ColorMaterial>>()
            .init_resource::<MapLayout>()
            .insert_resource(PlayerVisualMode::Sprite2d)
            .init_resource::<GameStateSnapshot>()
            .add_plugins(TeamVisionPlugin);
        app.update();
        let count = app.world().entities().count_spawned();
        let roots: Vec<_> = app
            .world_mut()
            .query::<(Entity, &BrushArt, &Transform, &Visibility)>()
            .iter(app.world())
            .map(|(entity, art, transform, visibility)| (entity, art.id, *transform, *visibility))
            .collect();
        assert_eq!(roots.len(), brush_layout().len());
        for (entity, id, transform, visibility) in roots {
            let zone = brush_layout().iter().find(|zone| zone.id == id).unwrap();
            assert_eq!(transform.translation.xy(), Vec2::from_array(zone.center));
            assert!(transform.translation.z < crate::world2d::layer::ACTOR);
            assert_eq!(visibility, Visibility::Visible);
            let children = app.world().get::<Children>(entity).unwrap();
            assert_eq!(children.len(), 20);
            let footprint = children
                .iter()
                .find(|child| app.world().get::<BrushFootprint2d>(*child).is_some())
                .unwrap();
            let footprint = app.world().get::<Transform>(footprint).unwrap();
            assert_eq!(footprint.scale, Vec3::new(zone.radius, zone.radius, 1.));
            for child in children.iter() {
                assert!(app.world().get::<Mesh2d>(child).is_some());
                assert_eq!(
                    *app.world().get::<Pickable>(child).unwrap(),
                    Pickable::IGNORE
                );
            }
        }
        assert_eq!(app.world().resource::<Assets<Mesh>>().len(), 2);
        assert_eq!(app.world().resource::<Assets<ColorMaterial>>().len(), 4);
        for state in [GameState::Running, GameState::Lobby, GameState::Running] {
            let mut game = app.world_mut().resource_mut::<GameStateSnapshot>();
            game.state = state.clone();
            game.vision = Some(shared::vision::TeamVision {
                sources: vec![],
                local_brush: Some(11),
                local_hidden: true,
            });
            app.update();
            let node = app
                .world_mut()
                .query_filtered::<&Node, With<BrushStatus>>()
                .single(app.world())
                .unwrap();
            assert_eq!(
                node.display,
                if matches!(state, GameState::Running) {
                    Display::Flex
                } else {
                    Display::None
                }
            );
            assert!(
                !app.world().resource::<VisionPresentation>().active,
                "3D fog is unchanged in sprite mode"
            );
            assert_eq!(app.world().entities().count_spawned(), count);
        }
    }
    #[test]
    fn brush_and_fog_assets_are_fixed_noninteractive_and_reset_in_lobby() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<Assets<Image>>()
            .init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StandardMaterial>>()
            .init_resource::<Assets<ColorMaterial>>()
            .init_resource::<MapLayout>()
            .insert_resource(PlayerVisualMode::Models3d)
            .init_resource::<GameStateSnapshot>()
            .init_resource::<crate::pause_menu::PauseMenuState>()
            .init_resource::<crate::input_context::GameplayInputContext>()
            .add_plugins(TeamVisionPlugin);
        app.update();
        let count = app.world().entities().count_spawned();
        let images = app.world().resource::<Assets<Image>>().len();
        let fog_image = app
            .world_mut()
            .query_filtered::<&ImageNode, With<FogOverlay>>()
            .single(app.world())
            .unwrap();
        assert_eq!(
            fog_image.image_mode,
            NodeImageMode::Stretch,
            "screen-space mask UVs must fill every viewport aspect ratio"
        );
        assert_eq!(images, 2);
        assert_eq!(
            app.world_mut()
                .query::<&GrassTuft>()
                .iter(app.world())
                .count(),
            brush_layout().len() * 31
        );
        assert_eq!(
            app.world_mut()
                .query_filtered::<Entity, (
                    With<GrassTuft>,
                    With<bevy::light::NotShadowCaster>,
                    With<bevy::light::NotShadowReceiver>,
                )>()
                .iter(app.world())
                .count(),
            brush_layout().len() * 31,
            "thin animated brush blades never enter cascaded shadow maps"
        );
        let mut game = app.world_mut().resource_mut::<GameStateSnapshot>();
        game.state = GameState::Running;
        game.vision = Some(shared::vision::TeamVision {
            sources: vec![],
            local_brush: Some(1),
            local_hidden: true,
        });
        for _ in 0..30 {
            app.update();
        }
        assert!(app.world().resource::<VisionPresentation>().active);
        let (text, node) = app
            .world_mut()
            .query_filtered::<(&Text, &Node), With<BrushStatus>>()
            .single(app.world())
            .unwrap();
        assert_eq!(text.0, "BRUSH · CONCEALED");
        assert_eq!(node.display, Display::Flex);
        let pick = app
            .world_mut()
            .query_filtered::<&Pickable, With<FogOverlay>>()
            .single(app.world())
            .unwrap();
        assert_eq!(*pick, Pickable::IGNORE);
        let minimap = app
            .world_mut()
            .spawn((Node::default(), crate::minimap::MinimapContainer))
            .id();
        app.update();
        let (image, parent) = app
            .world_mut()
            .query_filtered::<(&ImageNode, &ChildOf), With<MinimapFog>>()
            .single(app.world())
            .unwrap();
        assert_eq!(parent.parent(), minimap);
        assert_eq!(image.image_mode, NodeImageMode::Stretch);
        app.world_mut().entity_mut(minimap).despawn();
        app.insert_resource(crate::pause_menu::PauseMenuState {
            open: true,
            in_settings: true,
        });
        app.update();
        let status_display = |app: &mut App| {
            app.world_mut()
                .query_filtered::<&Node, With<BrushStatus>>()
                .single(app.world())
                .unwrap()
                .display
        };
        assert_eq!(status_display(&mut app), Display::None);
        assert!(
            app.world().resource::<VisionPresentation>().active,
            "settings hide badges, not world fog"
        );
        app.world_mut()
            .resource_mut::<crate::pause_menu::PauseMenuState>()
            .open = false;
        app.insert_resource(crate::input_context::GameplayInputContext {
            modal_open: true,
            ..default()
        });
        app.update();
        assert_eq!(status_display(&mut app), Display::None);
        assert!(app.world().resource::<VisionPresentation>().active);
        app.world_mut()
            .resource_mut::<crate::input_context::GameplayInputContext>()
            .modal_open = false;
        app.update();
        assert_eq!(
            status_display(&mut app),
            Display::Flex,
            "closing the modal restores the brush badge"
        );
        app.world_mut().resource_mut::<GameStateSnapshot>().state = GameState::Lobby;
        app.update();
        assert!(!app.world().resource::<VisionPresentation>().active);
        assert_eq!(app.world().entities().count_spawned(), count);
        assert_eq!(app.world().resource::<Assets<Image>>().len(), images);
    }
}
