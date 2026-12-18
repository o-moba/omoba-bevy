//! Personal face controls alongside the collection's live avatar preview.
// i18n-strict

use bevy::prelude::*;

use super::{CollectionDrag, widgets};
use crate::face_picture::{FaceChoice, FacePicture, IMPORTED, bundled};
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
    Loop(u8),
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    Import,
}

impl Action {
    fn choice(self) -> Option<FaceChoice> {
        match self {
            Self::Profile => Some(FaceChoice::Profile),
            Self::Saved => Some(FaceChoice::Custom),
            Self::Black => Some(FaceChoice::Black),
            Self::Loop(slot) => Some(FaceChoice::Loop(slot)),
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            Self::Import => None,
            Self::PickImage => None,
        }
    }
}

#[derive(Component)]
pub(super) struct FaceStatus;

#[derive(Component)]
pub(super) struct FaceSwatch;

#[derive(Component)]
pub(super) struct Thumbnail(u8);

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
        flex_wrap: FlexWrap::Wrap,
        column_gap: Val::Px(5.),
        row_gap: Val::Px(5.),
        flex_shrink: 0.,
        ..default()
    })
    .with_children(|row| {
        for i in (0..bundled().len() as u8).chain([IMPORTED]) {
            let side = Val::Px(if phone { 48. } else { 70. });
            row.spawn(crate::ui::widgets::button_bundle(
                Node {
                    width: side,
                    height: side,
                    padding: UiRect::all(Val::Px(4.)),
                    border_radius: BorderRadius::all(Val::Px(9.)),
                    ..default()
                },
                theme::ButtonKind::Tile,
                Action::Loop(i),
                crate::ui::TestId::new(format!("FaceLoop-{i}")),
            ))
            .with_child((
                Thumbnail(i),
                ImageNode::solid_color(Color::BLACK),
                Node {
                    width: Val::Percent(100.),
                    height: Val::Percent(100.),
                    border_radius: BorderRadius::all(Val::Px(6.)),
                    ..default()
                },
            ));
        }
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
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            (Action::Import, "collection.face.import", "FaceImport"),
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
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        if matches!(action, Action::Import) {
            face.pick_animation();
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
    time: Res<Time<Real>>,
    mut thumbs: Query<(&Thumbnail, &mut ImageNode), Without<FaceSwatch>>,
    mut swatches: Query<&mut ImageNode, With<FaceSwatch>>,
    mut labels: Query<(&mut Text, &mut TextColor), With<FaceStatus>>,
) {
    for (slot, mut thumb) in &mut thumbs {
        if let Some(image) = face.loop_frame(slot.0, time.elapsed().as_millis() as u64)
            && thumb.image != *image
        {
            thumb.image = image.clone();
            thumb.color = Color::WHITE;
        }
    }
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
        if matches!(action.0, Action::Saved | Action::Loop(IMPORTED)) {
            let available = match action.0 {
                Action::Saved => face.has_custom_photo(),
                _ => face.has_import(),
            };
            let visible = if available {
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
        let value = key
            .map(tr)
            .unwrap_or_else(|| face.loop_name().unwrap_or(""));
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
