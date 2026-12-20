//! Put a player's portrait on the mesh explicitly authored as the face display.
use bevy::{gltf::GltfMaterialName, prelude::*, world_serialization::WorldAssetRoot};

use crate::{player::Player, team_vision::ConcealedMaterial};

pub(crate) const FACE_MATERIAL_NAME: &str = "OMOBA_Face";

/// Ready-to-display image chosen for this installation's player and their previews.
#[derive(Resource, Default)]
pub(crate) struct LocalFacePortrait(pub Option<Handle<Image>>);

/// A model outside the match (collection preview or the viewer's lobby slot).
#[derive(Component)]
pub(crate) struct LocalFaceModel;

/// Remote stage slots use only bundled public artwork, never a profile slot.
#[derive(Component)]
pub(crate) struct PublicFaceModel(pub shared::HeroClass);

fn public_slot(hero: shared::HeroClass) -> u8 {
    // The seven original bundled expressions have stable save-file indices.
    (shared::HeroClass::ALL
        .iter()
        .position(|h| *h == hero)
        .unwrap_or_default()
        % 7) as u8
}

#[derive(Component, Default)]
struct FaceSurface(Option<FaceBinding>);

struct FaceBinding {
    original: Handle<StandardMaterial>,
    personalized: Handle<StandardMaterial>,
    image: AssetId<Image>,
}

#[derive(SystemSet, Clone, Debug, Hash, PartialEq, Eq)]
pub(crate) struct FaceMaterialSystems;

pub(super) fn register(app: &mut App) {
    app.init_resource::<LocalFacePortrait>().add_systems(
        PostUpdate,
        (discover_face_surfaces, sync_face_materials)
            .chain()
            .in_set(FaceMaterialSystems),
    );
}

fn discover_face_surfaces(
    mut commands: Commands,
    primitives: Query<
        (Entity, &GltfMaterialName),
        (
            With<MeshMaterial3d<StandardMaterial>>,
            Without<FaceSurface>,
            Or<(
                Changed<GltfMaterialName>,
                Added<MeshMaterial3d<StandardMaterial>>,
            )>,
        ),
    >,
) {
    for (entity, name) in &primitives {
        if name.0 == FACE_MATERIAL_NAME {
            commands.entity(entity).insert(FaceSurface::default());
        }
    }
}

fn sync_face_materials(
    mut commands: Commands,
    local: Res<LocalFacePortrait>,
    images: Res<Assets<Image>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    parents: Query<&ChildOf>,
    pictures: Option<Res<crate::face_picture::FacePicture>>,
    owners: Query<
        (
            Has<Player>,
            Has<LocalFaceModel>,
            Option<&PublicFaceModel>,
            Option<&crate::net::NetworkHeroClass>,
        ),
        With<WorldAssetRoot>,
    >,
    mut surfaces: Query<(
        Entity,
        Option<&GltfMaterialName>,
        &mut MeshMaterial3d<StandardMaterial>,
        &mut FaceSurface,
        Option<&ConcealedMaterial>,
    )>,
) {
    for (entity, name, mut binding, mut surface, concealed) in &mut surfaces {
        let is_face = name.is_some_and(|name| name.0 == FACE_MATERIAL_NAME);
        if !is_face {
            commands.entity(entity).remove::<FaceSurface>();
        }
        // Stop at the nearest scene; a separately attached prop is its own model.
        let owner = std::iter::once(entity)
            .chain(parents.iter_ancestors(entity))
            .find_map(|ancestor| owners.get(ancestor).ok());
        let desired = owner
            .and_then(|(is_player, is_preview, stage, network)| {
                if is_player || is_preview {
                    // A deliberately blank local face must stay blank.
                    return local.0.as_ref();
                }
                let hero = stage.map(|s| s.0).or_else(|| network.map(|n| n.0))?;
                pictures.as_ref()?.loop_frame(public_slot(hero), 0)
            })
            .filter(|image| is_face && images.contains(image.id()));
        // The fog system may be displaying a faded copy of our material.
        let underlying = concealed.map_or(&binding.0, |c| c.unfaded(&binding.0));
        let Some(image) = desired else {
            if let Some(previous) = surface.0.take()
                && previous.personalized == *underlying
            {
                binding.0 = previous.original;
            }
            continue;
        };
        // Frame changes reuse the per-surface copy. Concealment keeps a
        // separate faded material that must follow the same animation.
        if let Some(previous) = &mut surface.0
            && previous.personalized == *underlying
            && previous.image != image.id()
        {
            if let Some(mut mat) = materials.get_mut(underlying) {
                mat.base_color_texture = Some(image.clone());
            } else {
                continue;
            }
            if binding.0 != *underlying
                && let Some(mut faded) = materials.get_mut(&binding.0)
            {
                faded.base_color_texture = Some(image.clone());
            }
            previous.image = image.id();
            continue;
        }
        if let Some(previous) = &surface.0
            && previous.image == image.id()
        {
            if previous.personalized == *underlying {
                continue;
            }
            // The scene spawner can restore its initial glTF material after Update.
            if previous.original == *underlying {
                binding.0 = previous.personalized.clone();
                continue;
            }
        }
        let original = surface
            .0
            .as_ref()
            .filter(|previous| previous.personalized == *underlying)
            .map_or(underlying, |previous| &previous.original)
            .clone();
        let Some(mut personalized) = materials.get(&original).cloned() else {
            continue;
        };
        personalized.base_color_texture = Some(image.clone());
        personalized.base_color = Color::WHITE;
        personalized.unlit = true;
        let personalized = materials.add(personalized);
        binding.0 = personalized.clone();
        surface.0 = Some(FaceBinding {
            original,
            personalized,
            image: image.id(),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn peer_portraits_never_select_a_private_slot() {
        let mut slots = std::collections::BTreeSet::new();
        for hero in shared::HeroClass::ALL {
            let slot = public_slot(hero);
            assert!(usize::from(slot) < crate::face_picture::bundled().len());
            slots.insert(slot);
        }
        assert_eq!(slots.len(), 7);
    }

    #[test]
    fn local_texture_applies_when_ready_and_never_changes_a_shared_or_unrelated_material() {
        let mut app = App::new();
        app.init_resource::<Assets<StandardMaterial>>()
            .init_resource::<Assets<Image>>();
        register(&mut app);
        let source = app
            .world_mut()
            .resource_mut::<Assets<StandardMaterial>>()
            .add(StandardMaterial::default());
        let image = app.world().resource::<Assets<Image>>().reserve_handle();
        app.world_mut().resource_mut::<LocalFacePortrait>().0 = Some(image.clone());
        let player = app
            .world_mut()
            .spawn((WorldAssetRoot(default()), Player))
            .id();
        let remote = app.world_mut().spawn(WorldAssetRoot(default())).id();
        let preview = app
            .world_mut()
            .spawn((WorldAssetRoot(default()), LocalFaceModel))
            .id();
        let prop = app
            .world_mut()
            .spawn((WorldAssetRoot(default()), ChildOf(player)))
            .id();
        let mut primitive = |parent, name: &str| {
            app.world_mut()
                .spawn((
                    ChildOf(parent),
                    GltfMaterialName(name.into()),
                    MeshMaterial3d(source.clone()),
                ))
                .id()
        };
        let face = primitive(player, FACE_MATERIAL_NAME);
        let other = primitive(remote, FACE_MATERIAL_NAME);
        let preview = primitive(preview, FACE_MATERIAL_NAME);
        let shadow = primitive(player, "OMOBA_Face_Shadow");
        let prop = primitive(prop, FACE_MATERIAL_NAME);
        let current = |app: &App, entity| {
            app.world()
                .get::<MeshMaterial3d<StandardMaterial>>(entity)
                .unwrap()
                .0
                .clone()
        };
        app.update();
        assert_eq!(current(&app, face), source);
        app.world_mut()
            .resource_mut::<Assets<Image>>()
            .insert(image.id(), Image::default())
            .unwrap();
        app.update();
        let personalized = current(&app, face);
        let materials = app.world().resource::<Assets<StandardMaterial>>();
        assert_ne!(personalized, current(&app, preview));
        for visible in [&personalized, &current(&app, preview)] {
            let mat = materials.get(visible).unwrap();
            assert!(mat.unlit);
            assert_eq!(mat.base_color_texture.as_ref(), Some(&image));
        }
        assert!(materials.get(&source).unwrap().base_color_texture.is_none());
        for untouched in [shadow, other, prop] {
            assert_eq!(current(&app, untouched), source);
        }
        app.world_mut()
            .entity_mut(face)
            .insert(MeshMaterial3d(source.clone()));
        app.update();
        assert_eq!(current(&app, face), personalized);
        let next = app
            .world_mut()
            .resource_mut::<Assets<Image>>()
            .add(Image::default());
        app.world_mut().resource_mut::<LocalFacePortrait>().0 = Some(next.clone());
        app.update();
        assert_eq!(current(&app, face), personalized);
        assert_eq!(
            app.world()
                .resource::<Assets<StandardMaterial>>()
                .get(&personalized)
                .unwrap()
                .base_color_texture
                .as_ref(),
            Some(&next)
        );
        app.world_mut().resource_mut::<LocalFacePortrait>().0 = None;
        app.update();
        assert_eq!(current(&app, face), source);
        assert_eq!(current(&app, preview), source);
    }
}
