//! The stage starts with the illustrated pose on its original loadout only.
//! The live model stays available for rotation, greetings and custom looks.
use super::preview::AvatarPreview;
use crate::face_picture::{FaceChoice, FacePicture};
use bevy::prelude::*;
use shared::HeroClass;

#[derive(Component)]
pub(crate) struct StageModel;

#[derive(Component)]
pub(crate) struct Illustration;

pub(crate) fn poster(parent: &mut ChildSpawnerCommands) {
    parent.spawn((
        Node {
            position_type: PositionType::Absolute,
            top: Val::ZERO,
            height: Val::Percent(100.),
            ..default()
        },
        UiTransform::IDENTITY,
        ImageNode::default(),
        Visibility::Hidden,
        Illustration,
        Pickable::IGNORE,
    ));
}

pub(super) fn sync_stage_art(
    preview: Res<AvatarPreview>,
    face: Option<Res<FacePicture>>,
    assets: Option<Res<AssetServer>>,
    mut posters: Query<
        (&mut ImageNode, &mut Node, &mut Visibility, &mut UiTransform),
        With<Illustration>,
    >,
    mut models: Query<&mut Visibility, (With<StageModel>, Without<Illustration>)>,
    mut cached: Local<Option<[Handle<Image>; 2]>>,
) {
    if posters.is_empty() {
        return;
    }
    let Some(assets) = assets else { return };
    let handles = cached.get_or_insert_with(|| {
        ["warrior", "mage"].map(|id| assets.load(format!("ui/terrace/lead-{id}.webp")))
    });
    let custom = face
        .as_deref()
        .is_some_and(|f| !matches!(f.choice(), FaceChoice::Loop(0)));
    let shown = [HeroClass::Warrior, HeroClass::Mage]
        .into_iter()
        .position(|hero| {
            preview.showing_illustration()
                && !custom
                && preview.slug.as_deref() == Some(hero.default_avatar_slug())
        })
        .filter(|i| assets.is_loaded_with_dependencies(&handles[*i]));
    for (mut art, mut node, mut visible, mut transform) in &mut posters {
        if let Some(i) = shown {
            if art.image != handles[i] {
                art.image = handles[i].clone();
                node.aspect_ratio = Some(if i == 0 { 1. } else { 1135. / 1384. });
                transform.translation =
                    Val2::new(Val::Percent(if i == 0 { 5. } else { 0. }), Val::ZERO);
            }
            visible.set_if_neq(Visibility::Inherited);
        } else {
            visible.set_if_neq(Visibility::Hidden);
        }
    }
    for mut visible in &mut models {
        visible.set_if_neq(if shown.is_none() {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}
