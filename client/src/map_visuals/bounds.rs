use bevy::{mesh::VertexAttributeValues, prelude::*};

#[derive(Clone, Copy, Debug)]
pub(super) struct MeshBounds {
    pub(super) min: Vec3,
    pub(super) max: Vec3,
    pub(super) meshes: usize,
}

impl MeshBounds {
    pub(super) fn fit_group(self, min: Vec3, max: Vec3) -> Option<Transform> {
        let scale = (self.max - self.min) / (max - min);
        if !scale.is_finite() || scale.min_element() < 0.25 || scale.max_element() > 4.0 {
            return None;
        }
        // Fit to each instance before applying its authored rotation and scale.
        // This preserves the footprint and ground plane of variants in a group.
        Some(Transform::from_translation(self.min - min * scale).with_scale(scale))
    }

    pub(super) fn collision_compatible(self, other: Self) -> bool {
        let own = self.max - self.min;
        let new = other.max - other.min;
        let center_delta = ((self.max + self.min) - (other.max + other.min)) * 0.5;
        [0, 2].into_iter().all(|axis| {
            own[axis] > 0.01
                && (0.85..=1.15).contains(&(new[axis] / own[axis]))
                && center_delta[axis].abs() <= 0.25
        }) && (self.min.y - other.min.y).abs() <= 0.25
    }
}

/// Bounds in the target root's local frame, including intermediate node TRS.
pub(super) fn drawable_bounds(
    root: Entity,
    children: &Query<&Children>,
    nodes: &Query<(&Transform, Option<&ChildOf>)>,
    drawables: &Query<&Mesh3d>,
    meshes: &Assets<Mesh>,
) -> Option<MeshBounds> {
    let mut result = MeshBounds {
        min: Vec3::splat(f32::INFINITY),
        max: Vec3::splat(f32::NEG_INFINITY),
        meshes: 0,
    };
    for entity in children.iter_descendants(root) {
        let Ok(handle) = drawables.get(entity) else {
            continue;
        };
        let mesh = meshes.get(&handle.0)?;
        let VertexAttributeValues::Float32x3(points) = mesh.attribute(Mesh::ATTRIBUTE_POSITION)?
        else {
            return None;
        };
        if points.is_empty() {
            return None;
        }
        let mut matrix = Mat4::IDENTITY;
        let mut current = entity;
        let mut reached = false;
        for _ in 0..32 {
            if current == root {
                reached = true;
                break;
            }
            let (transform, parent) = nodes.get(current).ok()?;
            matrix = transform.to_matrix() * matrix;
            current = parent?.parent();
        }
        if !reached {
            return None;
        }
        for point in points {
            let point = matrix.transform_point3(Vec3::from_array(*point));
            if !point.is_finite() {
                return None;
            }
            result.min = result.min.min(point);
            result.max = result.max.max(point);
        }
        result.meshes += 1;
    }
    (result.meshes > 0).then_some(result)
}
