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
    choices: HashMap<(usize, u32), usize>,
    reset_draft: bool,
    draft_targets: HashMap<usize, usize>,
    presets: HashMap<usize, usize>,
    wings: [u32; shared::forest_pickups::FOREST_PICKUP_COUNT],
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
    if index == map_creator::targets().len() + GROUPS.len() {
        fingerprint("verdant.forest.butterfly")
    } else {
        key(index).map_or(0, fingerprint)
    }
}

fn fingerprint(id: &str) -> u32 {
    id.bytes().fold(2166136261u32, |hash, b| {
        (hash ^ u32::from(b)).wrapping_mul(16777619)
    })
}

// Swap complete editor snapshots between frames, including an empty snapshot.
// Keep shared slots and the camera alive while retiring private models.
#[unsafe(no_mangle)]
pub extern "C" fn omoba_map_reset_draft() {
    if !active() {
        return;
    }
    BRIDGE.with_borrow_mut(|b| {
        b.reset_draft = true;
        b.changes.retain(|&slot, _| slot < 64);
        b.displayed.truncate(64);
        b.choices.clear();
        b.presets.clear();
        b.draft_targets.clear();
        b.wings.fill(0);
    });
}

// Preview assignments only exist for the lifetime of this private tour.
// Slot 0..64 is reserved for the shared map. Instance 0 represents a whole group.
#[unsafe(no_mangle)]
pub extern "C" fn omoba_map_choice(
    index: usize,
    instance: u32,
    slot: usize,
    preset: usize,
) -> bool {
    if !active() || key(index).is_none() || !(64..1100).contains(&slot) {
        return false;
    }
    if preset != 0 {
        let base = map_creator::targets().len();
        let (Some(from), Some(to)) = (
            index.checked_sub(base).and_then(|i| GROUPS.get(i)),
            preset.checked_sub(base).and_then(|i| GROUPS.get(i)),
        ) else {
            return false;
        };
        if std::mem::discriminant(&from.kind) != std::mem::discriminant(&to.kind) {
            return false;
        }
    }
    BRIDGE.with_borrow_mut(|b| {
        b.choices.insert((index, instance), slot);
        b.draft_targets.insert(slot, index);
        if preset != 0 {
            b.presets.insert(slot, preset);
        }
    });
    true
}

#[unsafe(no_mangle)]
pub extern "C" fn omoba_map_wings(point: usize, style: u32) {
    BRIDGE.with_borrow_mut(|b| {
        if let Some(value) = b.wings.get_mut(point) {
            *value = style.min(3);
        }
    });
}

pub fn wing_styles() -> [u32; shared::forest_pickups::FOREST_PICKUP_COUNT] {
    BRIDGE.with_borrow(|b| b.wings)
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
    let target = BRIDGE.with_borrow(|b| b.draft_targets.get(&index).copied().unwrap_or(index));
    let Some(id) = key(target) else {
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
    geometry: Option<model::ModelGeometry>,
    serial: u64,
    path: String,
}
#[derive(Resource, Default)]
struct Library {
    dir: Dir,
    serial: u64,
    models: HashMap<usize, Loaded>,
    choices: HashMap<(usize, u32), usize>,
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
    let (pending, choices, presets, reset) = BRIDGE.with_borrow_mut(|b| {
        (
            std::mem::take(&mut b.changes),
            std::mem::take(&mut b.choices),
            std::mem::take(&mut b.presets),
            std::mem::take(&mut b.reset_draft),
        )
    });
    if reset {
        let library = &mut *library;
        library.choices.clear();
        library.models.retain(|&slot, model| {
            if slot < 64 {
                return true;
            }
            if !model.path.is_empty() {
                library.dir.remove_asset(Path::new(&model.path));
            }
            false
        });
    }
    if !choices.is_empty() {
        library.choices.extend(choices);
    }
    for (slot, preset) in presets {
        let group = GROUPS[preset - map_creator::targets().len()];
        library.serial += 1;
        let serial = library.serial;
        let handle = assets.load(format!("library/{}.glb#Scene0", group.archetype));
        library.models.insert(
            slot,
            Loaded {
                handle,
                geometry: None,
                serial,
                path: String::new(),
            },
        );
    }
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
                    geometry: Some(geometry),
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
    shown.resize_with(1100, Vec::new);
    shown.iter_mut().for_each(Vec::clear);
    for (root, mut site) in &mut sites {
        let slot = library
            .choices
            .get(&(site.index, site.instance))
            .or_else(|| library.choices.get(&(site.index, 0)))
            .copied()
            .unwrap_or(site.index);
        let next = library.models.get(&slot);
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
                    shown[slot].push(site.instance);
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
                    let fit = if next.is_some_and(|model| model.geometry.is_none()) {
                        let Some(fitted) = candidate.bounds.fit_group(actual.min, actual.max)
                        else {
                            return false;
                        };
                        commands.entity(entity).insert(fitted);
                        fitted
                    } else {
                        *fit
                    };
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
                shown[slot].push(site.instance);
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
        let transform = if let Some(geometry) = &next.geometry {
            let min = Vec3::from_array(geometry.min);
            let max = Vec3::from_array(geometry.max);
            if site.index >= map_creator::targets().len() {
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
            }
        } else {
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
