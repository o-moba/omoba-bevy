//! Hero and appearance selection before a match.
//!
//! Each class has a bundled model and can equip an eligible hosted skin.
//! Picking a team commits the class, appearance and team in one packet.
// i18n-strict

use crate::ui::Button;
use bevy::prelude::*;
use omoba_passport::avatars::avatar_roster;
use shared::prematch::Role;
use shared::{HeroClass, handheld::HandheldSelection};
use std::collections::HashMap;

pub use crate::domain::Team;
use crate::frontend::AppScreen;
use crate::i18n::{Locale, Localized, data, locale_changed, tr};
use crate::net::{ClientConnectionState, ClientSession, NetworkCommand, SessionUiCommand};
use crate::sprite::{PlayerVisualMode, SpriteVisualAssets};
use crate::ui::kit_assets::Icon;
use crate::ui::theme::ButtonKind;
use crate::ui::theme::{self, TextStyle};
use crate::ui::tokens::{Metric, TextRole};
use crate::ui::widgets::ButtonStyle;
use crate::ui::{Activated, FocusEntry, TestId, UiAction, UiActionAppExt, UiSet};
pub use shared::wire::CharacterChoice;

mod practice_input;
pub(crate) mod practice_picker;

const TEAM_BUTTON_SIZE: f32 = 64.0;
const TEAM_BUTTON_GAP: f32 = 28.0;
const CLASS_BUTTON_WIDTH: f32 = 190.0;
const CLASS_BUTTON_HEIGHT: f32 = 60.0;
const CLASS_BUTTON_GAP: f32 = 12.0;
const AVATAR_BUTTON_WIDTH: f32 = 76.0;
const AVATAR_BUTTON_HEIGHT: f32 = 92.0;
const AVATAR_THUMBNAIL_SIZE: f32 = 56.0;
const AVATAR_GRID_GAP: f32 = 8.0;
const AVATAR_GRID_COLUMNS: usize = 8;
const SPRITE_GRID_MAX_COLUMNS: usize = 5;
const SPRITE_GRID_WIDTH_PERCENT: f32 = 92.0;
// Opaque: the match world must not be visible while a hero is being picked.
const TEAM_OVERLAY_COLOR: Color = crate::ui::theme::BACKDROP;
const SELECT_BUTTON_COLOR: Color = crate::ui::theme::TILE;
const SELECT_BUTTON_SELECTED_COLOR: Color = crate::ui::theme::TILE_SELECTED;

/// Every press on hero select. Buttons carry `UiAction<HeroSelectAction>`
/// and a `ButtonStyle`; the lock-in itself is decided by [`lock_in`].
#[derive(Clone, Debug, PartialEq, Eq)]
enum HeroSelectAction {
    Back,
    Class(HeroClass),
    PracticeFilter(Option<Role>),
    PracticeSkin(i8),
    Inspect(usize),
    ToggleOverview,
    Page(i8),
    SaveFavorite,
    Avatar(String),
    Sprite(String),
    LockIn(Team),
}

#[derive(Default, Resource)]
pub(crate) struct FavoritePicker(pub Option<HeroClass>);

#[derive(Default, Resource)]
pub(crate) struct PracticePickerState {
    active: bool,
    pub(crate) favorite: Option<HeroClass>,
    filter: Option<Role>,
    skin_index: usize,
    inspect: Option<usize>,
    overview: bool,
    skins: Vec<&'static str>,
}

impl PracticePickerState {
    fn select_hero(&mut self, class: HeroClass) {
        // The current practice catalog ships one admitted skin per hero.
        self.skins.clear();
        self.skins.push(class.default_avatar_slug());
        self.skin_index = 0;
        self.inspect = None;
    }

    fn skin_count(&self) -> usize {
        self.skins.len()
    }

    fn selected_skin(&self) -> Option<&'static str> {
        self.skins.get(self.skin_index).copied()
    }

    fn step_skin(&mut self, direction: i8) {
        let count = self.skin_count();
        if count > 1 {
            self.skin_index = (self.skin_index as isize + isize::from(direction.signum()))
                .rem_euclid(count as isize) as usize;
        }
    }

    fn join_avatar<'a>(
        &self,
        selection: &'a TeamSelection,
        sandbox: bool,
        offline: bool,
    ) -> Option<&'a str> {
        self.active
            .then(|| self.selected_skin())
            .flatten()
            .or_else(|| selection.join_avatar(sandbox, offline))
    }
}

#[derive(Resource)]
pub struct TeamSelection {
    pub handheld: HandheldSelection,
    pub(crate) handheld_by_class: HashMap<HeroClass, HandheldSelection>,
    pub team: Option<Team>,
    /// Legacy SDK character; used as the model when no roster avatar is picked.
    pub character: CharacterChoice,
    /// Selected hero class (gameplay kit).
    pub hero_class: HeroClass,
    /// An explicitly equipped skin for the selected class.
    pub avatar: Option<String>,
    /// Selected 2D sprite character, preserved independently of the 3D avatar.
    pub sprite_character: String,
}

pub(crate) fn handheld_for_class(
    choice: &HandheldSelection,
    class: HeroClass,
) -> HandheldSelection {
    if choice.allowed_in_match() && choice.compatible(class) {
        choice.clone()
    } else {
        HandheldSelection::ClassDefault
    }
}

pub(crate) fn combat_avatar_available(class: HeroClass, slug: &str) -> bool {
    slug == class.default_avatar_slug()
        || (crate::account_region::features().ekza
            && crate::passport::avatar_library_signed_in()
            && omoba_passport::avatars::avatar_definition(slug).is_some_and(|avatar| {
                avatar.passport.is_some()
                    && omoba_passport::avatars::skin_class(avatar).is_none_or(|required| {
                        required == class && omoba_passport::store::knows(slug)
                    })
                    && crate::passport::can_select(avatar)
            }))
}

/// The bundled hero is always available. An account look is offered only
/// while both market policy and the current entitlement snapshot allow it.
/// Re-evaluate on every catalogue revision without mutating saved preferences.
pub(crate) fn eligible_skins<'a>(
    hero: HeroClass,
    library_enabled: bool,
    catalogue: impl IntoIterator<Item = &'a str>,
    can_use: impl Fn(&str) -> bool,
) -> Vec<&'a str> {
    let mut skins = vec![hero.default_avatar_slug()];
    if library_enabled {
        for slug in catalogue {
            if !slug.is_empty() && !skins.contains(&slug) && can_use(slug) {
                skins.push(slug);
            }
        }
    }
    skins
}

fn included_practice_avatar(slug: &str) -> bool {
    avatar_roster()
        .iter()
        .any(|avatar| avatar.slug == slug && avatar.passport.is_none())
}

impl TeamSelection {
    pub(crate) fn effective_handheld(&self) -> HandheldSelection {
        handheld_for_class(&self.handheld, self.hero_class)
    }

    pub(crate) fn match_handheld_for(&self, class: HeroClass) -> HandheldSelection {
        if class == self.hero_class {
            return self.effective_handheld();
        }
        self.handheld_by_class
            .get(&class)
            .map(|choice| handheld_for_class(choice, class))
            .unwrap_or_default()
    }

    pub(crate) fn set_match_handheld(&mut self, choice: HandheldSelection) {
        let choice = handheld_for_class(&choice, self.hero_class);
        if choice.is_default() {
            self.handheld_by_class.remove(&self.hero_class);
        } else {
            self.handheld_by_class
                .insert(self.hero_class, choice.clone());
        }
        self.handheld = choice;
    }

    pub(crate) fn effective_avatar(&self) -> Option<&str> {
        Some(
            self.avatar
                .as_deref()
                .filter(|slug| combat_avatar_available(self.hero_class, slug))
                .unwrap_or(self.hero_class.default_avatar_slug()),
        )
    }

    fn join_avatar(&self, sandbox: bool, offline: bool) -> Option<&str> {
        sandbox
            .then(|| crate::sandbox::launch().avatar.as_deref())
            .flatten()
            .or_else(|| self.effective_avatar())
            .filter(|slug| !offline || included_practice_avatar(slug))
            .or(Some(self.hero_class.default_avatar_slug()))
    }

    pub(crate) fn pick_class(&mut self, class: HeroClass) {
        if self.hero_class != class {
            self.set_match_handheld(self.handheld.clone());
            self.handheld = self.match_handheld_for(class);
            self.avatar = None;
            self.hero_class = class;
        }
        self.set_match_handheld(self.handheld.clone());
    }
}

impl Default for TeamSelection {
    fn default() -> Self {
        Self {
            handheld: Default::default(),
            handheld_by_class: HashMap::new(),
            team: None,
            character: CharacterChoice::default(),
            hero_class: HeroClass::default(),
            avatar: None,
            sprite_character: shared::DEFAULT_SPRITE_CHARACTER_ID.to_owned(),
        }
    }
}

impl TeamSelection {
    /// A public queue starts with the profile's main class.
    pub(crate) fn queue_from_card(
        &mut self,
        card: &crate::frontend::card::ProfileCard,
    ) -> NetworkCommand {
        self.pick_class(card.main_class);
        // A committed join enables local actor admission. The allocation's
        // server-assigned team replaces this placeholder on the first snapshot.
        self.team = Some(Team::Green);
        NetworkCommand::JoinPrematch {
            handheld: self.handheld.clone(),
            character: self.character,
            hero_class: self.hero_class,
            avatar: self.effective_avatar().map(str::to_owned),
            sprite_character: Some(self.sprite_character.clone()),
        }
    }
}

/// Thumbnail image handles for the avatar grid, keyed by slug.
#[derive(Resource, Default)]
pub struct AvatarThumbnails(pub HashMap<String, Handle<Image>>);

pub struct TeamSelectPlugin;

impl Plugin for TeamSelectPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<TeamSelection>()
            .init_resource::<FavoritePicker>()
            .init_resource::<PracticePickerState>()
            .init_resource::<AvatarThumbnails>()
            .add_ui_action::<HeroSelectAction>()
            // Thumbnails are loaded up front so the collection and the profile
            // card can draw avatars without opening the picker first.
            .add_systems(
                Startup,
                preload_avatar_thumbnails
                    .after(crate::persistence::load_persistent_client_settings)
                    .after(crate::sprite::load_sprite_visual_assets),
            )
            // The picker is a screen now: it exists only while the player is
            // choosing a hero, never behind or on top of a live match.
            .add_systems(OnEnter(AppScreen::HeroSelect), setup_team_select_ui)
            .add_systems(
                Update,
                (
                    // Before the network send: the join written by a lock-in is
                    // committed in the same frame, so the search screen never
                    // opens on an uncommitted join.
                    practice_input::practice_skin_input
                        .after(UiSet::Dispatch)
                        .before(team_select_ui_system),
                    team_select_ui_system
                        .after(UiSet::Dispatch)
                        .before(crate::net::ClientNetPipeline::SendCommands),
                    sync_hero_panel.after(team_select_ui_system),
                    practice_picker::sync_selection.after(team_select_ui_system),
                    practice_picker::sync_abilities.after(team_select_ui_system),
                    sync_hero_select_status,
                    apply_phone_copy,
                )
                    .run_if(in_state(AppScreen::HeroSelect)),
            )
            .add_systems(Update, attach_avatar_thumbnails)
            .add_systems(
                Update,
                sync_picker_catalogue
                    .before(team_select_ui_system)
                    .run_if(in_state(AppScreen::HeroSelect)),
            )
            .add_systems(Update, (autojoin_from_env, sync_practice_picker));
        app.add_systems(
            PostUpdate,
            (layout_spacious_picker, practice_picker::layout)
                .after(crate::mobile_ui::MobileUiLayout)
                .before(bevy::ui::UiSystems::Layout)
                .run_if(in_state(AppScreen::HeroSelect)),
        );
        app.add_systems(
            PostUpdate,
            (practice_picker::reveal_pick, sync_picker_scrollbar)
                .chain()
                .after(bevy::ui::UiSystems::Layout)
                .run_if(in_state(AppScreen::HeroSelect)),
        );
    }
}

#[derive(Component)]
pub struct TeamSelectRoot;

/// Leaves the picker without committing a join.
#[derive(Component)]
pub struct HeroSelectBackButton;

/// Connection status inside the picker header.
#[derive(Component)]
struct HeroSelectStatus;

/// Admission failures have their own stable place above the primary action.
#[derive(Component)]
struct HeroSelectNotice;

#[derive(Component)]
struct JoinActionLabel;

/// A hero-select label with a shorter phone wording: [`apply_phone_copy`]
/// points its `Localized` key at `phone` on a phone and at `desktop`
/// elsewhere (the relabel system then rewrites the text).
#[derive(Component)]
struct PhoneCopy {
    desktop: &'static str,
    phone: &'static str,
}

impl PhoneCopy {
    /// The label (filled with the desktop wording) and its phone variant.
    fn label(desktop: &'static str, phone: &'static str) -> (Text, Localized, Self) {
        let (text, localized) = Localized::new(desktop).into_text();
        (text, localized, Self { desktop, phone })
    }
}

fn apply_phone_copy(
    mobile: Option<Res<crate::mobile_controls::MobileControls>>,
    mut labels: Query<(Ref<PhoneCopy>, &mut Localized)>,
) {
    let phone = mobile.as_ref().is_some_and(|mobile| mobile.enabled);
    let platform_changed = mobile.as_ref().is_some_and(|mobile| mobile.is_changed());
    for (copy, mut localized) in &mut labels {
        if !platform_changed && !copy.is_added() {
            continue;
        }
        let key = if phone { copy.phone } else { copy.desktop };
        if localized.key != key {
            localized.key = key;
        }
    }
}

/// Dictionary keys of a class's name and tagline, for `Localized` labels.
fn class_keys(class: HeroClass) -> (&'static str, &'static str) {
    match class {
        HeroClass::Warrior => ("hero.warrior.name", "hero.warrior.tagline"),
        HeroClass::Mage => ("hero.mage.name", "hero.mage.tagline"),
        HeroClass::Ranger => ("hero.ranger.name", "hero.ranger.tagline"),
        HeroClass::Cleric => ("hero.cleric.name", "hero.cleric.tagline"),
        HeroClass::Warden => ("hero.warden.name", "hero.warden.tagline"),
        HeroClass::Dawnweaver => ("hero.dawnweaver.name", "hero.dawnweaver.tagline"),
        HeroClass::Wildspark => ("hero.wildspark.name", "hero.wildspark.tagline"),
        HeroClass::Cinderforge => ("hero.cinderforge.name", "hero.cinderforge.tagline"),
        HeroClass::Edgeweaver => ("hero.edgeweaver.name", "hero.edgeweaver.tagline"),
        HeroClass::Stormfist => ("hero.stormfist.name", "hero.stormfist.tagline"),
        HeroClass::Veilstalker => ("hero.veilstalker.name", "hero.veilstalker.tagline"),
        HeroClass::Emberveil => ("hero.emberveil.name", "hero.emberveil.tagline"),
        HeroClass::Orbitwright => ("hero.orbitwright.name", "hero.orbitwright.tagline"),
        HeroClass::Riftshot => ("hero.riftshot.name", "hero.riftshot.tagline"),
        HeroClass::Chainkeeper => ("hero.chainkeeper.name", "hero.chainkeeper.tagline"),
        HeroClass::Frostguard => ("hero.frostguard.name", "hero.frostguard.tagline"),
        HeroClass::Adventurer => ("hero.adventurer.name", "hero.adventurer.tagline"),
    }
}

/// `Warrior · Melee bruiser…` in the active language.
fn class_line(class: HeroClass) -> String {
    format!("{} · {}", data::hero_name(class), data::hero_tagline(class))
}

#[derive(Component)]
struct TeamSelectButton;

#[derive(Component)]
struct ClassSelectButton;

#[derive(Component)]
struct ClassSelectLabel(HeroClass);

#[derive(Component)]
struct AvatarSelectButton;

/// Placeholder node inside an avatar button that receives the thumbnail image
/// once [`AvatarThumbnails`] has a handle for the slug.
#[derive(Component)]
struct AvatarThumbnailSlot {
    slug: String,
}

#[derive(Component)]
struct ModelAvatarGrid;

#[derive(Component)]
struct StudioAvatarRow;

#[derive(Component)]
struct PickerScrollbar(Entity);

#[derive(Component)]
struct SpriteAvatarGrid;

#[derive(Component)]
struct SpriteSelectButton;

#[derive(Clone, Copy, Debug, PartialEq)]
struct SpriteGridLayout {
    columns: usize,
    rows: usize,
    max_width: f32,
}

fn sprite_grid_layout(character_count: usize) -> SpriteGridLayout {
    let columns = character_count.clamp(1, SPRITE_GRID_MAX_COLUMNS);
    SpriteGridLayout {
        columns,
        rows: character_count.div_ceil(columns),
        max_width: columns as f32 * AVATAR_BUTTON_WIDTH
            + columns.saturating_sub(1) as f32 * AVATAR_GRID_GAP,
    }
}

fn update_sprite_selection(selection: &mut TeamSelection, requested: &str) -> bool {
    let normalized = shared::normalize_sprite_character_id(Some(requested));
    if crate::sprite_roster::sprite_character_definition(normalized)
        .is_some_and(|entry| entry.render_fallback.is_some())
    {
        return false;
    }
    if selection.sprite_character == normalized {
        false
    } else {
        selection.sprite_character = normalized.to_owned();
        true
    }
}

fn setup_team_select_ui(
    mut favorite: Option<ResMut<FavoritePicker>>,
    card: Option<Res<crate::frontend::card::ProfileCard>>,
    mut selection: ResMut<TeamSelection>,
    mut practice: ResMut<PracticePickerState>,
    visual_mode: Res<PlayerVisualMode>,
    sprite_assets: Res<SpriteVisualAssets>,
    asset_server: Res<AssetServer>,
    mut thumbnails: ResMut<AvatarThumbnails>,
    mut preview: ResMut<crate::frontend::preview::AvatarPreview>,
    session: Res<ClientSession>,
    windows: Query<&Window, With<bevy::window::PrimaryWindow>>,
    mut commands: Commands,
) {
    // Entering the picker always means "not committed yet", even when the
    // player backed out of a queue with a team already chosen.
    selection.team = None;
    let sandbox = crate::sandbox::requested();
    *practice = PracticePickerState::default();
    practice.favorite = favorite.as_mut().and_then(|f| f.0.take());
    practice.active =
        practice.favorite.is_some() || (!sandbox && *visual_mode == PlayerVisualMode::Models3d);
    let initial = practice.favorite.unwrap_or(selection.hero_class);
    if practice.active {
        practice.select_hero(initial);
    }
    load_avatar_thumbnails(&asset_server, *visual_mode, &mut thumbnails);
    if let Some(slug) = practice.join_avatar(&selection, sandbox, session.is_offline()) {
        preview.show_portrait(slug);
    } else {
        preview.slug = None;
    }
    let image = preview.image.clone();
    let compact = is_compact(&windows);
    if practice.active {
        let mode = if practice.favorite.is_some() {
            practice_picker::Mode::Favorite
        } else if session.is_aram() {
            practice_picker::Mode::Shard
        } else if session.is_offline() {
            practice_picker::Mode::Practice
        } else {
            practice_picker::Mode::Join
        };
        practice_picker::spawn(
            &mut commands,
            initial,
            image,
            compact,
            mode,
            card.as_deref().map(|card| card.main_class),
        );
    } else {
        spawn_team_select_ui(
            &mut commands,
            &selection,
            *visual_mode,
            &sprite_assets,
            image,
            compact,
        );
    }
}

/// A short window gets the compact picker layout.
fn is_compact(windows: &Query<&Window, With<bevy::window::PrimaryWindow>>) -> bool {
    windows
        .single()
        .is_ok_and(|window| window.resolution.height() < COMPACT_HEIGHT)
}

/// Avatar thumbnails are used outside the picker (profile card, collection),
/// so they are requested once at startup.
fn preload_avatar_thumbnails(
    visual_mode: Res<PlayerVisualMode>,
    asset_server: Res<AssetServer>,
    mut thumbnails: ResMut<AvatarThumbnails>,
) {
    load_avatar_thumbnails(&asset_server, *visual_mode, &mut thumbnails);
}

fn load_avatar_thumbnails(
    asset_server: &AssetServer,
    visual_mode: PlayerVisualMode,
    thumbnails: &mut AvatarThumbnails,
) {
    if visual_mode != PlayerVisualMode::Models3d {
        return;
    }
    for avatar in avatar_roster()
        .iter()
        .cloned()
        .chain(omoba_passport::store::catalogue_definitions())
    {
        if let Some(thumbnail) = crate::passport::thumbnail_asset_path(&avatar) {
            thumbnails
                .0
                .insert(avatar.slug.clone(), asset_server.load(thumbnail));
        }
    }
}

/// Refresh the picker when sign-in or a catalogue update makes skins available.
fn sync_picker_catalogue(
    mut commands: Commands,
    selection: Res<TeamSelection>,
    visual_mode: Res<PlayerVisualMode>,
    asset_server: Res<AssetServer>,
    mut thumbnails: ResMut<AvatarThumbnails>,
    grids: Query<Entity, With<ModelAvatarGrid>>,
    studio_rows: Query<(Entity, &ChildOf), With<StudioAvatarRow>>,
    mut listed_revision: Local<Option<u64>>,
    mut listed_signed_in: Local<Option<bool>>,
) {
    if selection.team.is_some() || *visual_mode != PlayerVisualMode::Models3d {
        return;
    }
    let Ok(grid) = grids.single() else { return };
    crate::passport::poll_wallet();
    crate::passport::poll_account();
    let catalogue = crate::passport::avatar_catalogue();
    let signed_in = crate::passport::avatar_library_signed_in();
    let stale = picker_catalogue_changed(
        *listed_revision,
        catalogue.revision,
        *listed_signed_in,
        signed_in,
    );
    *listed_signed_in = Some(signed_in);
    *listed_revision = Some(catalogue.revision);
    if stale {
        // The class pane, avatar grid and bundled tiles keep their UI state.
        for (row, parent) in &studio_rows {
            if parent.parent() == grid {
                commands.entity(row).despawn();
            }
        }
        load_avatar_thumbnails(&asset_server, *visual_mode, &mut thumbnails);
        if signed_in {
            commands.entity(grid).with_children(|grid| {
                spawn_picker_studio_rows(grid, &selection, &catalogue.entries);
            });
        }
    }
}

fn picker_catalogue_changed(
    previous_revision: Option<u64>,
    revision: u64,
    previous_signed_in: Option<bool>,
    signed_in: bool,
) -> bool {
    previous_revision != Some(revision) || previous_signed_in != Some(signed_in)
}

/// Window height under which the picker switches to its compact layout.
const COMPACT_HEIGHT: f32 = 700.0;

pub fn spawn_team_select_ui(
    commands: &mut Commands,
    selection: &TeamSelection,
    visual_mode: PlayerVisualMode,
    sprite_assets: &SpriteVisualAssets,
    preview_image: Handle<Image>,
    compact: bool,
) {
    let sprite_grid = sprite_grid_layout(crate::sprite_roster::sprite_character_roster().len());
    let root = commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                right: Val::Px(0.0),
                top: Val::Px(0.0),
                bottom: Val::Px(0.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(if compact { 5.0 } else { 10.0 }),
                // Room on the right for the live hero panel (3D mode only).
                // Proportional, so a small window keeps both columns readable.
                padding: UiRect::axes(Val::Px(18.0), Val::Px(18.0)).with_right(
                    if visual_mode == PlayerVisualMode::Models3d {
                        Val::Percent(HERO_PANEL_PERCENT + 2.0)
                    } else {
                        Val::Px(18.0)
                    },
                ),
                ..default()
            },
            BackgroundColor(TEAM_OVERLAY_COLOR),
            ZIndex(crate::ui::theme::SCREEN_Z),
            // Leaving hero select always takes the picker with it, whether the
            // player locked in, went back, or the session pulled the screen.
            bevy::state::state_scoped::DespawnOnExit(AppScreen::HeroSelect),
            TeamSelectRoot,
            PickerPart::Root,
            Name::new("TeamSelectOverlay"),
        ))
        .with_children(|parent| {
            crate::ui::living_background::spawn(
                parent,
                crate::ui::living_background::LivingScene::Arena,
                crate::ui::living_background::LivingBands {
                    header: Some(120.0),
                    footer: None,
                },
                crate::ui::theme::Form::of(compact),
            );
            parent.spawn((
                crate::ui::widgets::surfaces::ornament_frame(),
                PickerPart::SpaciousOnly,
                Name::new("HeroSelectOrnament"),
            ));
            parent
                .spawn((
                    Node {
                        width: Val::Percent(100.0),
                        justify_content: JustifyContent::FlexStart,
                        align_items: AlignItems::Center,
                        column_gap: Val::Px(16.0),
                        ..default()
                    },
                    PickerPart::Header,
                    Name::new("HeroSelectHeader"),
                ))
                .with_children(|header| {
                    header
                        .spawn((
                            Button,
                            Node {
                                padding: UiRect::axes(Val::Px(16.0), Val::Px(7.0)),
                                justify_content: JustifyContent::Center,
                                align_items: AlignItems::Center,
                                ..default()
                            },
                            BackgroundColor(SELECT_BUTTON_COLOR),
                            ButtonStyle::new(ButtonKind::Secondary),
                            UiAction(HeroSelectAction::Back),
                            HeroSelectBackButton,
                            PickerPart::Back,
                            TestId::new("HeroSelectBack"),
                        ))
                        .with_children(|button| {
                            button.spawn(crate::ui::widgets::icon_node(
                                Icon::NavChevronLeft,
                                20.0,
                                theme::GOLD,
                            ));
                            button.spawn((
                                Localized::new("team.back").into_text(),
                                theme::role_text(TextRole::Button),
                                TextColor(theme::IVORY),
                                PickerPart::SpaciousOnly,
                                Name::new("HeroSelectBackLabel"),
                            ));
                        });
                    header.spawn((
                        Localized::new("team.title").into_text(),
                        TextFont {
                            font_size: (26.0).into(),
                            ..default()
                        },
                        TextStyle::new(TextRole::Title),
                        TextColor(theme::GOLD),
                        PickerPart::Title,
                        Name::new("HeroSelectTitle"),
                    ));
                    header.spawn((
                        Text::new(String::new()),
                        TextFont {
                            font_size: (13.0).into(),
                            ..default()
                        },
                        TextStyle::keep_case(TextRole::Caption),
                        TextColor(crate::ui::theme::MUTED),
                        Node {
                            margin: UiRect::left(Val::Auto),
                            max_width: Val::Percent(45.0),
                            ..default()
                        },
                        HeroSelectStatus,
                        PickerPart::Status,
                        Name::new("HeroSelectStatus"),
                    ));
                });
            spawn_section_title(
                parent,
                PhoneCopy::label("team.section.class", "team.section.class_phone"),
                PickerPart::ClassesTitle,
                "ClassSelectTitle",
            );

            let class_grid = parent
                .spawn((
                    Node {
                        flex_direction: FlexDirection::Row,
                        flex_wrap: FlexWrap::Wrap,
                        justify_content: JustifyContent::Center,
                        max_width: Val::Percent(100.0),
                        column_gap: Val::Px(CLASS_BUTTON_GAP),
                        row_gap: Val::Px(CLASS_BUTTON_GAP),
                        ..default()
                    },
                    PickerPart::Classes,
                    Name::new("ClassButtonsRow"),
                    crate::ui::ScrollArea::wheel(48.0)
                        .page_keys(180.0)
                        .hover_only()
                        .touch_drag(8.0)
                        .keyed(0x434c4153),
                ))
                .with_children(|row| {
                    for class in HeroClass::ALL {
                        spawn_class_button(row, class, selection.hero_class == class);
                    }
                })
                .id();
            spawn_picker_scrollbar(
                parent,
                class_grid,
                PickerPart::ClassesTrack,
                "ClassPickerScrollbar",
            );

            spawn_section_title(
                parent,
                PhoneCopy::label("team.section.avatar", "team.section.avatar_phone"),
                PickerPart::SkinsTitle,
                "AvatarSelectTitle",
            );
            parent.spawn((
                PhoneCopy::label("team.scroll_hint", "team.scroll_hint_phone"),
                TextFont {
                    font_size: (12.5).into(),
                    ..default()
                },
                TextColor(crate::ui::theme::MUTED),
                PickerPart::Hidden,
                Name::new("RendererStatus"),
            ));

            let avatar_grid = parent
                .spawn((
                    Node {
                        display: if visual_mode == PlayerVisualMode::Models3d {
                            Display::Flex
                        } else {
                            Display::None
                        },
                        width: Val::Percent(92.0),
                        max_width: Val::Px(
                            AVATAR_GRID_COLUMNS as f32 * (AVATAR_BUTTON_WIDTH + AVATAR_GRID_GAP),
                        ),
                        // Whole rows only: a half-cut row reads as a broken
                        // layout rather than as something to scroll. A short
                        // window gets one row so the lock-in stays visible.
                        max_height: Val::Px(
                            if compact { 1.0 } else { 2.0 }
                                * (AVATAR_BUTTON_HEIGHT + AVATAR_GRID_GAP)
                                + AVATAR_GRID_GAP,
                        ),
                        overflow: Overflow::scroll_y(),
                        flex_shrink: 0.0,
                        flex_direction: FlexDirection::Row,
                        flex_wrap: FlexWrap::Wrap,
                        justify_content: JustifyContent::Center,
                        column_gap: Val::Px(AVATAR_GRID_GAP),
                        row_gap: Val::Px(AVATAR_GRID_GAP),
                        ..default()
                    },
                    if visual_mode == PlayerVisualMode::Models3d {
                        Visibility::Visible
                    } else {
                        Visibility::Hidden
                    },
                    roster_scroll(),
                    ModelAvatarGrid,
                    BackgroundColor(crate::ui::theme::perceptual(
                        crate::ui::tokens::color::SURFACE_1,
                    )),
                    PickerPart::Skins,
                    Name::new("AvatarGrid"),
                ))
                .with_children(|grid| {
                    if visual_mode != PlayerVisualMode::Models3d {
                        return;
                    }
                    spawn_avatar_group_label(grid, "team.group.default", "DefaultAvatarsLabel", ());
                    for avatar in crate::passport::default_avatars()
                        .into_iter()
                        .filter(|avatar| {
                            omoba_passport::avatars::is_class_default_slug(&avatar.slug)
                        })
                    {
                        spawn_avatar_button(
                            grid,
                            &avatar.slug,
                            &avatar.display_name,
                            selection.effective_avatar() == Some(avatar.slug.as_str()),
                            (),
                        );
                    }
                    if crate::passport::avatar_library_signed_in() {
                        spawn_picker_studio_rows(
                            grid,
                            selection,
                            &crate::passport::avatar_catalogue().entries,
                        );
                    }
                })
                .id();
            spawn_picker_scrollbar(
                parent,
                avatar_grid,
                PickerPart::SkinsTrack,
                "PickerScrollbar",
            );

            parent
                .spawn((
                    Node {
                        display: if visual_mode == PlayerVisualMode::Sprite2d {
                            Display::Flex
                        } else {
                            Display::None
                        },
                        max_height: Val::Vh(32.0),
                        overflow: Overflow::scroll_y(),
                        flex_shrink: 0.0,
                        width: Val::Percent(SPRITE_GRID_WIDTH_PERCENT),
                        max_width: Val::Px(sprite_grid.max_width),
                        flex_direction: FlexDirection::Row,
                        flex_wrap: FlexWrap::Wrap,
                        justify_content: JustifyContent::Center,
                        column_gap: Val::Px(AVATAR_GRID_GAP),
                        row_gap: Val::Px(AVATAR_GRID_GAP),
                        ..default()
                    },
                    if visual_mode == PlayerVisualMode::Sprite2d {
                        Visibility::Visible
                    } else {
                        Visibility::Hidden
                    },
                    roster_scroll(),
                    SpriteAvatarGrid,
                    Name::new("SpriteCharacterGrid"),
                ))
                .with_children(|grid| {
                    for (index, character) in crate::sprite_roster::sprite_character_roster()
                        .iter()
                        .enumerate()
                        .filter(|_| visual_mode == PlayerVisualMode::Sprite2d)
                    {
                        spawn_sprite_button(
                            grid,
                            character,
                            sprite_assets.portrait(index),
                            selection.sprite_character == character.id,
                        );
                    }
                });

            spawn_section_title(
                parent,
                PhoneCopy::label(
                    if crate::sandbox::requested() {
                        "team.section.combat_test"
                    } else {
                        "team.section.match"
                    },
                    "team.section.match_phone",
                ),
                PickerPart::Hidden,
                "TeamSelectTitle",
            );

            parent
                .spawn((
                    Node {
                        flex_direction: FlexDirection::Row,
                        column_gap: Val::Px(TEAM_BUTTON_GAP),
                        ..default()
                    },
                    PickerPart::Actions,
                    Name::new("TeamButtonsRow"),
                ))
                .with_children(|row| {
                    spawn_team_button(row, Team::Green, "FindMatchButton");
                });

            parent.spawn((
                PhoneCopy::label("team.hint", "team.hint_phone"),
                TextFont {
                    font_size: (15.0).into(),
                    ..default()
                },
                TextColor(Color::srgba(0.78, 0.80, 0.86, 1.0)),
                TextStyle::new(TextRole::Caption),
                PickerPart::Hint,
                Name::new("TeamSelectHint"),
            ));
            parent.spawn((
                Text::new(""),
                theme::role_text(TextRole::Caption),
                TextColor(theme::GOLD),
                HeroSelectNotice,
                PickerPart::Notice,
                Name::new("HeroSelectNotice"),
            ));
            if visual_mode == PlayerVisualMode::Models3d {
                spawn_hero_panel(parent, selection, preview_image.clone());
            }
        })
        .id();
    if visual_mode == PlayerVisualMode::Sprite2d {
        let (image, layout) = sprite_assets.ui_frame();
        commands.entity(root).insert(ImageNode::from_atlas_image(
            image,
            TextureAtlas { layout, index: 0 },
        ));
    }
}

/// Share of the window the live hero panel takes on the right of the picker.
const HERO_PANEL_PERCENT: f32 = 27.0;
/// Upper bound for that panel on a wide window.
const HERO_PANEL_MAX_WIDTH: f32 = 320.0;

/// Marks the live hero panel's avatar name.
#[derive(Component)]
struct HeroPanelAvatarName;

/// Marks the live hero panel's class name.
#[derive(Component)]
struct HeroPanelClassName;

/// One ability row in the live hero panel, by slot index.
#[derive(Component)]
struct HeroPanelAbility(usize);

/// Shows what the player is about to lock in: the avatar in 3D, the class and
/// the kit that class brings. Everything here is read-only; selection stays
/// with the grids on the left.
fn spawn_hero_panel(
    parent: &mut ChildSpawnerCommands,
    selection: &TeamSelection,
    preview_image: Handle<Image>,
) {
    let class = selection.hero_class;
    let avatar_name = crate::passport::avatar_display_name(
        selection.join_avatar(crate::sandbox::requested(), false),
    );
    parent
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                right: Val::Px(12.0),
                top: Val::Px(12.0),
                bottom: Val::Px(12.0),
                width: Val::Percent(HERO_PANEL_PERCENT),
                max_width: Val::Px(HERO_PANEL_MAX_WIDTH),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Val::Px(10.0),
                padding: UiRect::all(Val::Px(14.0)),
                border: UiRect::all(Val::Px(1.0)),
                border_radius: BorderRadius::all(Val::Px(12.0)),
                ..default()
            },
            BackgroundColor(crate::ui::theme::PANEL_OPAQUE),
            BorderColor::all(crate::ui::theme::PANEL_EDGE),
            PickerPart::Stage,
            Name::new("HeroSelectPanel"),
        ))
        .with_children(|panel| {
            panel.spawn((
                crate::frontend::preview::portrait_image(preview_image),
                Node {
                    width: Val::Percent(92.0),
                    // The preview texture is portrait; keep its shape at any size.
                    aspect_ratio: Some(crate::frontend::preview::PORTRAIT_ASPECT),
                    border_radius: BorderRadius::all(Val::Px(10.0)),
                    ..default()
                },
                PickerPart::Preview,
                Name::new("HeroSelectPreview"),
                crate::frontend::preview::InteractivePreview,
            ));
            panel
                .spawn((
                    Node {
                        width: Val::Percent(100.0),
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        row_gap: Val::Px(4.0),
                        padding: UiRect::all(Val::Px(12.0)),
                        ..default()
                    },
                    BackgroundColor(theme::PANEL_OPAQUE),
                    PickerPart::Caption,
                    Name::new("HeroSelectStageCaption"),
                ))
                .with_children(|caption| {
                    caption.spawn((
                        Text::new(avatar_name.to_owned()),
                        TextFont::default(),
                        TextStyle::keep_case(TextRole::Heading),
                        TextColor(theme::IVORY),
                        TextLayout::justify(Justify::Center),
                        HeroPanelAvatarName,
                        PickerPart::CaptionLabel,
                        Name::new("HeroSelectAvatarName"),
                    ));
                    caption.spawn((
                        Text::new(class_line(class)),
                        theme::role_text(TextRole::Caption),
                        TextColor(theme::GOLD),
                        TextLayout::justify(Justify::Center),
                        HeroPanelClassName,
                        PickerPart::CaptionLabel,
                        Name::new("HeroSelectClassName"),
                    ));
                });
            panel
                .spawn((
                    Node {
                        width: Val::Percent(100.0),
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(4.0),
                        padding: UiRect::all(Val::Px(12.0)),
                        border: UiRect::top(Val::Px(1.0)),
                        ..default()
                    },
                    BorderColor::all(theme::EDGE),
                    PickerPart::SpaciousOnly,
                    Name::new("HeroSelectAbilityList"),
                ))
                .with_children(|kit| {
                    for (index, ability) in class.abilities().iter().enumerate() {
                        kit.spawn((
                            Text::new(format!(
                                "{}  {}",
                                ability_key(index),
                                data::ability_name(ability)
                            )),
                            theme::role_text(TextRole::Caption),
                            TextColor(theme::MUTED),
                            HeroPanelAbility(index),
                            Name::new(format!("HeroSelectAbility-{index}")),
                        ));
                    }
                });
        });
}

/// Hotkey label for an ability slot, matching the in-match hotbar.
fn ability_key(index: usize) -> &'static str {
    ["Q", "W", "E", "R"].get(index).copied().unwrap_or("?")
}

/// Keeps the live hero panel in step with the grids, and points the shared 3D
/// preview at the avatar the player currently has selected.
fn sync_hero_select_status(
    session: Res<crate::net::ClientSession>,
    notice: Option<Res<crate::frontend::JoinNotice>>,
    mut status: Query<
        (&mut Text, &mut TextColor),
        (With<HeroSelectStatus>, Without<HeroSelectNotice>),
    >,
    mut notices: Query<&mut Text, (With<HeroSelectNotice>, Without<HeroSelectStatus>)>,
) {
    let (line, color) = {
        if session.is_aram() {
            (tr("team.aram_hint").to_owned(), crate::ui::theme::GOLD)
        } else if session.is_offline() {
            (tr("team.practice.title").to_owned(), crate::ui::theme::GOLD)
        } else {
            let (line, _) = crate::frontend::home::connection_line(&session);
            (line, crate::ui::theme::MUTED)
        }
    };
    let notice_line = notice
        .as_ref()
        .and_then(|notice| notice.0.as_deref())
        .unwrap_or("");
    for mut text in &mut notices {
        if text.0 != notice_line {
            text.0 = notice_line.to_owned();
        }
    }
    for (mut text, mut text_color) in &mut status {
        if text.0 != line {
            text.0.clone_from(&line);
        }
        if text_color.0 != color {
            text_color.0 = color;
        }
    }
}

fn sync_hero_panel(
    selection: Res<TeamSelection>,
    session: Res<ClientSession>,
    practice: Res<PracticePickerState>,
    locale: Option<Res<Locale>>,
    mut preview: ResMut<crate::frontend::preview::AvatarPreview>,
    mut names: Query<&mut Text, (With<HeroPanelAvatarName>, Without<HeroPanelClassName>)>,
    mut classes: Query<&mut Text, (With<HeroPanelClassName>, Without<HeroPanelAvatarName>)>,
    mut abilities: Query<
        (&HeroPanelAbility, &mut Text),
        (Without<HeroPanelAvatarName>, Without<HeroPanelClassName>),
    >,
) {
    let slug = practice.join_avatar(
        &selection,
        crate::sandbox::requested(),
        session.is_offline(),
    );
    if !selection.is_changed()
        && !session.is_changed()
        && !practice.is_changed()
        && !locale_changed(&locale)
        && preview.slug.as_deref() == slug
    {
        return;
    }
    if preview.slug.as_deref() != slug {
        if let Some(slug) = slug {
            preview.show_portrait(slug);
        } else {
            preview.slug = None;
        }
    }
    let avatar_name = crate::passport::avatar_display_name(slug);
    for mut text in &mut names {
        if text.0 != avatar_name {
            text.0 = avatar_name.to_owned();
        }
    }
    let class = selection.hero_class;
    let class_line = class_line(class);
    for mut text in &mut classes {
        if text.0 != class_line {
            text.0.clone_from(&class_line);
        }
    }
    let kit = class.abilities();
    for (slot, mut text) in &mut abilities {
        let Some(ability) = kit.get(slot.0) else {
            continue;
        };
        let line = format!("{}  {}", ability_key(slot.0), data::ability_name(ability));
        if text.0 != line {
            text.0 = line;
        }
    }
}

/// Offline practice and markets without Ekza only show the bundled roster.
fn ekza_rows_hidden(offline: bool, ekza: bool) -> bool {
    offline || !ekza
}

fn roster_scroll() -> crate::ui::ScrollArea {
    crate::ui::ScrollArea::wheel(48.0)
        .page_keys(180.0)
        .hover_only()
        .touch_drag(8.0)
        .keyed(0x4845524f)
}

fn spawn_picker_scrollbar(
    parent: &mut ChildSpawnerCommands,
    grid: Entity,
    part: PickerPart,
    name: &'static str,
) {
    parent
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                border_radius: BorderRadius::all(Val::Px(2.0)),
                ..default()
            },
            BackgroundColor(theme::EDGE),
            PickerScrollbar(grid),
            part,
            Pickable::IGNORE,
            Name::new(name),
        ))
        .with_children(|track| {
            track.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    width: Val::Percent(100.0),
                    border_radius: BorderRadius::all(Val::Px(2.0)),
                    ..default()
                },
                BackgroundColor(theme::GOLD),
                Pickable::IGNORE,
            ));
        });
}

fn sync_picker_scrollbar(
    grids: Query<(&ComputedNode, &ScrollPosition)>,
    mut tracks: Query<(&PickerScrollbar, &Children, &mut Visibility)>,
    mut thumbs: Query<&mut Node>,
) {
    for (&PickerScrollbar(grid), children, mut visibility) in &mut tracks {
        let Ok((computed, scroll)) = grids.get(grid) else {
            continue;
        };
        let viewport = computed.size().y * computed.inverse_scale_factor();
        let content = computed.content_size().y * computed.inverse_scale_factor();
        let overflow = (content - viewport).max(0.0);
        *visibility = if overflow > 1.0 {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
        let Some(&thumb) = children.first() else {
            continue;
        };
        let Ok(mut node) = thumbs.get_mut(thumb) else {
            continue;
        };
        let ratio = (viewport / content.max(1.0)).clamp(0.08, 1.0);
        node.height = Val::Percent(ratio * 100.0);
        node.top =
            Val::Percent((scroll.y / overflow.max(1.0)).clamp(0.0, 1.0) * (1.0 - ratio) * 100.0);
    }
}

fn spawn_sprite_button(
    grid: &mut ChildSpawnerCommands,
    character: &crate::sprite_roster::SpriteCharacterDefinition,
    portrait: (Handle<Image>, Handle<TextureAtlasLayout>, usize),
    selected: bool,
) {
    let draft = character.render_fallback.is_some();
    let mut tile = grid.spawn((
        Node {
            width: Val::Px(AVATAR_BUTTON_WIDTH),
            height: Val::Px(AVATAR_BUTTON_HEIGHT + if draft { 24.0 } else { 0.0 }),
            flex_shrink: 0.0,
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            row_gap: Val::Px(3.0),
            border_radius: BorderRadius::all(Val::Px(6.0)),
            ..default()
        },
        BackgroundColor(if selected {
            SELECT_BUTTON_SELECTED_COLOR
        } else {
            SELECT_BUTTON_COLOR
        }),
        TestId::new(format!("SpriteButton-{}", character.id)),
    ));
    if !draft {
        tile.insert((
            Button,
            ButtonStyle {
                kind: ButtonKind::Tile,
                selected,
            },
            UiAction(HeroSelectAction::Sprite(character.id.clone())),
            SpriteSelectButton,
        ));
    }
    tile.with_children(|button| {
        let mut entity = button.spawn((
            Node {
                width: Val::Px(AVATAR_THUMBNAIL_SIZE),
                height: Val::Px(AVATAR_THUMBNAIL_SIZE),
                ..default()
            },
            BackgroundColor(Color::srgba(0.10, 0.10, 0.12, 0.9)),
        ));
        entity.insert(ImageNode::from_atlas_image(
            portrait.0,
            TextureAtlas {
                layout: portrait.1,
                index: portrait.2,
            },
        ));
        let style = (
            TextFont {
                font_size: (9.5).into(),
                ..default()
            },
            TextColor(Color::srgba(0.86, 0.88, 0.92, 1.0)),
        );
        if draft {
            let fallback =
                crate::sprite_roster::sprite_character_render_definition(Some(&character.id))
                    .map_or(tr("team.sprite.default"), |entry| {
                        entry.display_name.as_str()
                    });
            button.spawn((
                Localized::with_args(
                    "team.sprite.pending",
                    [("name", &character.display_name), ("fallback", &fallback)],
                )
                .into_text(),
                style,
            ));
        } else {
            button.spawn((Text::new(character.display_name.clone()), style));
        }
    });
}

fn spawn_section_title(
    parent: &mut ChildSpawnerCommands,
    title: impl Bundle,
    part: PickerPart,
    name: &str,
) {
    parent.spawn((
        title,
        part,
        theme::role_text(TextRole::Eyebrow),
        TextColor(theme::GOLD),
        Name::new(name.to_owned()),
    ));
}

/// Full-width row inside the wrapping avatar grid, so each group starts on its
/// own line while the grid keeps a single scroll area.
fn spawn_avatar_group_label(
    grid: &mut ChildSpawnerCommands,
    title: &'static str,
    name: &str,
    marker: impl Bundle,
) {
    grid.spawn((
        Node {
            width: Val::Percent(100.0),
            justify_content: JustifyContent::FlexStart,
            padding: UiRect::top(Val::Px(8.0)),
            ..default()
        },
        Name::new(name.to_owned()),
        marker,
    ))
    .with_children(|row| {
        row.spawn((
            Localized::new(title).into_text(),
            theme::role_text(TextRole::Eyebrow),
            TextColor(theme::GOLD),
        ));
    });
}

fn spawn_picker_studio_rows(
    grid: &mut ChildSpawnerCommands,
    selection: &TeamSelection,
    entries: &[crate::passport::AvatarCatalogueEntry],
) {
    let mut studio = entries
        .iter()
        .filter(|e| e.avatar.passport.is_some())
        .peekable();
    if studio.peek().is_some() {
        spawn_avatar_group_label(
            grid,
            "team.group.studio",
            "StudioAvatarsLabel",
            (StudioAvatarRow, PickerPart::StudioGroup),
        );
    }
    for entry in studio {
        let avatar = &entry.avatar;
        spawn_avatar_button(
            grid,
            &avatar.slug,
            &avatar.display_name,
            selection.effective_avatar() == Some(avatar.slug.as_str()),
            StudioAvatarRow,
        );
    }
}

fn spawn_class_button(row: &mut ChildSpawnerCommands, class: HeroClass, selected: bool) {
    row.spawn((
        Button,
        Node {
            width: Val::Px(CLASS_BUTTON_WIDTH),
            height: Val::Px(CLASS_BUTTON_HEIGHT),
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            row_gap: Val::Px(3.0),
            padding: UiRect::axes(Val::Px(10.0), Val::Px(6.0)),
            border_radius: BorderRadius::all(Val::Px(8.0)),
            ..default()
        },
        BackgroundColor(if selected {
            SELECT_BUTTON_SELECTED_COLOR
        } else {
            SELECT_BUTTON_COLOR
        }),
        ButtonStyle {
            kind: ButtonKind::Tile,
            selected,
        },
        UiAction(HeroSelectAction::Class(class)),
        ClassSelectButton,
        PickerPart::ClassButton,
        FocusEntry::Preserve,
        TestId::new(format!("ClassButton-{}", class.id())),
    ))
    .with_children(|button| {
        let (name, _) = class_keys(class);
        button.spawn(crate::ui::widgets::icon_node(
            crate::ui::widgets::game::class_icon(class),
            24.0,
            theme::GOLD,
        ));
        button.spawn((
            Localized::new(name).into_text(),
            theme::role_text(TextRole::Button),
            TextColor(theme::IVORY),
            ClassSelectLabel(class),
        ));
    });
}

fn spawn_avatar_button(
    grid: &mut ChildSpawnerCommands,
    slug: &str,
    display_name: &str,
    selected: bool,
    marker: impl Bundle,
) {
    grid.spawn((
        Button,
        Node {
            width: Val::Px(AVATAR_BUTTON_WIDTH),
            height: Val::Px(AVATAR_BUTTON_HEIGHT),
            flex_shrink: 0.0,
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            row_gap: Val::Px(3.0),
            border_radius: BorderRadius::all(Val::Px(6.0)),
            ..default()
        },
        BackgroundColor(if selected {
            SELECT_BUTTON_SELECTED_COLOR
        } else {
            SELECT_BUTTON_COLOR
        }),
        ButtonStyle {
            kind: ButtonKind::Tile,
            selected,
        },
        UiAction(HeroSelectAction::Avatar(slug.to_owned())),
        AvatarSelectButton,
        PickerPart::AvatarButton,
        TestId::new(format!("AvatarButton-{slug}")),
        marker,
    ))
    .with_children(|button| {
        button
            .spawn((
                Node {
                    width: Val::Px(AVATAR_THUMBNAIL_SIZE),
                    height: Val::Px(AVATAR_THUMBNAIL_SIZE),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    border_radius: BorderRadius::all(Val::Px(6.0)),
                    ..default()
                },
                BackgroundColor(crate::ui::theme::PANEL),
                AvatarThumbnailSlot {
                    slug: slug.to_owned(),
                },
                PickerPart::Thumbnail,
                Name::new("PickerAvatarThumbnail"),
            ))
            .with_children(|portrait| {
                if omoba_passport::avatars::avatar_definition(slug)
                    .and_then(crate::passport::thumbnail_asset_path)
                    .is_none()
                {
                    portrait.spawn(crate::ui::widgets::icon_node(
                        Icon::ClassWarrior,
                        32.0,
                        theme::GOLD,
                    ));
                }
            });
        button.spawn((
            Text::new(display_name),
            TextFont::default(),
            TextStyle::keep_case(TextRole::Caption).sized(Metric::new(13.0, 11.0)),
            TextColor(theme::IVORY),
            TextLayout::justify(Justify::Center),
            Node {
                max_width: Val::Percent(100.0),
                ..default()
            },
        ));
    });
}

/// Attaches the thumbnail image to avatar buttons once (avatars without a
/// shipped thumbnail keep the dark placeholder tile + name).
fn attach_avatar_thumbnails(
    mut commands: Commands,
    thumbnails: Res<AvatarThumbnails>,
    slots: Query<(Entity, &AvatarThumbnailSlot), Without<ImageNode>>,
) {
    for (entity, slot) in &slots {
        if let Some(handle) = thumbnails.0.get(&slot.slug) {
            // try_insert: the overlay (and these slots) can be despawned by a
            // join in the same frame; inserting into a dead entity must not panic.
            commands
                .entity(entity)
                .try_insert(ImageNode::new(handle.clone()));
        }
    }
}

fn spawn_team_button(row: &mut ChildSpawnerCommands, team: Team, name: &str) {
    row.spawn((
        Button,
        Node {
            width: Val::Px(230.0),
            height: Val::Px(TEAM_BUTTON_SIZE),
            border_radius: BorderRadius::all(Val::Px(8.0)),
            border: UiRect::all(Val::Px(1.0)),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        BackgroundColor(crate::ui::theme::button_idle_color(
            ButtonKind::Primary,
            false,
        )),
        BorderColor::all(crate::ui::theme::EDGE),
        ButtonStyle::new(ButtonKind::Primary),
        UiAction(HeroSelectAction::LockIn(team)),
        TeamSelectButton,
        PickerPart::LockIn,
        TestId::new(name.to_owned()),
    ))
    .with_children(|button| {
        button.spawn((
            JoinActionLabel,
            Text::new(tr(if crate::sandbox::requested() {
                "team.join.combat_test"
            } else {
                "team.join.find_match"
            })),
            theme::role_text(TextRole::ButtonLg),
            TextColor(crate::ui::tokens::color::TEXT_ON_GOLD),
        ));
    });
}

/// Applies hero-select presses. Runs after `UiSet::Dispatch` and before the
/// network send, so a lock-in's join leaves in the same frame.
fn team_select_ui_system(
    mut card: Option<ResMut<crate::frontend::card::ProfileCard>>,
    mut roster: Query<(&ComputedNode, &mut ScrollPosition), With<practice_picker::PracticeRoster>>,
    mut commands: Commands,
    client_session: Res<ClientSession>,
    mut selection: ResMut<TeamSelection>,
    mut practice: ResMut<PracticePickerState>,
    mut activated: MessageReader<Activated<HeroSelectAction>>,
    mut styles: Query<(&UiAction<HeroSelectAction>, &mut ButtonStyle)>,
    overlay_query: Query<Entity, With<TeamSelectRoot>>,
    mut screen: Option<ResMut<NextState<AppScreen>>>,
    mut notice: Option<ResMut<crate::frontend::JoinNotice>>,
    mut command_writer: MessageWriter<NetworkCommand>,
    mut session_ui_writer: MessageWriter<SessionUiCommand>,
) {
    if selection.team.is_some() {
        // Locked in: a press queued before the lock must not fire later.
        activated.clear();
        return;
    }
    let mut selection_changed = false;
    for Activated { action, .. } in activated.read() {
        match action {
            HeroSelectAction::Back => {
                if let Some(screen) = screen.as_deref_mut() {
                    if practice.favorite.is_none() && client_session.is_offline() {
                        session_ui_writer.write(SessionUiCommand::LeaveMatch);
                    }
                    screen.set(AppScreen::Home);
                    return;
                }
            }
            HeroSelectAction::Class(class) => {
                if practice.favorite.is_some() {
                    practice.favorite = Some(*class);
                    practice.select_hero(*class);
                    continue;
                }
                if practice.active && selection.hero_class != *class {
                    practice.select_hero(*class);
                }
                selection.pick_class(*class);
                selection_changed = true;
            }
            HeroSelectAction::PracticeFilter(role) => {
                if practice.active && practice.filter != *role {
                    practice.filter = *role;
                    practice.inspect = None;
                }
            }
            HeroSelectAction::Inspect(index) => {
                if practice.active {
                    practice.inspect = (practice.inspect != Some(*index)).then_some(*index);
                }
            }
            HeroSelectAction::ToggleOverview => {
                practice.overview = !practice.overview;
                practice.inspect = None;
            }
            HeroSelectAction::Page(direction) => {
                if let Ok((node, mut scroll)) = roster.single_mut() {
                    let page = node.size().y * node.inverse_scale_factor() + practice_picker::GAP;
                    scroll.y = (scroll.y + page * f32::from(*direction))
                        .clamp(0., crate::ui::scroll::max_offset(node));
                }
            }
            HeroSelectAction::SaveFavorite => {
                if let (Some(class), Some(card)) = (practice.favorite, card.as_mut()) {
                    if class == card.main_class {
                        return;
                    }
                    if card.save_favorite(class).is_ok() {
                        if let Some(screen) = screen.as_deref_mut() {
                            screen.set(AppScreen::Home);
                        }
                    } else if let Some(notice) = notice.as_deref_mut() {
                        notice.0 = Some(tr("team.gallery.failure").into());
                    }
                    return;
                }
            }
            HeroSelectAction::PracticeSkin(direction) => {
                if practice.active && practice.skin_count() > 1 {
                    practice.step_skin(*direction);
                }
            }
            HeroSelectAction::Avatar(slug) => {
                if !combat_avatar_available(selection.hero_class, slug) {
                    continue;
                }
                if client_session.is_offline() && !included_practice_avatar(slug) {
                    if let Some(notice) = notice.as_deref_mut() {
                        notice.0 = Some(tr("team.notice.offline_avatar").into());
                    }
                    continue;
                }
                selection.avatar =
                    (slug != selection.hero_class.default_avatar_slug()).then(|| slug.clone());
                selection_changed = true;
            }
            HeroSelectAction::Sprite(id) => {
                selection_changed |= update_sprite_selection(&mut selection, id);
            }
            HeroSelectAction::LockIn(team) => {
                if practice.favorite.is_some() {
                    continue;
                }
                let sandbox = crate::sandbox::requested();
                let offline = client_session.is_offline();
                let avatar = practice.join_avatar(&selection, sandbox, offline);
                let (join, next_screen) = match lock_in(
                    *team,
                    &selection,
                    client_session.join_in_flight(),
                    client_session.state(),
                    sandbox,
                    offline,
                    practice.active.then(|| practice.selected_skin()).flatten(),
                ) {
                    LockIn::Ignore => continue,
                    LockIn::Reconnect => {
                        info!(
                            "[omoba:cli] event=join_deferred reason=disconnected \
                             msg=\"Reconnecting to server; try finding a match once connected.\""
                        );
                        session_ui_writer.write(SessionUiCommand::Retry);
                        continue;
                    }
                    LockIn::Join { command, screen } => (command, screen),
                };
                // A new attempt: the previous failure is no longer the story.
                if let Some(notice) = notice.as_deref_mut() {
                    notice.0 = None;
                }
                info!(
                    "[omoba:cli] event=join_request team={:?} class={} avatar={:?} character={:?}",
                    team,
                    selection.hero_class.id(),
                    avatar,
                    selection.character
                );
                selection.team = Some(*team);
                command_writer.write(join);
                if let Ok(overlay) = overlay_query.single() {
                    commands
                        .entity(overlay)
                        .despawn_related::<Children>()
                        .despawn();
                }
                // The hero is locked: matchmaking owns the screen from here.
                if let Some(screen) = screen.as_deref_mut() {
                    screen.set(next_screen);
                }
                return;
            }
        }
    }
    if selection_changed {
        for (action, mut style) in &mut styles {
            let selected = match &action.0 {
                HeroSelectAction::Class(class) => *class == selection.hero_class,
                HeroSelectAction::Avatar(slug) => selection.effective_avatar() == Some(slug),
                HeroSelectAction::Sprite(id) => selection.sprite_character == *id,
                _ => continue,
            };
            if style.selected != selected {
                style.selected = selected;
            }
        }
    }
}

/// What pressing a team's lock-in button on hero select does.
#[derive(Debug)]
enum LockIn {
    /// A join is already on its way: the press is ignored.
    Ignore,
    /// The transport is dead: a join written now would be lost, so the
    /// select screen stays and the connection is retried instead.
    Reconnect,
    /// Send `command` and hand the screen to `screen`.
    Join {
        command: NetworkCommand,
        screen: AppScreen,
    },
}

/// The lock-in decision, without the ECS: the sandbox and offline practice
/// join the arena directly, everyone else joins the prematch draft; the
/// sandbox goes straight into the match, everyone else to the search screen.
fn lock_in(
    team: Team,
    selection: &TeamSelection,
    join_in_flight: bool,
    connection: ClientConnectionState,
    sandbox: bool,
    offline: bool,
    practice_skin: Option<&str>,
) -> LockIn {
    if join_in_flight {
        return LockIn::Ignore;
    }
    if connection == ClientConnectionState::Disconnected {
        return LockIn::Reconnect;
    }
    let sprite_character = Some(selection.sprite_character.clone());
    let handheld = if sandbox && selection.handheld.compatible(selection.hero_class) {
        selection.handheld.clone()
    } else {
        selection.effective_handheld()
    };
    let avatar = practice_skin
        .or_else(|| selection.join_avatar(sandbox, offline))
        .map(str::to_owned);
    let command = if sandbox || offline {
        NetworkCommand::Join {
            handheld,
            team,
            character: selection.character,
            hero_class: selection.hero_class,
            avatar,
            sprite_character,
        }
    } else {
        NetworkCommand::JoinPrematch {
            handheld,
            character: selection.character,
            hero_class: selection.hero_class,
            avatar,
            sprite_character,
        }
    };
    LockIn::Join {
        command,
        screen: if sandbox {
            AppScreen::InMatch
        } else {
            AppScreen::Searching
        },
    }
}

/// Debug/automation hook: `OMOBA_AUTOJOIN="<class>:<avatar-slug|->:<team>[:<sprite-id>]"`
/// (e.g. `mage:agnes:green`) joins immediately without UI interaction. Used by
/// the headless evidence runs; ignored when unset.
fn autojoin_from_env(
    mut done: Local<bool>,
    mut commands: Commands,
    client_session: Res<ClientSession>,
    mut selection: ResMut<TeamSelection>,
    overlay_query: Query<Entity, With<TeamSelectRoot>>,
    mut command_writer: MessageWriter<NetworkCommand>,
) {
    if *done {
        return;
    }
    let Ok(raw) = std::env::var("OMOBA_AUTOJOIN") else {
        *done = true;
        return;
    };
    if selection.team.is_some() || client_session.join_in_flight() {
        *done = true;
        return;
    }
    *done = true;

    let mut parts = raw.split(':');
    let class = HeroClass::from_id(parts.next().unwrap_or("")).unwrap_or_default();
    let requested = omoba_passport::avatars::normalize_avatar_slug(parts.next());
    let avatar = if crate::sandbox::requested() {
        requested.unwrap_or(class.default_avatar_slug())
    } else {
        omoba_passport::avatars::match_avatar_slug(class, requested)
    };
    let team = match parts.next() {
        Some("blue") => Team::Blue,
        _ => Team::Green,
    };
    let sprite_character = shared::normalize_sprite_character_id(parts.next()).to_owned();

    selection.pick_class(class);
    // An explicit QA/operator choice still reaches server admission for validation.
    // Saved preferences use the same effective choice as regular joins.
    if let Ok(id) = std::env::var("OMOBA_AUTOJOIN_WEAPON") {
        selection.handheld = match id.as_str() {
            "empty" => HandheldSelection::Unequipped,
            "default" => HandheldSelection::ClassDefault,
            _ => HandheldSelection::Item(id),
        };
    } else {
        selection.handheld = selection.effective_handheld();
    }
    selection.avatar = requested
        .filter(|slug| *slug == avatar && *slug != class.default_avatar_slug())
        .map(str::to_owned);
    selection.team = Some(team);
    selection.sprite_character.clone_from(&sprite_character);
    info!(
        "[omoba:cli] event=autojoin team={:?} class={} avatar={:?}",
        team,
        class.id(),
        avatar
    );
    command_writer.write(NetworkCommand::Join {
        handheld: selection.handheld.clone(),
        team,
        character: selection.character,
        hero_class: class,
        avatar: Some(avatar.to_owned()),
        sprite_character: Some(sprite_character),
    });
    for overlay in &overlay_query {
        commands
            .entity(overlay)
            .despawn_related::<Children>()
            .despawn();
    }
}

fn sync_practice_picker(
    session: Res<ClientSession>,
    mut labels: Query<&mut Text, With<JoinActionLabel>>,
    mut class_labels: Query<(&ClassSelectLabel, &mut Localized)>,
) {
    let aram = session.is_aram();
    let label = tr(if aram {
        "team.join.aram"
    } else if session.is_offline() {
        "team.join.practice"
    } else if crate::sandbox::requested() {
        "team.join.combat_test"
    } else {
        "team.join.find_match"
    });
    for mut text in &mut labels {
        if text.0 != label {
            text.0 = label.into();
        }
    }
    for (&ClassSelectLabel(class), mut label) in &mut class_labels {
        let key = match (aram, class) {
            (true, HeroClass::Ranger) => "team.aram.ranger",
            (true, HeroClass::Warrior) => "team.aram.warrior",
            (true, HeroClass::Cleric) => "team.aram.cleric",
            _ => class_keys(class).0,
        };
        if label.key != key {
            label.key = key;
        }
    }
}

/// Only the direct picker opts into this layout. The practice roster,
/// thumbnails in other screens and diagnostic identifiers are independent.
#[derive(Component)]
enum PickerPart {
    ClassButton,
    AvatarButton,
    StudioGroup,
    Thumbnail,
    Root,
    Header,
    Title,
    Status,
    Back,
    SpaciousOnly,
    ClassesTitle,
    Classes,
    ClassesTrack,
    SkinsTitle,
    Hidden,
    SkinsTrack,
    Skins,
    Stage,
    Preview,
    Caption,
    CaptionLabel,
    Notice,
    Actions,
    LockIn,
    Hint,
}

/// Tablet touch input keeps the spacious picker, including its live hero.
/// Online account controls are not useful in the bundled offline arena.
fn layout_spacious_picker(
    windows: Query<&Window, With<bevy::window::PrimaryWindow>>,
    scale: Res<UiScale>,
    session: Res<ClientSession>,
    selection: Res<TeamSelection>,
    practice: Res<PracticePickerState>,
    mobile: Option<Res<crate::mobile_controls::MobileControls>>,
    mut nodes: Query<(&PickerPart, Option<&UiAction<HeroSelectAction>>, &mut Node)>,
) {
    if practice.active {
        return;
    }
    let Ok(window) = windows.single() else {
        return;
    };
    let w = window.width() / scale.0.max(0.1);
    let h = window.height() / scale.0.max(0.1);
    let phone = window.height() < 600.0;
    let safe = mobile
        .as_ref()
        .filter(|m| m.enabled)
        .map(|m| [m.safe.left, m.safe.right, m.safe.top, m.safe.bottom])
        .unwrap_or([0.0; 4]);
    let layout = PickerLayout::new(w, h, phone, safe.map(|v| v / scale.0.max(0.1)));
    let PickerLayout {
        inset,
        top,
        bottom,
        left_w,
        stage_x,
        stage_w,
        class_y,
        grid_x,
        grid_y,
        grid_w,
        grid_h,
        stage_y,
        stage_h,
        action_y,
        ..
    } = layout;
    let absolute = |node: &mut Node, x, y, width, height| {
        node.position_type = PositionType::Absolute;
        node.left = Val::Px(x);
        node.top = Val::Px(y);
        node.right = Val::Auto;
        node.bottom = Val::Auto;
        node.width = Val::Px(width);
        node.height = Val::Px(height);
        node.max_width = Val::Auto;
        node.max_height = Val::Auto;
        node.min_width = Val::Px(0.0);
        node.min_height = Val::Px(0.0);
    };
    let hide_ekza = ekza_rows_hidden(session.is_offline(), crate::account_region::features().ekza);
    let class_height = if phone {
        bottom - class_y
    } else {
        layout.class_height()
    };
    for (part, action, mut node) in &mut nodes {
        match part {
            PickerPart::ClassButton => {
                node.width = Val::Px(if phone { left_w } else { (left_w - 24.0) / 4.0 });
                node.height = Val::Px(if phone {
                    ((bottom - class_y - 24.0) / 5.0).clamp(40.0, 48.0)
                } else {
                    64.0
                });
                node.flex_direction = if phone {
                    FlexDirection::Row
                } else {
                    FlexDirection::Column
                };
                node.column_gap = Val::Px(8.0);
                node.flex_shrink = 0.0;
            }
            PickerPart::AvatarButton => {
                let Some(HeroSelectAction::Avatar(slug)) = action.map(|a| &a.0) else {
                    continue;
                };
                let allowed = combat_avatar_available(selection.hero_class, slug)
                    && (!hide_ekza || included_practice_avatar(slug));
                node.display = if allowed {
                    Display::Flex
                } else {
                    Display::None
                };
                if !allowed {
                    continue;
                }
                node.width = Val::Px(layout.tile_width());
                node.height = Val::Px(layout.tile_width() + if phone { 28.0 } else { 32.0 });
                node.padding = UiRect::all(Val::Px(5.0));
                node.justify_content = JustifyContent::FlexStart;
            }
            PickerPart::StudioGroup => {
                node.display = if hide_ekza {
                    Display::None
                } else {
                    Display::Flex
                };
            }
            PickerPart::Thumbnail => {
                node.width = Val::Px(layout.tile_width() - 10.0);
                node.height = Val::Px(layout.tile_width() - 10.0);
                node.flex_shrink = 0.0;
            }
            PickerPart::Root => {
                node.padding = UiRect::ZERO;
            }
            PickerPart::Header => {
                absolute(&mut node, inset, top, w - inset - layout.right, 48.0);
                node.flex_direction = FlexDirection::Row;
                node.column_gap = Val::Px(if phone { 12.0 } else { 20.0 });
            }
            PickerPart::Title => {
                node.display = Display::Flex;
                node.max_width = Val::Percent(60.0);
                node.margin.left = Val::Px(if phone { 0.0 } else { 16.0 });
            }
            PickerPart::Status => {
                node.display = if phone { Display::None } else { Display::Flex };
                node.max_width = Val::Px(stage_w);
            }
            PickerPart::Back => {
                node.width = Val::Px(if phone { 44.0 } else { 128.0 });
                node.height = Val::Px(44.0);
                node.flex_shrink = 0.0;
                node.padding = UiRect::ZERO;
                node.column_gap = Val::Px(8.0);
            }
            PickerPart::SpaciousOnly => {
                node.display = if phone { Display::None } else { Display::Flex }
            }
            PickerPart::ClassesTitle => absolute(&mut node, inset, class_y - 24.0, left_w, 20.0),
            PickerPart::Classes => {
                absolute(&mut node, inset, class_y, left_w, class_height);
                node.flex_direction = if phone {
                    FlexDirection::Column
                } else {
                    FlexDirection::Row
                };
                node.justify_content = JustifyContent::FlexStart;
                node.column_gap = Val::Px(8.0);
                node.row_gap = Val::Px(6.0);
                node.flex_wrap = if phone {
                    FlexWrap::NoWrap
                } else {
                    FlexWrap::Wrap
                };
                node.overflow = Overflow::scroll_y();
            }
            PickerPart::ClassesTrack => {
                absolute(&mut node, inset + left_w + 3.0, class_y, 3.0, class_height)
            }
            PickerPart::SkinsTitle => absolute(&mut node, grid_x, grid_y - 24.0, grid_w, 20.0),
            PickerPart::Hidden => node.display = Display::None,
            PickerPart::SkinsTrack => absolute(
                &mut node,
                grid_x + grid_w - 4.0,
                grid_y + 8.0,
                3.0,
                grid_h - 16.0,
            ),
            PickerPart::Skins => {
                absolute(&mut node, grid_x, grid_y, grid_w, grid_h);
                node.padding = UiRect::all(Val::Px(if phone { 4.0 } else { 12.0 }));
                node.row_gap = Val::Px(8.0);
                node.column_gap = Val::Px(8.0);
                node.align_content = AlignContent::FlexStart;
                node.justify_content = JustifyContent::FlexStart;
                node.border_radius = BorderRadius::all(Val::Px(12.0));
            }
            PickerPart::Stage => {
                node.display = Display::Flex;
                absolute(&mut node, stage_x, stage_y, stage_w, stage_h);
                node.padding = UiRect::ZERO;
                node.row_gap = Val::Px(0.0);
                node.overflow = Overflow::clip();
            }
            PickerPart::Preview => {
                node.width = Val::Auto;
                node.height = Val::Px(if phone {
                    (stage_h - 62.0).max(100.0)
                } else {
                    (stage_h - 204.0).max(156.0)
                });
                node.flex_shrink = 0.0;
            }
            PickerPart::Caption => {
                node.padding = UiRect::all(Val::Px(if phone { 6.0 } else { 12.0 }));
                node.position_type = if phone {
                    PositionType::Absolute
                } else {
                    PositionType::Relative
                };
                node.bottom = if phone { Val::Px(0.0) } else { Val::Auto };
                node.max_height = Val::Px(if phone { 72.0 } else { 92.0 });
                node.flex_shrink = 0.0;
            }
            PickerPart::CaptionLabel => node.max_width = Val::Percent(100.0),
            PickerPart::Notice => absolute(
                &mut node,
                stage_x,
                action_y - if phone { 46.0 } else { 52.0 },
                stage_w,
                40.0,
            ),
            PickerPart::Actions => {
                absolute(&mut node, stage_x, action_y, stage_w, 56.0);
                node.justify_content = JustifyContent::Center;
            }
            PickerPart::LockIn => {
                node.width = Val::Percent(100.0);
                node.height = Val::Px(56.0);
            }
            PickerPart::Hint => {
                node.display = if phone { Display::None } else { Display::Flex };
                absolute(&mut node, inset, top + 52.0, left_w, 22.0);
            }
        }
    }
}

/// One set of geometry keeps the roster, live preview and action disjoint on
/// wide screens and on the compact, three-column phone picker.
#[derive(Clone, Copy, Debug)]
struct PickerLayout {
    phone: bool,
    inset: f32,
    right: f32,
    top: f32,
    bottom: f32,
    left_w: f32,
    class_y: f32,
    grid_x: f32,
    grid_y: f32,
    grid_w: f32,
    grid_h: f32,
    stage_x: f32,
    stage_y: f32,
    stage_w: f32,
    stage_h: f32,
    action_y: f32,
}

impl PickerLayout {
    fn new(w: f32, h: f32, phone: bool, safe: [f32; 4]) -> Self {
        let inset = if phone {
            safe[0] + 12.0
        } else {
            safe[0].max(48.0)
        };
        let right = if phone {
            safe[1] + 12.0
        } else {
            safe[1].max(48.0)
        };
        let top = if phone {
            safe[2] + 8.0
        } else {
            safe[2].max(40.0)
        };
        let bottom = h - if phone {
            safe[3] + 12.0
        } else {
            safe[3].max(48.0)
        };
        let available = w - inset - right;
        let stage_w = if phone {
            available * 0.35
        } else {
            (available * 0.29).min(352.0)
        };
        let stage_x = w - right - stage_w;
        let left_w = if phone {
            available * 0.22
        } else {
            stage_x - inset - 24.0
        };
        let class_y = top + if phone { 72.0 } else { 104.0 };
        let grid_x = if phone { inset + left_w + 12.0 } else { inset };
        let class_rows = HeroClass::ALL.len().div_ceil(4).min(2) as f32;
        let grid_y = if phone {
            class_y
        } else {
            class_y + class_rows * 64.0 + (class_rows - 1.0) * 6.0 + 40.0
        };
        let grid_w = if phone {
            stage_x - grid_x - 12.0
        } else {
            left_w
        };
        let stage_y = class_y - 24.0;
        let action_y = bottom - 56.0;
        let stage_h = action_y - stage_y - if phone { 54.0 } else { 64.0 };
        Self {
            phone,
            inset,
            right,
            top,
            bottom,
            left_w,
            class_y,
            grid_x,
            grid_y,
            grid_w,
            grid_h: bottom - grid_y,
            stage_x,
            stage_y,
            stage_w,
            stage_h,
            action_y,
        }
    }

    fn tile_width(self) -> f32 {
        let columns = if self.phone { 3.0 } else { 8.0 };
        let padding = if self.phone { 8.0 } else { 24.0 };
        ((self.grid_w - padding - (columns - 1.0) * 8.0) / columns).floor()
    }

    fn class_height(self) -> f32 {
        self.grid_y - self.class_y - 40.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use shared::SPRITE_CHARACTER_IDS;

    #[test]
    fn the_picker_hides_ekza_rows_offline_and_in_every_build_without_ekza() {
        use shared::market::Market;
        let ekza = Market::Global.default_features().ekza;
        assert!(!ekza_rows_hidden(false, ekza));
        assert!(ekza_rows_hidden(true, ekza));
        for market in [Market::Ru, Market::Cn] {
            let ekza = market.default_features().ekza;
            assert!(ekza_rows_hidden(false, ekza) && ekza_rows_hidden(true, ekza));
        }
    }

    #[test]
    fn hero_picker_keeps_preview_notice_and_action_inside_each_viewport() {
        for (w, h, phone, safe) in [
            (1280.0, 720.0, false, [0.0; 4]),
            (1180.0, 820.0, false, [32.0, 32.0, 12.0, 20.0]),
            (844.0, 390.0, true, [32.0, 32.0, 12.0, 20.0]),
        ] {
            let p = PickerLayout::new(w, h, phone, safe);
            assert!(p.grid_x + p.grid_w + 10.0 <= p.stage_x);
            assert!(p.stage_h >= 140.0, "{p:?}");
            assert!(p.stage_y + p.stage_h <= p.action_y - 46.0);
            assert!(p.action_y + 56.0 <= h - safe[3]);
            assert!(p.stage_x + p.stage_w <= w - safe[1]);
            assert!(p.grid_y + p.grid_h <= h - safe[3]);
            assert!(p.tile_width() >= 68.0, "{p:?}");
            if phone {
                assert!(p.inset + p.left_w + 10.0 <= p.grid_x);
            }
        }
    }

    #[test]
    fn picker_admission_notice_and_connection_queries_are_disjoint() {
        let mut world = World::new();
        let mut system = IntoSystem::into_system(sync_hero_select_status);
        system.initialize(&mut world);
    }

    #[test]
    fn picker_roster_supports_swipe_without_turning_taps_into_scroll() {
        let scroll = roster_scroll();
        assert!(scroll.wheel.is_some());
        assert!(scroll.drag.is_some());
        assert_eq!(scroll.key, Some(0x4845524f));
    }

    /// O25: the lock-in decision for every connection/mode combination.
    #[test]
    fn lock_in_ignores_in_flight_reconnects_dead_and_routes_by_mode() {
        let selection = TeamSelection {
            hero_class: HeroClass::Mage,
            handheld: HandheldSelection::Item("forge-sword".into()),
            avatar: Some("agnes".into()),
            sprite_character: "ronin".into(),
            ..default()
        };
        let connected = ClientConnectionState::Connected;
        for (sandbox, offline) in [(false, false), (true, false), (false, true)] {
            assert!(matches!(
                lock_in(
                    Team::Blue,
                    &selection,
                    true,
                    connected,
                    sandbox,
                    offline,
                    None
                ),
                LockIn::Ignore
            ));
            assert!(
                matches!(
                    lock_in(
                        Team::Blue,
                        &selection,
                        true,
                        ClientConnectionState::Disconnected,
                        sandbox,
                        offline,
                        None
                    ),
                    LockIn::Ignore
                ),
                "an in-flight join wins over a reconnect"
            );
            assert!(matches!(
                lock_in(
                    Team::Blue,
                    &selection,
                    false,
                    ClientConnectionState::Disconnected,
                    sandbox,
                    offline,
                    None
                ),
                LockIn::Reconnect
            ));
        }

        let LockIn::Join { command, screen } =
            lock_in(Team::Blue, &selection, false, connected, false, false, None)
        else {
            panic!("online lock-in joins");
        };
        assert_eq!(screen, AppScreen::Searching);
        assert!(matches!(
            command,
            NetworkCommand::JoinPrematch {
                hero_class: HeroClass::Mage,
                handheld: HandheldSelection::ClassDefault,
                avatar: Some(ref a),
                sprite_character: Some(ref s),
                ..
            }
                if a == HeroClass::Mage.default_avatar_slug() && s == "ronin"
        ));

        for (sandbox, expected) in [(true, AppScreen::InMatch), (false, AppScreen::Searching)] {
            let LockIn::Join { command, screen } = lock_in(
                Team::Blue,
                &selection,
                false,
                connected,
                sandbox,
                !sandbox,
                None,
            ) else {
                panic!("sandbox and offline lock-ins join");
            };
            assert_eq!(screen, expected);
            assert!(matches!(
                command,
                NetworkCommand::Join {
                    team: Team::Blue,
                    hero_class: HeroClass::Mage,
                    handheld: HandheldSelection::ClassDefault,
                    avatar: Some(ref a),
                    ..
                } if a == HeroClass::Mage.default_avatar_slug()
            ));
        }
    }

    #[test]
    fn optional_skins_require_market_and_ownership_and_never_displace_the_default() {
        let hero = HeroClass::Cleric;
        let empty = eligible_skins(hero, true, [], |_| true);
        assert_eq!(empty, ["set01-healer"]);
        let library = ["one", "two", "one", "set01-healer", ""];
        assert_eq!(
            eligible_skins(hero, false, library, |_| panic!("region disabled")),
            empty
        );
        assert_eq!(
            eligible_skins(hero, true, library, |s| s == "one"),
            ["set01-healer", "one"]
        );
        assert_eq!(
            eligible_skins(hero, true, library, |_| true),
            ["set01-healer", "one", "two"]
        );
        assert_eq!(eligible_skins(hero, true, library, |_| false), empty);
    }

    #[test]
    fn practice_picker_uses_the_same_admitted_skin_for_preview_and_join() {
        for hero in HeroClass::ALL {
            let selection = TeamSelection {
                hero_class: hero,
                avatar: Some("agnes".into()),
                ..default()
            };
            let mut practice = PracticePickerState {
                active: true,
                ..default()
            };
            practice.select_hero(hero);
            practice.step_skin(-1);
            practice.step_skin(1);
            let slug = hero.default_avatar_slug();
            assert_eq!(practice.skin_count(), 1);
            assert_eq!(practice.join_avatar(&selection, false, true), Some(slug));
            assert!(included_practice_avatar(slug));
            assert_eq!(
                omoba_passport::avatars::match_avatar_slug(hero, Some(slug)),
                slug
            );
            let LockIn::Join { command, .. } = lock_in(
                Team::Green,
                &selection,
                false,
                ClientConnectionState::Connected,
                false,
                true,
                practice.selected_skin(),
            ) else {
                panic!("practice hero can join");
            };
            assert!(matches!(
                command,
                NetworkCommand::Join { hero_class, avatar: Some(avatar), .. }
                    if hero_class == hero && avatar == slug
            ));
            assert_eq!(selection.avatar.as_deref(), Some("agnes"));
        }
    }

    #[test]
    fn practice_picker_skin_carousel_wraps_and_resets_on_hero_change() {
        let mut practice = PracticePickerState {
            active: true,
            skins: vec!["classic", "forest", "sunrise"],
            ..default()
        };
        practice.step_skin(-1);
        assert_eq!(practice.selected_skin(), Some("sunrise"));
        practice.step_skin(1);
        assert_eq!(practice.selected_skin(), Some("classic"));
        practice.step_skin(1);
        assert_eq!(practice.selected_skin(), Some("forest"));
        practice.select_hero(HeroClass::Ranger);
        assert_eq!(
            practice.selected_skin(),
            Some(HeroClass::Ranger.default_avatar_slug())
        );
    }

    #[test]
    fn weapon_choices_are_scoped_to_their_class_even_for_an_item_both_classes_can_use() {
        let hammer = HandheldSelection::Item("forge-hammer".into());
        let mut selection = TeamSelection::default();
        selection.set_match_handheld(hammer.clone());
        selection.pick_class(HeroClass::Cinderforge);
        assert_eq!(selection.handheld, HandheldSelection::ClassDefault);
        selection.set_match_handheld(hammer.clone());
        selection.pick_class(HeroClass::Wildspark);
        assert_eq!(selection.handheld, HandheldSelection::ClassDefault);
        selection.handheld = HandheldSelection::Unequipped;
        selection.pick_class(HeroClass::Ranger);
        assert_eq!(selection.handheld, HandheldSelection::ClassDefault);
        assert_eq!(
            selection.match_handheld_for(HeroClass::Wildspark),
            HandheldSelection::ClassDefault
        );
        selection.pick_class(HeroClass::Warrior);
        assert_eq!(selection.handheld, hammer);
        selection.set_match_handheld(HandheldSelection::ClassDefault);
        selection.pick_class(HeroClass::Cinderforge);
        assert_eq!(selection.handheld, hammer);
    }

    #[test]
    fn class_defaults_follow_the_class_and_preserve_the_showcase_preference() {
        let card = crate::frontend::card::ProfileCard {
            main_class: HeroClass::Cleric,
            showcase_avatar: Some("agnes".into()),
            ..default()
        };
        let mut selection = TeamSelection {
            avatar: Some("anna".into()),
            ..default()
        };
        let queue = selection.queue_from_card(&card);
        assert!(matches!(
            queue,
            NetworkCommand::JoinPrematch { hero_class: HeroClass::Cleric, avatar: Some(ref slug), .. }
                if slug == HeroClass::Cleric.default_avatar_slug()
        ));
        assert_eq!(card.showcase_avatar.as_deref(), Some("agnes"));
        assert_eq!(selection.avatar, None);

        selection.pick_class(HeroClass::Ranger);
        assert_eq!(
            selection.effective_avatar(),
            Some(HeroClass::Ranger.default_avatar_slug())
        );
        assert!(!combat_avatar_available(HeroClass::Ranger, "agnes"));

        selection.pick_class(HeroClass::Warden);
        assert_eq!(
            selection.effective_avatar(),
            Some(HeroClass::Warden.default_avatar_slug())
        );
        assert!(!combat_avatar_available(
            HeroClass::Warden,
            HeroClass::Ranger.default_avatar_slug()
        ));
    }

    #[test]
    fn picker_refreshes_on_sign_in_sign_out_and_catalogue_updates() {
        assert!(picker_catalogue_changed(None, 3, None, false));
        assert!(!picker_catalogue_changed(Some(3), 3, Some(false), false));
        assert!(picker_catalogue_changed(Some(3), 3, Some(false), true));
        assert!(picker_catalogue_changed(Some(3), 3, Some(true), false));
        assert!(picker_catalogue_changed(Some(3), 4, Some(true), true));
    }

    #[test]
    fn ten_sprite_buttons_use_a_bounded_two_row_grid() {
        let layout = sprite_grid_layout(SPRITE_CHARACTER_IDS.len());
        assert_eq!(
            layout,
            SpriteGridLayout {
                columns: 5,
                rows: 2,
                max_width: 412.0,
            }
        );
        assert!(layout.max_width < 480.0);
    }

    #[test]
    fn smaller_rosters_do_not_reserve_empty_columns() {
        assert_eq!(sprite_grid_layout(3).columns, 3);
        assert_eq!(sprite_grid_layout(3).rows, 1);
        assert_eq!(sprite_grid_layout(0).rows, 0);
    }

    #[test]
    fn shipped_sprite_buttons_select_their_ids_and_drafts_do_not_replace_selection() {
        let mut selection = TeamSelection::default();
        for id in &SPRITE_CHARACTER_IDS[..9] {
            let changed = update_sprite_selection(&mut selection, id);
            assert_eq!(selection.sprite_character, *id);
            assert_eq!(changed, *id != shared::DEFAULT_SPRITE_CHARACTER_ID);
        }
        assert!(!update_sprite_selection(
            &mut selection,
            "orchard-comet-centaur"
        ));
        assert_eq!(selection.sprite_character, "aurora-magnet-ram");
        assert!(update_sprite_selection(&mut selection, "unknown"));
        assert_eq!(
            selection.sprite_character,
            shared::DEFAULT_SPRITE_CHARACTER_ID
        );
    }

    #[test]
    fn signed_out_hero_picker_shows_only_the_selected_class_avatar() {
        let mut app = App::new();
        let selection = TeamSelection {
            hero_class: HeroClass::Warden,
            ..default()
        };
        app.insert_resource(selection).add_systems(
            Startup,
            |mut commands: Commands, selection: Res<TeamSelection>| {
                spawn_team_select_ui(
                    &mut commands,
                    &selection,
                    PlayerVisualMode::Models3d,
                    &SpriteVisualAssets::default(),
                    Handle::default(),
                    false,
                )
            },
        );
        app.world_mut()
            .spawn((Window::default(), bevy::window::PrimaryWindow));
        app.update();
        let mut model = app
            .world_mut()
            .query_filtered::<(Entity, &Node), With<ModelAvatarGrid>>();
        let (_, node) = model.single(app.world()).unwrap();
        assert_eq!(node.display, Display::Flex);
        // Two whole avatar rows on a normal window; a short window gets one.
        assert_eq!(
            node.max_height,
            Val::Px(2.0 * (AVATAR_BUTTON_HEIGHT + AVATAR_GRID_GAP) + AVATAR_GRID_GAP)
        );
        assert_eq!(node.overflow.y, OverflowAxis::Scroll);
        let mut inactive = app
            .world_mut()
            .query_filtered::<&Node, With<SpriteAvatarGrid>>();
        assert_eq!(inactive.single(app.world()).unwrap().display, Display::None);
        let mut choices = app.world_mut().query::<&AvatarSelectButton>();
        assert_eq!(choices.iter(app.world()).count(), HeroClass::ALL.len());
        let mut names = app.world_mut().query::<crate::ui::test_id::NodeKey>();
        let names: Vec<String> = names
            .iter(app.world())
            .map(|name| name.as_str().to_owned())
            .collect();
        assert!(names.iter().any(|name| name == "DefaultAvatarsLabel"));
        for hidden in [
            "StudioAvatarsLabel",
            "PurchasedAvatarsHint",
            "PickerRefreshStudio",
            "EkzaConnectRow",
            "WalletConnectButton",
            "AccountConnectButton",
        ] {
            assert!(!names.iter().any(|name| name == hidden), "{hidden}");
        }
        let mut sprite_choices = app.world_mut().query::<&SpriteSelectButton>();
        assert_eq!(sprite_choices.iter(app.world()).count(), 0);
        let mut teams = app.world_mut().query::<&TeamSelectButton>();
        assert_eq!(teams.iter(app.world()).count(), 1);
        let mut status = app.world_mut().query::<(&Name, Option<&Button>)>();
        assert!(
            status
                .iter(app.world())
                .any(|(name, button)| name.as_str() == "RendererStatus" && button.is_none())
        );

        // The live layout filters the mounted tiles as players switch classes.
        app.init_resource::<ClientSession>()
            .init_resource::<PracticePickerState>()
            .init_resource::<UiScale>()
            .add_systems(PostUpdate, layout_spacious_picker);
        app.update();
        let mut visible_tiles = app
            .world_mut()
            .query_filtered::<(&UiAction<HeroSelectAction>, &Node), With<AvatarSelectButton>>();
        for class in HeroClass::ALL {
            app.world_mut()
                .resource_mut::<TeamSelection>()
                .pick_class(class);
            app.update();
            let shown: Vec<_> = visible_tiles
                .iter(app.world())
                .filter_map(|(action, node)| match &action.0 {
                    HeroSelectAction::Avatar(slug) if node.display != Display::None => {
                        Some(slug.as_str())
                    }
                    _ => None,
                })
                .collect();
            assert_eq!(shown, [class.default_avatar_slug()], "{class:?}");
        }
    }

    #[test]
    fn hero_classes_and_avatars_scroll_independently() {
        use crate::ui::scroll::harness::{drag, install, measure, offset, wheel_lines};
        use bevy::input::mouse::{MouseScrollUnit, MouseWheel};

        let mut app = App::new();
        let window = install(&mut app, crate::platform::UiProfile::Desktop);
        app.add_systems(Startup, |mut commands: Commands| {
            spawn_team_select_ui(
                &mut commands,
                &TeamSelection::default(),
                PlayerVisualMode::Models3d,
                &SpriteVisualAssets::default(),
                Handle::default(),
                false,
            );
        });
        app.update();
        let classes = app
            .world_mut()
            .query::<(Entity, &Name)>()
            .iter(app.world())
            .find(|(_, name)| name.as_str() == "ClassButtonsRow")
            .unwrap()
            .0;
        let avatars = app
            .world_mut()
            .query_filtered::<Entity, With<ModelAvatarGrid>>()
            .single(app.world())
            .unwrap();
        let class_center = Vec2::new(300.0, 200.0);
        let avatar_center = Vec2::new(300.0, 450.0);
        measure(&mut app, classes, class_center);
        measure(&mut app, avatars, avatar_center);
        let set_cursor = |app: &mut App, point| {
            app.world_mut()
                .get_mut::<Window>(window)
                .unwrap()
                .set_cursor_position(Some(point));
        };

        set_cursor(&mut app, class_center);
        wheel_lines(&mut app, window, -1.0);
        assert_eq!(offset(&app, classes), 48.0);
        assert_eq!(offset(&app, avatars), 0.0);

        set_cursor(&mut app, avatar_center);
        app.world_mut().write_message(MouseWheel {
            phase: bevy::input::touch::TouchPhase::Moved,
            unit: MouseScrollUnit::Pixel,
            x: 0.0,
            y: -30.0,
            window,
        });
        app.update();
        assert_eq!(offset(&app, classes), 48.0);
        assert_eq!(offset(&app, avatars), 30.0);

        drag(&mut app, window, 1, class_center, 64.0);
        assert_eq!(offset(&app, classes), 112.0);
        assert_eq!(offset(&app, avatars), 30.0);

        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::PageDown);
        app.update();
        assert_eq!(offset(&app, classes), 112.0);
        assert_eq!(offset(&app, avatars), 210.0);
    }

    #[test]
    fn catalogue_refresh_keeps_picker_panes_and_bundled_tiles_mounted() {
        use bevy::asset::AssetApp;
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::asset::AssetPlugin::default()))
            .init_asset::<Image>()
            .insert_resource(PlayerVisualMode::Models3d)
            .init_resource::<TeamSelection>()
            .init_resource::<AvatarThumbnails>()
            .add_systems(Startup, |mut commands: Commands| {
                spawn_team_select_ui(
                    &mut commands,
                    &TeamSelection::default(),
                    PlayerVisualMode::Models3d,
                    &SpriteVisualAssets::default(),
                    Handle::default(),
                    false,
                );
            });
        app.update();
        let classes = app
            .world_mut()
            .query::<(Entity, &Name)>()
            .iter(app.world())
            .find(|(_, name)| name.as_str() == "ClassButtonsRow")
            .unwrap()
            .0;
        let avatars = app
            .world_mut()
            .query_filtered::<Entity, With<ModelAvatarGrid>>()
            .single(app.world())
            .unwrap();
        let default_tile = crate::ui::test_id::harness::find(
            app.world_mut(),
            &format!("AvatarButton-{}", HeroClass::Warrior.default_avatar_slug()),
        )
        .unwrap();
        for (pane, y) in [(classes, 112.0), (avatars, 30.0)] {
            app.world_mut().get_mut::<ScrollPosition>(pane).unwrap().y = y;
        }
        let old_studio_row = app
            .world_mut()
            .spawn((StudioAvatarRow, ChildOf(avatars)))
            .id();
        app.add_systems(Update, sync_picker_catalogue);
        app.update();
        assert!(
            app.world()
                .get::<AvatarSelectButton>(default_tile)
                .is_some()
        );
        assert!(app.world().get_entity(old_studio_row).is_err());
        for (pane, y) in [(classes, 112.0), (avatars, 30.0)] {
            assert_eq!(app.world().get::<ScrollPosition>(pane).unwrap().y, y);
        }
    }

    fn hero_select_app() -> App {
        use crate::ui::test_id::harness;
        let mut app = harness::kit_app();
        let mut session = ClientSession::default();
        session.set_state_for_test(ClientConnectionState::Connected);
        app.add_plugins(bevy::state::app::StatesPlugin)
            .init_state::<AppScreen>()
            .insert_resource(session)
            .init_resource::<TeamSelection>()
            .init_resource::<PracticePickerState>()
            .init_resource::<crate::frontend::JoinNotice>()
            .add_message::<NetworkCommand>()
            .add_message::<SessionUiCommand>()
            .add_ui_action::<HeroSelectAction>()
            .add_systems(Startup, |mut commands: Commands| {
                spawn_team_select_ui(
                    &mut commands,
                    &TeamSelection::default(),
                    PlayerVisualMode::Models3d,
                    &SpriteVisualAssets::default(),
                    Handle::default(),
                    false,
                )
            })
            .add_systems(Update, team_select_ui_system.after(UiSet::Dispatch));
        app.update();
        app
    }

    #[test]
    fn class_presses_select_once_and_repaint_the_tiles() {
        use crate::ui::test_id::harness;
        let mut app = hero_select_app();
        let mage = format!("ClassButton-{}", HeroClass::Mage.id());
        harness::press(app.world_mut(), &mage);
        app.update();
        assert_eq!(
            harness::drain_actions::<HeroSelectAction>(app.world_mut()),
            [HeroSelectAction::Class(HeroClass::Mage)]
        );
        assert_eq!(
            app.world().resource::<TeamSelection>().hero_class,
            HeroClass::Mage
        );
        app.update();
        assert!(harness::drain_actions::<HeroSelectAction>(app.world_mut()).is_empty());
        let tile = harness::find(app.world_mut(), &mage).unwrap();
        assert_eq!(
            app.world().get::<BackgroundColor>(tile).unwrap().0,
            SELECT_BUTTON_SELECTED_COLOR
        );
        let warrior = harness::find(
            app.world_mut(),
            &format!("ClassButton-{}", HeroClass::Warrior.id()),
        )
        .unwrap();
        assert_eq!(
            app.world().get::<BackgroundColor>(warrior).unwrap().0,
            SELECT_BUTTON_COLOR
        );
        // A disabled tile does nothing.
        let ranger = format!("ClassButton-{}", HeroClass::Ranger.id());
        harness::set_disabled(app.world_mut(), &ranger, true);
        harness::press(app.world_mut(), &ranger);
        app.update();
        assert_eq!(
            app.world().resource::<TeamSelection>().hero_class,
            HeroClass::Mage
        );
    }

    #[test]
    fn the_lock_in_press_goes_through_the_lock_in_decision_once() {
        use crate::ui::test_id::harness;
        let mut app = hero_select_app();
        let button = harness::find(app.world_mut(), "FindMatchButton").unwrap();
        assert_eq!(
            app.world().get::<BackgroundColor>(button).unwrap().0,
            crate::ui::theme::PRIMARY
        );
        harness::set_disabled(app.world_mut(), "FindMatchButton", true);
        harness::press(app.world_mut(), "FindMatchButton");
        app.update();
        assert!(
            app.world()
                .resource::<Messages<NetworkCommand>>()
                .is_empty()
        );
        harness::set_disabled(app.world_mut(), "FindMatchButton", false);
        harness::press(app.world_mut(), "FindMatchButton");
        app.update();
        let joins: Vec<_> = app
            .world_mut()
            .resource_mut::<Messages<NetworkCommand>>()
            .drain()
            .collect();
        // Not the sandbox, not offline: the prematch draft, then Searching.
        assert!(matches!(joins[..], [NetworkCommand::JoinPrematch { .. }]));
        assert_eq!(
            app.world().resource::<TeamSelection>().team,
            Some(Team::Green)
        );
        assert!(matches!(
            *app.world().resource::<NextState<AppScreen>>(),
            NextState::Pending(AppScreen::Searching)
        ));
        app.update();
        assert!(
            app.world()
                .resource::<Messages<NetworkCommand>>()
                .is_empty()
        );
    }

    #[test]
    fn phone_copy_follows_the_platform_and_the_language() {
        use crate::i18n::{Locale, LocaleId, relabel_localized};
        let mut controls = crate::mobile_controls::MobileControls::default();
        controls.enabled = true;
        let mut app = App::new();
        app.insert_resource(Locale::detached(LocaleId::ENGLISH))
            .insert_resource(controls)
            .add_systems(Update, apply_phone_copy)
            .add_systems(PostUpdate, relabel_localized);
        let label = app
            .world_mut()
            .spawn(PhoneCopy::label(
                "team.section.class",
                "team.section.class_phone",
            ))
            .id();
        let text = |app: &App| app.world().get::<Text>(label).unwrap().0.clone();
        assert_eq!(text(&app), "01  CHOOSE YOUR CLASS");
        app.update();
        assert_eq!(text(&app), "01  CLASS");
        app.insert_resource(Locale::detached(LocaleId::parse("zh-Hans").unwrap()));
        app.update();
        assert_eq!(text(&app), "01  职业");
        app.world_mut()
            .resource_mut::<crate::mobile_controls::MobileControls>()
            .enabled = false;
        app.update();
        assert_eq!(text(&app), "01  选择职业");
    }
}
