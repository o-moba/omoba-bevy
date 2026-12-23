//! Secondary motion on the painted Set 01 cape panels. The GPU applies the
//! displacements before skinning. The stock mesh and humanoid rig stay intact.
use super::{PlayerBody, SandboxVisualClock};
use crate::{combat::CombatStats, net::GameStateSnapshot};
use bevy::{
    gltf::GltfMeshExtras,
    mesh::morph::{MeshMorphWeights, MorphAttributes},
    prelude::*,
};
use serde::Deserialize;
use std::collections::HashMap;

pub(super) fn register(app: &mut App) {
    app.add_systems(
        PostUpdate,
        (bind, animate)
            .chain()
            .after(bevy::app::AnimationSystems)
            .after(super::facing::face_confirmed_actions)
            .before(bevy::transform::TransformSystems::Propagate),
    );
}

const SHAPES: usize = 4;
#[derive(Deserialize)]
struct Panels {
    parts: Vec<Part>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Part {
    name: String,
    primitive: usize,
    primitive_first_index: usize,
    index_count: usize,
}

// The face and its shadow also carry the mesh extras, but the index ranges
// belong to the painted body primitive. Never infer cloth from vertex height.
fn cape_mesh(source: &Mesh, extras: &str) -> Option<Mesh> {
    if source.try_morph_targets().is_ok() {
        return None;
    }
    let panels: Panels = serde_json::from_str(extras).ok()?;
    let positions = source
        .try_attribute(Mesh::ATTRIBUTE_POSITION)
        .ok()?
        .as_float3()?;
    let normals = source
        .try_attribute(Mesh::ATTRIBUTE_NORMAL)
        .ok()?
        .as_float3()?;
    let indices = source.try_indices().ok()?;
    let mut mask = vec![false; positions.len()];
    let mut top = f32::NEG_INFINITY;
    let mut bottom = f32::INFINITY;
    for part in panels.parts {
        // Includes the embroidered star, which must travel with the fabric.
        if part.primitive != 0 || !part.name.starts_with("Cape · ") {
            continue;
        }
        let start = part.primitive_first_index;
        if start.checked_add(part.index_count)? > indices.len() {
            return None;
        }
        for i in indices.iter().skip(start).take(part.index_count) {
            *mask.get_mut(i)? = true;
            top = top.max(positions[i][1]);
            bottom = bottom.min(positions[i][1]);
        }
    }
    if top - bottom < 0.2 || normals.len() != positions.len() {
        return None;
    }
    let anchor = top - 0.10;
    let mut targets = vec![MorphAttributes::default(); SHAPES * positions.len()];
    for (i, &cloth) in mask.iter().enumerate() {
        if !cloth || positions[i][1] >= anchor {
            continue;
        }
        let p = Vec3::from(positions[i]);
        let n = Vec3::from(normals[i]);
        for shape in 0..SHAPES {
            let deform = |v: Vec3| {
                let t = ((anchor - v.y) / (anchor - bottom)).max(0.0);
                let pivot = Vec3::new(0.0, anchor, 0.12);
                match shape {
                    // In these two GLBs +Z points out of the back.
                    0 => pivot + Quat::from_rotation_x(-0.56 * t) * (v - pivot),
                    1 => pivot + Quat::from_rotation_z(0.32 * t) * (v - pivot),
                    // Quadrature pair for a travelling wave, including the hem.
                    _ => {
                        let phase = 5.2 * t + 6.0 * v.x;
                        let wave = if shape == 2 { phase.sin() } else { phase.cos() };
                        v + Vec3::new(0.012, 0.023, 0.049) * (t * t * wave)
                    }
                }
            };
            // Differentiate the bend along the two surface tangents once at
            // load time so the original faceted shading follows the folds.
            let (u, v) = n.any_orthonormal_pair();
            let q = deform(p);
            let normal = (deform(p + u * 0.001) - q)
                .cross(deform(p + v * 0.001) - q)
                .normalize_or_zero();
            targets[shape * positions.len() + i] =
                MorphAttributes::new(q - p, normal - n, Vec3::ZERO);
        }
    }
    let mut mesh = source.clone();
    mesh.try_set_morph_targets(targets).ok()?;
    Some(mesh)
}

fn bind(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut cache: Local<HashMap<AssetId<Mesh>, Handle<Mesh>>>,
    primitives: Query<(Entity, &Mesh3d, &GltfMeshExtras), Changed<Mesh3d>>,
    parents: Query<&ChildOf>,
    heroes: Query<(), With<PlayerBody>>,
) {
    for (entity, source, extras) in &primitives {
        let Some(path) = source.0.path() else {
            continue;
        };
        if path.source().as_str().is_some()
            || path.label() != Some("Mesh0/Primitive0")
            || !matches!(
                path.path().to_str(),
                Some("avatars/set01-mage.glb" | "avatars/set01-warrior.glb")
            )
        {
            continue;
        }
        let Some(owner) = parents.iter_ancestors(entity).find(|e| heroes.contains(*e)) else {
            continue;
        };
        let handle = if let Some(handle) = cache.get(&source.id()) {
            handle.clone()
        } else {
            let Some(mesh) = meshes
                .get(source.id())
                .and_then(|m| cape_mesh(m, &extras.value))
            else {
                continue;
            };
            let handle = meshes.add(mesh);
            cache.insert(source.id(), handle.clone());
            handle
        };
        commands.entity(entity).insert((
            Mesh3d(handle),
            MeshMorphWeights::Value {
                weights: vec![0.0; SHAPES],
            },
            Cape {
                owner,
                motion: Motion::default(),
            },
        ));
    }
}

#[derive(Component)]
struct Cape {
    owner: Entity,
    motion: Motion,
}

#[derive(Default)]
struct Motion {
    previous: Option<(Vec3, Quat)>,
    bend: Vec2,
    velocity: Vec2,
    phase: f32,
}

impl Motion {
    fn step(&mut self, pose: &Transform, dt: f32) -> [f32; SHAPES] {
        let current = (pose.translation, pose.rotation);
        let (last, facing) = self.previous.replace(current).unwrap_or(current);
        let delta = (pose.translation - last).with_y(0.0);
        // Ignore respawns, long frame gaps and server position corrections.
        if dt > 0.15 || delta.length() > 0.4 + 22.0 * dt {
            self.bend = Vec2::ZERO;
            self.velocity = Vec2::ZERO;
            return [0.0; SHAPES];
        }
        let local = pose.rotation.inverse() * delta / dt;
        let turn = (facing.inverse() * pose.rotation).to_scaled_axis().y;
        let run = (local.length() / shared::hero_balance::PLAYER_SPEED).min(1.45);
        let goal = Vec2::new(
            0.06 + 0.67 * run + 0.04 * self.phase.sin(),
            (-0.10 * local.x + 0.08 * (0.63 * self.phase).sin()).clamp(-0.65, 0.65),
        );
        // A sharp yaw change is an impulse, even if it takes only one frame.
        self.velocity.y -= 7.0 * turn.clamp(-1.5, 1.5);
        let steps = (dt * 120.0).ceil().max(1.0) as usize;
        let h = dt / steps as f32;
        for _ in 0..steps {
            self.velocity += ((goal - self.bend) * 145.0 - self.velocity * 13.0) * h;
            self.bend += self.velocity * h;
        }
        let lift = self.bend.x.clamp(0.0, 1.05);
        self.phase += (2.5 + 10.0 * lift) * dt;
        let amplitude = 0.24 + 0.82 * lift;
        let (sin, cos) = self.phase.sin_cos();
        [
            lift,
            self.bend.y.clamp(-1.0, 1.0),
            amplitude * cos,
            -amplitude * sin,
        ]
    }
}

fn animate(
    time: Res<Time>,
    game: Option<Res<GameStateSnapshot>>,
    mut clock: Local<SandboxVisualClock>,
    heroes: Query<(&Transform, &CombatStats), With<PlayerBody>>,
    mut capes: Query<(&mut Cape, &mut MeshMorphWeights, &ViewVisibility)>,
) {
    let dt = clock.delta(&time, game.as_deref());
    if dt <= 0.0 {
        return;
    }
    for (mut cape, mut target, visible) in &mut capes {
        let Ok((pose, stats)) = heroes.get(cape.owner) else {
            continue;
        };
        if !visible.get() || !stats.is_alive() {
            if cape.motion.previous.is_some() {
                cape.motion = Motion::default();
                if let MeshMorphWeights::Value { weights } = &mut *target {
                    weights.fill(0.0);
                }
            }
            continue;
        }
        if let MeshMorphWeights::Value { weights } = &mut *target {
            weights.copy_from_slice(&cape.motion.step(pose, dt));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::mesh::{Indices, PrimitiveTopology};

    #[test]
    fn only_free_cloth_and_embroidery_move() {
        let mesh = Mesh::new(PrimitiveTopology::TriangleList, default())
            .with_inserted_attribute(
                Mesh::ATTRIBUTE_POSITION,
                vec![
                    [0.0, 1.3, 0.1],
                    [0.2, 0.4, 0.3],
                    [0.0, 0.5, 0.3],
                    [0.0, 0.5, 0.3],
                    [0.0, 0.1, 0.1],
                ],
            )
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 0.0, 1.0]; 5])
            .with_inserted_indices(Indices::U16(vec![0, 1, 2, 1, 3, 0, 4, 4, 4]));
        let parts = r#"{"parts":[
            {"primitive":0,"primitiveFirstIndex":0,"indexCount":3,"name":"Cape · cloth"},
            {"primitive":0,"primitiveFirstIndex":3,"indexCount":3,"name":"Cape · star"},
            {"primitive":0,"primitiveFirstIndex":6,"indexCount":3,"name":"Boot"},
            {"primitive":1,"primitiveFirstIndex":6,"indexCount":3,"name":"Cape · other primitive"}
        ]}"#;
        let result = cape_mesh(&mesh, parts).unwrap();
        let targets = result.morph_targets().unwrap();
        assert_eq!(targets.len(), SHAPES * 5);
        for layer in targets.chunks_exact(5) {
            assert_eq!(layer[0], MorphAttributes::default());
            assert_eq!(layer[4], MorphAttributes::default());
            assert_eq!(layer[2], layer[3]);
        }
        assert!(targets[1].position.z > 0.2);
        assert!(mesh.morph_targets().is_none());
        assert!(cape_mesh(&result, parts).is_none());
        assert!(
            cape_mesh(
                &mesh,
                &parts.replace("\"indexCount\":3", "\"indexCount\":99")
            )
            .is_none()
        );
    }

    #[test]
    fn running_lifts_the_hem_turns_lag_and_stopping_settles() {
        for fps in [20, 60, 120] {
            let dt = 1.0 / fps as f32;
            let mut motion = Motion::default();
            let mut pose = Transform::default();
            motion.step(&pose, dt);
            for _ in 0..fps {
                pose.translation.z -= dt * shared::hero_balance::PLAYER_SPEED;
                motion.step(&pose, dt);
            }
            assert!((0.6..0.85).contains(&motion.bend.x));
            pose.rotation = Quat::from_rotation_y(1.0);
            for _ in 0..fps / 10 {
                motion.step(&pose, dt);
            }
            assert!(motion.bend.y < -0.15);
            for _ in 0..fps {
                motion.step(&pose, dt);
            }
            assert!(motion.bend.length() < 0.16);
            pose.translation.x += 50.0;
            assert_eq!(motion.step(&pose, dt), [0.0; SHAPES]);
            assert_eq!(motion.velocity, Vec2::ZERO);
        }
    }
}
