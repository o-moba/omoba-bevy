//! Personal face controls alongside the collection's live avatar preview.
// i18n-strict

use bevy::prelude::*;

use super::{CollectionDrag, widgets};
use crate::face_picture::{FaceChoice, FacePicture};
use crate::frontend::preview::AvatarPreview;
use crate::i18n::{Localized, tr};
use crate::ui::theme;
use crate::ui::widgets::{ButtonStyle, compact_screen_tile};
use crate::ui::{Activated, UiAction};
use crate::world::LocalFacePortrait;

#[derive(Clone, Copy, Debug)]
pub(super) enum Action {
    Profile,
    Saved,
    Black,
    PickImage,
}

impl Action {
    fn choice(self) -> Option<FaceChoice> {
        match self {
            Self::Profile => Some(FaceChoice::Profile),
            Self::Saved => Some(FaceChoice::Custom),
            Self::Black => Some(FaceChoice::Black),
            Self::PickImage => None,
        }
    }
}

#[derive(Component)]
pub(super) struct FaceStatus;

#[derive(Component)]
pub(super) struct FaceSwatch;

pub(super) fn spawn(grid: &mut ChildSpawnerCommands, phone: bool) {
    grid.spawn(Node {
        align_items: AlignItems::Center,
        column_gap: Val::Px(12.0),
        flex_shrink: 0.0,
        ..default()
    })
    .with_children(|row| {
        let edge = Val::Px(if phone { 44.0 } else { 68.0 });
        row.spawn((
            FaceSwatch,
            ImageNode::solid_color(Color::BLACK),
            Node {
                width: edge,
                height: edge,
                border: UiRect::all(Val::Px(1.0)),
                ..default()
            },
            BorderColor::all(theme::PANEL_EDGE),
        ));
        row.spawn(widgets::heading(
            Localized::new("collection.face.title"),
            17.0,
        ));
    });
    grid.spawn(Node {
        flex_direction: FlexDirection::Row,
        flex_wrap: FlexWrap::Wrap,
        column_gap: Val::Px(6.0),
        row_gap: Val::Px(6.0),
        flex_shrink: 0.0,
        ..default()
    })
    .with_children(|buttons| {
        for (action, label, id) in [
            (Action::Profile, "collection.face.profile", "FaceUseProfile"),
            (Action::Saved, "collection.face.saved", "FaceUseSaved"),
            (Action::Black, "collection.face.black", "FaceBlack"),
            (Action::PickImage, "collection.face.pick", "FaceChooseImage"),
        ] {
            compact_screen_tile(buttons, Localized::new(label), false, action, id, phone);
        }
    });
    grid.spawn((widgets::label("", 13.0, theme::MUTED), FaceStatus));
}

pub(super) fn handle(
    mut actions: MessageReader<Activated<Action>>,
    drag: Res<CollectionDrag>,
    mut face: ResMut<FacePicture>,
) {
    for Activated { action, .. } in actions.read() {
        if drag.block_actions {
            continue;
        }
        if let Some(choice) = action.choice() {
            face.choose(choice);
        } else {
            face.pick_file();
        }
    }
}

pub(super) fn refresh(
    face: Res<FacePicture>,
    portrait: Res<LocalFacePortrait>,
    preview: Res<AvatarPreview>,
    gltfs: Res<Assets<Gltf>>,
    mut buttons: Query<(&UiAction<Action>, &mut ButtonStyle, &mut Node)>,
    mut swatches: Query<&mut ImageNode, With<FaceSwatch>>,
    mut labels: Query<(&mut Text, &mut TextColor), With<FaceStatus>>,
) {
    for mut swatch in &mut swatches {
        let image = portrait.0.clone().unwrap_or_default();
        let tint = if portrait.0.is_some() {
            Color::WHITE
        } else {
            Color::BLACK
        };
        if swatch.image != image || swatch.color != tint {
            swatch.image = image;
            swatch.color = tint;
        }
    }
    for (action, mut style, mut node) in &mut buttons {
        if matches!(action.0, Action::Saved) {
            let visible = if face.has_custom_photo() {
                Display::Flex
            } else {
                Display::None
            };
            if node.display != visible {
                node.display = visible;
            }
        }
        let selected = action.0.choice() == Some(face.choice());
        if style.selected != selected {
            style.selected = selected;
        }
    }
    for (mut line, mut color) in &mut labels {
        let error = face.error_key();
        let key = if let Some(key) = error {
            Some(key)
        } else if face.busy() {
            Some("collection.face.loading")
        } else if preview.supports_face_picture(&gltfs) == Some(false) {
            Some("collection.face.unsupported")
        } else if face.choice() == FaceChoice::Profile && !face.has_profile_photo() {
            Some("collection.face.empty_profile")
        } else {
            None
        };
        let value = key.map(tr).unwrap_or("");
        if line.0 != value {
            line.0 = value.to_owned();
        }
        let tint = if error.is_some() {
            theme::GOLD
        } else {
            theme::MUTED
        };
        if color.0 != tint {
            color.0 = tint;
        }
    }
}
