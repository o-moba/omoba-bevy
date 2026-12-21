//! Camera-only tour and revocable, presentation-only map overrides.
//! No match commands or account data cross the browser bridge.
use super::*;
use bevy::{
    asset::io::{
        AssetSourceBuilder,
        memory::{Dir, MemoryAssetReader},
    },
    gltf::GltfExtras,
    world_serialization::{WorldAssetRoot, WorldInstance},
};
use shared::map_creator::{self, GROUPS};
use std::{cell::RefCell, path::Path};

#[path = "../../client/src/map_visuals/bounds.rs"]
mod bounds;
#[allow(dead_code)]
#[path = "../../passport/src/sponsorship/model.rs"]
mod model;

#[derive(Default)]
struct Bridge {
    view: Option<(Vec3, f32, Vec3)>,
    projection: Mat4,
    buffer: Vec<u8>,
    changes: HashMap<usize, Option<(Vec<u8>, model::ModelGeometry)>>,
    displayed: Vec<Vec<u32>>,
}
thread_local! { static BRIDGE: RefCell<Bridge> = RefCell::default(); }

pub fn active() -> bool {
    BRIDGE.with_borrow(|b| b.view.is_some())
}
pub fn view() -> (Vec3, f32, Vec3) {
    BRIDGE.with_borrow(|b| b.view.unwrap())
}

#[unsafe(no_mangle)]
pub extern "C" fn omoba_map_camera(x: f32, z: f32, zoom: f32, mx: f32, mz: f32) {
    if [x, z, zoom, mx, mz].into_iter().all(f32::is_finite) {
        BRIDGE.with_borrow_mut(|b| {
            b.view = Some((
                Vec3::new(x.clamp(-87., 87.), 0., z.clamp(-87., 87.)),
                zoom.clamp(0.35, 2.5),
                Vec3::new(mx, 0., mz),
            ))
        });
    }
}

fn projection(camera: Single<(&Camera, &GlobalTransform), With<Camera3d>>) {
    if active() {
        BRIDGE.with_borrow_mut(|b| {
            b.projection = camera.0.clip_from_view() * camera.1.to_matrix().inverse()
        });
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn omoba_map_project(x: f32, y: f32, z: f32, axis: u32) -> f32 {
    BRIDGE.with_borrow(|b| {
        let p = b.projection * Vec4::new(x, y, z, 1.);
        if p.w <= 0. {
            return -10.;
        }
        if axis == 0 {
            0.5 + 0.5 * p.x / p.w
        } else {
            0.5 - 0.5 * p.y / p.w
        }
    })
}

fn key(index: usize) -> Option<&'static str> {
    let fixed = map_creator::targets();
    if index < fixed.len() {
        Some(&fixed[index].requirement_id)
    } else {
        GROUPS.get(index - fixed.len()).map(|g| g.requirement_id)
    }
}

// Match the portal snapshot to the compiled target order before accepting any overrides.
#[unsafe(no_mangle)]
pub extern "C" fn omoba_map_key(index: usize) -> u32 {
    key(index).map_or(0, fingerprint)
}

fn fingerprint(id: &str) -> u32 {
    id.bytes().fold(2166136261u32, |hash, b| {
        (hash ^ u32::from(b)).wrapping_mul(16777619)
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn omoba_map_buffer(bytes: usize) -> *mut u8 {
    if !(28..=model::MAX_BYTES).contains(&bytes) {
        return std::ptr::null_mut();
    }
    BRIDGE.with_borrow_mut(|b| {
        b.buffer.resize(bytes, 0);
        b.buffer.as_mut_ptr()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn omoba_map_apply(index: usize, enable: bool) -> bool {
    let Some(id) = key(index) else {
        return false;
    };
    BRIDGE.with_borrow_mut(|b| {
        let change = if enable {
            let bytes = std::mem::take(&mut b.buffer);
            let Ok((_, geo)) = model::inspect(&bytes) else {
                return false;
            };
            if let Some(group) = map_creator::group(id)
                && (geo.triangles > group.max_triangles()
                    || geo.vertices > group.max_triangles() * 3
                    || geo.primitives > 12
                    || geo.nodes > 24)
            {
                return false;
            }
            Some((bytes, geo))
        } else {
            None
        };
        b.changes.insert(index, change);
        true
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn omoba_map_instances(index: usize) -> u32 {
    BRIDGE.with_borrow(|b| b.displayed.get(index).map_or(0, |items| items.len() as u32))
}

#[unsafe(no_mangle)]
pub extern "C" fn omoba_map_visible(index: usize, instance: u32) -> bool {
    BRIDGE.with_borrow(|b| {
        b.displayed
            .get(index)
            .is_some_and(|items| items.contains(&instance))
    })
}

#[derive(Component)]
pub struct Scenery(pub &'static str);
#[derive(Component)]
struct Replacement;

#[derive(Clone, Copy)]
struct Candidate {
    entity: Entity,
    serial: u64,
    bounds: bounds::MeshBounds,
    ready: Option<bool>,
}
#[derive(Component)]
pub struct Site {
    index: usize,
    instance: u32,
    solid: bool,
    replacement: Option<Candidate>,
    originals: Vec<(Entity, Visibility)>,
}
impl Site {
    pub fn new(id: &str) -> Self {
        let index = (0..64)
            .find(|&i| key(i) == Some(id))
            .expect("known map site");
        Self {
            index,
            instance: map_creator::targets()
                .get(index)
                .map_or(0, |t| fingerprint(&t.instance_key)),
            solid: index != 0,
            replacement: None,
            originals: Vec::new(),
        }
    }
}

struct Loaded {
    handle: Handle<WorldAsset>,
    geometry: model::ModelGeometry,
    serial: u64,
    path: String,
}
#[derive(Resource, Default)]
struct Library {
    dir: Dir,
    serial: u64,
    models: HashMap<usize, Loaded>,
}

pub fn install(app: &mut App) {
    let library = Library::default();
    let root = library.dir.clone();
    app.register_asset_source(
        "reviewed",
        AssetSourceBuilder::new(move || Box::new(MemoryAssetReader { root: root.clone() })),
    )
    .insert_resource(library)
    .add_systems(
        Update,
        (receive, identify, reconcile).chain().after(arena::render),
    )
    .add_systems(
        PostUpdate,
        projection.after(bevy::transform::TransformSystems::Propagate),
    );
}

fn receive(mut library: ResMut<Library>, assets: Res<AssetServer>) {
    let pending = BRIDGE.with_borrow_mut(|b| std::mem::take(&mut b.changes));
    for (index, change) in pending {
        if let Some(previous) = library.models.remove(&index) {
            library.dir.remove_asset(Path::new(&previous.path));
        }
        if let Some((bytes, geometry)) = change {
            library.serial += 1;
            let serial = library.serial;
            let path = format!("{serial}.glb");
            library.dir.insert_asset(Path::new(&path), bytes);
            let handle = assets.load(format!("reviewed://{path}#Scene0"));
            library.models.insert(
                index,
                Loaded {
                    handle,
                    geometry,
                    serial,
                    path,
                },
            );
        }
    }
}

fn identify(
    mut commands: Commands,
    props: Query<(Entity, &Name, &GltfExtras), Added<GltfExtras>>,
    parents: Query<&ChildOf>,
    scenes: Query<&Scenery>,
    other: Query<(), Or<(With<Site>, With<Replacement>)>>,
) {
    if props.is_empty() {
        return;
    }
    let solid: std::collections::HashSet<_> = shared::navigation::world_navigation()
        .obstacles()
        .iter()
        .map(|o| o.id.as_str())
        .collect();
    for (entity, name, extras) in &props {
        let Some(scene) = parents
            .iter_ancestors(entity)
            .take(32)
            .take_while(|p| !other.contains(*p))
            .find_map(|p| scenes.get(p).ok())
        else {
            continue;
        };
        let instance = format!("{}.glb:{}", scene.0, name.as_str());
        if instance == map_creator::CALYX_INSTANCE {
            commands
                .entity(entity)
                .insert(Site::new(&map_creator::targets()[0].requirement_id));
        } else if let Ok(data) = serde_json::from_str::<serde_json::Value>(&extras.value)
            && let Some(asset) = data["asset_id"].as_str()
            && let Some(group) = GROUPS.iter().find(|g| g.matches(&instance, asset))
        {
            let mut site = Site::new(group.requirement_id);
            site.instance = fingerprint(&instance);
            site.solid = solid.contains(instance.as_str());
            commands.entity(entity).insert(site);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn reconcile(
    mut commands: Commands,
    library: Res<Library>,
    assets: Res<AssetServer>,
    mut sites: Query<(Entity, &mut Site)>,
    children: Query<&Children>,
    nodes: Query<(&Transform, Option<&ChildOf>)>,
    drawables: Query<&Mesh3d>,
    meshes: Res<Assets<Mesh>>,
    visibility: Query<&Visibility>,
    instances: Query<&WorldInstance>,
    spawner: Res<WorldInstanceSpawner>,
) {
    if library.models.is_empty() && !library.is_changed() {
        return;
    }
    let mut shown = BRIDGE.with_borrow_mut(|b| std::mem::take(&mut b.displayed));
    shown.resize_with(64, Vec::new);
    shown.iter_mut().for_each(Vec::clear);
    for (root, mut site) in &mut sites {
        let next = library.models.get(&site.index);
        if let Some(candidate) = site.replacement {
            let entity = candidate.entity;
            if next.is_none_or(|m| m.serial != candidate.serial) {
                commands.entity(entity).despawn();
                for (e, v) in site.originals.drain(..) {
                    commands.entity(e).try_insert(v);
                }
                site.replacement = None;
                continue;
            }
            if let Some(visible) = candidate.ready {
                if visible {
                    shown[site.index].push(site.instance);
                }
                continue;
            }
            // Keep the original visible until the loaded scene contains compatible meshes.
            if !instances
                .get(entity)
                .is_ok_and(|id| spawner.instance_is_ready(**id))
            {
                continue;
            }
            let ready = bounds::drawable_bounds(entity, &children, &nodes, &drawables, &meshes)
                .zip(nodes.get(entity).ok())
                .is_some_and(|(mut actual, (fit, _))| {
                    actual.min = actual.min * fit.scale + fit.translation;
                    actual.max = actual.max * fit.scale + fit.translation;
                    if site.solid {
                        candidate.bounds.collision_compatible(actual)
                    } else {
                        (actual.max - actual.min).max_element() <= 16.
                    }
                });
            site.replacement = Some(Candidate {
                ready: Some(ready),
                ..candidate
            });
            if ready {
                for &(e, _) in &site.originals {
                    commands.entity(e).try_insert(Visibility::Hidden);
                }
                commands.entity(entity).insert(Visibility::Inherited);
                shown[site.index].push(site.instance);
            }
            continue;
        }
        let Some(next) = next else {
            continue;
        };
        if !assets.is_loaded_with_dependencies(next.handle.id()) {
            continue;
        }
        let Some(original) = bounds::drawable_bounds(root, &children, &nodes, &drawables, &meshes)
        else {
            continue;
        };
        let min = Vec3::from_array(next.geometry.min);
        let max = Vec3::from_array(next.geometry.max);
        let transform = if site.index >= map_creator::targets().len() {
            let Some(fit) = original.fit_group(min, max) else {
                continue;
            };
            fit
        } else {
            if site.index != 0
                && !original.collision_compatible(bounds::MeshBounds {
                    min,
                    max,
                    meshes: 1,
                })
            {
                continue;
            }
            Transform::IDENTITY
        };
        let Ok(current) = children.get(root) else {
            continue;
        };
        for e in current.iter() {
            if let Ok(&v) = visibility.get(e) {
                site.originals.push((e, v));
            }
        }
        let displayed = commands
            .spawn((
                WorldAssetRoot(next.handle.clone()),
                ChildOf(root),
                transform,
                Replacement,
                Visibility::Hidden,
            ))
            .id();
        site.replacement = Some(Candidate {
            entity: displayed,
            serial: next.serial,
            bounds: original,
            ready: None,
        });
    }
    BRIDGE.with_borrow_mut(|b| b.displayed = shown);
}
