//! Avatar collection: every avatar the player can look at, with a live 3D
//! preview, animation switching and the showcase/loadout choices.
//!
//! Text comes from the `collection` dictionary: the header is `Localized`, the
//! grid and the detail panel rebuild on a language change. Avatar names,
//! collections, authors, licences and clip names are data and stay as authored.
// i18n-strict

use crate::ui::{
    Button,
    viewport::{MenuViewport, Viewport},
};
use bevy::input::mouse::MouseMotion;
use bevy::input::touch::{TouchInput, TouchPhase};
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use omoba_passport::avatars::AvatarDefinition;
use shared::{HeroClass, handheld::HandheldSelection};

use super::AppScreen;
use super::card::ProfileCard;
use super::preview::{AvatarPreview, PreviewStatus};
use super::widgets;
use crate::i18n::{Locale, Localized, data, tr, trf};
use crate::team::{AvatarThumbnails, TeamSelection};
use crate::ui::kit_assets::{CoverImage, Frame, Icon, KitImage};
use crate::ui::living_background::{self, LivingBands, LivingScene};
use crate::ui::portrait_grid::PortraitGrid;
use crate::ui::theme::{self, ButtonKind};
use crate::ui::widgets::{ButtonStyle, compact_screen_tile, screen_button, screen_tile};
use crate::ui::{Activated, TestId, UiAction, UiActionAppExt, UiSet};

mod face;

pub use crate::passport::AvatarCatalogueSource as AvatarSource;

pub struct CollectionScreenPlugin;

impl Plugin for CollectionScreenPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<CollectionDrag>()
            .init_resource::<CollectionFilter>()
            .add_ui_action::<CollectionAction>()
            .add_ui_action::<face::Action>()
            .add_systems(OnEnter(AppScreen::Collection), spawn_collection)
            .add_systems(OnExit(AppScreen::Collection), clear_collection_drag)
            .add_systems(
                PostUpdate,
                (layout_collection, fit_catalogue_tiles)
                    .before(bevy::ui::UiSystems::Layout)
                    .run_if(in_state(AppScreen::Collection)),
            )
            .add_systems(
                Update,
                (
                    refresh_collection_catalogue,
                    refresh_connection_labels,
                    drag_to_rotate,
                    collection_actions,
                    face::handle,
                    face::refresh,
                    refresh_collection_details,
                )
                    .chain()
                    .after(UiSet::Dispatch)
                    .run_if(in_state(AppScreen::Collection)),
            );
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum CollectionAction {
    Back,
    Select(String),
    Clip(usize),
    ToggleSpin,
    Showcase,
    Equip,
    Refresh,
    ConnectAccount,
    ConnectWallet,
    Filter(CollectionFilter),
    Handheld(shared::handheld::HandheldSelection),
}

#[derive(Resource, Default, Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum CollectionFilter {
    #[default]
    All,
    Included,
    Studio,
    Weapons,
    Face,
}

impl CollectionFilter {
    /// The tabs (value, label key, test id) a build offers; Studio only with Ekza.
    fn tabs(ekza: bool) -> Vec<(Self, &'static str, &'static str)> {
        let mut tabs = vec![
            (Self::All, "collection.all", "CollectionAll"),
            (Self::Weapons, "collection.weapons", "CollectionWeapons"),
            (Self::Face, "collection.face.tab", "CollectionFace"),
            (Self::Included, "collection.included", "CollectionIncluded"),
        ];
        if ekza {
            tabs.push((Self::Studio, "collection.studio", "CollectionStudio"));
        }
        tabs
    }
}

/// The avatar sections a build lists, in order: the shipped roster (`true`),
/// then, with Ekza, Ekza Studio (`false`). Shared with the draft picker.
pub(super) fn avatar_sections(ekza: bool) -> &'static [bool] {
    if ekza { &[true, false] } else { &[true] }
}

#[derive(Component)]
struct PreviewSurface;

/// The scrolling avatar grid.
#[derive(Component)]
struct CollectionGrid;

#[derive(Component)]
struct CatalogueRevision(u64);

#[derive(Component)]
struct ClipRow;

#[derive(Component)]
struct DetailPanel;

#[derive(Component)]
struct CatalogueTiles(Option<(f32, f32, usize)>);

#[derive(Component)]
struct CatalogueViewport;

/// Measure the scrolling body and every section separately. Studio entries
/// can arrive after the initial layout, with a different number of tiles.
fn fit_catalogue_tiles(
    windows: Query<&Window, With<PrimaryWindow>>,
    mut sections: Query<(&ComputedNode, &ChildOf, Ref<Children>, &mut CatalogueTiles)>,
    bodies: Query<&ComputedNode, With<CatalogueViewport>>,
    mut tiles: Query<&mut Node, With<Button>>,
) {
    let compact = windows.single().is_ok_and(|w| w.height() < 600.);
    for (section, parent, children, mut last) in &mut sections {
        let Ok(view) = bodies.get(parent.parent()) else {
            continue;
        };
        let width = section.unrounded_size().x * section.inverse_scale_factor();
        if width <= 0. {
            continue;
        }
        let height = if compact {
            ((view.unrounded_size().y * view.inverse_scale_factor() - 8.) * 0.5).clamp(76., 114.)
        } else {
            146.
        };
        let bounds = (width, height, children.len());
        if last.0 == Some(bounds) && !children.is_changed() {
            continue;
        }
        last.0 = Some(bounds);
        let plan = PortraitGrid::new(
            width,
            8.,
            if compact { 90. } else { 124. },
            children.len(),
            usize::MAX,
        );
        for (i, entity) in children.iter().enumerate() {
            if let Ok(mut node) = tiles.get_mut(entity) {
                plan.fit(&mut node, i, height);
            }
        }
    }
}

#[derive(Component)]
enum CollectionPart {
    Root,
    Surface,
    Clips,
    Details,
    Grid,
    Preview,
}

fn layout_collection(
    menu: MenuViewport,
    mut nodes: Query<(Ref<CollectionPart>, &mut Node)>,
    mut previous: Local<Option<(Viewport, bool)>>,
) {
    let Some(window) = menu.window() else { return };
    let compact = window.height() < 600.;
    let view = menu.current();
    let resized = previous.replace((view, compact)) != Some((view, compact));
    let crate::mobile_controls::MobileSafeInsets {
        left,
        right,
        top,
        bottom,
    } = view.safe;
    for (part, mut node) in &mut nodes {
        if !resized && !part.is_changed() {
            continue;
        }
        match *part {
            CollectionPart::Root => {
                node.padding = if compact {
                    UiRect {
                        left: Val::Px((left + 8.).max(32.)),
                        right: Val::Px((right + 8.).max(32.)),
                        top: Val::Px((top + 2.).max(12.)),
                        bottom: Val::Px((bottom + 2.).max(12.)),
                    }
                } else {
                    UiRect::axes(Val::Px(32.), Val::Px(28.))
                };
                node.row_gap = Val::Px(if compact { 8.0 } else { 20.0 });
            }
            CollectionPart::Surface => {
                node.height = if compact {
                    Val::Px((view.available().y - 190.).max(80.))
                } else {
                    Val::Auto
                };
                node.flex_grow = if compact { 0.0 } else { 1.0 };
                node.min_height = Val::Px(100.0);
                node.max_height = Val::Px(580.0);
                node.flex_shrink = 0.0;
            }
            CollectionPart::Clips => {
                node.display = if compact {
                    Display::None
                } else {
                    Display::Flex
                };
                node.max_height = Val::Auto;
                node.flex_shrink = 0.0;
                node.overflow = Overflow::visible();
            }
            CollectionPart::Details => {
                node.row_gap = Val::Px(if compact { 2.0 } else { 8.0 });
                node.flex_shrink = 0.0;
            }
            CollectionPart::Grid => {
                node.width = Val::Percent(if compact { 60. } else { 49. });
                node.padding = UiRect::all(Val::Px(if compact { 8.0 } else { 20.0 }));
            }
            CollectionPart::Preview => {
                node.padding = UiRect::all(Val::Px(if compact { 8.0 } else { 20.0 }));
            }
        }
    }
}

/// Same ordering and approved membership as the pre-match picker.
pub fn collection_entries() -> Vec<(AvatarDefinition, AvatarSource)> {
    crate::passport::avatar_catalogue()
        .entries
        .into_iter()
        .map(|entry| (entry.avatar, entry.source))
        .collect()
}

fn ensure_thumbnails(asset_server: &AssetServer, thumbnails: &mut AvatarThumbnails) {
    for entry in crate::passport::avatar_catalogue().entries {
        if let Some(path) = crate::passport::thumbnail_asset_path(&entry.avatar) {
            thumbnails
                .0
                .insert(entry.avatar.slug.clone(), asset_server.load(path));
        }
    }
}

fn spawn_catalogue_grid(
    grid: &mut ChildSpawnerCommands,
    catalogue: &crate::passport::AvatarCatalogue,
    selected: Option<&str>,
    thumbnails: &AvatarThumbnails,
    phone: bool,
    filter: CollectionFilter,
    selection: &TeamSelection,
) {
    let ekza = crate::account_region::features().ekza;
    grid.spawn(Node {
        flex_wrap: FlexWrap::Wrap,
        column_gap: Val::Px(8.0),
        row_gap: Val::Px(8.0),
        flex_shrink: 0.0,
        ..default()
    })
    .with_children(|tabs| {
        for (value, label, id) in CollectionFilter::tabs(ekza) {
            if phone {
                let label = match value {
                    CollectionFilter::Included => "collection.included_tab",
                    CollectionFilter::Studio => "collection.studio_tab",
                    _ => label,
                };
                let tab = compact_screen_tile(
                    tabs,
                    Localized::new(label),
                    filter == value,
                    CollectionAction::Filter(value),
                    id,
                    true,
                );
                tabs.commands().entity(tab).insert(Node {
                    height: Val::Px(44.),
                    min_width: Val::Px(44.),
                    flex_grow: 1.,
                    padding: UiRect::horizontal(Val::Px(2.)),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    border: UiRect::bottom(Val::Px(1.)),
                    ..default()
                });
            } else {
                compact_screen_tile(
                    tabs,
                    Localized::new(label),
                    filter == value,
                    CollectionAction::Filter(value),
                    id,
                    false,
                );
            }
        }
    });
    grid.spawn((
        Node {
            flex_direction: FlexDirection::Column,
            flex_grow: 1.0,
            flex_basis: Val::Px(0.0),
            min_height: Val::Px(0.0),
            width: Val::Percent(100.0),
            row_gap: Val::Px(10.0),
            overflow: Overflow::scroll_y(),
            ..default()
        },
        grid_scroll(),
        CatalogueViewport,
        Name::new("CollectionCatalogueScroll"),
    ))
    .with_children(|grid| {
        if filter == CollectionFilter::Face {
            face::spawn(grid, phone);
            return;
        }
        if filter == CollectionFilter::Weapons {
            spawn_weapon_choices(grid, selection, phone, ekza);
            return;
        }
        if !phone && filter != CollectionFilter::Studio {
            grid.spawn(widgets::heading(tr("collection.included"), 17.0));
        }
        for &defaults in avatar_sections(ekza) {
            if (filter == CollectionFilter::Included && !defaults)
                || (filter == CollectionFilter::Studio && defaults)
            {
                continue;
            }
            if !defaults {
                grid.spawn((
                    widgets::heading(tr("collection.studio"), 17.0),
                    Name::new("CollectionStudioHeading"),
                ));
                grid.spawn((
                    widgets::label(
                        crate::i18n::data::catalogue_status(&catalogue.status),
                        12.0,
                        theme::MUTED,
                    ),
                    ConnectionLine::Catalogue,
                    Name::new("CollectionStudioStatus"),
                ));
                grid.spawn(Node {
                    flex_wrap: FlexWrap::Wrap,
                    column_gap: Val::Px(6.0),
                    row_gap: Val::Px(6.0),
                    ..default()
                })
                .with_children(|row| {
                    screen_button(
                        row,
                        tr("collection.button.refresh"),
                        ButtonKind::Secondary,
                        CollectionAction::Refresh,
                        "CollectionRefresh",
                    );
                    screen_button(
                        row,
                        if crate::passport::account_connected() {
                            tr("collection.button.sign_out")
                        } else {
                            tr("collection.button.connect")
                        },
                        ButtonKind::Secondary,
                        CollectionAction::ConnectAccount,
                        "CollectionConnectAccount",
                    );
                });
                grid.spawn((
                    widgets::label(
                        &crate::passport::avatar_account_status_line(),
                        11.0,
                        theme::MUTED,
                    ),
                    ConnectionLine::Account,
                    Name::new("CollectionAccountStatus"),
                ));
            }
            grid.spawn((
                CatalogueTiles(None),
                Node {
                    flex_direction: FlexDirection::Row,
                    flex_wrap: FlexWrap::Wrap,
                    column_gap: Val::Px(8.0),
                    row_gap: Val::Px(8.0),
                    justify_content: JustifyContent::Center,
                    width: Val::Percent(100.0),
                    flex_shrink: 0.0,
                    ..default()
                },
            ))
            .with_children(|tiles| {
                for entry in &catalogue.entries {
                    if (entry.source == AvatarSource::Default) == defaults {
                        spawn_avatar_tile(
                            tiles,
                            &entry.avatar,
                            entry.source,
                            selected == Some(entry.avatar.slug.as_str()),
                            thumbnails,
                            phone,
                        );
                    }
                }
            });
        }
        // Preserve existing paid-avatar pairing as an optional action, below the
        // primary account/free library path.
        if ekza {
            screen_button(
                grid,
                tr("collection.button.connect_wallet"),
                ButtonKind::Secondary,
                CollectionAction::ConnectWallet,
                "CollectionConnectWallet",
            );
            grid.spawn((
                widgets::label(&crate::passport::wallet_status_line(), 11.0, theme::MUTED),
                ConnectionLine::Wallet,
                Name::new("CollectionWalletStatus"),
            ));
        }
    });
}

/// Collection → Weapons: "My Ekza library" first, with the account controls
/// and the market hint while it is empty, then the shipped choices, then the
/// rest of the public Ekza catalogue. Ekza items show their author and licence,
/// and the selected one its attribution line. Without Ekza: the shipped
/// choices only.
fn spawn_weapon_choices(
    grid: &mut ChildSpawnerCommands,
    selection: &TeamSelection,
    phone: bool,
    ekza: bool,
) {
    use omoba_passport::store::CatalogueStatus;
    let handheld = &selection.effective_handheld();
    let hero_name = data::hero_name(selection.hero_class);
    grid.spawn(widgets::heading(tr("collection.weapons"), 17.0));
    grid.spawn(widgets::label(
        &trf("collection.weapons_hint", &[("hero", &hero_name)]),
        12.0,
        theme::MUTED,
    ));
    if ekza {
        screen_button(
            grid,
            tr("collection.button.refresh"),
            ButtonKind::Secondary,
            CollectionAction::Refresh,
            "CollectionRefreshWeapons",
        );
    }
    if let Some(status) = handheld_status(handheld) {
        grid.spawn((
            widgets::label(status, 12.0, theme::GOLD),
            Name::new("SelectedWeaponStatus"),
        ));
    }
    let choices = handheld_choices(selection.hero_class);
    // The tiles show author and licence; the chosen item's attribution line
    // (CC-BY credit) is shown in full here.
    if let Some(attribution) = choices
        .iter()
        .find(|choice| choice.value == *handheld)
        .and_then(|choice| choice.attribution.as_deref())
    {
        grid.spawn((
            widgets::label(attribution, 11.0, theme::MUTED),
            Name::new("SelectedWeaponAttribution"),
        ));
    }
    let connected = crate::passport::account_connected();
    for &group in HandheldGroup::listed(ekza) {
        match group {
            HandheldGroup::Library => {
                grid.spawn((
                    widgets::heading(tr("collection.weapons_library"), 15.0),
                    Name::new("CollectionWeaponLibraryHeading"),
                ));
                screen_button(
                    grid,
                    if connected {
                        tr("collection.button.sign_out")
                    } else {
                        tr("collection.button.connect")
                    },
                    ButtonKind::Secondary,
                    CollectionAction::ConnectAccount,
                    "CollectionWeaponsConnectAccount",
                );
                // Same live line as the avatar library: approval code, errors.
                grid.spawn((
                    widgets::label(
                        &crate::passport::avatar_account_status_line(),
                        11.0,
                        theme::MUTED,
                    ),
                    ConnectionLine::Account,
                    Name::new("CollectionAccountStatus"),
                ));
                if !choices.iter().any(|c| c.group == group) {
                    grid.spawn((
                        widgets::label(library_hint(connected), 12.0, theme::MUTED),
                        Name::new("CollectionWeaponMarketHint"),
                    ));
                }
            }
            HandheldGroup::Included => {
                grid.spawn(widgets::heading(tr("collection.weapons_included"), 15.0));
            }
            HandheldGroup::Catalogue => {
                grid.spawn((
                    widgets::heading(tr("collection.weapons_catalogue"), 15.0),
                    Name::new("CollectionWeaponCatalogueHeading"),
                ));
                let key = match omoba_passport::weapon_store::snapshot().1 {
                    CatalogueStatus::Loading { .. } => "collection.weapons_loading",
                    CatalogueStatus::Empty => "collection.weapons_empty",
                    CatalogueStatus::Unavailable { .. } => "collection.weapons_unavailable",
                    CatalogueStatus::Ready { .. } => "collection.weapons_ready",
                };
                grid.spawn(widgets::label(tr(key), 12.0, theme::MUTED));
            }
        }
        for choice in choices.iter().filter(|c| c.group == group) {
            let Some(credit) = &choice.credit else {
                weapon_tile(grid, choice, handheld, phone);
                continue;
            };
            grid.spawn(Node {
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(2.0),
                flex_shrink: 0.0,
                ..default()
            })
            .with_children(|item| {
                weapon_tile(item, choice, handheld, phone);
                item.spawn(widgets::label(credit, 11.0, theme::MUTED));
            });
        }
    }
}

fn weapon_tile(
    parent: &mut ChildSpawnerCommands,
    choice: &HandheldChoice,
    handheld: &shared::handheld::HandheldSelection,
    phone: bool,
) {
    compact_screen_tile(
        parent,
        choice.name.clone(),
        *handheld == choice.value,
        CollectionAction::Handheld(choice.value.clone()),
        choice.id.clone(),
        phone,
    );
}

/// Shown while "My Ekza library" has no weapons; names this build's market
/// (`session_config::market_address`), so a dev build never sends testers to
/// the production one.
pub(super) fn library_hint(connected: bool) -> String {
    let key = if connected {
        "collection.weapons_library_empty"
    } else {
        "collection.weapons_market_hint"
    };
    trf(key, &[("market", &crate::session_config::market_address())])
}

#[derive(Component)]
enum ConnectionLine {
    Account,
    Wallet,
    Catalogue,
}

fn refresh_connection_labels(
    mut lines: Query<(&ConnectionLine, &mut Text)>,
    buttons: Query<(&UiAction<CollectionAction>, &crate::ui::widgets::KitParts)>,
    mut labels: Query<&mut Text, Without<ConnectionLine>>,
) {
    for (line, mut text) in &mut lines {
        let value = match line {
            ConnectionLine::Account => crate::passport::avatar_account_status_line(),
            ConnectionLine::Wallet => crate::passport::wallet_status_line(),
            ConnectionLine::Catalogue => {
                crate::i18n::data::catalogue_status(&omoba_passport::store::catalogue_status())
                    .to_owned()
            }
        };
        if text.0 != value {
            text.0 = value;
        }
    }
    for (action, parts) in &buttons {
        let value = match action.0 {
            CollectionAction::ConnectAccount => crate::passport::account_button_label(),
            CollectionAction::ConnectWallet => crate::passport::wallet_button_label(),
            _ => continue,
        };
        if let Some(label) = parts.label
            && let Ok(mut text) = labels.get_mut(label)
            && text.0 != value
        {
            text.0 = value.to_owned();
        }
    }
}

fn refresh_collection_catalogue(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut thumbnails: ResMut<AvatarThumbnails>,
    preview: Res<AvatarPreview>,
    mut grids: Query<(Entity, &mut CatalogueRevision), With<CollectionGrid>>,
    platform: Res<crate::ui::UiPlatform>,
    locale: Option<Res<Locale>>,
    mut language: Local<Option<u32>>,
    filter: Res<CollectionFilter>,
    selection: Res<TeamSelection>,
    mut weapon_revision: Local<u64>,
    mut listed_account: Local<Option<bool>>,
) {
    crate::passport::poll_account();
    crate::passport::poll_wallet();
    let catalogue = crate::passport::avatar_catalogue();
    // A language change rebuilds the grid like a new catalogue revision.
    let generation = locale.as_ref().map(|locale| locale.generation());
    let relocalize = language.is_some() && *language != generation;
    *language = generation;
    // The library weapons (and the account library) refresh about every 15 s;
    // only a changed list bumps this revision.
    let next_weapons = omoba_passport::weapon_store::snapshot().0;
    let weapons_changed = next_weapons != *weapon_revision;
    *weapon_revision = next_weapons;
    // Connecting or signing out swaps the account button and library hint.
    let connected = crate::passport::account_connected();
    let account_changed = listed_account.is_some_and(|listed| listed != connected);
    *listed_account = Some(connected);
    for (grid, mut revision) in &mut grids {
        if revision.0 == catalogue.revision
            && !relocalize
            && !filter.is_changed()
            && !weapons_changed
            && !account_changed
            && !selection.is_changed()
        {
            continue;
        }
        ensure_thumbnails(&asset_server, &mut thumbnails);
        revision.0 = catalogue.revision;
        // Keep the scrolling entity and selected preview; only replace its
        // contents. A same-count roster replacement therefore preserves offset.
        commands
            .entity(grid)
            .despawn_related::<Children>()
            .with_children(|grid| {
                spawn_catalogue_grid(
                    grid,
                    &catalogue,
                    preview.slug.as_deref(),
                    &thumbnails,
                    platform.is_mobile(),
                    *filter,
                    &selection,
                );
            });
    }
}

fn spawn_collection(
    mut commands: Commands,
    mut preview: ResMut<AvatarPreview>,
    card: Res<ProfileCard>,
    selection: Res<TeamSelection>,
    mut thumbnails: ResMut<AvatarThumbnails>,
    asset_server: Res<AssetServer>,
    platform: Res<crate::ui::UiPlatform>,
    filter: Res<CollectionFilter>,
) {
    ensure_thumbnails(&asset_server, &mut thumbnails);
    let catalogue = crate::passport::avatar_catalogue();
    let phone = platform.is_mobile();
    let form = theme::Form::of(phone);
    let entries = collection_entries();
    // Open on something: the current loadout avatar, else the showcase, else
    // the first entry.
    let initial = (*filter == CollectionFilter::Face)
        .then(|| card.main_class.default_avatar_slug().to_owned())
        .or_else(|| {
            selection
                .avatar
                .clone()
                .filter(|slug| entries.iter().any(|(avatar, _)| avatar.slug == *slug))
        })
        .or_else(|| {
            card.showcase_avatar
                .clone()
                .filter(|slug| entries.iter().any(|(avatar, _)| avatar.slug == *slug))
        })
        .or_else(|| entries.first().map(|(avatar, _)| avatar.slug.clone()));
    if let Some(slug) = initial.as_deref() {
        preview.show_portrait(slug);
    }
    let image = preview.image.clone();
    commands
        .spawn(widgets::screen_root(
            AppScreen::Collection,
            "CollectionScreen",
        ))
        .insert(CollectionPart::Root)
        .with_children(|root| {
            living_background::spawn(
                root,
                LivingScene::Arena,
                LivingBands {
                    header: Some(if phone { 56.0 } else { 104.0 }),
                    footer: None,
                },
                form,
            );
            if !phone {
                root.spawn(crate::ui::widgets::surfaces::ornament_frame());
            }
            root.spawn((
                Node {
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    flex_shrink: 0.0,
                    ..default()
                },
                ZIndex(1),
            ))
            .with_children(|header| {
                header
                    .spawn(Node {
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(2.0),
                        ..default()
                    })
                    .with_children(|title| {
                        title.spawn(widgets::heading(
                            Localized::new("collection.title"),
                            if phone { 22. } else { 30. },
                        ));
                        if !phone {
                            title.spawn(widgets::label(
                                Localized::new("collection.subtitle"),
                                13.0,
                                theme::MUTED,
                            ));
                        }
                    });
                screen_button(
                    header,
                    Localized::new("common.back"),
                    ButtonKind::Secondary,
                    CollectionAction::Back,
                    "CollectionBack",
                );
            });

            root.spawn((
                Node {
                    flex_grow: 1.0,
                    column_gap: Val::Px(20.0),
                    min_height: Val::Px(0.0),
                    ..default()
                },
                ZIndex(1),
            ))
            .with_children(|body| {
                // Grid of avatars.
                body.spawn((
                    Node {
                        width: Val::Percent(49.0),
                        padding: UiRect::all(Val::Px(20.0)),
                        border: UiRect::all(Val::Px(1.0)),
                        border_radius: BorderRadius::all(Val::Px(12.0)),
                        flex_direction: FlexDirection::Column,
                        flex_shrink: 0.0,
                        align_content: AlignContent::FlexStart,
                        column_gap: Val::Px(10.0),
                        row_gap: Val::Px(10.0),
                        min_height: Val::Px(0.0),
                        overflow: Overflow::clip(),
                        ..default()
                    },
                    KitImage::frame(Frame::Panel),
                    BorderColor::all(theme::PANEL_EDGE),
                    CollectionGrid,
                    CatalogueRevision(catalogue.revision),
                    CollectionPart::Grid,
                    Name::new("CollectionGrid"),
                ))
                .with_children(|grid| {
                    spawn_catalogue_grid(
                        grid,
                        &catalogue,
                        initial.as_deref(),
                        &thumbnails,
                        phone,
                        *filter,
                        &selection,
                    );
                });

                // Preview column.
                body.spawn((
                    Node {
                        flex_grow: 1.0,
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        row_gap: Val::Px(8.0),
                        padding: UiRect::all(Val::Px(12.0)),
                        border: UiRect::all(Val::Px(1.0)),
                        border_radius: BorderRadius::all(Val::Px(12.0)),
                        min_width: Val::Px(0.0),
                        ..default()
                    },
                    KitImage::frame(Frame::Panel),
                    BorderColor::all(theme::PANEL_EDGE),
                    CollectionPart::Preview,
                    Name::new("CollectionPreview"),
                ))
                .with_children(|column| {
                    crate::ui::terrace::layer(column, "stage-halo.png");
                    column.spawn((
                        Button,
                        crate::frontend::preview::portrait_image(image),
                        Node {
                            // Height-driven so the clip buttons and the
                            // avatar details stay on screen on a short window.
                            height: Val::Vh(if phone { 28.0 } else { 43.0 }),
                            max_height: Val::Px(420.0),
                            aspect_ratio: Some(crate::frontend::preview::PORTRAIT_ASPECT),
                            ..default()
                        },
                        BorderColor::all(theme::PANEL_EDGE),
                        PreviewSurface,
                        CollectionPart::Surface,
                        Name::new("AvatarPreviewSurface"),
                    ));
                    column.spawn((
                        Node {
                            flex_direction: FlexDirection::Row,
                            flex_wrap: FlexWrap::Wrap,
                            justify_content: JustifyContent::Center,
                            column_gap: Val::Px(6.0),
                            row_gap: Val::Px(6.0),
                            ..default()
                        },
                        ClipRow,
                        CollectionPart::Clips,
                        Name::new("AvatarClipRow"),
                    ));
                    column.spawn((
                        Node {
                            flex_direction: FlexDirection::Column,
                            align_items: AlignItems::Center,
                            row_gap: Val::Px(8.0),
                            ..default()
                        },
                        DetailPanel,
                        CollectionPart::Details,
                        Name::new("AvatarDetailPanel"),
                    ));
                });
            });
        });
}

fn spawn_avatar_tile(
    grid: &mut ChildSpawnerCommands,
    avatar: &AvatarDefinition,
    source: AvatarSource,
    selected: bool,
    thumbnails: &AvatarThumbnails,
    phone: bool,
) {
    let playable = crate::passport::can_select(avatar);
    let style = ButtonStyle {
        kind: ButtonKind::Tile,
        selected,
    };
    grid.spawn((
        Button,
        Node {
            width: Val::Px(if phone { 96.0 } else { 124.0 }),
            height: Val::Px(if phone { 116.0 } else { 146.0 }),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::FlexStart,
            padding: UiRect::all(Val::Px(if phone { 2. } else { 6. })),
            row_gap: Val::Px(2.),
            flex_shrink: 0.,
            overflow: Overflow::clip(),
            border_radius: BorderRadius::all(Val::Px(6.0)),
            ..default()
        },
        BackgroundColor(style.idle_color()),
        style,
        UiAction(CollectionAction::Select(avatar.slug.clone())),
        TestId::new(format!("CollectionTile-{}", avatar.slug)),
        Name::new("CollectionAvatarTile"),
    ))
    .with_children(|tile| {
        let mut thumb = tile.spawn((
            Node {
                width: Val::Percent(100.),
                flex_grow: 1.,
                flex_basis: Val::ZERO,
                min_height: Val::ZERO,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border_radius: BorderRadius::all(Val::Px(5.)),
                ..default()
            },
            BackgroundColor(theme::PANEL_OPAQUE),
            Pickable::IGNORE,
        ));
        if let Some(image) = thumbnails.0.get(&avatar.slug) {
            thumb.insert((ImageNode::new(image.clone()), CoverImage { anchor_y: 0.05 }));
        } else {
            thumb.with_child(crate::ui::widgets::icon_node(
                Icon::ClassWarrior,
                32.,
                theme::GOLD,
            ));
        }
        tile.spawn((
            Text::new(&avatar.display_name),
            theme::text(12.),
            TextColor(theme::IVORY),
            TextLayout::no_wrap().with_justify(Justify::Center),
            widgets::FittedLabel,
            Node {
                width: Val::Percent(100.),
                flex_shrink: 0.,
                ..default()
            },
        ));
        if !phone || !playable || source != AvatarSource::Default {
            tile.spawn(widgets::label(
                if playable {
                    source.label()
                } else {
                    tr("collection.view_only")
                },
                10.5,
                if playable { theme::MUTED } else { theme::GOLD },
            ));
        }
    });
}

fn collection_actions(
    mut face: Option<ResMut<crate::face_picture::FacePicture>>,
    mut preview: ResMut<AvatarPreview>,
    mut card: ResMut<ProfileCard>,
    mut selection: ResMut<TeamSelection>,
    mut next: ResMut<NextState<AppScreen>>,
    drag: Res<CollectionDrag>,
    mut activated: MessageReader<Activated<CollectionAction>>,
    mut tiles: Query<(&UiAction<CollectionAction>, &mut ButtonStyle)>,
    filter: Option<ResMut<CollectionFilter>>,
    gltfs: Option<Res<Assets<Gltf>>>,
) {
    let mut filter = filter;
    if drag.block_actions {
        // A press made while the preview owns the pointer is dropped, not
        // replayed later.
        activated.clear();
        return;
    }
    let mut picked: Option<String> = None;
    for Activated { action, .. } in activated.read() {
        match action {
            CollectionAction::Filter(value) => {
                if *value == CollectionFilter::Face
                    && gltfs
                        .as_ref()
                        .and_then(|assets| preview.supports_face_picture(assets))
                        != Some(true)
                {
                    preview.show_portrait(card.main_class.default_avatar_slug());
                }
                if let Some(filter) = filter.as_mut() {
                    **filter = *value;
                }
            }
            CollectionAction::Back => next.set(AppScreen::Home),
            CollectionAction::Refresh => {
                crate::passport::refresh_avatar_catalogue();
                omoba_passport::weapon_store::refresh(true);
            }
            CollectionAction::Handheld(choice) => {
                if !choice.allowed_in_match() || !choice.compatible(selection.hero_class) {
                    continue;
                }
                if let HandheldSelection::Item(id) = choice {
                    if !omoba_passport::weapon_store::eligible(id) {
                        continue;
                    }
                    omoba_passport::weapon_store::model_state(id);
                }
                selection.set_match_handheld(choice.clone());
            }
            CollectionAction::ConnectAccount => crate::passport::connect_account(),
            CollectionAction::ConnectWallet => crate::passport::connect(),
            CollectionAction::Select(slug) => {
                preview.show(slug);
                picked = Some(slug.clone());
            }
            CollectionAction::Clip(index) => {
                if *index < preview.clips.len() {
                    preview.selected = *index;
                }
            }
            CollectionAction::ToggleSpin => preview.auto_spin = !preview.auto_spin,
            CollectionAction::Showcase => {
                card.showcase_avatar = preview.slug.clone();
            }
            CollectionAction::Equip => {
                if let Some(slug) = preview.slug.as_deref()
                    && crate::team::combat_avatar_available(selection.hero_class, slug)
                {
                    if let Some(face) = face.as_mut()
                        && !face.save_skin(selection.hero_class, slug)
                    {
                        warn!("Could not save hero appearance");
                        continue;
                    }
                    selection.avatar = (slug != selection.hero_class.default_avatar_slug())
                        .then(|| slug.to_owned());
                }
            }
        }
    }
    let Some(picked) = picked else {
        return;
    };
    for (action, mut button) in &mut tiles {
        if let CollectionAction::Select(slug) = &action.0 {
            let selected = *slug == picked;
            if button.selected != selected {
                button.selected = selected;
            }
        }
    }
}

/// The avatar grid: 48 px per wheel notch, 300 px per PageUp/PageDown, touch
/// drag from the first pixel (`drag_to_rotate` still owns the finger so it
/// cannot also turn the preview, and blocks actions after 4 px).
fn grid_scroll() -> crate::ui::ScrollArea {
    crate::ui::ScrollArea::wheel(48.0)
        .page_keys(300.0)
        .touch_drag(0.0)
}

#[derive(Resource, Default)]
struct CollectionDrag {
    owner: Option<DragOwner>,
    // Captured before action dispatch and retained through release/cancel.
    block_actions: bool,
}

#[derive(Clone, Copy)]
enum DragOwner {
    Mouse,
    PreviewTouch {
        id: u64,
        previous: Vec2,
    },
    GridTouch {
        id: u64,
        previous: Vec2,
        moved: bool,
    },
}

fn clear_collection_drag(mut drag: ResMut<CollectionDrag>) {
    drag.owner = None;
    drag.block_actions = false;
}

fn rotate_delta(preview: &mut AvatarPreview, delta_x: f32) {
    if delta_x != 0.0 {
        preview.auto_spin = false;
        // A rightward drag pulls the front of the model toward the right.
        preview.yaw += delta_x * 0.012;
    }
}

fn surface_rect(node: &ComputedNode, transform: &UiGlobalTransform, window_scale: f32) -> Rect {
    // TouchInput/cursor positions are logical window pixels. UiScale is already
    // applied to the rendered node; undo only display DPI, not menu scaling.
    Rect::from_center_size(
        transform.translation / window_scale,
        node.size() * transform.to_scale_angle_translation().0.abs() / window_scale,
    )
}

/// The first pointer owns the gesture until release/cancel, including outside
/// the preview. Unrelated touches never steal it or turn the avatar.
fn drag_to_rotate(
    mut preview: ResMut<AvatarPreview>,
    mut drag: ResMut<CollectionDrag>,
    mut motion: MessageReader<MouseMotion>,
    mut touches: MessageReader<TouchInput>,
    mouse: Res<ButtonInput<MouseButton>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    surfaces: Query<(&ComputedNode, &UiGlobalTransform), With<PreviewSurface>>,
    grids: Query<(&ComputedNode, &UiGlobalTransform), With<CollectionGrid>>,
) {
    drag.block_actions = matches!(
        drag.owner,
        Some(
            DragOwner::Mouse
                | DragOwner::PreviewTouch { .. }
                | DragOwner::GridTouch { moved: true, .. }
        )
    );
    let delta_x: f32 = motion.read().map(|event| event.delta.x).sum();
    let Some(window) = windows.single().ok().filter(|window| window.focused) else {
        touches.clear();
        drag.owner = None;
        drag.block_actions = true;
        return;
    };
    let mut touched = false;
    for event in touches.read() {
        touched = true;
        match event.phase {
            TouchPhase::Started if drag.owner.is_none() => {
                if surfaces.iter().any(|(node, transform)| {
                    surface_rect(node, transform, window.scale_factor()).contains(event.position)
                }) {
                    drag.owner = Some(DragOwner::PreviewTouch {
                        id: event.id,
                        previous: event.position,
                    });
                    drag.block_actions = true;
                } else if grids.iter().any(|(node, transform)| {
                    surface_rect(node, transform, window.scale_factor()).contains(event.position)
                }) {
                    drag.owner = Some(DragOwner::GridTouch {
                        id: event.id,
                        previous: event.position,
                        moved: false,
                    });
                }
            }
            TouchPhase::Moved => match drag.owner {
                Some(DragOwner::PreviewTouch { id, previous }) if id == event.id => {
                    rotate_delta(&mut preview, event.position.x - previous.x);
                    drag.owner = Some(DragOwner::PreviewTouch {
                        id,
                        previous: event.position,
                    });
                }
                Some(DragOwner::GridTouch {
                    id,
                    previous,
                    moved,
                }) if id == event.id => {
                    // `ui::scroll` moves the grid; this only keeps the
                    // finger from turning the preview or pressing a tile.
                    let moved = moved || event.position.distance(previous) > 4.0;
                    drag.block_actions |= moved;
                    drag.owner = Some(DragOwner::GridTouch {
                        id,
                        previous: event.position,
                        moved,
                    });
                }
                _ => {}
            },
            TouchPhase::Ended | TouchPhase::Canceled => {
                if matches!(drag.owner, Some(DragOwner::PreviewTouch { id, .. } | DragOwner::GridTouch { id, .. }) if id == event.id)
                {
                    drag.owner = None;
                }
            }
            _ => {}
        }
    }
    if !touched
        && drag.owner.is_none()
        && mouse.just_pressed(MouseButton::Left)
        && window.cursor_position().is_some_and(|point| {
            surfaces.iter().any(|(node, transform)| {
                surface_rect(node, transform, window.scale_factor()).contains(point)
            })
        })
    {
        drag.owner = Some(DragOwner::Mouse);
        drag.block_actions = true;
    }
    if matches!(drag.owner, Some(DragOwner::Mouse)) {
        if mouse.pressed(MouseButton::Left) {
            rotate_delta(&mut preview, delta_x);
        } else {
            drag.owner = None;
        }
    }
}

/// Keeps the clip buttons and the detail panel in step with the loaded model.
fn refresh_collection_details(
    mut commands: Commands,
    preview: Res<AvatarPreview>,
    card: Res<ProfileCard>,
    selection: Res<TeamSelection>,
    clip_row: Query<Entity, With<ClipRow>>,
    detail: Query<(Entity, Ref<DetailPanel>)>,
    platform: Res<crate::ui::UiPlatform>,
    locale: Option<Res<Locale>>,
    mut last: Local<
        Option<(
            Option<String>,
            PreviewStatus,
            usize,
            usize,
            bool,
            bool,
            bool,
            bool,
            bool,
            u64,
            u32,
        )>,
    >,
) {
    let catalogue = crate::passport::avatar_catalogue();
    let definition = catalogue
        .entries
        .iter()
        .find(|entry| Some(entry.avatar.slug.as_str()) == preview.slug.as_deref())
        .map(|entry| &entry.avatar)
        .or_else(|| {
            preview
                .slug
                .as_deref()
                .and_then(omoba_passport::avatars::avatar_definition)
        });
    let playable = definition.is_some_and(crate::passport::can_select);
    let combat_selectable = definition.is_some_and(|avatar| {
        crate::team::combat_avatar_available(selection.hero_class, &avatar.slug)
    });
    let is_equipped = selection.effective_avatar() == preview.slug.as_deref();
    let current = (
        preview.slug.clone(),
        preview.status,
        preview.clips.len(),
        preview.selected,
        preview.auto_spin,
        card.showcase_avatar == preview.slug,
        is_equipped,
        playable,
        combat_selectable,
        catalogue.revision,
        locale.as_ref().map_or(0, |locale| locale.generation()),
    );
    if last.as_ref() == Some(&current) && detail.iter().all(|(_, panel)| !panel.is_added()) {
        return;
    }
    *last = Some(current);

    if let Ok(row) = clip_row.single() {
        commands.entity(row).despawn_related::<Children>();
        let clips: Vec<(usize, String)> = preview
            .clips
            .iter()
            .enumerate()
            .map(|(index, clip)| (index, clip_display(&clip.name)))
            .collect();
        let status = preview.status;
        let selected = preview.selected;
        let spinning = preview.auto_spin;
        commands.entity(row).with_children(|row| {
            match status {
                PreviewStatus::Empty => {
                    row.spawn(widgets::label(
                        tr("collection.preview.empty"),
                        13.0,
                        theme::MUTED,
                    ));
                }
                PreviewStatus::Loading => {
                    row.spawn(widgets::label(
                        tr("collection.preview.loading"),
                        13.0,
                        theme::MUTED,
                    ));
                }
                PreviewStatus::Unavailable => {
                    row.spawn(widgets::label(
                        tr("collection.preview.unavailable"),
                        13.0,
                        theme::GOLD,
                    ));
                }
                PreviewStatus::NoAnimations => {
                    row.spawn(widgets::label(
                        tr("collection.preview.no_animations"),
                        13.0,
                        theme::GOLD,
                    ));
                }
                PreviewStatus::Ready => {
                    for (index, label) in clips {
                        compact_screen_tile(
                            row,
                            &label,
                            index == selected,
                            CollectionAction::Clip(index),
                            format!("AvatarClip-{index}"),
                            platform.is_mobile(),
                        );
                    }
                }
            }
            compact_screen_tile(
                row,
                if spinning {
                    tr("collection.button.stop_spin")
                } else {
                    tr("collection.button.auto_spin")
                },
                spinning,
                CollectionAction::ToggleSpin,
                "AvatarAutoSpin",
                platform.is_mobile(),
            );
        });
    }

    if let Ok((panel, _)) = detail.single() {
        commands.entity(panel).despawn_related::<Children>();
        let is_showcase = card.showcase_avatar == preview.slug;
        commands.entity(panel).with_children(|panel| {
            if let Some(definition) = definition {
                let title = match omoba_passport::avatars::skin_class(definition) {
                    Some(class) => {
                        format!("{} · {}", definition.display_name, data::hero_name(class))
                    }
                    None => definition.display_name.clone(),
                };
                panel.spawn(widgets::heading(&title, 20.0));
                panel.spawn(widgets::label(
                    &format!(
                        "{} · {}",
                        definition.collection,
                        definition
                            .author
                            .as_deref()
                            .unwrap_or(tr("collection.unknown_author"))
                    ),
                    12.0,
                    theme::MUTED,
                ));
                panel.spawn(widgets::label(&definition.license, 11.5, theme::MUTED));
                // CC-BY credit as the creator wrote it in Ekza Studio.
                if let Some(attribution) = &definition.attribution {
                    panel.spawn((
                        widgets::label(attribution, 11.0, theme::MUTED),
                        TextLayout::justify(Justify::Center),
                        Node {
                            max_width: Val::Percent(100.0),
                            ..default()
                        },
                        Name::new("AvatarAttribution"),
                    ));
                }
            }
            panel
                .spawn(Node {
                    column_gap: Val::Px(8.0),
                    ..default()
                })
                .with_children(|row| {
                    screen_tile(
                        row,
                        if is_showcase {
                            tr("collection.button.on_card")
                        } else {
                            tr("collection.button.put_on_card")
                        },
                        is_showcase,
                        CollectionAction::Showcase,
                        "AvatarShowcase",
                    );
                    if playable && combat_selectable {
                        screen_tile(
                            row,
                            if is_equipped {
                                tr("collection.button.selected")
                            } else {
                                tr("collection.button.play_as")
                            },
                            is_equipped,
                            CollectionAction::Equip,
                            "AvatarEquip",
                        );
                    } else if crate::account_region::features().ekza
                        && definition
                            .and_then(omoba_passport::avatars::skin_class)
                            .is_some()
                        && !crate::passport::avatar_library_signed_in()
                    {
                        screen_tile(
                            row,
                            tr("collection.button.connect"),
                            false,
                            CollectionAction::ConnectAccount,
                            "SkinConnectAccount",
                        );
                    } else if !playable {
                        row.spawn(widgets::label(
                            tr("collection.not_unlocked"),
                            12.0,
                            theme::GOLD,
                        ));
                    }
                });
        });
    }
}

/// A preview clip's button label: the common clip names (`idle`, `walk`,
/// `attack`, …) come from the dictionary (`collection.clip.<name>`); any other
/// name the model ships is shown readable but as authored.
fn clip_display(name: &str) -> String {
    let key: String = name
        .trim()
        .to_ascii_lowercase()
        .chars()
        .map(|c| if matches!(c, '-' | '.' | ' ') { '_' } else { c })
        .collect();
    crate::i18n::lookup(&format!("collection.clip.{key}"))
        .map_or_else(|| AvatarPreview::clip_label(name), str::to_owned)
}

/// Where a handheld choice is listed, in display order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum HandheldGroup {
    /// "My Ekza library": weapons the connected account created, saved or claimed.
    Library,
    /// Class default and the packaged props.
    Included,
    /// The rest of the public Ekza catalogue (approved free weapons).
    Catalogue,
}
impl HandheldGroup {
    pub(super) const ALL: [Self; 3] = [Self::Library, Self::Included, Self::Catalogue];

    /// The groups a build lists: without Ekza only the shipped choices.
    pub(super) fn listed(ekza: bool) -> &'static [Self] {
        if ekza { &Self::ALL } else { &[Self::Included] }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct HandheldChoice {
    pub value: shared::handheld::HandheldSelection,
    pub name: String,
    /// Stable test id, never displayed.
    pub id: String,
    pub group: HandheldGroup,
    /// "author · licence" of an Ekza item; shipped choices have none.
    pub credit: Option<String>,
    /// The registry's attribution line of an Ekza item, when it has one.
    pub attribution: Option<String>,
}

/// Identical cosmetic choices in the collection and the authoritative draft.
pub(super) fn handheld_choices(class: HeroClass) -> Vec<HandheldChoice> {
    handheld_choices_from(
        &omoba_passport::weapons::catalog().items,
        omoba_passport::weapon_store::snapshot().2,
    )
    .into_iter()
    .filter(|choice| choice.value.compatible(class))
    .collect()
}

/// Library entries first, then the shipped choices, then the catalogue; the
/// store already lists an owned asset only once.
fn handheld_choices_from(
    packaged: &[omoba_passport::weapons::Weapon],
    store: Vec<omoba_passport::weapon_store::Entry>,
) -> Vec<HandheldChoice> {
    use shared::handheld::HandheldSelection as H;
    let included = |value, name: String, id: &str| HandheldChoice {
        value,
        name,
        id: format!("Handheld-{id}"), // i18n-allow: stable test id, never displayed
        group: HandheldGroup::Included,
        credit: None,
        attribution: None,
    };
    let (owned, public): (Vec<_>, Vec<_>) = store.into_iter().partition(|entry| entry.owned);
    let item = |entry: omoba_passport::weapon_store::Entry| HandheldChoice {
        credit: Some(weapon_credit(&entry)),
        value: H::Item(entry.id.clone()),
        id: format!("Handheld-{}", entry.id), // i18n-allow: stable test id, never displayed
        name: entry.name,
        group: if entry.owned {
            HandheldGroup::Library
        } else {
            HandheldGroup::Catalogue
        },
        attribution: entry.attribution,
    };
    let mut result: Vec<_> = owned.into_iter().map(item).collect();
    result.push(included(
        H::ClassDefault,
        tr("collection.weapon_default").into(),
        "default",
    ));
    result.extend(
        packaged
            .iter()
            .map(|w| included(H::Item(w.id.clone()), w.name.clone(), &w.id)),
    );
    result.extend(public.into_iter().map(item));
    result
}

/// Author and licence as the creator published them.
fn weapon_credit(entry: &omoba_passport::weapon_store::Entry) -> String {
    let author = entry
        .author
        .as_deref()
        .unwrap_or(tr("collection.unknown_author"));
    match entry.license.as_deref() {
        Some(license) => [author, license].join(" · "),
        None => author.to_owned(),
    }
}

/// Selection feedback shares the same installer state used by the renderer.
pub(super) fn handheld_status(
    choice: &shared::handheld::HandheldSelection,
) -> Option<&'static str> {
    use omoba_passport::store::ModelState;
    let shared::handheld::HandheldSelection::Item(id) = choice else {
        return None;
    };
    if !omoba_passport::weapon_store::eligible(id) {
        return Some(tr("collection.weapon_not_available"));
    }
    Some(tr(match omoba_passport::weapon_store::model_state(id) {
        ModelState::Pending => "collection.weapon_download_pending",
        ModelState::Unavailable => "collection.weapon_download_failed",
        ModelState::Ready => "collection.weapon_download_ready",
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weapon_picker_only_offers_models_for_the_selected_class() {
        let offered =
            |class, id: &str| handheld_choices(class).iter().any(|choice| choice.id == id);
        for class in HeroClass::ALL {
            assert!(offered(class, "Handheld-default"));
            assert!(!offered(class, "Handheld-empty"));
        }
        assert!(offered(HeroClass::Warrior, "Handheld-forge-sword"));
        assert!(offered(HeroClass::Warrior, "Handheld-forge-hammer"));
        assert!(offered(HeroClass::Cinderforge, "Handheld-forge-hammer"));
        assert!(!offered(HeroClass::Wildspark, "Handheld-forge-sword"));
        assert!(!offered(HeroClass::Warrior, "Handheld-verdant-bow"));
        assert!(offered(HeroClass::Wildspark, "Handheld-wildspark-repeater"));
        assert!(!offered(HeroClass::Wildspark, "Handheld-wild-repeater"));
        assert!(offered(HeroClass::Riftshot, "Handheld-wild-repeater"));
        assert!(!offered(HeroClass::Riftshot, "Handheld-wildspark-repeater"));
        assert!(offered(HeroClass::Wildspark, "Handheld-wild-launcher"));
    }

    /// The per-frame connection refresh keeps the Studio line in the active
    /// language instead of the passport crate's English label.
    #[test]
    fn studio_status_line_follows_the_language() {
        if crate::i18n::testing::isolated(
            "frontend::collection::tests::studio_status_line_follows_the_language",
        ) {
            return;
        }
        use crate::i18n::{I18nPlugin, Locale, LocaleId};
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, I18nPlugin::default()))
            .add_systems(Update, refresh_connection_labels);
        let line = app
            .world_mut()
            .spawn((
                ConnectionLine::Catalogue,
                Name::new("CollectionStudioStatus"),
                Text::new(""),
            ))
            .id();
        app.world_mut()
            .resource_mut::<Locale>()
            .set(LocaleId::parse("zh-Hans").unwrap());
        app.update();
        let status = omoba_passport::store::catalogue_status();
        let shown = app.world().get::<Text>(line).unwrap().0.clone();
        assert_eq!(shown, crate::i18n::data::catalogue_status(&status));
        assert_ne!(shown, status.label());
    }

    fn drag_app() -> (App, Entity) {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<Assets<Image>>()
            .init_resource::<AvatarPreview>()
            .init_resource::<CollectionDrag>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<TeamSelection>()
            .init_resource::<ProfileCard>()
            .init_resource::<NextState<AppScreen>>()
            .add_message::<MouseMotion>()
            .add_message::<TouchInput>()
            .add_ui_action::<CollectionAction>()
            .add_systems(
                Update,
                (drag_to_rotate, collection_actions)
                    .chain()
                    .after(UiSet::Dispatch),
            );
        let window = app
            .world_mut()
            .spawn((Window::default(), PrimaryWindow))
            .id();
        app.world_mut().spawn((
            PreviewSurface,
            ComputedNode {
                size: Vec2::splat(100.0),
                ..default()
            },
            UiGlobalTransform::from_translation(Vec2::splat(100.0)),
        ));
        (app, window)
    }

    #[test]
    fn collection_ignores_an_empty_hands_action() {
        let (mut app, _) = drag_app();
        let hammer = HandheldSelection::Item("forge-hammer".into());
        app.world_mut()
            .resource_mut::<TeamSelection>()
            .set_match_handheld(hammer.clone());
        app.world_mut().write_message(Activated {
            action: CollectionAction::Handheld(HandheldSelection::Unequipped),
            source: Entity::PLACEHOLDER,
        });
        app.update();
        assert_eq!(
            app.world().resource::<TeamSelection>().effective_handheld(),
            hammer
        );
    }

    fn touch(app: &mut App, window: Entity, id: u64, phase: TouchPhase, position: Vec2) {
        app.world_mut().write_message(TouchInput {
            window,
            id,
            phase,
            position,
            force: None,
        });
        app.update();
    }

    #[test]
    fn scaled_phone_menu_uses_visible_window_coordinates_for_touch_hits() {
        let (mut app, window) = drag_app();
        let surface = app
            .world_mut()
            .query_filtered::<Entity, With<PreviewSurface>>()
            .single(app.world())
            .unwrap();
        app.world_mut().entity_mut(surface).insert((
            ComputedNode {
                size: Vec2::new(81.0, 109.0),
                inverse_scale_factor: 1.0 / 0.61,
                ..default()
            },
            UiGlobalTransform::from_translation(Vec2::new(630.5, 133.5)),
        ));
        let initial = app.world().resource::<AvatarPreview>().yaw;
        touch(
            &mut app,
            window,
            1,
            TouchPhase::Started,
            Vec2::new(630.5, 133.5),
        );
        touch(
            &mut app,
            window,
            1,
            TouchPhase::Moved,
            Vec2::new(694.5, 133.5),
        );
        assert!((app.world().resource::<AvatarPreview>().yaw - initial - 0.768).abs() < 0.001);
    }

    #[test]
    fn preview_touch_keeps_owner_outside_and_ignores_second_finger_until_cancel() {
        let (mut app, window) = drag_app();
        let initial = app.world().resource::<AvatarPreview>().yaw;
        touch(&mut app, window, 1, TouchPhase::Started, Vec2::splat(100.0));
        touch(&mut app, window, 2, TouchPhase::Started, Vec2::splat(110.0));
        touch(&mut app, window, 2, TouchPhase::Moved, Vec2::splat(140.0));
        assert_eq!(app.world().resource::<AvatarPreview>().yaw, initial);
        touch(
            &mut app,
            window,
            1,
            TouchPhase::Moved,
            Vec2::new(300.0, 100.0),
        );
        let turned = app.world().resource::<AvatarPreview>().yaw;
        assert!(
            (turned - initial - 2.4).abs() < 0.001,
            "rightward drag must increase yaw"
        );
        touch(&mut app, window, 2, TouchPhase::Ended, Vec2::splat(140.0));
        assert!(app.world().resource::<CollectionDrag>().owner.is_some());
        touch(
            &mut app,
            window,
            1,
            TouchPhase::Canceled,
            Vec2::new(300.0, 100.0),
        );
        assert!(app.world().resource::<CollectionDrag>().owner.is_none());
        touch(&mut app, window, 1, TouchPhase::Moved, Vec2::splat(100.0));
        assert_eq!(app.world().resource::<AvatarPreview>().yaw, turned);
    }

    #[test]
    fn same_frame_preview_touch_suppresses_unrelated_actions_in_the_real_chain() {
        let (mut app, window) = drag_app();
        app.world_mut()
            .resource_mut::<AvatarPreview>()
            .show("selected-preview");
        app.world_mut()
            .resource_mut::<ProfileCard>()
            .showcase_avatar = None;
        app.world_mut()
            .spawn((UiAction(CollectionAction::Showcase), Interaction::Pressed));
        app.world_mut().write_message(TouchInput {
            window,
            id: 1,
            phase: TouchPhase::Started,
            position: Vec2::splat(100.0),
            force: None,
        });
        app.world_mut().write_message(TouchInput {
            window,
            id: 2,
            phase: TouchPhase::Started,
            position: Vec2::new(500.0, 100.0),
            force: None,
        });
        app.update();
        assert!(
            app.world()
                .resource::<ProfileCard>()
                .showcase_avatar
                .is_none()
        );
        assert!(app.world().resource::<CollectionDrag>().block_actions);
        touch(&mut app, window, 1, TouchPhase::Ended, Vec2::splat(100.0));
        assert!(
            app.world().resource::<CollectionDrag>().block_actions,
            "release frame must not dispatch an unrelated pressed action"
        );
    }

    #[test]
    fn an_ordinary_grid_tap_still_selects_an_avatar() {
        let (mut app, window) = drag_app();
        app.world_mut().spawn((
            CollectionGrid,
            ScrollPosition::default(),
            ComputedNode {
                size: Vec2::splat(100.0),
                ..default()
            },
            UiGlobalTransform::from_translation(Vec2::new(300.0, 100.0)),
        ));
        app.world_mut().spawn((
            UiAction(CollectionAction::Select("grid-choice".into())),
            Interaction::Pressed,
            ButtonStyle::new(ButtonKind::Tile),
        ));
        touch(
            &mut app,
            window,
            1,
            TouchPhase::Started,
            Vec2::new(300.0, 100.0),
        );
        assert_eq!(
            app.world().resource::<AvatarPreview>().slug.as_deref(),
            Some("grid-choice")
        );
        assert!(!app.world().resource::<CollectionDrag>().block_actions);
    }

    #[test]
    fn mouse_drag_retains_ownership_and_clears_on_focus_loss() {
        let (mut app, window) = drag_app();
        app.world_mut()
            .entity_mut(window)
            .get_mut::<Window>()
            .unwrap()
            .set_cursor_position(Some(Vec2::splat(100.0)));
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);
        app.update();
        app.world_mut()
            .entity_mut(window)
            .get_mut::<Window>()
            .unwrap()
            .set_cursor_position(Some(Vec2::new(500.0, 100.0)));
        app.world_mut().write_message(MouseMotion {
            delta: Vec2::new(10.0, 0.0),
        });
        app.update();
        let yaw = app.world().resource::<AvatarPreview>().yaw;
        assert!((yaw - std::f32::consts::PI - 0.12).abs() < 0.001);
        app.world_mut()
            .entity_mut(window)
            .get_mut::<Window>()
            .unwrap()
            .focused = false;
        app.update();
        assert!(app.world().resource::<CollectionDrag>().owner.is_none());
    }

    #[test]
    fn catalogue_rebuild_preserves_selection_scroll_and_loads_direct_entry_thumbnails() {
        let mut app = App::new();
        app.init_resource::<CollectionFilter>();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .init_resource::<AvatarPreview>()
            .init_resource::<AvatarThumbnails>()
            .init_resource::<TeamSelection>()
            .insert_resource(crate::ui::UiPlatform(crate::platform::UiProfile::Desktop))
            .add_systems(Update, refresh_collection_catalogue);
        let selected = omoba_passport::avatars::avatar_roster()[0].slug.clone();
        app.world_mut()
            .resource_mut::<AvatarPreview>()
            .show_portrait(&selected);
        let grid = app
            .world_mut()
            .spawn((
                CollectionGrid,
                CatalogueRevision(u64::MAX),
                Node::default(),
                ScrollPosition(Vec2::new(0.0, 120.0)),
            ))
            .id();
        app.update();
        assert_eq!(app.world().get::<ScrollPosition>(grid).unwrap().y, 120.0);
        assert_eq!(
            app.world().resource::<AvatarPreview>().slug.as_deref(),
            Some(selected.as_str())
        );
        assert_eq!(
            app.world().get::<CatalogueRevision>(grid).unwrap().0,
            crate::passport::avatar_catalogue().revision
        );
        assert!(!app.world().get::<Children>(grid).unwrap().is_empty());
        for avatar in crate::passport::default_avatars() {
            if avatar.thumbnail.is_some() {
                assert!(
                    app.world()
                        .resource::<AvatarThumbnails>()
                        .0
                        .contains_key(&avatar.slug)
                );
            }
        }
    }

    #[test]
    fn connection_status_changes_do_not_replace_pressed_controls_or_scroll() {
        // Ekza controls: a build without Ekza has none
        // (`a_build_without_ekza_lists_only_shipped_avatars_and_weapons`).
        if !crate::account_region::features().ekza {
            return;
        }
        let mut app = App::new();
        app.init_resource::<CollectionFilter>();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .init_resource::<AvatarPreview>()
            .init_resource::<AvatarThumbnails>()
            .init_resource::<TeamSelection>()
            .insert_resource(crate::ui::UiPlatform(crate::platform::UiProfile::Desktop))
            .add_systems(
                Update,
                (refresh_collection_catalogue, refresh_connection_labels).chain(),
            );
        let grid = app
            .world_mut()
            .spawn((
                CollectionGrid,
                CatalogueRevision(u64::MAX),
                Node::default(),
                ScrollPosition(Vec2::new(0.0, 120.0)),
            ))
            .id();
        app.update();
        let button = app
            .world_mut()
            .query::<(Entity, crate::ui::test_id::NodeKey)>()
            .iter(app.world())
            .find(|(_, name)| name.as_str() == "CollectionConnectAccount")
            .unwrap()
            .0;
        let label = app
            .world_mut()
            .query::<(Entity, crate::ui::test_id::NodeKey)>()
            .iter(app.world())
            .find(|(_, name)| name.as_str() == "CollectionAccountStatus")
            .unwrap()
            .0;
        app.world_mut()
            .entity_mut(button)
            .insert(Interaction::Pressed);
        app.world_mut().get_mut::<Text>(label).unwrap().0 = "Previous connection state".into();
        let children: Vec<_> = app.world().get::<Children>(grid).unwrap().iter().collect();
        app.update();
        assert_eq!(
            *app.world().get::<Interaction>(button).unwrap(),
            Interaction::Pressed
        );
        assert_ne!(
            app.world().get::<Text>(label).unwrap().0,
            "Previous connection state"
        );
        assert_eq!(
            app.world()
                .get::<Children>(grid)
                .unwrap()
                .iter()
                .collect::<Vec<_>>(),
            children
        );
        assert_eq!(app.world().get::<ScrollPosition>(grid).unwrap().y, 120.0);
    }

    #[test]
    fn the_avatar_grid_scrolls_by_wheel_page_keys_and_touch_drag() {
        use bevy::input::{
            mouse::{MouseScrollUnit, MouseWheel},
            touch::{TouchInput, TouchPhase},
        };
        let mut app = App::new();
        app.insert_resource(crate::ui::UiPlatform(crate::platform::UiProfile::Desktop))
            .init_resource::<ButtonInput<KeyCode>>()
            .add_message::<MouseWheel>()
            .add_message::<TouchInput>()
            .add_systems(Update, crate::ui::scroll::scroll_areas);
        let window = app
            .world_mut()
            .spawn((Window::default(), PrimaryWindow))
            .id();
        let grid = app
            .world_mut()
            .spawn((
                CollectionGrid,
                grid_scroll(),
                ComputedNode {
                    size: Vec2::new(400.0, 300.0),
                    content_size: Vec2::new(400.0, 1200.0),
                    inverse_scale_factor: 1.0,
                    ..default()
                },
                UiGlobalTransform::from_translation(Vec2::new(300.0, 300.0)),
            ))
            .id();
        let y = |app: &App| app.world().get::<ScrollPosition>(grid).unwrap().y;
        app.world_mut().write_message(MouseWheel {
            phase: bevy::input::touch::TouchPhase::Moved,
            unit: MouseScrollUnit::Line,
            x: 0.0,
            y: -1.0,
            window,
        });
        app.update();
        assert_eq!(y(&app), 48.0);
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::PageDown);
        app.update();
        assert_eq!(y(&app), 348.0);
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .reset_all();
        for (phase, dy) in [
            (TouchPhase::Started, 0.0),
            (TouchPhase::Moved, 2.0),
            (TouchPhase::Moved, 50.0),
            (TouchPhase::Ended, 50.0),
        ] {
            app.world_mut().write_message(TouchInput {
                window,
                id: 1,
                phase,
                position: Vec2::new(300.0, 300.0 - dy),
                force: None,
            });
        }
        app.update();
        assert_eq!(
            y(&app),
            398.0,
            "the grid follows the finger from the first pixel"
        );
    }

    #[test]
    fn library_weapons_list_first_and_carry_author_licence_and_attribution() {
        use omoba_passport::weapon_store::Entry;
        use shared::handheld::HandheldSelection as H;
        let entry = |id: &str, owned| Entry {
            id: id.into(),
            name: id.into(),
            author: Some("jinx-artist".into()),
            license: Some("CC-BY-4.0".into()),
            attribution: Some(format!("{id} by jinx-artist, CC-BY-4.0")),
            owned,
        };
        let packaged = &omoba_passport::weapons::catalog().items[..1];
        let shipped = format!("Handheld-{}", packaged[0].id);
        let choices = handheld_choices_from(
            packaged,
            vec![entry("ekza-owned", true), entry("ekza-public", false)],
        );
        let order: Vec<_> = choices.iter().map(|c| (c.id.as_str(), c.group)).collect();
        assert_eq!(
            order,
            [
                ("Handheld-ekza-owned", HandheldGroup::Library),
                ("Handheld-default", HandheldGroup::Included),
                (shipped.as_str(), HandheldGroup::Included),
                ("Handheld-ekza-public", HandheldGroup::Catalogue),
            ]
        );
        assert_eq!(choices[0].value, H::Item("ekza-owned".into()));
        assert_eq!(
            choices[0].credit.as_deref(),
            Some("jinx-artist · CC-BY-4.0")
        );
        assert_eq!(
            choices[3].credit.as_deref(),
            Some("jinx-artist · CC-BY-4.0")
        );
        assert!(choices[1..3].iter().all(|c| c.credit.is_none()));
        assert_eq!(
            choices[3].attribution.as_deref(),
            Some("ekza-public by jinx-artist, CC-BY-4.0")
        );
        assert!(choices[1..3].iter().all(|c| c.attribution.is_none()));
        // Signed out: no library group, the shipped choices lead as before.
        let signed_out = handheld_choices_from(packaged, vec![entry("ekza-public", false)]);
        assert_eq!(signed_out[0].value, H::ClassDefault);
        assert!(signed_out.iter().all(|c| c.group != HandheldGroup::Library));
        let anonymous = Entry {
            author: None,
            license: None,
            ..entry("ekza-anonymous", true)
        };
        assert_eq!(weapon_credit(&anonymous), tr("collection.unknown_author"));
    }

    #[test]
    fn a_studio_avatar_detail_credits_its_attribution_line() {
        use ekza_bevy_sdk::passport::{ProjectSupport, ProtectedAvatar, Rendition};
        // A unique Studio avatar in the process-wide registry.
        let protected = ProtectedAvatar {
            avatar_id: "ekza:avatar:7e57a77b-1d2c-4a3b-8c4d-00000000a771".into(),
            support: ProjectSupport {
                project_id: "omoba".into(),
                platform: "desktop".into(),
                profile: "humanoid-glb-v1".into(),
                status: "approved".into(),
                rendition: Rendition {
                    id: "sha256:".to_owned() + &"7".repeat(64),
                    url: "https://registry.example/v1/studio/assets/7/rendition".into(),
                    sha256: "7".repeat(64),
                    size_bytes: 4096,
                    format: "glb".into(),
                },
            },
        };
        let credit = "Pyre Sorcerer by Polygonal Mind (100Avatars R2), CC0 1.0";
        let studio = omoba_passport::avatars::register_store_avatar(AvatarDefinition {
            slug: omoba_passport::protected_slug(&protected),
            display_name: "Pyre Sorcerer".into(),
            collection: "Ekza store".into(),
            license: "CC0-1.0".into(),
            source_url: protected.support.rendition.url.clone(),
            author: Some("jinx-artist".into()),
            attribution: Some(credit.into()),
            thumbnail: None,
            passport: Some(protected),
            free: true,
        })
        .unwrap()
        .slug
        .clone();
        let shipped = omoba_passport::avatars::avatar_roster()[0].slug.clone();
        for (slug, expected) in [(studio, Some(credit)), (shipped, None)] {
            let mut app = App::new();
            app.add_plugins((MinimalPlugins, AssetPlugin::default()))
                .init_asset::<Image>()
                .init_resource::<AvatarPreview>()
                .init_resource::<ProfileCard>()
                .init_resource::<TeamSelection>()
                .insert_resource(crate::ui::UiPlatform(crate::platform::UiProfile::Desktop))
                .add_systems(Update, refresh_collection_details);
            app.world_mut()
                .resource_mut::<AvatarPreview>()
                .show_portrait(&slug);
            app.world_mut().spawn((Node::default(), DetailPanel));
            app.update();
            let mut labels = app.world_mut().query::<(&Name, &Text)>();
            let shown: Vec<_> = labels
                .iter(app.world())
                .filter(|(name, _)| name.as_str() == "AvatarAttribution")
                .map(|(_, text)| text.0.clone())
                .collect();
            assert_eq!(
                shown,
                expected.into_iter().map(str::to_owned).collect::<Vec<_>>()
            );
        }
    }

    #[test]
    fn the_weapons_tab_puts_the_library_and_its_market_hint_first() {
        // Ekza controls: a build without Ekza has none
        // (`a_build_without_ekza_lists_only_shipped_avatars_and_weapons`).
        if !crate::account_region::features().ekza {
            return;
        }
        let mut app = App::new();
        app.insert_resource(CollectionFilter::Weapons);
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .init_resource::<AvatarPreview>()
            .init_resource::<AvatarThumbnails>()
            .init_resource::<TeamSelection>()
            .insert_resource(crate::ui::UiPlatform(crate::platform::UiProfile::Desktop))
            .add_systems(Update, refresh_collection_catalogue);
        app.world_mut()
            .spawn((CollectionGrid, CatalogueRevision(u64::MAX), Node::default()));
        app.update();
        let find = |app: &mut App, key: &str| {
            app.world_mut()
                .query::<(Entity, crate::ui::test_id::NodeKey)>()
                .iter(app.world())
                .find(|(_, name)| name.as_str() == key)
                .map(|(entity, _)| entity)
        };
        let scroll = find(&mut app, "CollectionCatalogueScroll").unwrap();
        let order: Vec<_> = app
            .world()
            .get::<Children>(scroll)
            .unwrap()
            .iter()
            .collect();
        let at = |app: &mut App, key: &str| {
            let entity = find(app, key).unwrap_or_else(|| panic!("{key} is missing"));
            order.iter().position(|child| *child == entity).unwrap()
        };
        let library = at(&mut app, "CollectionWeaponLibraryHeading");
        let connect = at(&mut app, "CollectionWeaponsConnectAccount");
        let hint = at(&mut app, "CollectionWeaponMarketHint");
        let shipped = at(&mut app, "Handheld-default");
        let catalogue = at(&mut app, "CollectionWeaponCatalogueHeading");
        assert!(library < connect && connect < hint && hint < shipped && shipped < catalogue);
        // No account in tests: the disconnected hint points at this build's market.
        let hint = find(&mut app, "CollectionWeaponMarketHint").unwrap();
        assert_eq!(
            app.world().get::<Text>(hint).unwrap().0,
            library_hint(false)
        );
        let market = crate::session_config::market_address();
        assert!(library_hint(false).contains(&market));
        assert!(library_hint(true).contains(&market));
        assert_eq!(
            library_hint(false).contains("app.omoba.io/market"),
            crate::session_config::BUILD_CONTOUR.is_none()
        );
    }

    /// The market host is never written into a dictionary: every locale names
    /// it through `{market}`, which this build fills with its own contour's.
    #[test]
    fn every_locale_names_the_market_through_its_placeholder() {
        use crate::i18n::{available_locales, tr_in, trf_in};
        for locale in available_locales() {
            for key in [
                "collection.weapons_market_hint",
                "collection.weapons_library_empty",
            ] {
                let template = tr_in(key, locale);
                assert!(template.contains("{market}"), "{}: {key}", locale.code());
                assert!(!template.contains("omoba.io"), "{}: {key}", locale.code());
                let dev = trf_in(key, locale, &[("market", &"app.dev.omoba.io/market")]);
                assert!(dev.contains("app.dev.omoba.io/market"), "{dev}");
                assert!(!dev.contains("{market}"), "{dev}");
            }
        }
    }

    #[test]
    fn a_build_without_ekza_lists_only_shipped_avatars_and_weapons() {
        use shared::market::Market;
        let ekza = Market::Global.default_features().ekza;
        let tabs = |ekza| -> Vec<_> {
            CollectionFilter::tabs(ekza)
                .into_iter()
                .map(|(value, _, _)| value)
                .collect()
        };
        assert!(tabs(ekza).contains(&CollectionFilter::Studio));
        assert_eq!(avatar_sections(ekza), [true, false]);
        assert_eq!(HandheldGroup::listed(ekza), HandheldGroup::ALL);
        for market in [Market::Ru, Market::Cn] {
            let ekza = market.default_features().ekza;
            assert_eq!(
                tabs(ekza),
                [
                    CollectionFilter::All,
                    CollectionFilter::Weapons,
                    CollectionFilter::Face,
                    CollectionFilter::Included
                ]
            );
            assert_eq!(avatar_sections(ekza), [true]);
            assert_eq!(HandheldGroup::listed(ekza), [HandheldGroup::Included]);
        }
    }

    #[test]
    fn defaults_precede_the_studio_library() {
        let entries = collection_entries();
        let mut studio = false;
        for (_, source) in entries {
            if source != AvatarSource::Default {
                studio = true;
            }
            assert!(!studio || source != AvatarSource::Default);
        }
    }

    #[test]
    fn collection_has_no_duplicate_slugs() {
        let entries = collection_entries();
        let mut slugs: Vec<&str> = entries
            .iter()
            .map(|(avatar, _)| avatar.slug.as_str())
            .collect();
        slugs.sort_unstable();
        let before = slugs.len();
        slugs.dedup();
        assert_eq!(
            before,
            slugs.len(),
            "the collection must not repeat avatars"
        );
    }

    #[test]
    fn shipped_avatars_are_listed() {
        assert!(
            !collection_entries().is_empty(),
            "the shipped roster must be visible in the collection"
        );
    }

    #[test]
    fn a_tile_press_selects_once_repaints_and_a_disabled_tile_does_nothing() {
        use crate::ui::test_id::harness;
        let mut app = harness::kit_app();
        app.init_resource::<Assets<Image>>()
            .init_resource::<AvatarPreview>()
            .init_resource::<CollectionDrag>()
            .init_resource::<TeamSelection>()
            .init_resource::<ProfileCard>()
            .init_resource::<NextState<AppScreen>>()
            .add_ui_action::<CollectionAction>()
            .add_systems(Update, collection_actions.after(UiSet::Dispatch));
        harness::spawn_ui(app.world_mut(), |grid| {
            for slug in ["first", "second"] {
                grid.spawn((
                    Button,
                    ButtonStyle::new(ButtonKind::Tile),
                    BackgroundColor(theme::TILE),
                    UiAction(CollectionAction::Select(slug.into())),
                    TestId::new(format!("CollectionTile-{slug}")),
                ));
            }
            screen_button(
                grid,
                "Back",
                ButtonKind::Secondary,
                CollectionAction::Back,
                "CollectionBack",
            );
        });
        app.update();
        harness::press(app.world_mut(), "CollectionTile-second");
        app.update();
        assert_eq!(
            harness::drain_actions::<CollectionAction>(app.world_mut()),
            [CollectionAction::Select("second".into())]
        );
        assert_eq!(
            app.world().resource::<AvatarPreview>().slug.as_deref(),
            Some("second")
        );
        app.update();
        assert!(harness::drain_actions::<CollectionAction>(app.world_mut()).is_empty());
        let second = harness::find(app.world_mut(), "CollectionTile-second").unwrap();
        assert!(app.world().get::<ButtonStyle>(second).unwrap().selected);
        assert_eq!(
            app.world().get::<BackgroundColor>(second).unwrap().0,
            theme::TILE_SELECTED
        );
        harness::set_disabled(app.world_mut(), "CollectionTile-first", true);
        harness::press(app.world_mut(), "CollectionTile-first");
        harness::set_disabled(app.world_mut(), "CollectionBack", true);
        harness::press(app.world_mut(), "CollectionBack");
        app.update();
        assert_eq!(
            app.world().resource::<AvatarPreview>().slug.as_deref(),
            Some("second")
        );
        assert!(matches!(
            *app.world().resource::<NextState<AppScreen>>(),
            NextState::Unchanged
        ));
    }
    #[test]
    fn common_clip_names_come_from_the_dictionary() {
        assert_eq!(clip_display("idle"), "Idle");
        assert_eq!(clip_display("Attack"), "Attack");
        assert_eq!(
            crate::i18n::lookup_in(
                crate::i18n::LocaleId::parse("zh-Hans").unwrap(),
                "collection.clip.walk"
            ),
            Some("行走")
        );
        assert_eq!(clip_display("walk_cycle"), "Walk Cycle");
    }
}
