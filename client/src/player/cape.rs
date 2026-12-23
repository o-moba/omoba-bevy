//! Secondary motion on the painted Set 01 cape panels. The GPU applies the
//! displacements before skinning. The stock mesh and humanoid rig stay intact.
use super::{PlayerBody, SandboxVisualClock};
use crate::{combat::CombatStats, net::GameStateSnapshot};
use bevy::{
    gltf::GltfMeshExtras,
    mesh::{
        morph::{MeshMorphWeights, MorphAttributes},
        skinning::SkinnedMesh,
    },
    prelude::*,
};
use serde::Deserialize;
use std::collections::HashMap;

pub(super) fn register(app: &mut App) {
    app.add_systems(
        PostUpdate,
        bind.after(bevy::app::AnimationSystems)
            .before(bevy::transform::TransformSystems::Propagate),
    )
    .add_systems(
        PostUpdate,
        // Sample the final joint orientation, including the current run pose.
        animate
            .after(bevy::transform::TransformSystems::Propagate)
            .after(bevy::camera::visibility::VisibilitySystems::MarkNewlyHiddenEntitiesInvisible),
    );
}

// A vertical strip with independently bending shoulders, skirt and hem.
// Integrating the three quadratic Bernstein basis functions gives smooth
// displacement even across the sparse triangles of the Warrior's cape.
const SHAPES: usize = 9;
const IDLE_PITCH: f32 = 0.46;

fn offset(shape: usize, p: Vec3, t: f32, length: f32) -> Vec3 {
    let d = t * length;
    let u = t * t;
    match shape {
        // Gather the wide, asymmetric cut into vertical pleats. Preserve the
        // small gap between the liner, outside surface and embroidery.
        0 => {
            let rib = 21.0 * (p.x + 0.18 * t) / (0.65 + 0.35 * t);
            Vec3::new(
                -0.46 * (p.x + 0.012) * t,
                -0.048 * u,
                0.037 * t * rib.sin() + 0.019 * u * (rib * 0.52).cos() - 0.15 * u * (p.z - 0.31),
            )
        }
        1 => Vec3::Z * d * (1.0 - t + u / 3.0),
        2 => Vec3::Z * d * (t - 2.0 * u / 3.0),
        3 => Vec3::Z * d * u / 3.0,
        4 => Vec3::Y * d,
        5 => Vec3::new(0.32 * t, 0.17 * p.x, -0.27 * p.x) * t,
        // Untwist the free edge as the shoulders rotate during a stride.
        8 => Vec3::new(0.17 + 0.25 * d - p.z, 0.0, p.x) * (1.0 - (1.0 - t).powi(3)),
        // A travelling, diagonal ripple. The edges catch more air.
        _ => {
            let phase = 8.6 * t + 7.3 * p.x;
            let wave = if shape == 6 { phase.sin() } else { phase.cos() };
            Vec3::new(0.026, 0.020, 0.092) * (t * wave * (0.64 + (p.x + 0.14).abs()))
        }
    }
}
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
        // Move the Mage's embroidered star and the loose end of the
        // Warrior's overlapping shoulder panel with the rear drape.
        if part.primitive != 0
            || !(part.name.starts_with("Cape · ")
                || part.name == "Mantle · reconstructed swept shoulder")
        {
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
    let anchor = top - 0.13;
    let mut targets = vec![MorphAttributes::default(); SHAPES * positions.len()];
    for (i, &cloth) in mask.iter().enumerate() {
        if !cloth || positions[i][1] >= anchor {
            continue;
        }
        let p = Vec3::from(positions[i]);
        let n = Vec3::from(normals[i]).try_normalize()?;
        for shape in 0..SHAPES {
            let deform = |v: Vec3| {
                let t = ((anchor - v.y) / (anchor - bottom)).max(0.0);
                // Keep the front wrap and the seam under the collar pinned.
                let free = (v.z * 7.0).clamp(0., 1.) * (t * 5.0).clamp(0., 1.);
                v + free * offset(shape, v, t, anchor - bottom)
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
    // Three pitch angles relative to gravity and a sideways swing.
    bend: Vec4,
    velocity: Vec4,
    phase: f32,
}

impl Motion {
    fn step(&mut self, pose: &Transform, chest: Quat, dt: f32) -> [f32; SHAPES] {
        let current = (pose.translation, pose.rotation);
        let last = self.previous.replace(current);
        let (position, facing) = last.unwrap_or(current);
        let delta = (pose.translation - position).with_y(0.0);
        let reset = last.is_none() || dt > 0.15 || delta.length() > 0.4 + 22.0 * dt;
        let local = if reset {
            Vec3::ZERO
        } else {
            pose.rotation.inverse() * delta / dt
        };
        let turn = (facing.inverse() * pose.rotation).to_scaled_axis().y;
        let run = (local.length() / shared::hero_balance::PLAYER_SPEED).min(1.25);
        let wind = (self.phase * 0.78).sin();
        let goal = Vec4::new(
            IDLE_PITCH + 0.82 * run,
            0.135 + 0.85 * run + (0.075 + 0.075 * run) * wind,
            -0.045 + 0.53 * run + (0.13 + 0.105 * run) * (0.78 * self.phase - 1.65).sin(),
            (-0.11 * local.x + 0.14 * (0.59 * self.phase).sin()).clamp(-0.8, 0.8),
        );
        if reset {
            self.bend = goal;
            self.velocity = Vec4::ZERO;
        } else {
            // The heavy lower panels lag behind the shoulders. Substep the
            // damped springs to keep the same response on slow displays.
            self.velocity.w -= 8.0 * turn.clamp(-1.5, 1.5);
            let steps = (dt * 120.0).ceil().max(1.0) as usize;
            let h = dt / steps as f32;
            for _ in 0..steps {
                let k = Vec4::new(320., 155., 80., 92.);
                let drag = Vec4::new(27., 14., 7., 9.);
                self.velocity += ((goal - self.bend) * k - self.velocity * drag) * h;
                self.bend += self.velocity * h;
            }
        }

        // Resolve gravity in the animated chest frame. Otherwise the sprint
        // pose alone lifts the trailing edge by nearly a radian.
        let down = chest.inverse() * Vec3::NEG_Y;
        let right = chest.inverse() * (pose.rotation * Vec3::X);
        let lean = (-down.z).atan2(-down.y).clamp(-0.3, 1.15);
        let angles = self.bend.truncate() - Vec3::splat(lean);
        let mut slopes = [0.0; 3];
        let mut rise = 0.0;
        for (slope, angle) in slopes.iter_mut().zip(angles.to_array()) {
            let (sin, cos) = angle.clamp(-0.86, 0.93).sin_cos();
            // The authored panels already sweep back about 0.28 m per
            // metre of drop. Preserve that strip length when bending it.
            *slope = 1.04 * sin - 0.28;
            rise += (1.0 - cos) / 3.0;
        }
        let airflow = (self.bend.x - IDLE_PITCH).clamp(0.0, 1.05);
        self.phase += (2.3 + 8.5 * airflow) * dt.min(0.1);
        let amplitude = 0.37 + 0.80 * airflow;
        let (sin, cos) = self.phase.sin_cos();
        [
            1.0,
            slopes[0],
            slopes[1],
            slopes[2],
            rise,
            (self.bend.w + down.x * 0.52).clamp(-1.0, 1.0),
            amplitude * cos,
            -amplitude * sin,
            right.z * 0.30,
        ]
    }
}

fn animate(
    time: Res<Time>,
    game: Option<Res<GameStateSnapshot>>,
    mut clock: Local<SandboxVisualClock>,
    heroes: Query<(&Transform, &CombatStats), With<PlayerBody>>,
    joints: Query<&GlobalTransform>,
    mut capes: Query<(
        &mut Cape,
        &mut MeshMorphWeights,
        &ViewVisibility,
        &SkinnedMesh,
    )>,
) {
    let dt = clock.delta(&time, game.as_deref());
    if dt <= 0.0 {
        return;
    }
    for (mut cape, mut target, visible, skin) in &mut capes {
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
        // These Set 01 skins have an unrotated upperChest at joint 3.
        let Some(chest) = skin.joints.get(3).and_then(|e| joints.get(*e).ok()) else {
            continue;
        };
        if let MeshMorphWeights::Value { weights } = &mut *target {
            weights.copy_from_slice(&cape.motion.step(pose, chest.rotation(), dt));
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
        assert!(targets[1].position.y < 0.0);
        assert!(targets[6].position.z > 0.2);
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

    // Approximate central seam from the two Set 01 models. Evaluate the
    // same displacements as the vertex shader, then apply chest skinning.
    fn hem(chest: Quat, weights: [f32; SHAPES]) -> Vec3 {
        let p = Vec3::new(-0.2, 0.3, 0.38);
        let mut relative = p - Vec3::new(0.0, 1.15, 0.14);
        for (i, weight) in weights.into_iter().enumerate() {
            relative += offset(i, p, 1.0, 0.85) * weight;
        }
        chest * relative
    }

    #[test]
    fn gravity_keeps_the_hem_below_the_shoulders_even_in_the_sprint_pose() {
        let mut motion = Motion::default();
        let pose = Transform::default();
        for lean in [0.25, 0.5, 0.85, 0.97] {
            let chest = Quat::from_rotation_x(-lean);
            let edge = hem(chest, motion.step(&pose, chest, 1.0 / 60.0));
            assert!(edge.y < -0.75 && edge.z.abs() < 0.35, "{edge:?}");
        }
    }

    #[test]
    fn running_lifts_the_hem_turns_lag_and_stopping_settles() {
        for fps in [20, 60, 120] {
            let dt = 1.0 / fps as f32;
            let mut motion = Motion::default();
            let mut pose = Transform::default();
            let idle = Quat::from_rotation_x(-0.27);
            let sprint = Quat::from_rotation_x(-0.86);
            motion.step(&pose, idle, dt);
            for _ in 0..fps {
                pose.translation.z -= dt * shared::hero_balance::PLAYER_SPEED;
                motion.step(&pose, sprint, dt);
            }
            pose.translation.z -= dt * shared::hero_balance::PLAYER_SPEED;
            let running = hem(sprint, motion.step(&pose, sprint, dt));
            assert!(running.y < -0.25 && running.z > 0.5, "{running:?}");
            pose.rotation = Quat::from_rotation_y(1.0);
            let chest = pose.rotation * idle;
            for _ in 0..fps / 10 {
                motion.step(&pose, chest, dt);
            }
            assert!(motion.bend.w < -0.15);
            for _ in 0..fps {
                motion.step(&pose, chest, dt);
            }
            let stopped = hem(chest, motion.step(&pose, chest, dt));
            assert!(stopped.y < running.y - 0.12 && stopped.y < -0.75);
            pose.translation.x += 50.0;
            let warped = hem(chest, motion.step(&pose, chest, dt));
            assert!(warped.y < -0.75);
            assert_eq!(motion.velocity, Vec4::ZERO);
        }
    }
}
