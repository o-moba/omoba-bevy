//! One cosmetic avatar per embedded practice session. No identity, simulation
//! or account state crosses this bridge. All asset bytes stay in this page.
use super::*;
use bevy::{
    asset::io::{
        AssetSourceBuilder,
        memory::{Dir, MemoryAssetReader},
    },
    world_serialization::{WorldAssetRoot, WorldInstanceReady},
};
use std::{cell::RefCell, path::Path, time::Duration};

const MAX_BYTES: u32 = 8 * 1024 * 1024;
const FILE: &str = "player.glb";
const LOADING: u32 = 1;
const APPLIED: u32 = 2;
const FAILED: u32 = 3;

#[derive(Default)]
struct Upload {
    bytes: Vec<u8>,
    status: u32,
}

thread_local! { static UPLOAD: RefCell<Upload> = RefCell::default(); }

// JS fills the allocation synchronously and relinquishes the pointer on commit.
// A second reservation may never invalidate a pointer still held by the page.
#[unsafe(no_mangle)]
pub extern "C" fn omoba_space_reserve(len: u32) -> *mut u8 {
    UPLOAD.with_borrow_mut(|upload| {
        if upload.status != 0 || !upload.bytes.is_empty() || !(28..=MAX_BYTES).contains(&len) {
            return std::ptr::null_mut();
        }
        upload.bytes.resize(len as usize, 0);
        upload.bytes.as_mut_ptr()
    })
}

// Space validates the geometry before transfer. Also enforce the self-contained
// GLB envelope here so the loader never follows a supplied URL or asset path.
fn embedded_glb(bytes: &[u8]) -> bool {
    if !(28..=MAX_BYTES as usize).contains(&bytes.len())
        || &bytes[..8] != b"glTF\x02\0\0\0"
        || bytes[8..12] != (bytes.len() as u32).to_le_bytes()
        || &bytes[16..20] != b"JSON"
    {
        return false;
    }
    let size = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
    if size > bytes.len() - 28 {
        return false;
    }
    let Ok(doc) = serde_json::from_slice::<serde_json::Value>(&bytes[20..20 + size]) else {
        return false;
    };
    doc["scenes"][0].is_object()
        && doc["meshes"][0].is_object()
        && ["buffers", "images"].iter().all(|&key| {
            doc[key]
                .as_array()
                .is_none_or(|items| items.iter().all(|item| item.get("uri").is_none()))
        })
}

#[unsafe(no_mangle)]
pub extern "C" fn omoba_space_commit() -> u32 {
    UPLOAD.with_borrow_mut(|upload| {
        if upload.status != 0 {
            return 0;
        }
        if !embedded_glb(&upload.bytes) {
            upload.bytes = Vec::new();
            upload.status = FAILED;
            return 0;
        }
        upload.status = LOADING;
        1
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn omoba_space_status() -> u32 {
    UPLOAD.with_borrow(|upload| upload.status)
}

#[derive(Resource, Default)]
pub(super) struct Avatar {
    dir: Dir,
    pending: Option<Handle<Gltf>>,
    scene: Option<Handle<WorldAsset>>,
    motion: Option<Motion>,
}

struct Motion {
    graph: Handle<AnimationGraph>,
    clips: [AnimationNodeIndex; 3],
}

impl Motion {
    fn new(model: &Gltf, graphs: &mut Assets<AnimationGraph>) -> Option<Self> {
        let find = |name: &str| {
            model
                .named_animations
                .iter()
                .find(|(key, _)| key.eq_ignore_ascii_case(name))
                .map(|(_, clip)| clip.clone())
        };
        let idle = find("idle")?;
        let run = find("run")
            .or_else(|| find("walk"))
            .unwrap_or_else(|| idle.clone());
        let cast = find("cast")
            .or_else(|| find("attack"))
            .unwrap_or_else(|| idle.clone());
        let (graph, indices) = AnimationGraph::from_clips([idle, run, cast]);
        Some(Self {
            graph: graphs.add(graph),
            clips: indices.try_into().ok()?,
        })
    }
}

pub(super) fn install(app: &mut App) {
    let avatar = Avatar::default();
    let root = avatar.dir.clone();
    app.register_asset_source(
        "space",
        AssetSourceBuilder::new(move || Box::new(MemoryAssetReader { root: root.clone() })),
    )
    .insert_resource(avatar)
    .add_systems(Update, receive.before(arena::render))
    .add_systems(Update, animate.after(arena::render));
}

fn receive(
    mut avatar: ResMut<Avatar>,
    assets: Res<AssetServer>,
    models: Res<Assets<Gltf>>,
    scenes: Res<Assets<WorldAsset>>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
) {
    if omoba_space_status() != LOADING || avatar.ready() {
        return;
    }
    let Some(handle) = &avatar.pending else {
        let bytes = UPLOAD.with_borrow_mut(|upload| std::mem::take(&mut upload.bytes));
        avatar.dir.insert_asset(Path::new(FILE), bytes);
        avatar.pending = Some(assets.load("space://player.glb"));
        return;
    };
    let id = handle.id();
    let loaded = assets.is_loaded_with_dependencies(id);
    if !loaded
        && !assets.load_state(id).is_failed()
        && !assets.recursive_dependency_load_state(id).is_failed()
    {
        return;
    }
    // Keep the stock hero until the imported scene has a drawable mesh.
    avatar.dir.remove_asset(Path::new(FILE));
    avatar.pending = None;
    if loaded
        && let Some(model) = models.get(id)
        && let Some(scene) = model.scenes.first()
        && let Some(asset) = scenes.get(scene)
        && asset.world.iter_entities().any(|e| e.contains::<Mesh3d>())
    {
        avatar.scene = Some(scene.clone());
        avatar.motion = Motion::new(model, &mut graphs);
    } else {
        UPLOAD.with_borrow_mut(|upload| upload.status = FAILED);
    }
}

impl Avatar {
    pub(super) fn ready(&self) -> bool {
        self.scene.is_some()
    }

    pub(super) fn attach(&self, actor: &mut EntityCommands) {
        actor
            .insert(WorldAssetRoot(self.scene.clone().expect("loaded avatar")))
            .observe(start);
    }
}

#[derive(Component)]
struct Pilot(Entity);

fn start(
    ready: On<WorldInstanceReady>,
    mut commands: Commands,
    avatar: Res<Avatar>,
    children: Query<&Children>,
    players: Query<(), With<AnimationPlayer>>,
) {
    UPLOAD.with_borrow_mut(|upload| upload.status = APPLIED);
    if let Some(motion) = &avatar.motion {
        for child in children.iter_descendants(ready.entity) {
            if players.contains(child) {
                commands.entity(child).insert((
                    Pilot(ready.entity),
                    AnimationGraphHandle(motion.graph.clone()),
                    AnimationTransitions::new(),
                ));
            }
        }
    }
}

fn animate(
    avatar: Res<Avatar>,
    practice: Res<Practice>,
    actors: Query<&arena::Actor>,
    mut players: Query<(&Pilot, &mut AnimationPlayer, &mut AnimationTransitions)>,
) {
    let Some(motion) = &avatar.motion else { return };
    for (pilot, mut player, mut transitions) in &mut players {
        let Ok(actor) = actors.get(pilot.0) else {
            continue;
        };
        if practice.paused {
            player.pause_all();
            continue;
        }
        player.resume_all();
        let clip = motion.clips[actor.motion()];
        if transitions.get_main_animation() != Some(clip) {
            transitions
                .play(&mut player, clip, Duration::from_millis(100))
                .repeat();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MODEL: &[u8] = include_bytes!("../../client/assets/avatars/set01-wildspark.glb");

    #[test]
    fn upload_allows_one_bounded_transfer_per_session() {
        assert_eq!(omoba_space_status(), 0);
        assert!(omoba_space_reserve(0).is_null());
        assert!(omoba_space_reserve(MAX_BYTES + 1).is_null());
        assert!(!omoba_space_reserve(MODEL.len() as u32).is_null());
        assert!(omoba_space_reserve(128).is_null());
        UPLOAD.with_borrow_mut(|upload| upload.bytes.copy_from_slice(MODEL));
        assert_eq!(omoba_space_commit(), 1);
        assert_eq!(omoba_space_status(), LOADING);
        assert_eq!(omoba_space_commit(), 0);
        assert!(omoba_space_reserve(128).is_null());
    }

    #[test]
    fn rejects_truncated_or_external_assets() {
        assert!(!embedded_glb(&MODEL[..MODEL.len() - 1]));
        let mut bytes = MODEL.to_vec();
        bytes[12..16].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(!embedded_glb(&bytes));
        let size = u32::from_le_bytes(MODEL[12..16].try_into().unwrap()) as usize;
        let mut doc: serde_json::Value = serde_json::from_slice(&MODEL[20..20 + size]).unwrap();
        doc["images"][0]["uri"] = "external.png".into();
        let mut json = serde_json::to_vec(&doc).unwrap();
        json.resize(json.len().next_multiple_of(4), b' ');
        let mut external = [&MODEL[..20], &json, &MODEL[20 + size..]].concat();
        let length = external.len() as u32;
        external[8..12].copy_from_slice(&length.to_le_bytes());
        external[12..16].copy_from_slice(&(json.len() as u32).to_le_bytes());
        assert!(!embedded_glb(&external));
    }
}
