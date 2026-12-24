//! The player's profile card: the identity shown on the home screen, and the
//! screen that customizes it.
//!
//! The card is local-first. Career profiles (`ProfileSummary`) carry the facts
//! the server owns — nickname, rating, level, wins — while the card carries the
//! presentation the player chooses. It is stored next to the client
//! preferences in its own file so the preferences schema stays untouched.
//!
//! Text comes from the `card` dictionary (titles through `i18n::data`); the
//! customization screen is rebuilt on a language change.
// i18n-strict

use crate::ui::Button;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use shared::HeroClass;
use shared::career::ProfileSummary;
use std::path::PathBuf;

use super::AppScreen;
use super::widgets;
use crate::face_picture::FacePicture;
use crate::i18n::{Locale, data, tr, trf};
use crate::team::AvatarThumbnails;
use crate::ui::backdrop::{Backdrop, ScreenRoots};
use crate::ui::theme::{self, ButtonKind};
use crate::ui::widgets::{ButtonStyle, screen_button, screen_tile};
use crate::ui::{Activated, Pressable, TestId, UiAction, UiActionAppExt, UiSet};

const CARD_FILE: &str = "profile_card.json";

/// Titles a player can put on the card. The requirement is the number of
/// matches won; index 0 is always available. The names are ids (TestIds);
/// the shown text is `i18n::data::card_title(index)`.
pub const TITLES: [(&str, u32); 6] = [
    ("Newcomer", 0),           // i18n-allow
    ("Lane Regular", 5),       // i18n-allow
    ("Jungle Warden", 15),     // i18n-allow
    ("Tower Breaker", 30),     // i18n-allow
    ("Verdant Veteran", 60),   // i18n-allow
    ("Ancient Champion", 120), // i18n-allow
];

pub fn title_unlocked(index: usize, wins: u32) -> bool {
    TITLES.get(index).is_some_and(|(_, needed)| wins >= *needed)
}

/// Chosen presentation of the player's identity.
#[derive(Resource, Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct ProfileCard {
    /// The hero the card shows off.
    pub main_class: HeroClass,
    /// Avatar slug displayed on the card, if the player picked one.
    pub showcase_avatar: Option<String>,
    /// Index into [`theme::ACCENTS`].
    pub accent: usize,
    /// Index into [`TITLES`].
    pub title: usize,
}

impl Default for ProfileCard {
    fn default() -> Self {
        Self {
            main_class: HeroClass::default(),
            showcase_avatar: Some(HeroClass::default().default_avatar_slug().to_owned()),
            accent: 0,
            title: 0,
        }
    }
}

impl ProfileCard {
    pub(crate) fn save_favorite(&mut self, class: HeroClass) -> std::io::Result<()> {
        let mut updated = self.clone();
        updated.set_favorite(class);
        let path = card_path().ok_or(std::io::ErrorKind::NotFound)?;
        write_card(&path, &updated)?;
        *self = updated;
        Ok(())
    }

    fn set_favorite(&mut self, class: HeroClass) {
        // Follow the standard portrait, but preserve personal and late-loading card art.
        if self
            .showcase_avatar
            .as_deref()
            .is_none_or(|slug| slug == self.main_class.default_avatar_slug())
        {
            self.showcase_avatar = Some(class.default_avatar_slug().to_owned());
        }
        self.main_class = class;
    }

    pub(crate) fn portrait(&self, thumbnails: &AvatarThumbnails) -> Option<Handle<Image>> {
        self.showcase_avatar
            .as_ref()
            .and_then(|slug| thumbnails.0.get(slug))
            .cloned()
    }

    pub(crate) fn display_portrait(
        &self,
        thumbnails: &AvatarThumbnails,
        profile_photo: Option<&Handle<Image>>,
    ) -> Option<Handle<Image>> {
        profile_photo.cloned().or_else(|| self.portrait(thumbnails))
    }

    pub fn accent_color(&self) -> Color {
        theme::accent_color(self.accent)
    }

    /// The shown title, in the active language.
    pub fn title_text(&self, wins: u32) -> &'static str {
        if title_unlocked(self.title, wins) {
            data::card_title(self.title.min(TITLES.len() - 1))
        } else {
            data::card_title(0)
        }
    }

    /// Keeps a card read from disk inside the ranges the UI can render.
    ///
    /// The showcase avatar is only checked for shape, not for existence: owned
    /// and community avatars arrive with the store catalogue, which is still
    /// empty when the card loads. Dropping an unknown slug here would erase
    /// the player's choice on every launch. An avatar that never turns up
    /// simply renders without a portrait.
    pub fn sanitized(mut self) -> Self {
        self.accent = self.accent.min(theme::ACCENTS.len() - 1);
        self.title = self.title.min(TITLES.len() - 1);
        self.showcase_avatar = self.showcase_avatar.filter(|slug| plausible_slug(slug));
        self
    }
}

/// A slug the asset pipeline could have produced: short, lowercase, no path.
fn plausible_slug(slug: &str) -> bool {
    !slug.is_empty()
        && slug.len() <= 64
        && slug
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}

fn card_path() -> Option<PathBuf> {
    crate::platform::preferences_file_path(
        std::env::var("OMOBA_CLIENT_CONFIG_DIR").ok().as_deref(),
        crate::platform::preferences_directory(),
        CARD_FILE,
    )
}

/// Reads a card from disk. A missing, unreadable or malformed file is not an
/// error: the player simply gets the default card.
pub fn read_card(path: &std::path::Path) -> Option<ProfileCard> {
    let bytes = std::fs::read(path).ok()?;
    serde_json::from_slice::<ProfileCard>(&bytes)
        .ok()
        .map(ProfileCard::sanitized)
}

/// Writes a card, creating the preferences directory if it is missing.
pub fn write_card(path: &std::path::Path, card: &ProfileCard) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let bytes = serde_json::to_vec_pretty(card)
        .map_err(|error| std::io::Error::new(std::io::ErrorKind::InvalidData, error))?;
    let tmp = path.with_extension(format!(
        "{}.tmp",
        getrandom::u64().map_err(|_| std::io::ErrorKind::Other)?
    ));
    let result = std::fs::write(&tmp, bytes).and_then(|_| std::fs::rename(&tmp, path));
    if result.is_err() {
        let _ = std::fs::remove_file(tmp);
    }
    result
}

fn load_card(mut commands: Commands) {
    let card = card_path()
        .as_deref()
        .and_then(read_card)
        .unwrap_or_default();
    commands.insert_resource(card);
}

/// A saved showcase may belong to a registry that arrives after the bundled thumbnails.
fn load_missing_showcase(
    card: Res<ProfileCard>,
    assets: Res<AssetServer>,
    mut thumbnails: ResMut<AvatarThumbnails>,
) {
    let Some(slug) = &card.showcase_avatar else {
        return;
    };
    if thumbnails.0.contains_key(slug) {
        return;
    }
    let Some(path) = omoba_passport::avatars::avatar_definition(slug)
        .and_then(crate::passport::thumbnail_asset_path)
    else {
        return;
    };
    thumbnails.0.insert(slug.clone(), assets.load(path));
}

fn save_card(card: Res<ProfileCard>, mut ready: Local<bool>) {
    // The load system inserts the resource, which counts as a change; the
    // first frame must not write that back out.
    if !*ready {
        *ready = true;
        return;
    }
    if !card.is_changed() {
        return;
    }
    let Some(path) = card_path() else {
        return;
    };
    if let Err(error) = write_card(&path, card.as_ref()) {
        warn!("Failed to save the profile card: {error}");
    }
}

pub struct ProfileCardPlugin;

impl Plugin for ProfileCardPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ProfileCard>()
            .add_ui_action::<CardAction>()
            .add_systems(Startup, load_card)
            .add_systems(Update, save_card)
            .add_systems(
                Update,
                load_missing_showcase.run_if(bevy::time::common_conditions::on_real_timer(
                    std::time::Duration::from_secs(1),
                )),
            )
            .add_systems(OnEnter(AppScreen::Card), spawn_card_screen)
            .add_systems(
                Update,
                (card_actions, refresh_card_screen)
                    .chain()
                    .after(UiSet::Dispatch)
                    .run_if(in_state(AppScreen::Card)),
            )
            .add_systems(
                Update,
                relocalize_card_screen
                    .after(refresh_card_screen)
                    .run_if(in_state(AppScreen::Card)),
            );
    }
}

pub(super) const PROFILE_CARD_WIDTH: f32 = 320.0;

/// Renders the card itself. Shared by the home screen (read-only) and the
/// customization screen (live preview), so both always agree.
pub fn spawn_card(
    parent: &mut ChildSpawnerCommands,
    card: &ProfileCard,
    profile: Option<&ProfileSummary>,
    nickname: &str,
    portrait: Option<Handle<Image>>,
) {
    let accent = card.accent_color();
    let wins = profile.map_or(0, |profile| profile.wins);
    parent
        .spawn((
            Node {
                width: Val::Px(PROFILE_CARD_WIDTH),
                flex_direction: FlexDirection::Column,
                padding: UiRect::all(Val::Px(18.0)),
                row_gap: Val::Px(12.0),
                border: UiRect::left(Val::Px(3.0)),
                border_radius: BorderRadius::all(Val::Px(8.0)),
                ..default()
            },
            BackgroundColor(theme::TILE),
            BorderColor::all(accent),
            Name::new("ProfileCard"),
        ))
        .with_children(|card_node| {
            card_node
                .spawn(Node {
                    column_gap: Val::Px(14.0),
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|row| {
                    let mut avatar_node = row.spawn((
                        Node {
                            width: Val::Px(84.0),
                            height: Val::Px(84.0),
                            border: UiRect::left(Val::Px(3.0)),
                            border_radius: BorderRadius::all(Val::Px(42.0)),
                            ..default()
                        },
                        BackgroundColor(theme::TILE),
                        BorderColor::all(accent),
                        Name::new("ProfileCardPortrait"),
                    ));
                    if let Some(image) = portrait {
                        avatar_node.insert(ImageNode::new(image));
                    }
                    row.spawn((
                        Node {
                            flex_direction: FlexDirection::Column,
                            row_gap: Val::Px(4.0),
                            ..default()
                        },
                        Name::new("ProfileCardIdentity"),
                    ))
                    .with_children(|column| {
                        let name = profile.map_or(nickname, |profile| profile.nickname.as_str());
                        column.spawn(widgets::heading(name, 24.0));
                        column.spawn(widgets::label(card.title_text(wins), 14.0, accent));
                        let level = profile.map_or(1, ProfileSummary::level);
                        column.spawn(widgets::label(
                            &trf(
                                "card.level_class",
                                &[
                                    ("level", &level),
                                    ("hero", &data::hero_name(card.main_class)),
                                ],
                            ),
                            13.0,
                            theme::MUTED,
                        ));
                    });
                });
            let stats = match profile {
                Some(profile) => trf(
                    "card.stats",
                    &[
                        ("rating", &profile.rating),
                        ("matches", &profile.matches_played),
                        ("wins", &profile.wins),
                        ("losses", &profile.losses),
                    ],
                ),
                None => tr("card.not_loaded").to_owned(),
            };
            card_node.spawn(widgets::label(&stats, 13.0, theme::IVORY));
            if profile.is_some_and(ProfileSummary::newcomer) {
                card_node.spawn(widgets::label(
                    tr("card.newcomer_placement"),
                    12.0,
                    theme::MUTED,
                ));
            }
        });
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CardAction {
    Back,
    Class(HeroClass),
    Accent(usize),
    Title(usize),
    Showcase,
    ChoosePhoto,
    UseAvatarPortrait,
}

#[derive(Component)]
struct CardPreviewSlot;

/// The customization screen's root. A language change replaces its controls.
#[derive(Component)]
struct CardScreenRoot;

fn spawn_editable_card(
    slot: &mut ChildSpawnerCommands,
    card: &ProfileCard,
    career: &crate::career::CareerClient,
    thumbnails: &AvatarThumbnails,
    face: &FacePicture,
) {
    spawn_card(
        slot,
        card,
        career.view.profile.as_ref(),
        &career.nickname,
        card.display_portrait(thumbnails, face.profile_photo()),
    );
    let choose = screen_button(
        slot,
        if face.busy() {
            tr("collection.face.loading")
        } else {
            tr("card.photo.choose")
        },
        ButtonKind::Secondary,
        CardAction::ChoosePhoto,
        "CardChoosePhoto",
    );
    if face.busy() {
        slot.commands().entity(choose).insert(Pressable {
            disabled: true,
            ..default()
        });
    }
    if face.profile_photo().is_some() {
        screen_button(
            slot,
            tr("card.photo.use_avatar"),
            ButtonKind::Secondary,
            CardAction::UseAvatarPortrait,
            "CardUseAvatarPortrait",
        );
    }
    if let Some(error) = face.profile_error_key() {
        slot.spawn(widgets::label(tr(error), 13.0, theme::DANGER));
    }
}

fn spawn_card_screen(
    mut commands: Commands,
    roots: ScreenRoots<CardScreenRoot>,
    card: Res<ProfileCard>,
    career: Res<crate::career::CareerClient>,
    thumbnails: Res<AvatarThumbnails>,
    face: Res<FacePicture>,
    platform: Res<crate::ui::UiPlatform>,
) {
    let phone = platform.is_mobile();
    let form = theme::Form::of(phone);
    let wins = career
        .view
        .profile
        .as_ref()
        .map_or(0, |profile| profile.wins);
    roots
        .rebuild(
            &mut commands,
            CardScreenRoot,
            Some(Backdrop::arena(form, 104.0)),
        )
        .insert(widgets::screen_root(AppScreen::Card, "CardScreen"))
        .with_children(|root| {
            root.spawn(Node {
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|header| {
                header.spawn(widgets::heading(tr("card.title"), 30.0));
                header
                    .spawn(Node {
                        column_gap: Val::Px(8.0),
                        ..default()
                    })
                    .with_children(|actions| {
                        screen_button(
                            actions,
                            tr("card.button.avatars"),
                            ButtonKind::Secondary,
                            CardAction::Showcase,
                            "CardOpenCollection",
                        );
                        screen_button(
                            actions,
                            tr("common.back"),
                            ButtonKind::Secondary,
                            CardAction::Back,
                            "CardBack",
                        );
                    });
            });
            root.spawn((
                Node {
                    min_height: Val::ZERO,
                    flex_grow: 1.,
                    flex_basis: Val::ZERO,
                    column_gap: Val::Px(if phone { 12. } else { 24. }),
                    overflow: Overflow::scroll_y(),
                    ..default()
                },
                crate::ui::ScrollArea::phone_panel(),
            ))
            .with_children(|body| {
                body.spawn((
                    Node {
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(12.0),
                        ..default()
                    },
                    CardPreviewSlot,
                    Name::new("CardPreviewSlot"),
                ))
                .with_children(|slot| {
                    spawn_editable_card(slot, &card, &career, &thumbnails, &face);
                });
                body.spawn((
                    Node {
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(if phone { 8.0 } else { 18.0 }),
                        flex_grow: 1.0,
                        min_width: Val::ZERO,
                        flex_basis: Val::ZERO,
                        align_self: AlignSelf::FlexStart,
                        padding: UiRect::all(Val::Px(if phone { 12. } else { 20. })),
                        border_radius: BorderRadius::all(Val::Px(10.)),
                        border: UiRect::all(Val::Px(1.)),
                        ..default()
                    },
                    crate::ui::terrace::window_wash(),
                    BorderColor::all(theme::EDGE),
                    Name::new("CardEditors"),
                ))
                .with_children(|editors| {
                    editors.spawn(widgets::label(tr("card.main_hero"), 16.0, theme::MUTED));
                    editors
                        .spawn(Node {
                            column_gap: Val::Px(8.0),
                            flex_wrap: FlexWrap::Wrap,
                            row_gap: Val::Px(8.0),
                            ..default()
                        })
                        .with_children(|row| {
                            for class in HeroClass::ALL {
                                screen_tile(
                                    row,
                                    data::hero_name(class),
                                    class == card.main_class,
                                    CardAction::Class(class),
                                    format!("CardClass-{}", class.id()),
                                );
                            }
                        });
                    editors.spawn(widgets::label(tr("card.accent"), 16.0, theme::MUTED));
                    editors
                        .spawn(Node {
                            column_gap: Val::Px(8.0),
                            ..default()
                        })
                        .with_children(|row| {
                            for (index, (name, color)) in theme::ACCENTS.iter().enumerate() {
                                row.spawn((
                                    Button,
                                    Node {
                                        width: Val::Px(46.),
                                        height: Val::Px(46.),
                                        border: UiRect::all(Val::Px(if index == card.accent {
                                            3.0
                                        } else {
                                            1.0
                                        })),
                                        border_radius: BorderRadius::all(Val::Percent(50.0)),
                                        ..default()
                                    },
                                    BackgroundColor(*color),
                                    BorderColor::all(if index == card.accent {
                                        theme::IVORY
                                    } else {
                                        theme::PANEL_EDGE
                                    }),
                                    // The swatch is its own colour: no ButtonStyle.
                                    UiAction(CardAction::Accent(index)),
                                    TestId::new(format!("CardAccent-{name}")),
                                ));
                            }
                        });
                    editors.spawn(widgets::label(tr("card.title_heading"), 16.0, theme::MUTED));
                    editors
                        .spawn(Node {
                            column_gap: Val::Px(8.0),
                            row_gap: Val::Px(8.0),
                            flex_wrap: FlexWrap::Wrap,
                            ..default()
                        })
                        .with_children(|row| {
                            for (index, (name, needed)) in TITLES.iter().enumerate() {
                                let unlocked = wins >= *needed;
                                let title = data::card_title(index);
                                let text = if unlocked {
                                    title.to_owned()
                                } else {
                                    trf("card.title_locked", &[("title", &title), ("wins", needed)])
                                };
                                screen_tile(
                                    row,
                                    &text,
                                    index == card.title && unlocked,
                                    CardAction::Title(index),
                                    format!("CardTitle-{name}"),
                                );
                            }
                        });
                    editors.spawn(widgets::label(tr("card.showcase_hint"), 13.0, theme::MUTED));
                });
            });
        });
}

fn card_actions(
    mut card: ResMut<ProfileCard>,
    mut face: ResMut<FacePicture>,
    career: Res<crate::career::CareerClient>,
    mut next: ResMut<NextState<AppScreen>>,
    mut activated: MessageReader<Activated<CardAction>>,
) {
    let wins = career
        .view
        .profile
        .as_ref()
        .map_or(0, |profile| profile.wins);
    for Activated { action, .. } in activated.read() {
        match action {
            CardAction::Back => next.set(AppScreen::Home),
            CardAction::Showcase => next.set(AppScreen::Collection),
            CardAction::ChoosePhoto => face.pick_profile_photo(),
            CardAction::UseAvatarPortrait => face.clear_profile_photo(),
            CardAction::Class(class) => card.set_favorite(*class),
            CardAction::Accent(index) => card.accent = *index,
            CardAction::Title(index) => {
                if title_unlocked(*index, wins) {
                    card.title = *index;
                }
            }
        }
    }
}

/// Rebuilds the live preview whenever the card changes, so what the player
/// edits is exactly what the home screen will show.
fn refresh_card_screen(
    mut commands: Commands,
    card: Res<ProfileCard>,
    career: Res<crate::career::CareerClient>,
    thumbnails: Res<AvatarThumbnails>,
    face: Res<FacePicture>,
    slot: Query<Entity, With<CardPreviewSlot>>,
    mut tiles: Query<(&UiAction<CardAction>, &mut ButtonStyle)>,
    mut swatches: Query<(&UiAction<CardAction>, &mut Node, &mut BorderColor), Without<ButtonStyle>>,
) {
    if !card.is_changed() && !thumbnails.is_changed() && !face.is_changed() {
        return;
    }
    for (action, mut node, mut border) in &mut swatches {
        let CardAction::Accent(index) = action.0 else {
            continue;
        };
        let chosen = index == card.accent;
        node.border = UiRect::all(Val::Px(if chosen { 3.0 } else { 1.0 }));
        *border = BorderColor::all(if chosen {
            theme::IVORY
        } else {
            theme::PANEL_EDGE
        });
    }
    let wins = career
        .view
        .profile
        .as_ref()
        .map_or(0, |profile| profile.wins);
    for (action, mut button) in &mut tiles {
        let selected = match &action.0 {
            CardAction::Class(class) => *class == card.main_class,
            CardAction::Title(index) => *index == card.title && title_unlocked(*index, wins),
            _ => continue,
        };
        if button.selected != selected {
            button.selected = selected;
        }
    }
    let Ok(slot) = slot.single() else {
        return;
    };
    commands.entity(slot).despawn_related::<Children>();
    commands.entity(slot).with_children(|slot| {
        spawn_editable_card(slot, &card, &career, &thumbnails, &face);
    });
}

/// Rebuilds the customization screen when the language changes.
fn relocalize_card_screen(
    commands: Commands,
    card: Res<ProfileCard>,
    career: Res<crate::career::CareerClient>,
    thumbnails: Res<AvatarThumbnails>,
    face: Res<FacePicture>,
    platform: Res<crate::ui::UiPlatform>,
    locale: Option<Res<Locale>>,
    roots: ScreenRoots<CardScreenRoot>,
    mut last: Local<Option<u32>>,
) {
    let Some(generation) = locale.as_ref().map(|locale| locale.generation()) else {
        return;
    };
    let first = last.is_none();
    if last.replace(generation) == Some(generation) || first {
        return;
    }
    spawn_card_screen(commands, roots, card, career, thumbnails, face, platform);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles_unlock_by_wins_and_fall_back_when_locked() {
        assert!(title_unlocked(0, 0));
        assert!(!title_unlocked(3, 10));
        let card = ProfileCard {
            title: 3,
            ..Default::default()
        };
        assert_eq!(card.title_text(10), TITLES[0].0);
        assert_eq!(card.title_text(30), TITLES[3].0);
    }

    #[test]
    fn a_saved_card_comes_back_after_a_restart() {
        let directory = std::env::temp_dir().join(format!(
            "omoba-card-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|since| since.as_nanos())
                .unwrap_or_default()
        ));
        let path = directory.join(CARD_FILE);
        assert!(read_card(&path).is_none(), "nothing is stored yet");
        let saved = ProfileCard {
            main_class: HeroClass::Cleric,
            showcase_avatar: None,
            accent: 3,
            title: 1,
        };
        write_card(&path, &saved).expect("the card is written");
        assert_eq!(read_card(&path), Some(saved));
        // A corrupt file must not take the front end down with it.
        std::fs::write(&path, b"{ not json").expect("the file is replaced");
        assert!(read_card(&path).is_none());
        let _ = std::fs::remove_dir_all(&directory);
    }

    #[test]
    fn sanitizing_drops_unknown_avatars_and_clamps_indexes() {
        let card = ProfileCard {
            accent: 99,
            title: 99,
            showcase_avatar: Some("../../etc/passwd".into()),
            ..Default::default()
        }
        .sanitized();
        assert_eq!(card.accent, theme::ACCENTS.len() - 1);
        assert_eq!(card.title, TITLES.len() - 1);
        assert!(card.showcase_avatar.is_none());
    }

    #[test]
    fn a_store_avatar_the_catalogue_has_not_delivered_yet_survives_loading() {
        // Not in the shipped roster, and the store catalogue is empty in a test:
        // exactly the situation at startup for an owned or community avatar.
        let slug = "community-star-walker";
        assert!(omoba_passport::avatars::avatar_definition(slug).is_none());
        let card = ProfileCard {
            showcase_avatar: Some(slug.into()),
            ..Default::default()
        }
        .sanitized();
        assert_eq!(card.showcase_avatar.as_deref(), Some(slug));
        let mut thumbnails = AvatarThumbnails::default();
        assert_eq!(card.display_portrait(&thumbnails, None), None);
        let mut images = Assets::<Image>::default();
        let avatar = images.add(Image::default());
        let personal_photo = images.add(Image::default());
        thumbnails.0.insert(slug.into(), avatar.clone());
        assert_eq!(card.display_portrait(&thumbnails, None), Some(avatar));
        assert_eq!(
            card.display_portrait(&thumbnails, Some(&personal_photo)),
            Some(personal_photo)
        );
    }

    #[test]
    fn favorite_tracks_class_portraits_without_replacing_custom_card_art() {
        let mut card = ProfileCard::default();
        assert_eq!(
            card.showcase_avatar.as_deref(),
            Some(card.main_class.default_avatar_slug())
        );
        card.set_favorite(HeroClass::Mage);
        assert_eq!(
            card.showcase_avatar.as_deref(),
            Some(HeroClass::Mage.default_avatar_slug())
        );
        card.showcase_avatar = Some("community-star-walker".into());
        card.set_favorite(HeroClass::Ranger);
        assert_eq!(
            card.showcase_avatar.as_deref(),
            Some("community-star-walker")
        );
    }

    #[test]
    fn card_presses_apply_once_repaint_tiles_and_disabled_buttons_do_nothing() {
        use crate::ui::test_id::harness;
        let mut app = harness::kit_app();
        app.add_plugins(bevy::state::app::StatesPlugin)
            .init_state::<AppScreen>()
            .init_resource::<ProfileCard>()
            .init_resource::<FacePicture>()
            .init_resource::<crate::career::CareerClient>()
            .init_resource::<AvatarThumbnails>()
            .insert_resource(crate::ui::UiPlatform(crate::platform::UiProfile::Desktop))
            .add_ui_action::<CardAction>()
            .add_systems(Startup, spawn_card_screen)
            .add_systems(
                Update,
                (card_actions, refresh_card_screen)
                    .chain()
                    .after(UiSet::Dispatch),
            );
        app.update();
        assert!(harness::find(app.world_mut(), "CardChoosePhoto").is_some());
        let backdrop = crate::ui::backdrop::single_layer(&mut app);
        assert!(harness::find(app.world_mut(), "CardUseAvatarPortrait").is_none());
        let mage = format!("CardClass-{}", HeroClass::Mage.id());
        harness::press(app.world_mut(), &mage);
        app.update();
        assert_eq!(
            harness::drain_actions::<CardAction>(app.world_mut()),
            [CardAction::Class(HeroClass::Mage)]
        );
        assert_eq!(
            app.world().resource::<ProfileCard>().main_class,
            HeroClass::Mage
        );
        app.update();
        assert!(harness::drain_actions::<CardAction>(app.world_mut()).is_empty());
        let tile = harness::find(app.world_mut(), &mage).unwrap();
        assert!(app.world().get::<ButtonStyle>(tile).unwrap().selected);
        assert_eq!(
            app.world().get::<BackgroundColor>(tile).unwrap().0,
            theme::TILE_SELECTED
        );
        // A locked title is pressable but does not change the card.
        harness::press(app.world_mut(), &format!("CardTitle-{}", TITLES[5].0));
        app.update();
        assert_eq!(app.world().resource::<ProfileCard>().title, 0);
        let rogue = format!("CardClass-{}", HeroClass::Ranger.id());
        harness::set_disabled(app.world_mut(), &rogue, true);
        harness::press(app.world_mut(), &rogue);
        app.update();
        assert_eq!(
            app.world().resource::<ProfileCard>().main_class,
            HeroClass::Mage
        );
        harness::press(app.world_mut(), "CardAccent-Ember");
        app.update();
        assert_eq!(app.world().resource::<ProfileCard>().accent, 1);
        // Relocalization uses the full screen builder, unlike a tile press.
        use bevy::ecs::system::RunSystemOnce;
        app.world_mut().run_system_once(spawn_card_screen).unwrap();
        assert_eq!(crate::ui::backdrop::single_layer(&mut app), backdrop);
    }
}
