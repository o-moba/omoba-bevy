//! Animated material for the authored Shard Causeway channel.
use bevy::{
    asset::{RenderAssetUsages, embedded_asset},
    gltf::GltfMaterialName,
    light::NotShadowCaster,
    material::OpaqueRendererMethod,
    mesh::{Indices, PrimitiveTopology, VertexAttributeValues},
    pbr::{ExtendedMaterial, MaterialExtension},
    prelude::*,
    render::render_resource::AsBindGroup,
    shader::ShaderRef,
};

use crate::{sprite::in_models3d, verdant3d::AramEnvironment};

type WaterMaterial = ExtendedMaterial<StandardMaterial, WaterSurface>;

#[derive(Asset, AsBindGroup, Reflect, Clone, Debug)]
struct WaterSurface {}

impl MaterialExtension for WaterSurface {
    fn fragment_shader() -> ShaderRef {
        "embedded://client/map_visuals/aram_river.wesl".into()
    }
}

#[derive(Component)]
struct HiddenStaticGlint;

pub(super) fn register(app: &mut App) {
    embedded_asset!(app, "aram_river.wesl");
    app.add_plugins(MaterialPlugin::<WaterMaterial>::default())
        .add_systems(
            PostUpdate,
            bind_water
                .before(bevy::transform::TransformSystems::Propagate)
                .run_if(in_models3d()),
        );
}

fn bind_water(
    mut commands: Commands,
    environments: Query<(), With<AramEnvironment>>,
    parents: Query<&ChildOf>,
    candidates: Query<
        (Entity, &GltfMaterialName, &Mesh3d),
        (
            With<MeshMaterial3d<StandardMaterial>>,
            Without<HiddenStaticGlint>,
        ),
    >,
    surfaces: Query<(), With<MeshMaterial3d<WaterMaterial>>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<WaterMaterial>>,
    mut water: Local<Option<Handle<WaterMaterial>>>,
) {
    if environments.is_empty() {
        return;
    }
    let mut surface_ready = !surfaces.is_empty();
    let mut glints = Vec::new();
    for (entity, name, mesh) in &candidates {
        if !matches!(name.0.as_str(), "Mint river" | "River glint")
            || !parents
                .iter_ancestors(entity)
                .any(|ancestor| environments.contains(ancestor))
        {
            continue;
        }
        if name.0 == "River glint" {
            glints.push(entity);
            continue;
        }
        let Some(channel) = meshes.get(&mesh.0).and_then(with_shore_coordinates) else {
            continue;
        };
        let material = water.get_or_insert_with(|| {
            materials.add(WaterMaterial {
                base: StandardMaterial {
                    perceptual_roughness: 0.30,
                    reflectance: 0.28,
                    opaque_render_method: OpaqueRendererMethod::Forward,
                    ..default()
                },
                extension: WaterSurface {},
            })
        });
        commands
            .entity(entity)
            .remove::<MeshMaterial3d<StandardMaterial>>()
            .insert((
                Mesh3d(meshes.add(channel)),
                MeshMaterial3d(material.clone()),
                NotShadowCaster,
            ));
        surface_ready = true;
    }
    if surface_ready {
        for glint in glints {
            commands
                .entity(glint)
                .insert((Visibility::Hidden, HiddenStaticGlint));
        }
    }
}

/// Resample the authored banks at matching Z coordinates. The shipped mesh
/// triangulates its outline as one polygon, so assigning bank UVs to its
/// existing vertices would mark entire same-bank triangles as shoreline.
fn with_shore_coordinates(source: &Mesh) -> Option<Mesh> {
    let VertexAttributeValues::Float32x3(positions) = source.attribute(Mesh::ATTRIBUTE_POSITION)?
    else {
        return None;
    };
    let mut banks = [Vec::new(), Vec::new()];
    for &position in positions {
        banks[usize::from(position[0] >= 0.0)].push(position);
    }
    for bank in &mut banks {
        bank.sort_unstable_by(|a, b| a[2].total_cmp(&b[2]));
        bank.dedup();
    }
    let [left, right] = &banks;
    if left.len() < 2
        || right.len() < 2
        || left.first()?[2] != right.first()?[2]
        || left.last()?[2] != right.last()?[2]
    {
        return None;
    }
    let mut stations: Vec<_> = banks.iter().flatten().map(|point| point[2]).collect();
    stations.sort_unstable_by(f32::total_cmp);
    stations.dedup();

    let mut vertices = Vec::with_capacity(stations.len() * 2);
    let mut coordinates = Vec::with_capacity(stations.len() * 2);
    let mut indices = Vec::with_capacity((stations.len() - 1) * 6);
    for (index, z) in stations.into_iter().enumerate() {
        vertices.extend([sample_bank(left, z), sample_bank(right, z)]);
        coordinates.extend([[0.0, 0.0], [0.0, 1.0]]);
        if index > 0 {
            let a = (index as u32 - 1) * 2;
            indices.extend([a, a + 2, a + 1, a + 1, a + 2, a + 3]);
        }
    }
    let normals = vec![[0.0, 1.0, 0.0]; vertices.len()];
    Some(
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vertices)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, coordinates)
        .with_inserted_indices(Indices::U32(indices)),
    )
}

fn sample_bank(bank: &[[f32; 3]], z: f32) -> [f32; 3] {
    let next = bank.partition_point(|point| point[2] < z).max(1);
    let [x0, y0, z0] = bank[next - 1];
    let [x1, y1, z1] = bank[next];
    let fraction = (z - z0) / (z1 - z0);
    [x0.lerp(x1, fraction), y0.lerp(y1, fraction), z]
}
