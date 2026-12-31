//! The authored Verdant arena and Set 01 rigs. The shared simulation owns
//! movement, structure lifetimes and combat. Rendering never advances it.
use super::*;
use bevy::world_serialization::WorldAssetRoot;
use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, PI};

const OFFSET: Vec3 = Vec3::new(-20.4, 23.8, 0.);
static READY: AtomicU32 = AtomicU32::new(0);
#[unsafe(no_mangle)]
pub extern "C" fn omoba_practice_3d() -> u32 {
    READY.load(Ordering::Relaxed)
}

#[derive(Resource)]
pub struct Art {
    scenery: Vec<Handle<WorldAsset>>,
    models: HashMap<HeroClass, Handle<WorldAsset>>,
    tower: [Handle<WorldAsset>; 4],
    body: Handle<Mesh>,
    orb: Handle<Mesh>,
    colors: [Handle<StandardMaterial>; 4],
    motion: Vec<HashMap<String, Vec<Quat>>>,
}
fn ground(x: f32, z: f32) -> f32 {
    let map = shared::map::geometry();
    let ramp = 6.0 * shared::map::WORLD_SCALE;
    let height = |pad: [f32; 2]| {
        let distance = (x - pad[0]).abs().max((z - pad[1]).abs());
        0.7 * ((shared::map::BASE_PAD_SIZE * 0.5 + ramp - distance) / ramp).clamp(0., 1.)
    };
    height(map.home).max(height(map.away))
}

fn load_motion() -> Vec<HashMap<String, Vec<Quat>>> {
    let library: serde_json::Value = serde_json::from_str(include_str!(
        "../../client/assets/animations/humanoid-motion-v1.json"
    ))
    .unwrap();
    let capes: HashMap<String, [Vec<[f32; 4]>; 12]> = serde_json::from_str(include_str!(
        "../../client/assets/animations/warrior-cape-v1.json"
    ))
    .unwrap();
    ["idle", "run", "cast"]
        .map(|name| {
            let clip = &library["clips"][name];
            let mut tracks: HashMap<String, Vec<Quat>> = clip["world_rotation_deltas"]
                .as_object()
                .unwrap()
                .iter()
                .map(|(bone, track)| {
                    (
                        bone.clone(),
                        track
                            .as_array()
                            .unwrap()
                            .iter()
                            .map(|q| {
                                // Set 01 faces -Z, the source library faces +Z.
                                let [x, y, z, w]: [f32; 4] =
                                    serde_json::from_value(q.clone()).unwrap();
                                Quat::from_xyzw(-x, y, -z, w).normalize()
                            })
                            .collect(),
                    )
                })
                .collect();
            for (index, track) in capes[name].iter().enumerate() {
                assert_eq!(track.len(), clip["times"].as_array().unwrap().len());
                tracks.insert(
                    format!("Cape.{index:02}"),
                    track
                        .iter()
                        .map(|&q| Quat::from_array(q).normalize())
                        .collect(),
                );
            }
            tracks
        })
        .into()
}
pub fn setup(
    mut commands: Commands,
    assets: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let home = shared::map::geometry().home;
    let focus = Vec3::new(home[0], 0., home[1]);
    commands.spawn((
        Camera3d::default(),
        Msaa::Off,
        bevy::core_pipeline::tonemapping::Tonemapping::ReinhardLuminance,
        Transform::from_translation(focus + OFFSET).looking_at(focus, Vec3::Y),
    ));
    commands.spawn((
        DirectionalLight {
            illuminance: 6600.,
            color: Color::srgb(1., 0.94, 0.84),
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_xyz(-7., 15., 8.).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.insert_resource(GlobalAmbientLight {
        brightness: 390.,
        color: Color::srgb(0.81, 0.90, 1.),
        ..default()
    });
    // The distant matte underneath the island covers the edge of wide viewports.
    commands.spawn((
        Mesh3d(meshes.add(Plane3d::default().mesh().size(440., 440.))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color_texture: Some(assets.load("verdant/surroundings.png")),
            unlit: true,
            ..default()
        })),
        Transform::from_xyz(0., -12., 0.).with_rotation(Quat::from_rotation_y(-FRAC_PI_2)),
    ));
    let scenery: Vec<Handle<WorldAsset>> = ["environment", "foliage"]
        .into_iter()
        .map(|id| {
            let handle = assets.load(format!("verdant/{id}.glb#Scene0"));
            let scale = shared::map::WORLD_SCALE;
            commands.spawn((
                explorer::Scenery(id),
                WorldAssetRoot(handle.clone()),
                Transform::from_scale(Vec3::new(scale, 1., scale)),
            ));
            handle
        })
        .collect();
    let colors = [GREEN, BLUE, GOLD, Color::srgb(1., 0.32, 0.09)].map(|base_color| {
        materials.add(StandardMaterial {
            base_color,
            perceptual_roughness: 0.78,
            ..default()
        })
    });
    commands.insert_resource(Art {
        scenery,
        colors,
        motion: load_motion(),
        models: HashMap::new(),
        tower: [
            "watchtower_green",
            "watchtower_blue",
            "sanctuary_green",
            "sanctuary_blue",
        ]
        .map(|id| assets.load(format!("verdant/{id}.glb#Scene0"))),
        body: meshes.add(Cuboid::new(0.72, 0.75, 0.6)),
        orb: meshes.add(Sphere::new(0.26).mesh().ico(1).unwrap()),
    });
}

#[derive(Component)]
pub struct Actor {
    key: (u8, u64),
    class: Option<HeroClass>,
    guest: bool,
    moving: bool,
    sequence: u32,
    cast: f32,
    blend_remaining: f32,
}
impl Actor {
    pub(super) fn motion(&self) -> usize {
        if self.cast > 0. {
            2
        } else {
            usize::from(self.moving)
        }
    }
}
#[derive(Clone, Copy)]
struct Pose {
    position: Vec3,
    yaw: f32,
    scale: f32,
    tint: usize,
    hero: Option<HeroClass>,
    sequence: u32,
}
impl Pose {
    fn transform(self) -> Transform {
        Transform::from_translation(self.position)
            .with_scale(Vec3::splat(self.scale))
            .with_rotation(Quat::from_rotation_y(self.yaw))
    }
}
fn pos(x: f32, z: f32, y: f32) -> Vec3 {
    Vec3::new(x, ground(x, z) + y, z)
}
fn tint(team: Team) -> usize {
    usize::from(team != Team::Green)
}
fn circle(g: &mut Gizmos, p: Vec3, r: f32, c: Color) {
    g.circle(Isometry3d::new(p, Quat::from_rotation_x(-FRAC_PI_2)), r, c);
}
fn bar(g: &mut Gizmos, p: Vec3, hp: f32, width: f32, c: Color) {
    let start = p - Vec3::Z * width * 0.5;
    for offset in [0., 0.07, 0.14] {
        let a = start + Vec3::Y * offset;
        let b = a + Vec3::Z * width * hp.clamp(0., 1.);
        g.line(a, b, c);
        g.line(b, a + Vec3::Z * width, Color::BLACK);
    }
}
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn render(
    mut commands: Commands,
    mut art: ResMut<Art>,
    avatar: Res<space::Avatar>,
    assets: Res<AssetServer>,
    practice: Res<Practice>,
    time: Res<Time>,
    mut actors: Query<(Entity, &mut Actor, &mut Transform)>,
    mut camera: Single<&mut Transform, (With<Camera3d>, Without<Actor>)>,
    mut gizmos: Gizmos,
) {
    let ServerPacket::Snapshot {
        players,
        your_id,
        structures,
        minions,
        neutrals,
        projectiles,
        combat_events,
        ..
    } = &practice.frame
    else {
        return;
    };
    let mut poses = HashMap::new();
    let me = players.iter().find(|p| p.id == *your_id);
    let exploring = explorer::active();
    if exploring {
        let (focus, distance, mark) = explorer::view();
        **camera =
            Transform::from_translation(focus + OFFSET * distance).looking_at(focus, Vec3::Y);
        circle(&mut gizmos, pos(mark.x, mark.z, 0.25), 1.35, GOLD);
    } else if let Some(hero) = me {
        let target = pos(hero.x, hero.z, 0.) + OFFSET;
        camera.translation = camera.translation.lerp(target, 0.22);
    }
    for p in players.iter().filter(|_| !exploring).filter(|p| p.hp > 0.) {
        let mine = p.id == *your_id;
        let origin = pos(p.x, p.z, 0.04);
        let c = if mine {
            GOLD
        } else if p.team == Team::Green {
            GREEN
        } else {
            BLUE
        };
        let scale = if mine { 1.55 } else { 1.3 };
        poses.insert(
            (0, p.id),
            Pose {
                position: origin,
                // The portal normalizes Space avatars to +Z. Set 01 faces -Z.
                yaw: if mine && avatar.ready() {
                    p.yaw
                } else {
                    p.yaw + PI
                },
                scale,
                tint: 0,
                hero: Some(p.hero_class),
                sequence: p.action_sequence as u32,
            },
        );
        circle(&mut gizmos, origin, scale * 0.72, c);
        bar(
            &mut gizmos,
            origin + Vec3::Y * (2.2 * scale),
            p.hp / p.max_hp,
            2.45,
            c,
        );
    }
    for s in structures.iter().filter(|s| s.hp > 0.) {
        let base = s.kind == StructureKind::BaseTower;
        let origin = pos(s.x, s.z, 0.02);
        let c = if s.team == Team::Green { GREEN } else { BLUE };
        poses.insert(
            (1, s.id),
            Pose {
                position: origin,
                yaw: if base { FRAC_PI_4 } else { 0. },
                scale: 1.,
                tint: tint(s.team) + 2 * usize::from(base),
                hero: None,
                sequence: 0,
            },
        );
        if !exploring {
            bar(&mut gizmos, origin + Vec3::Y * 6.4, s.hp / s.max_hp, 3.5, c);
        }
    }
    for m in minions.iter().filter(|_| !exploring).filter(|m| m.hp > 0.) {
        let origin = pos(m.x, m.z, 0.7);
        poses.insert(
            (2, m.id),
            Pose {
                position: origin,
                yaw: m.yaw,
                scale: 1.,
                tint: tint(m.team),
                hero: None,
                sequence: 0,
            },
        );
        bar(
            &mut gizmos,
            origin + Vec3::Y * 1.1,
            m.hp / m.max_hp,
            1.3,
            if m.team == Team::Green { GREEN } else { BLUE },
        );
    }
    for n in neutrals.iter().filter(|_| !exploring).filter(|n| n.hp > 0.) {
        let scale = if n.camp_type.is_boss() { 2.9 } else { 1.42 };
        let origin = pos(n.x, n.z, 0.7 * scale);
        poses.insert(
            (3, n.id),
            Pose {
                position: origin,
                yaw: n.yaw,
                scale,
                tint: 3,
                hero: None,
                sequence: 0,
            },
        );
        bar(
            &mut gizmos,
            origin + Vec3::Y * scale,
            n.hp / n.max_hp,
            scale,
            GOLD,
        );
    }
    for p in projectiles {
        poses.insert(
            (4, p.id),
            Pose {
                position: pos(p.x, p.z, 1.15),
                yaw: 0.,
                scale: 1.,
                tint: if p.owner_team == Team::Green { 2 } else { 1 },
                hero: None,
                sequence: 0,
            },
        );
    }
    for e in combat_events.iter().rev().take(20) {
        circle(
            &mut gizmos,
            pos(e.x, e.z, 0.12),
            0.4 + (time.elapsed_secs() * 3.).fract(),
            GOLD,
        );
    }
    if let Some(next) = practice.route.first() {
        circle(&mut gizmos, pos(next[0], next[1], 0.1), 0.6, GREEN);
    }
    let guest = |key| avatar.ready() && key == (0, *your_id);
    for (entity, mut actor, mut transform) in &mut actors {
        let Some(p) = poses
            .get(&actor.key)
            .copied()
            .filter(|p| p.hero == actor.class && actor.guest == guest(actor.key))
        else {
            commands.entity(entity).despawn();
            continue;
        };
        poses.remove(&actor.key);
        let previous_motion = actor.motion();
        actor.moving = transform.translation.distance_squared(p.position) > 0.00001;
        if actor.sequence != p.sequence {
            actor.sequence = p.sequence;
            actor.cast = 0.48;
        }
        if !practice.paused {
            actor.cast = (actor.cast - time.delta_secs()).max(0.);
            if actor.class == Some(HeroClass::Warrior) && actor.motion() != previous_motion {
                actor.blend_remaining = 0.12;
            } else {
                actor.blend_remaining = (actor.blend_remaining - time.delta_secs()).max(0.);
            }
        }
        *transform = p.transform();
    }
    for (key, p) in poses {
        let mut entity = commands.spawn((
            Actor {
                key,
                class: p.hero,
                guest: guest(key),
                moving: false,
                sequence: p.sequence,
                cast: 0.,
                blend_remaining: 0.,
            },
            p.transform(),
        ));
        if let Some(class) = p.hero {
            let handle = art.models.entry(class).or_insert_with(|| {
                let id = if class == HeroClass::Cleric {
                    "healer"
                } else {
                    class.id()
                };
                assets.load(format!("avatars/set01-{id}.glb#Scene0"))
            });
            if guest(key) {
                avatar.attach(&mut entity);
            } else {
                entity.insert(WorldAssetRoot(handle.clone()));
            }
        } else if key.0 == 1 {
            entity.insert(WorldAssetRoot(art.tower[p.tint].clone()));
            if let Some(target) = shared::map_creator::targets().iter().skip(1).find(|t| {
                (t.position[0] - p.position.x).abs() < 0.01
                    && (t.position[1] - p.position.z).abs() < 0.01
            }) {
                entity.insert(explorer::Site::new(&target.requirement_id));
            }
        } else {
            entity.insert((
                Mesh3d(if key.0 == 4 {
                    art.orb.clone()
                } else {
                    art.body.clone()
                }),
                MeshMaterial3d(art.colors[p.tint].clone()),
            ));
            if key.0 != 4 {
                // Crystal sentries share the same geometry across every wave.
                let stone = art.body.clone();
                let gem = art.orb.clone();
                entity.with_children(|parts| {
                    parts.spawn((
                        Mesh3d(gem.clone()),
                        MeshMaterial3d(art.colors[2].clone()),
                        Transform::from_xyz(0., 0.54, 0.06).with_scale(Vec3::new(1.0, 1.35, 1.0)),
                    ));
                    for side in [-1., 1.] {
                        parts.spawn((
                            Mesh3d(stone.clone()),
                            MeshMaterial3d(art.colors[2].clone()),
                            Transform::from_xyz(side * 0.46, 0.04, 0.)
                                .with_scale(Vec3::new(0.35, 0.71, 0.55))
                                .with_rotation(Quat::from_rotation_x(-0.55)),
                        ));
                        parts.spawn((
                            Mesh3d(stone.clone()),
                            MeshMaterial3d(art.colors[p.tint].clone()),
                            Transform::from_xyz(side * 0.2, -0.51, 0.)
                                .with_scale(Vec3::new(0.34, 0.55, 0.55)),
                        ));
                    }
                });
            }
        }
    }
    if (exploring || !art.models.is_empty())
        && art
            .scenery
            .iter()
            .chain(art.models.values())
            .chain(art.tower.iter())
            .all(|h| assets.is_loaded_with_dependencies(h.id()))
    {
        READY.store(1, Ordering::Relaxed);
    }
}

// The GLBs store a rest pose with identity local rotations. Convert the shared
// world-space track into parent-relative rotations before transform propagation.
pub fn animate(
    art: Res<Art>,
    practice: Res<Practice>,
    time: Res<Time>,
    parents: Query<&ChildOf>,
    names: Query<&Name>,
    actors: Query<&Actor>,
    mut bones: Query<(&Name, &ChildOf, &mut Transform)>,
) {
    if practice.paused {
        return;
    }
    for (name, parent, mut transform) in &mut bones {
        if !art.motion[0].contains_key(name.as_str()) {
            continue;
        }
        let Some(actor) = parents
            .iter_ancestors(parent.parent())
            .find_map(|e| actors.get(e).ok())
        else {
            continue;
        };
        // Space clips bind to their own rest pose, even for coincident bone names.
        if actor.guest {
            continue;
        }
        let mode = actor.motion();
        let clip = &art.motion[mode];
        let t = if mode == 2 {
            0.48 - actor.cast
        } else {
            time.elapsed_secs() + actor.key.1 as f32 * 0.13
        };
        let sample = |name: &str| {
            clip.get(name).map_or(Quat::IDENTITY, |q| {
                let f = t * 24.;
                // The final locomotion key closes the loop. Counting it twice
                // would stall both the stride and the cape for one frame.
                let period = if mode != 2 && actor.class == Some(HeroClass::Warrior) {
                    q.len() - 1
                } else {
                    q.len()
                };
                let i = f as usize % period;
                q[i].slerp(q[(i + 1) % period], f.fract())
            })
        };
        let mut rotation = sample(name.as_str());
        // Cape tracks are already local to each articulated panel in the GLB.
        if !name.as_str().starts_with("Cape.") {
            let parent_rotation = names
                .get(parent.parent())
                .map_or(Quat::IDENTITY, |n| sample(n.as_str()));
            rotation = parent_rotation.inverse() * rotation;
        }
        // Blend the whole rig so the cape's attachment follows the chest smoothly.
        if actor.blend_remaining > time.delta_secs() {
            rotation = transform
                .rotation
                .slerp(rotation, time.delta_secs() / actor.blend_remaining);
        }
        transform.rotation = rotation;
    }
}

#[path = "../../client/src/game_vfx/forest_wings.rs"]
mod forest_wings;

#[derive(Component)]
pub struct Wing {
    anchor: Vec3,
    pickup: usize,
    side: f32,
    phase: f32,
}

// The tour only shows the authored pickup positions. It cannot collect them.
pub fn tour_wings(
    mut commands: Commands,
    mut initialized: Local<bool>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    time: Res<Time>,
    mut wings: Query<(&Wing, &mut Transform)>,
) {
    if !explorer::active() {
        return;
    }
    if !*initialized {
        *initialized = true;
        let mesh = meshes.add(forest_wings::wing_mesh());
        let texture = images.add(forest_wings::texture(true));
        let palette = [
            Color::srgb(0.35, 1., 0.7),
            Color::srgb(1., 0.72, 0.22),
            Color::srgb(0.33, 0.84, 1.),
            Color::srgb(1., 0.48, 0.82),
        ]
        .map(|base_color| {
            materials.add(StandardMaterial {
                base_color,
                base_color_texture: Some(texture.clone()),
                unlit: true,
                cull_mode: None,
                double_sided: true,
                ..default()
            })
        });
        for (pickup, [x, z]) in shared::forest_pickups::pickup_layout()
            .into_iter()
            .enumerate()
        {
            for member in 0..3 {
                let phase = (pickup * 3 + member) as f32 * 2.399;
                for side in [-1., 1.] {
                    commands.spawn((
                        Mesh3d(mesh.clone()),
                        MeshMaterial3d(palette[0].clone()),
                        Wing {
                            anchor: pos(x, z, 0.),
                            pickup,
                            side,
                            phase,
                        },
                        Transform::default(),
                    ));
                }
            }
        }
        commands.insert_resource(WingPalette(palette));
    }
    let rotation = Transform::from_translation(OFFSET)
        .looking_at(Vec3::ZERO, Vec3::Y)
        .rotation;
    for (wing, mut t) in &mut wings {
        let flap = (time.elapsed_secs() * 12. + wing.phase).sin() * 0.9;
        t.translation =
            forest_wings::butterfly_position(wing.anchor, wing.phase, time.elapsed_secs_f64());
        t.scale = Vec3::new(wing.side * 1.85, 1.85, 1.);
        t.rotation = rotation
            * Quat::from_rotation_z(wing.phase.sin() * 0.42)
            * Quat::from_rotation_y(wing.side * flap);
    }
}

#[derive(Resource)]
pub struct WingPalette([Handle<StandardMaterial>; 4]);

pub fn color_wings(
    palette: Option<Res<WingPalette>>,
    mut wings: Query<(&Wing, &mut MeshMaterial3d<StandardMaterial>)>,
) {
    let Some(palette) = palette else {
        return;
    };
    let styles = explorer::wing_styles();
    for (wing, mut material) in &mut wings {
        let selected = &palette.0[styles[wing.pickup] as usize];
        if material.0 != *selected {
            material.0 = selected.clone();
        }
    }
}
