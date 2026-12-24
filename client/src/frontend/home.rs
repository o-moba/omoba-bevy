//! Welcome screen: profile, navigation and match entry points.
//!
//! The stage, navigation, account, notices and match controls have independent
//! lifetimes. A locale change refreshes every section in the same canvas.
// i18n-strict

mod announcements;
use crate::ui::viewport::MenuCanvas;
use announcements::News;
use bevy::prelude::*;

use super::card::ProfileCard;
use super::widgets;
use super::{AppScreen, automation_bypass};
use crate::career::CareerClient;
use crate::face_picture::FacePicture;
use crate::i18n::{Locale, data, tr, trf};
use crate::net::{ClientConnectionState, ClientSession, NetworkCommand};
use crate::team::AvatarThumbnails;
use crate::ui::kit_assets::Icon;
use crate::ui::terrace::{self, Art, GOLD, Glyph, INK, MINT, PAPER};
use crate::ui::theme::{self, ButtonKind, TextStyle};
use crate::ui::tokens::{Metric, TextRole, border, color, radius, space};
use crate::ui::widgets as kit;
use crate::ui::widgets::surfaces::{ToastKind, ToastRequest};
use crate::ui::{Activated, ModalAppExt, ModalId, ModalRoot, Pressable, UiActionAppExt, UiSet};

pub struct HomeScreenPlugin;

#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct HomeViews;

impl Plugin for HomeScreenPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<News>()
            .init_resource::<ModeMenu>()
            .register_modal::<ModeMenu>(ModalId::GameMode, |menu| menu.open)
            .add_systems(OnExit(AppScreen::Home), close_modes)
            .add_systems(
                Update,
                mode_back
                    .before(crate::pause_menu::toggle_pause_menu)
                    .run_if(in_state(AppScreen::Home)),
            )
            .add_ui_action::<HomeAction>()
            .add_message::<ToastRequest>()
            .add_systems(OnEnter(AppScreen::InMatch), remember_mode)
            .add_systems(OnEnter(AppScreen::Home), (spawn_home_backdrop, sync_home))
            .add_systems(
                Update,
                layout_home_chrome
                    .after(crate::ui::modal::ModalSet::Late)
                    .run_if(in_state(AppScreen::Home)),
            )
            .add_systems(
                Update,
                (
                    home_actions,
                    announcements::refresh.run_if(crate::legal::bound_and_accepted),
                    sync_home,
                )
                    .chain()
                    .in_set(HomeViews)
                    .after(UiSet::Dispatch)
                    .before(crate::net::ClientNetPipeline::SendCommands)
                    .run_if(in_state(AppScreen::Home)),
            );
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HomeAction {
    /// Casual PvP on the public lobby (LR-08); the server's only match
    /// elsewhere.
    Play,
    Modes,
    CloseModes,
    Resume,
    Retry,
    Ranked,
    BotPractice,
    OfflinePractice,
    Aram,
    Favorite,
    EditFace,
    Card,
    Collection,
    History,
    ViewRating,
    Profile,
    Party,
    Help,
    Settings,
    Server,
    AcceptInvite(u64),
    DeclineInvite(u64),
    /// Opens the update page (LR-14).
    Update,
    /// "Later" on the update-available banner.
    DismissUpdate,
    DismissNews(u64),
    /// Opens Protect progress from its card (LR-18).
    Protect,
    /// "Not now" on the protect-progress card.
    DeclineProtect,
}

#[derive(Component)]
struct HomeRoot {
    view: HomeView,
    slots: HomeSlots,
    last_mode: Option<String>,
}

/// Independent absolute layers keep the original paint order even when a
/// notice arrives between pointer down and pointer up.
#[derive(Clone, Copy)]
struct HomeSlots {
    utility: Entity,
    identity: Entity,
    stage: Entity,
    caption: Entity,
    entry: Entity,
    modes: Entity,
    links: Entity,
    brand: Entity,
    banner: Entity,
}

impl HomeSlots {
    fn mount(commands: &mut Commands) -> (Entity, Self) {
        let root = commands
            .spawn(widgets::screen_root(AppScreen::Home, "HomeScreen"))
            .id();
        let mut layer = || {
            commands
                .spawn((terrace::fill(), Pickable::IGNORE, ChildOf(root)))
                .id()
        };
        (
            root,
            Self {
                utility: layer(),
                identity: layer(),
                stage: layer(),
                caption: layer(),
                entry: layer(),
                modes: layer(),
                links: layer(),
                brand: layer(),
                banner: layer(),
            },
        )
    }
}

fn replace_section(
    commands: &mut Commands,
    slot: Entity,
    build: impl FnOnce(&mut ChildSpawnerCommands),
) {
    commands
        .entity(slot)
        .despawn_related::<Children>()
        .with_children(build);
}

#[derive(Component)]
struct ModeSheet;
#[derive(Component)]
struct ModePicker;
#[derive(Component)]
struct StatusPill;

/// Selection is a preview until a match is admitted. Only remember_mode persists it.
#[derive(Resource, Default, Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ModeMenu {
    open: bool,
    selected: Option<HomeAction>,
}

#[cfg(feature = "qa")]
impl ModeMenu {
    /// Keep automated journeys on the same visible controls as the player.
    pub(crate) fn next_button(&self, target: &'static str) -> &'static str {
        if self.open {
            return target;
        }
        let desired = match target {
            "HomeOfflinePractice" => HomeAction::OfflinePractice,
            "HomeAram" => HomeAction::Aram,
            "HomeBotPractice" => HomeAction::BotPractice,
            "HomeCasual" => HomeAction::Play,
            _ => unreachable!("unknown mode"),
        };
        if self.selected == Some(desired) {
            "HomePlay"
        } else {
            "HomeModePicker"
        }
    }
}

fn close_modes(mut menu: ResMut<ModeMenu>) {
    menu.open = false;
}

fn mode_back(
    mut back: crate::ui::BackInput,
    mut menu: ResMut<ModeMenu>,
    stack: Res<crate::ui::ModalStack>,
    resume: Option<Res<crate::net::recovery::ResumeMatchState>>,
    party: Option<Res<crate::party::PartyClient>>,
    mut last_invite: Local<Option<u64>>,
) {
    let invitation = party
        .as_ref()
        .and_then(|p| p.view.invites.last())
        .map(|i| i.party_id);
    if menu.open
        && (resume.is_some_and(|r| r.saved.is_some())
            || invitation.is_some() && invitation != *last_invite)
    {
        menu.open = false;
    }
    *last_invite = invitation;
    if menu.open && stack.top() == Some(ModalId::GameMode) && back.just_pressed() {
        menu.open = false;
        back.consume();
    }
}

fn mode_key(action: HomeAction) -> &'static str {
    match action {
        HomeAction::OfflinePractice => "home.button.offline_practice",
        HomeAction::Aram => "home.button.aram",
        HomeAction::Ranked => "queue.ranked",
        HomeAction::BotPractice => "queue.bots",
        _ => "queue.casual",
    }
}

fn local_mode(action: HomeAction) -> bool {
    matches!(action, HomeAction::Aram | HomeAction::OfflinePractice)
}

fn available_mode(
    choice: Option<HomeAction>,
    fallback: HomeAction,
    local: bool,
    online: bool,
    queues: bool,
    ranked: bool,
) -> HomeAction {
    let valid = |action: &HomeAction| match action {
        HomeAction::OfflinePractice | HomeAction::Aram => local,
        HomeAction::Play => online,
        HomeAction::BotPractice => online && queues,
        HomeAction::Ranked => online && queues && ranked,
        _ => false,
    };
    choice
        .filter(valid)
        .or_else(|| Some(fallback).filter(valid))
        .unwrap_or(if local {
            HomeAction::OfflinePractice
        } else {
            HomeAction::Play
        })
}

fn rating_line(profile: Option<&shared::career::ProfileSummary>) -> String {
    let Some(profile) = profile else {
        return tr("home.rating.pending").to_owned();
    };
    trf(
        if profile.newcomer() {
            "home.rating.newcomer"
        } else {
            "home.rating.rated"
        },
        &[
            ("rating", &profile.rating),
            (
                "tier",
                &crate::career::ranked::tier_name(shared::ranked::Tier::for_rating(profile.rating)),
            ),
            ("played", &profile.placement_matches()),
            ("total", &shared::career::NEWCOMER_MATCHES),
        ],
    )
}

#[derive(Component)]
struct BuildLabel;

fn layout_home_chrome(
    modals: Option<Res<crate::ui::ModalStack>>,
    mut labels: Query<&mut Node, With<BuildLabel>>,
) {
    let display = if modals.as_ref().is_some_and(|s| s.is_open()) {
        Display::None
    } else {
        Display::Flex
    };
    for mut node in &mut labels {
        if node.display != display {
            node.display = display;
        }
    }
}

fn spawn_home_backdrop(mut commands: Commands) {
    commands
        .spawn(widgets::screen_root(AppScreen::Home, "HomeBackdrop"))
        .insert((ZIndex(theme::SCREEN_Z - 1), BackgroundColor(INK)))
        .with_children(|root| {
            // Keep the platform at 76% height. Crop the sides on a tablet.
            root.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    top: Val::ZERO,
                    left: Val::Percent(50.),
                    height: Val::Percent(100.),
                    min_width: Val::Percent(100.),
                    aspect_ratio: Some(1860. / 845.),
                    ..default()
                },
                UiTransform::from_translation(Val2::new(Val::Percent(-50.), Val::ZERO)),
                Art::layer("terrace.webp"),
                Pickable::IGNORE,
            ));
            terrace::layer(root, "shade.png");
        });
}

// Fit the compact design once, then give each column the remaining height.
// The stage, utilities and bottom controls follow different anchors.
fn home_canvas(mobile: bool, viewport: Vec2, scale: f32) -> (bool, MenuCanvas) {
    (
        mobile && viewport.y < 600.,
        MenuCanvas::fit(viewport, scale, MenuCanvas::PHONE, Some(1080.)),
    )
}

const HOME_INSET: f32 = 46.;

fn home_control_size(authored: f32, mobile: bool, fit: f32) -> f32 {
    if mobile {
        authored.max((theme::metric::TOUCH_MIN / fit.max(0.1)).ceil())
    } else {
        authored
    }
}

fn round_action(
    parent: &mut ChildSpawnerCommands,
    side: f32,
    mark: Glyph,
    action: HomeAction,
    id: &'static str,
    label: &str,
) {
    parent
        .spawn((
            terrace::button(
                Node {
                    width: Val::Px(side),
                    height: Val::Px(side),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
                action,
                id,
            ),
            AccessibleLabel(label.to_owned()),
        ))
        .with_children(|b| terrace::disc(b, mark, side.min(43.) - 3., PAPER));
}

fn spawn_home_utilities(
    parent: &mut ChildSpawnerCommands,
    mobile: bool,
    fit: f32,
    connection: bool,
) {
    let side = home_control_size(46., mobile, fit);
    round_action(
        parent,
        side,
        Glyph::Account,
        HomeAction::Profile,
        "HomeAccount",
        tr("home.button.account"),
    );
    round_action(
        parent,
        side,
        Glyph::Info,
        HomeAction::Help,
        if mobile {
            "PhoneHelpButton"
        } else {
            "HomeHelp"
        },
        tr("pause.button.help"),
    );
    round_action(
        parent,
        side,
        Glyph::Menu,
        HomeAction::Settings,
        if mobile {
            "PhoneMenuButton"
        } else {
            "HomeSettings"
        },
        tr("pause.title"),
    );
    if connection {
        round_action(
            parent,
            side,
            Glyph::Signal,
            HomeAction::Server,
            if mobile {
                "PhoneServerButton"
            } else {
                "HomeServer"
            },
            tr("connection.title"),
        );
    }
}

fn title(text: impl Into<String>, size: f32, tint: Color) -> impl Bundle {
    (
        Text::new(text),
        theme::styled_text(TextStyle::keep_case(TextRole::Title).sized(Metric::new(size, size))),
        TextColor(tint),
        TextLayout::new(Justify::Center, bevy::text::LineBreak::NoWrap),
        Pickable::IGNORE,
    )
}

#[derive(PartialEq)]
struct HomeView {
    layout: HomeLayout,
    hero: shared::HeroClass,
    skin: Option<String>,
    crowded: bool,
    identity: Identity,
    status: (String, Color, Color),
    offers_connection: bool,
    entry: HomeEntry,
    choices: ModeChoices,
    last_match: Option<String>,
    banner: Option<Banner>,
}

#[derive(PartialEq)]
struct HomeLayout {
    viewport: Vec2,
    mobile: bool,
    scale: f32,
    locale: u32,
}

#[derive(PartialEq)]
struct Identity {
    nickname: String,
    level: u64,
    rating: String,
    portrait: Option<Handle<Image>>,
}

#[derive(PartialEq)]
struct ModeChoices {
    primary: HomeAction,
    available_locally: bool,
    public: bool,
    online: bool,
    ranked: String,
    offline_detail: Option<String>,
}

#[derive(PartialEq)]
enum Banner {
    UpdateRequired(Option<String>, bool),
    Admission(String, bool),
    Invite(u64, String),
    Update(String),
    Protect,
    News(u64, String),
}

fn ranked_label(career: &CareerClient) -> String {
    if career.view.ranked_season_open == Some(false) {
        return tr("home.ranked.between_seasons").to_owned();
    }
    let Some(p) = career.view.profile.as_ref() else {
        return tr(mode_key(HomeAction::Ranked)).to_owned();
    };
    if p.ranked_unlocked() {
        trf("home.ranked.rating", &[("rating", &p.rating)])
    } else {
        trf(
            "home.ranked.locked",
            &[
                ("played", &p.completed_public_matches),
                ("total", &shared::career::RANKED_REQUIRED_PUBLIC_MATCHES),
            ],
        )
    }
}

/// One line about the player's own last match, for the home screen.
pub fn last_match_line(result: &shared::career::MatchResult, profile_id: Option<&str>) -> String {
    let mine = profile_id.and_then(|id| {
        result
            .participants
            .iter()
            .find(|entry| entry.profile_id.as_deref() == Some(id))
    });
    let outcome = match (result.winner, mine.map(|entry| entry.team)) {
        (Some(winner), Some(team)) if winner == team => tr("home.outcome.victory"),
        (Some(_), Some(_)) => tr("home.outcome.defeat"),
        _ => tr("home.outcome.complete"),
    };
    let minutes = result.duration_ms / 60_000;
    match mine {
        Some(entry) => trf(
            "home.last_match.line",
            &[
                ("outcome", &outcome),
                ("kills", &entry.stats.kills),
                ("deaths", &entry.stats.deaths),
                ("assists", &entry.stats.assists),
                ("hero", &data::hero_name(entry.hero_class)),
                ("minutes", &minutes),
            ],
        ),
        None => trf(
            "home.last_match.short",
            &[("outcome", &outcome), ("minutes", &minutes)],
        ),
    }
}

/// Shared status line: the home header and the picker header both use it.
pub(crate) fn connection_line(session: &ClientSession) -> (String, Color) {
    use crate::net::CompatibilityVerdict;
    if let Some(notice) = session.directory_notice {
        return (notice.short_message(), theme::GOLD);
    }
    match session.compatibility_verdict() {
        Some(CompatibilityVerdict::Unverified) => {
            return (
                tr("net.compatibility.unverified_short").to_owned(),
                color::TEXT_DANGER,
            );
        }
        Some(CompatibilityVerdict::UpdateRequired) => {
            return (tr("update.pill.required").to_owned(), color::TEXT_DANGER);
        }
        Some(CompatibilityVerdict::ServersUpdating) => {
            return (tr("update.pill.servers_updating").to_owned(), theme::GOLD);
        }
        None => {}
    }
    if session.server_full() {
        // LR-09: the server answered, but has no room right now.
        return (tr("capacity.server_full").to_owned(), theme::GOLD);
    }
    match session.state() {
        ClientConnectionState::Connected => (tr("home.connection.online").to_owned(), theme::JADE),
        ClientConnectionState::Connecting | ClientConnectionState::WaitingForServer => {
            (tr("home.connection.connecting").to_owned(), theme::GOLD)
        }
        ClientConnectionState::Disconnected => {
            (tr("home.connection.offline").to_owned(), theme::DANGER)
        }
    }
}

#[derive(bevy::ecs::system::SystemParam)]
struct HomeData<'w, 's> {
    career: Res<'w, CareerClient>,
    session: Res<'w, ClientSession>,
    card: Res<'w, ProfileCard>,
    thumbnails: Res<'w, AvatarThumbnails>,
    face: Res<'w, FacePicture>,
    platform: Res<'w, crate::ui::UiPlatform>,
    ui_scale: Option<Res<'w, UiScale>>,
    party: Res<'w, crate::party::PartyClient>,
    locale: Option<Res<'w, Locale>>,
    windows: Query<'w, 's, &'static Window, With<bevy::window::PrimaryWindow>>,
    resume: Option<Res<'w, crate::net::recovery::ResumeMatchState>>,
    connection: Option<Res<'w, crate::connection_profile::ActiveConnection>>,
    update: Option<Res<'w, crate::update::ClientUpdate>>,
    prompt: Option<Res<'w, crate::career::protection::ProtectPrompt>>,
    news: Option<Res<'w, News>>,
    modes: Option<Res<'w, ModeMenu>>,
}

impl HomeData<'_, '_> {
    fn changed(&self) -> bool {
        self.career.is_changed()
            || self.session.is_changed()
            || self.card.is_changed()
            || self.face.is_changed()
            || self.thumbnails.is_changed()
            || self.party.is_changed()
            || self.resume.as_ref().is_some_and(|r| r.is_changed())
            || self.connection.as_ref().is_some_and(|c| c.is_changed())
            || self.update.as_ref().is_some_and(|u| u.is_changed())
            || self.prompt.as_ref().is_some_and(|p| p.is_changed())
            || self.news.as_ref().is_some_and(|n| n.is_changed())
            || self.modes.as_ref().is_some_and(|m| m.is_changed())
    }

    fn view(&self, layout: HomeLayout, last_mode: Option<&str>, fit: f32) -> HomeView {
        let career = &self.career;
        let session = &self.session;
        let profile = career.view.profile.as_ref();
        let party = self.party.view.party.as_ref();
        let can_resume = self.resume.as_ref().is_some_and(|r| r.saved.is_some());
        let local = !session.has_committed_join();
        let public = career.view.match_service.is_some();
        let offer = self
            .update
            .as_ref()
            .and_then(|update| update.offer(session));
        let required = matches!(offer, Some(crate::update::UpdateOffer::Required { .. }));
        let online = session.is_connected()
            && !required
            && session.directory_notice.is_none()
            && session.compatibility_issue.is_none();
        let quiet = session.compatibility_verdict()
            == Some(crate::net::CompatibilityVerdict::Unverified)
            && local
            && !session.is_connected();
        let download = !can_resume
            && matches!(
                &offer,
                Some(crate::update::UpdateOffer::Required { link: Some(_), .. })
            );
        let banner = if let Some(crate::update::UpdateOffer::Required { latest, link }) = offer {
            Some(Banner::UpdateRequired(latest, link.is_some()))
        } else if session.directory_notice.is_some()
            || (session.compatibility_issue.is_some() && !quiet)
        {
            let status = crate::net::link_status(session);
            Some(Banner::Admission(
                status.detail().unwrap_or_default(),
                session.directory_notice.is_some() && status.can_retry(),
            ))
        } else if let Some(invite) = self.party.view.invites.last() {
            Some(Banner::Invite(
                invite.party_id,
                invite.from_nickname.clone(),
            ))
        } else if let Some(crate::update::UpdateOffer::Available { version, .. }) = offer {
            Some(Banner::Update(version))
        } else if crate::career::protection::home_card(career, self.prompt.as_deref()) {
            Some(Banner::Protect)
        } else if !can_resume && session.compatibility_issue.is_none() {
            self.news
                .as_ref()
                .and_then(|n| n.visible.clone())
                .map(|(id, message)| Banner::News(id, message))
        } else {
            None
        };
        let can_rank = career.view.ranked_season_open != Some(false)
            && profile.is_some_and(|p| p.ranked_unlocked());
        let primary = if can_resume || required {
            HomeAction::Play
        } else {
            let suggested = if party.is_some() {
                HomeAction::Play
            } else {
                suggested_mode(
                    last_mode,
                    profile.is_none_or(|p| p.matches_played == 0),
                    local,
                    public && online,
                    can_rank,
                )
            };
            available_mode(
                self.modes.as_ref().and_then(|m| m.selected),
                suggested,
                local && party.is_none(),
                online,
                public,
                can_rank,
            )
        };
        let play_label = match party {
            Some(p) if p.leader == self.party.view.you => {
                trf("home.play.party", &[("size", &p.members.len())])
            }
            Some(_) => tr("home.play.party_lobby").to_owned(),
            None => tr("home.play.play").to_owned(),
        };
        let (status, ink) = if quiet {
            (tr("career.presence.offline").to_owned(), GOLD)
        } else {
            connection_line(session)
        };
        HomeView {
            layout,
            hero: self.card.main_class,
            skin: self
                .face
                .preferred_skin(self.card.main_class)
                .map(str::to_owned),
            crowded: banner.is_some() || fit < 0.84,
            identity: Identity {
                nickname: profile.map_or(&career.nickname, |p| &p.nickname).clone(),
                level: profile.map_or(1, shared::career::ProfileSummary::level),
                rating: rating_line(profile),
                portrait: self
                    .card
                    .display_portrait(&self.thumbnails, self.face.profile_photo()),
            },
            status: (
                status,
                if online { MINT } else { ink },
                if online { PAPER } else { ink },
            ),
            offers_connection: crate::mobile_ui::offers_connection(self.connection.as_deref()),
            entry: HomeEntry {
                primary,
                play_label,
                can_resume,
                download,
                party: party.is_some(),
                disabled: !can_resume && !download && !local_mode(primary) && !online,
            },
            choices: ModeChoices {
                primary,
                available_locally: local && party.is_none(),
                public,
                online,
                ranked: if public {
                    ranked_label(career)
                } else {
                    String::new()
                },
                offline_detail: quiet.then(|| {
                    crate::net::link_status(session)
                        .detail()
                        .unwrap_or_default()
                }),
            },
            last_match: career
                .view
                .last_result
                .as_ref()
                .map(|result| last_match_line(result, career.public_profile_id.as_deref())),
            banner,
        }
    }
}

fn sync_home(
    mut commands: Commands,
    data: HomeData,
    mut preview: ResMut<super::preview::AvatarPreview>,
    roots: Query<(Entity, &HomeRoot)>,
    mut sheets: Query<&mut Node, With<ModeSheet>>,
    pills: Query<Entity, With<StatusPill>>,
    pickers: Query<Entity, With<ModePicker>>,
    play_buttons: Query<Entity, With<PlayButton>>,
) {
    if automation_bypass() {
        return;
    }
    let layout = HomeLayout {
        viewport: data
            .windows
            .single()
            .map_or(Vec2::new(1280., 720.), Window::size),
        scale: data.ui_scale.as_ref().map_or(1., |s| s.0),
        mobile: data.platform.is_mobile(),
        locale: data.locale.as_deref().map_or(0, Locale::generation),
    };
    let mounted = roots.single().ok();
    let old = mounted.map(|(_, root)| &root.view);
    let layout_changed = old.is_none_or(|v| v.layout != layout);
    let open = data.modes.as_ref().is_some_and(|menu| menu.open);
    if let Ok(mut sheet) = sheets.single_mut() {
        let display = if open { Display::Flex } else { Display::None };
        if sheet.display != display {
            sheet.display = display;
        }
    }
    if !layout_changed && !data.changed() {
        return;
    }
    let (root, slots, last_mode) = if let Some((id, mounted)) = mounted {
        (id, mounted.slots, mounted.last_mode.clone())
    } else {
        let (id, slots) = HomeSlots::mount(&mut commands);
        let saved = crate::platform::settings_directory()
            .and_then(|dir| std::fs::read_to_string(dir.join("last-played-mode")).ok());
        (id, slots, saved)
    };
    let mobile = layout.mobile;
    let (
        phone,
        MenuCanvas {
            node,
            transform,
            size: reference,
            fit,
        },
    ) = home_canvas(mobile, layout.viewport, layout.scale);
    let view = data.view(layout, last_mode.as_deref(), fit);
    if old == Some(&view) {
        return;
    }
    let prior = old.filter(|_| !layout_changed);
    let side = home_control_size(48., mobile, fit);
    let base = if phone {
        (20. / fit).max(21.)
    } else {
        reference.y * 0.065
    };
    if layout_changed {
        commands
            .entity(root)
            .insert((node, transform, BackgroundColor(Color::NONE)));
        commands
            .entity(slots.entry)
            .insert((play_column(base), Name::new("HomePlayColumn")));
    }
    if prior.is_none_or(|v| v.offers_connection != view.offers_connection) {
        replace_section(&mut commands, slots.utility, |root| {
            root.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    right: Val::Px(HOME_INSET),
                    top: Val::Px(15.),
                    column_gap: Val::Px(3.),
                    align_items: AlignItems::Center,
                    ..default()
                },
                Name::new("HomeUtilityButtons"),
            ))
            .with_children(|buttons| {
                crate::contour_badge::spawn(buttons, data.connection.as_deref());
                buttons
                    .spawn((
                        Node {
                            max_width: Val::Px(154.),
                            margin: UiRect::right(Val::Px(6.)),
                            padding: UiRect::axes(Val::Px(12.), Val::Px(6.)),
                            border_radius: BorderRadius::MAX,
                            align_items: AlignItems::Center,
                            column_gap: Val::Px(6.),
                            ..default()
                        },
                        BackgroundColor(INK.with_alpha(0.87)),
                        StatusPill,
                        Name::new("HomeConnectionPill"),
                    ))
                    .with_children(|pill| paint_status(pill, &view.status));
                spawn_home_utilities(buttons, mobile, fit, view.offers_connection);
            });
        });
    } else if prior.is_some_and(|v| v.status != view.status)
        && let Ok(pill) = pills.single()
    {
        replace_section(&mut commands, pill, |p| paint_status(p, &view.status));
    }
    if prior.is_none_or(|v| v.identity != view.identity) {
        replace_section(&mut commands, slots.identity, |p| {
            spawn_home_identity(p, &view.identity, side)
        });
    }
    if old.is_none_or(|v| v.hero != view.hero || v.skin != view.skin) {
        preview.show_portrait(
            view.skin
                .as_deref()
                .unwrap_or(view.hero.default_avatar_slug()),
        );
    }
    if layout_changed {
        replace_section(&mut commands, slots.stage, |p| {
            spawn_showcase(p, preview.image.clone(), reference)
        });
    }
    if prior.is_none_or(|v| v.hero != view.hero || v.crowded != view.crowded) {
        replace_section(&mut commands, slots.caption, |p| {
            spawn_caption(p, view.hero, reference.x * 0.5, side, base, view.crowded)
        });
    }
    if prior.is_none_or(|v| v.entry != view.entry) {
        let reset = prior.is_none_or(|v| v.entry.can_resume != view.entry.can_resume);
        if reset {
            commands.entity(slots.entry).despawn_related::<Children>();
        } else if let Ok(play) = play_buttons.single() {
            // The command may now mean Resume or Download. Never repurpose
            // a button while a press on the previous action is in flight.
            commands.entity(play).despawn();
        }
        let picker = pickers.single().ok().filter(|_| !reset);
        commands
            .entity(slots.entry)
            .with_children(|column| spawn_match_entry(column, side, view.entry.clone(), picker));
    }
    if prior
        .is_none_or(|v| v.choices != view.choices || v.entry.can_resume != view.entry.can_resume)
    {
        replace_section(&mut commands, slots.modes, |p| {
            if !view.entry.can_resume {
                spawn_mode_sheet(p, &view.choices, mobile, phone, fit, reference, open);
            }
        });
    }
    if prior.is_none_or(|v| v.crowded != view.crowded) {
        replace_section(&mut commands, slots.links, |p| {
            spawn_home_links(p, fit, reference, view.crowded)
        });
    }
    if prior.is_none_or(|v| v.crowded != view.crowded || v.last_match != view.last_match) {
        replace_section(&mut commands, slots.brand, |p| {
            spawn_brand(p, view.crowded, view.last_match.as_deref())
        });
    }
    if prior.is_none_or(|v| v.banner != view.banner) {
        replace_section(&mut commands, slots.banner, |p| {
            if let Some(banner) = &view.banner {
                spawn_banner(p, banner, mobile, phone, fit);
            }
        });
    }
    commands.entity(root).insert(HomeRoot {
        view,
        slots,
        last_mode,
    });
}

fn paint_status(pill: &mut ChildSpawnerCommands, (text, signal, ink): &(String, Color, Color)) {
    pill.spawn(terrace::icon(Glyph::Signal, 15., *signal));
    pill.spawn((
        widgets::label(text.clone(), 12., *ink),
        Name::new("HomeConnectionStatus"),
    ));
}

fn spawn_mode_sheet(
    root: &mut ChildSpawnerCommands,
    choices: &ModeChoices,
    mobile: bool,
    phone: bool,
    fit: f32,
    reference: Vec2,
    open: bool,
) {
    let form = theme::Form::of(phone);
    let side = home_control_size(46., mobile, fit);
    root.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(-reference.x),
            top: Val::Px(-reference.y),
            width: Val::Px(reference.x * 3.),
            height: Val::Px(reference.y * 3.),
            display: if open { Display::Flex } else { Display::None },
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            ..default()
        },
        BackgroundColor(crate::ui::theme::BACKDROP.with_alpha(0.82)),
        ModalRoot(ModalId::GameMode),
        GlobalZIndex(ModalId::GameMode.layer()),
        ModeSheet,
        Name::new("HomeModeSheet"),
    ))
    .with_children(|veil| {
        veil.spawn((
            Node {
                width: Val::Px(if phone { 428. } else { 480. }),
                max_height: Val::Px(reference.y - 20.),
                padding: UiRect::all(Val::Px(10.)),
                border: UiRect::all(Val::Px(1.)),
                border_radius: BorderRadius::all(Val::Px(14.)),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(6.),
                ..default()
            },
            crate::ui::terrace::window_wash(),
            BorderColor::all(theme::EDGE),
        ))
        .with_children(|sheet| {
            sheet
                .spawn(Node {
                    height: Val::Px(side),
                    flex_shrink: 0.,
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::SpaceBetween,
                    ..default()
                })
                .with_children(|header| {
                    header.spawn(widgets::heading(tr("home.modes.title"), 22.));
                    let close = kit::controls::sized_icon_button(
                        header,
                        Icon::NavChevronLeft,
                        form,
                        ButtonKind::Secondary,
                        HomeAction::CloseModes,
                        "HomeModeClose",
                    );
                    header.commands().entity(close).insert((
                        kit::controls::icon_button_node(side, radius::PILL),
                        AccessibleLabel(tr("team.back").into()),
                    ));
                });
            if let Some(detail) = &choices.offline_detail {
                spawn_compatibility_detail(sheet, detail, false, true, mobile, fit);
            }
            if choices.available_locally {
                sheet.spawn(widgets::label(
                    tr("home.modes.local_hint"),
                    13.,
                    theme::IVORY,
                ));
            }
            sheet
                .spawn((
                    Node {
                        overflow: Overflow::scroll_y(),
                        min_height: Val::ZERO,
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(5.),
                        ..default()
                    },
                    crate::ui::ScrollArea::menu(36.),
                    ScrollPosition::default(),
                ))
                .with_children(|list| {
                    for (action, id) in [
                        (HomeAction::OfflinePractice, "HomeOfflinePractice"),
                        (HomeAction::Aram, "HomeAram"),
                        (HomeAction::Play, "HomeCasual"),
                        (HomeAction::BotPractice, "HomeBotPractice"),
                        (HomeAction::Ranked, "HomeRanked"),
                    ] {
                        if matches!(action, HomeAction::Ranked | HomeAction::BotPractice)
                            && !choices.public
                        {
                            continue;
                        }
                        let name = if action == HomeAction::Ranked {
                            choices.ranked.clone()
                        } else {
                            tr(mode_key(action)).to_owned()
                        };
                        let button = kit::spawn_button(
                            list,
                            Node {
                                width: Val::Percent(100.),
                                height: Val::Px(side),
                                flex_shrink: 0.,
                                align_items: AlignItems::Center,
                                justify_content: JustifyContent::Center,
                                column_gap: Val::Px(10.),
                                ..default()
                            },
                            name,
                            TextStyle::keep_case(TextRole::Button).sized(Metric::new(16., 14.)),
                            if action == choices.primary {
                                ButtonKind::Primary
                            } else {
                                ButtonKind::Secondary
                            },
                            (action == choices.primary).then_some(Icon::NavCheck),
                            action,
                            id.into(),
                            (),
                        );
                        let disabled = if local_mode(action) {
                            !choices.available_locally
                        } else {
                            !choices.online
                        };
                        if disabled {
                            list.commands().entity(button).insert(Pressable {
                                disabled: true,
                                ..default()
                            });
                        }
                    }
                });
        });
    });
}

fn spawn_banner(
    root: &mut ChildSpawnerCommands,
    banner: &Banner,
    mobile: bool,
    phone: bool,
    fit: f32,
) {
    match banner {
        Banner::Invite(id, from) => spawn_invite_banner(root, *id, from, phone, mobile, fit),
        Banner::Update(version) => spawn_update_banner(root, version, phone, mobile, fit),
        Banner::Protect => spawn_protect_banner(root, phone, mobile, fit),
        Banner::News(id, message) => announcements::banner(root, *id, message, phone, mobile, fit),
        Banner::UpdateRequired(..) | Banner::Admission(..) => {
            root.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(HOME_INSET),
                    top: Val::Px(84.),
                    width: Val::Px(300.),
                    flex_direction: FlexDirection::Column,
                    ..default()
                },
                Name::new("HomeAdmissionNotice"),
            ))
            .with_children(|notice| {
                if let Banner::UpdateRequired(latest, link) = banner {
                    spawn_update_required(notice, latest.as_deref(), *link, true, 1.);
                } else if let Banner::Admission(detail, retry) = banner {
                    spawn_compatibility_detail(notice, detail, *retry, true, mobile, fit);
                }
            });
        }
    }
}

fn spawn_showcase(root: &mut ChildSpawnerCommands, preview_image: Handle<Image>, reference: Vec2) {
    // Both poses share the same ground point. Only the camera has transparent foot padding.
    let stage_y = reference.y * 0.763;
    let poster_h = (reference.y * 0.73).min(reference.x * 0.425);
    let model_h = (poster_h * 1.23).min((stage_y + 14.) / super::preview::PREVIEW_GROUND_ANCHOR);
    let center = reference.x * 0.5;
    root.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(center - poster_h * 0.35),
            top: Val::Px(stage_y - 16.),
            width: Val::Px(poster_h * 0.7),
            height: Val::Px(30.),
            ..default()
        },
        Art::layer("shadow.png"),
        Pickable::IGNORE,
    ));
    root.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(center - poster_h * 0.5),
            top: Val::Px(stage_y - poster_h * 0.977),
            width: Val::Px(poster_h),
            height: Val::Px(poster_h),
            justify_content: JustifyContent::Center,
            ..default()
        },
        // Hit-test the stage, not the transparent margins of the square target.
        super::preview::InteractivePreview,
        Name::new("HomeShowcase"),
        Pickable::IGNORE,
    ))
    .with_children(|stage| {
        stage.spawn((
            ImageNode::new(preview_image),
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(poster_h * 0.977 - model_h * super::preview::PREVIEW_GROUND_ANCHOR),
                width: Val::Px(model_h),
                height: Val::Px(model_h),
                ..default()
            },
            Name::new("HomeShowcaseImage"),
            super::stage_art::StageModel,
            Pickable::IGNORE,
        ));
        super::stage_art::poster(stage);
    });
}

fn spawn_caption(
    root: &mut ChildSpawnerCommands,
    hero: shared::HeroClass,
    center: f32,
    side: f32,
    base: f32,
    crowded: bool,
) {
    let name = data::hero_name(hero);
    let long = name.chars().count() > 8;
    let plate = if crowded { 220. } else { 240. };
    root.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(center - plate * 0.5 + if crowded { 12. } else { 0. }),
            bottom: Val::Px(base),
            width: Val::Px(plate),
            height: Val::Px(side + 2.),
            column_gap: Val::Px(4.),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            ..default()
        },
        Art::layer("caption.png"),
        Name::new("HomeHeroPlate"),
    ))
    .with_children(|row| {
        row.spawn((
            terrace::button(
                Node {
                    width: Val::Px(plate - side - 6.),
                    height: Val::Px(side),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    column_gap: Val::Px(if long { 4. } else { 9. }),
                    ..default()
                },
                HomeAction::Favorite,
                "HomeFavorite",
            ),
            AccessibleLabel(tr("team.gallery.favorite").into()),
        ))
        .with_children(|b| {
            b.spawn(terrace::icon(Glyph::Star, 17., GOLD));
            b.spawn(title(name, if long { 15. } else { 20. }, PAPER));
            b.spawn(terrace::icon(Glyph::Next, 14., GOLD));
        });
        round_action(
            row,
            side,
            Glyph::Face,
            HomeAction::EditFace,
            "HomeEditFace",
            tr("team.gallery.face"),
        );
    });
}

#[derive(Clone, PartialEq)]
struct HomeEntry {
    primary: HomeAction,
    play_label: String,
    can_resume: bool,
    download: bool,
    party: bool,
    disabled: bool,
}

#[derive(Component)]
struct PlayButton;

fn play_column(base: f32) -> Node {
    Node {
        position_type: PositionType::Absolute,
        right: Val::Px(HOME_INSET),
        bottom: Val::Px(base),
        width: Val::Px(224.),
        flex_direction: FlexDirection::Column,
        row_gap: Val::Px(6.),
        ..default()
    }
}
fn spawn_match_entry(
    column: &mut ChildSpawnerCommands,
    side: f32,
    entry: HomeEntry,
    picker: Option<Entity>,
) {
    let HomeEntry {
        primary,
        play_label,
        can_resume,
        download,
        party,
        disabled,
    } = entry;
    if !can_resume {
        let mode = tr(mode_key(primary));
        let context = tr(if party {
            "home.play.party_lobby"
        } else {
            match primary {
                HomeAction::OfflinePractice => "home.modes.classic",
                HomeAction::Aram => "home.modes.bridge",
                _ => "home.modes.online",
            }
        });
        let label = AccessibleLabel(trf(
            "home.modes.label",
            &[("mode", &mode), ("context", &context)],
        ));
        if let Some(id) = picker {
            let mut p = column.commands();
            let mut picker = p.entity(id);
            picker.despawn_related::<Children>().insert(label);
            // Add the new caption to the existing focus target.
            picker.with_children(|b| paint_mode(b, mode, context));
        } else {
            column
                .spawn((
                    terrace::button(
                        Node {
                            width: Val::Percent(100.),
                            height: Val::Px(side.max(55.)),
                            padding: UiRect::horizontal(Val::Px(13.)),
                            align_items: AlignItems::Center,
                            column_gap: Val::Px(8.),
                            ..default()
                        },
                        HomeAction::Modes,
                        "HomeModePicker",
                    ),
                    ModePicker,
                    label,
                ))
                .with_children(|b| paint_mode(b, mode, context));
        }
    }
    let (action, label) = if can_resume {
        (HomeAction::Resume, tr("home.play.resume").to_owned())
    } else if download {
        (HomeAction::Update, tr("update.button.download").to_owned())
    } else {
        (primary, play_label)
    };
    let dark = Color::srgb(0.19, 0.128, 0.07);

    let play = column
        .spawn((
            terrace::button(
                Node {
                    width: Val::Percent(100.),
                    height: Val::Px(side.max(59.)),
                    padding: UiRect::horizontal(Val::Px(9.)),
                    column_gap: Val::Px(9.),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
                action,
                if download { "HomeUpdate" } else { "HomePlay" },
            ),
            PlayButton,
            Art::layer("play.png"),
            AccessibleLabel(label.clone()),
        ))
        .with_children(|b| {
            let len = label.chars().count();
            if len < 13 {
                b.spawn(terrace::icon(Glyph::Swords, 25., dark));
            }
            if len <= 7 {
                b.spawn(title(label, 24., dark));
            } else {
                b.spawn((
                    Text::new(label),
                    theme::styled_text(
                        TextStyle::keep_case(TextRole::Label).sized(Metric::new(15., 15.)),
                    ),
                    TextColor(dark),
                    TextLayout::justify(Justify::Center),
                ));
            }
        })
        .id();
    if disabled {
        column.commands().entity(play).insert(Pressable {
            disabled: true,
            ..default()
        });
    }
}

fn paint_mode(b: &mut ChildSpawnerCommands, mode: &'static str, context: &'static str) {
    terrace::layer(b, "mode.png");
    b.spawn(terrace::icon(Glyph::Arena, 25., GOLD));
    b.spawn(Node {
        flex_direction: FlexDirection::Column,
        min_width: Val::ZERO,
        flex_grow: 1.,
        row_gap: Val::Px(2.),
        ..default()
    })
    .with_children(|text| {
        let size = if mode.chars().count() > 17 { 12. } else { 15. };
        text.spawn((
            Text::new(mode),
            theme::styled_text(
                TextStyle::keep_case(TextRole::Label).sized(Metric::new(size, size)),
            ),
            TextColor(PAPER),
            Name::new("HomeModeName"),
        ));
        text.spawn((
            widgets::label(context, 12., Color::srgb(0.70, 0.92, 0.91)),
            Name::new("HomeModeScope"),
        ));
    });
    b.spawn(terrace::icon(Glyph::Up, 14., GOLD));
}

fn spawn_home_identity(root: &mut ChildSpawnerCommands, identity: &Identity, side: f32) {
    let side = side.max(54.);
    let name = identity.nickname.as_str();
    let level = identity.level;
    let slot = |left, width| Node {
        position_type: PositionType::Absolute,
        left: Val::Px(left),
        top: Val::Px(18.),
        width: Val::Px(width),
        height: Val::Px(side),
        align_items: AlignItems::Center,
        ..default()
    };
    root.spawn((
        terrace::button(
            Node {
                justify_content: JustifyContent::Center,
                ..slot(HOME_INSET, side)
            },
            HomeAction::Card,
            "HomeCustomizeCard",
        ),
        AccessibleLabel(tr("home.button.customize_card").into()),
    ))
    .with_children(|button| {
        let mut avatar = button.spawn((
            Node {
                width: Val::Px(51.),
                height: Val::Px(51.),
                border: UiRect::all(Val::Px(2.)),
                border_radius: BorderRadius::MAX,
                ..default()
            },
            BackgroundColor(INK),
            BorderColor::all(GOLD),
            Name::new("HomeIdentityPortrait"),
            Pickable::IGNORE,
        ));
        if let Some(image) = identity.portrait.clone() {
            avatar.insert(ImageNode::new(image));
        }
    });
    root.spawn((
        terrace::button(
            slot(HOME_INSET + side + 10., 220.),
            HomeAction::ViewRating,
            "HomeRatingProfile",
        ),
        AccessibleLabel(tr("home.profile").into()),
        Name::new("HomeIdentity"),
    ))
    .with_children(|chip| {
        chip.spawn((
            Node {
                flex_direction: FlexDirection::Column,
                min_width: Val::ZERO,
                flex_grow: 1.,
                row_gap: Val::Px(2.),
                ..default()
            },
            Name::new("HomeIdentityText"),
        ))
        .with_children(|text| {
            text.spawn((
                Text::new(name),
                Node {
                    width: Val::Percent(100.),
                    min_width: Val::ZERO,
                    overflow: Overflow::clip(),
                    ..default()
                },
                theme::styled_text(
                    TextStyle::keep_case(TextRole::Label).sized(Metric::new(18., 18.)),
                ),
                TextColor(PAPER),
                TextLayout::new(Justify::Left, bevy::text::LineBreak::NoWrap),
                Name::new("HomeNickname"),
                widgets::FittedLabel,
            ));
            text.spawn(Node {
                align_items: AlignItems::Center,
                column_gap: Val::Px(5.),
                ..default()
            })
            .with_children(|line| {
                line.spawn(widgets::label(
                    trf("combat.hotbar.level", &[("level", &level)]),
                    12.,
                    PAPER,
                ));
                line.spawn(terrace::icon(Glyph::Rank, 16., GOLD));
                line.spawn((
                    widgets::label(identity.rating.clone(), 12., Color::srgb(0.82, 0.94, 0.96)),
                    Name::new("HomeRating"),
                ));
            });
        });
    });
}

fn spawn_home_links(root: &mut ChildSpawnerCommands, fit: f32, size: Vec2, crowded: bool) {
    let gap = if crowded { 6. } else { 2. };
    let height = home_control_size(if crowded { 62. } else { 51. }, true, fit);
    let width = if crowded { 244. } else { 210. };
    let top = if crowded {
        size.y - 2. * height - gap - 24.
    } else {
        (size.y * 0.49 - 99.).max(94.)
    };
    root.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(HOME_INSET),
            top: Val::Px(top),
            width: Val::Px(width),
            flex_wrap: FlexWrap::Wrap,
            column_gap: Val::Px(gap),
            row_gap: Val::Px(gap),
            ..default()
        },
        Name::new("HomeNavigation"),
    ))
    .with_children(|nav| {
        for (label, icon, action, id, label_id) in [
            (
                tr("team.gallery.heroes"),
                Glyph::Heroes,
                HomeAction::Favorite,
                "HomeHeroes",
                "HomeHeroesLabel",
            ),
            (
                tr("home.button.appearance"),
                Glyph::Wardrobe,
                HomeAction::Collection,
                "HomeCollection",
                "HomeCollectionLabel",
            ),
            (
                tr("career.button.history"),
                Glyph::Book,
                HomeAction::History,
                "HomeHistory",
                "HomeHistoryLabel",
            ),
            (
                tr("home.button.party"),
                Glyph::Party,
                HomeAction::Party,
                "HomeParty",
                "HomePartyLabel",
            ),
        ] {
            let item_width = if crowded { (width - gap) * 0.5 } else { width };
            let mut link = nav.spawn((
                terrace::button(
                    Node {
                        width: Val::Px(item_width),
                        height: Val::Px(height),
                        flex_shrink: 0.,
                        flex_direction: if crowded {
                            FlexDirection::Column
                        } else {
                            FlexDirection::Row
                        },
                        align_items: AlignItems::Center,
                        justify_content: if crowded {
                            JustifyContent::Center
                        } else {
                            JustifyContent::FlexStart
                        },
                        padding: UiRect::horizontal(Val::Px(if crowded { 3. } else { 10. })),
                        column_gap: Val::Px(14.),
                        row_gap: Val::Px(3.),
                        ..default()
                    },
                    action,
                    id,
                ),
                AccessibleLabel(label.into()),
            ));
            link.insert(Art::layer(if crowded { "mode.png" } else { "nav.png" }));
            link.with_children(|row| {
                row.spawn(terrace::icon(icon, if crowded { 21. } else { 26. }, GOLD));
                let font = if crowded { 12.5 } else { 16. };
                row.spawn((
                    Text::new(label),
                    theme::styled_text(
                        TextStyle::keep_case(TextRole::Label).sized(Metric::new(font, font)),
                    ),
                    TextColor(PAPER),
                    TextShadow {
                        offset: Vec2::new(0., 1.),
                        color: INK,
                    },
                    TextLayout::new(
                        if crowded {
                            Justify::Center
                        } else {
                            Justify::Left
                        },
                        bevy::text::LineBreak::WordBoundary,
                    ),
                    Node {
                        max_width: Val::Px(if crowded {
                            item_width - 6.
                        } else {
                            width - 56.
                        }),
                        ..default()
                    },
                    Name::new(label_id),
                    Pickable::IGNORE,
                ));
            });
        }
    });
}

fn spawn_brand(root: &mut ChildSpawnerCommands, crowded: bool, last: Option<&str>) {
    if !crowded {
        root.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(HOME_INSET + 6.),
                bottom: Val::Px(25.),
                align_items: AlignItems::Center,
                column_gap: Val::Px(8.),
                ..default()
            },
            Name::new("HomeBrandTitle"),
        ))
        .with_children(|row| {
            if let Some(line) = last {
                row.spawn((
                    widgets::label(line, 12., PAPER),
                    Node {
                        max_width: Val::Px(240.),
                        ..default()
                    },
                    Name::new("HomeLastMatch"),
                ));
            } else {
                row.spawn(terrace::icon(Glyph::Gem, 17., GOLD));
                let wordmark = "O M O B A"; // i18n-allow
                row.spawn(title(wordmark, 14., GOLD));
            }
        });
    }
    root.spawn((
        widgets::label(crate::build_info::label(), 10., PAPER.with_alpha(0.65)),
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(HOME_INSET + 6.),
            bottom: Val::Px(6.),
            ..default()
        },
        BuildLabel,
        Name::new("HomeBuildInfo"),
        Pickable::IGNORE,
    ));
}

fn remember_mode(
    session: Res<ClientSession>,
    flow: Option<Res<crate::match_service::MatchServiceClient>>,
) {
    use shared::match_service::MatchPreference;
    if crate::sandbox::requested() || !session.join_confirmed() {
        return;
    }
    let mode = if session.is_aram() {
        "aram"
    } else if session.is_offline() {
        "practice"
    } else {
        match flow
            .as_ref()
            .and_then(|f| f.allocation.as_ref())
            .map(|a| a.preference)
        {
            Some(MatchPreference::Ranked) => "ranked",
            Some(MatchPreference::BotPractice) => "bots",
            _ => "online",
        }
    };
    if let Some(dir) = crate::platform::settings_directory()
        && crate::persistence::write_atomically(&dir.join("last-played-mode"), mode.as_bytes())
            .is_err()
    {
        warn!("Could not remember the last played mode");
    }
}

fn suggested_mode(
    last: Option<&str>,
    newcomer: bool,
    local: bool,
    queues: bool,
    ranked: bool,
) -> HomeAction {
    match last {
        Some("aram") if local => HomeAction::Aram,
        Some("practice") if local => HomeAction::OfflinePractice,
        Some("ranked") if queues && ranked => HomeAction::Ranked,
        Some("bots") if queues => HomeAction::BotPractice,
        None if newcomer && local => HomeAction::OfflinePractice,
        _ => HomeAction::Play,
    }
}

/// The queue a Home play button searches (LR-08).
fn queue_of(action: HomeAction) -> shared::match_service::MatchPreference {
    use shared::match_service::MatchPreference;
    match action {
        HomeAction::Ranked => MatchPreference::Ranked,
        HomeAction::BotPractice => MatchPreference::BotPractice,
        _ => MatchPreference::Casual,
    }
}

/// Recheck on activation so a late profile or season update cannot launch a locked queue.
pub(super) fn explain_ranked_lock(
    career: &mut CareerClient,
    notices: Option<&mut Messages<ToastRequest>>,
) -> bool {
    use shared::career::{RANKED_REQUIRED_PUBLIC_MATCHES, error_code};
    let view = &mut career.view;
    let (code, text) = if view.ranked_season_open == Some(false) {
        (
            Some(error_code::RANKED_SEASON_ENDED),
            tr("queue.failed.ranked_season_ended").to_owned(),
        )
    } else if view.match_service.is_some() {
        match &view.profile {
            Some(profile) if profile.ranked_unlocked() => return false,
            Some(profile) => (
                Some(error_code::RANKED_LOCKED),
                trf(
                    "home.ranked.explain",
                    &[
                        ("played", &profile.completed_public_matches),
                        ("total", &RANKED_REQUIRED_PUBLIC_MATCHES),
                    ],
                ),
            ),
            None => (None, tr("home.ranked.wait").to_owned()),
        }
    } else {
        return false;
    };
    if let Some(code) = code {
        view.error = Some(code.into());
        view.error_code = Some(code.into());
    }
    if let Some(notices) = notices {
        notices.write(ToastRequest {
            kind: ToastKind::Info,
            text,
        });
    }
    true
}

fn home_actions(
    mut next: ResMut<NextState<AppScreen>>,
    mut career: ResMut<CareerClient>,
    card: Res<ProfileCard>,
    mut selection: ResMut<crate::team::TeamSelection>,
    mut requests: MessageWriter<NetworkCommand>,
    mut session_ui: MessageWriter<crate::net::SessionUiCommand>,
    session: Res<ClientSession>,
    mut matchmaking: ResMut<crate::match_service::MatchServiceClient>,
    mut activated: MessageReader<Activated<HomeAction>>,
    party: Option<Res<crate::party::PartyClient>>,
    mut pause: Option<ResMut<crate::pause_menu::PauseMenuState>>,
    mut help: Option<ResMut<crate::help_overlay::HelpOverlayVisible>>,
    mut server_entry: Option<ResMut<crate::mobile_ui::ServerEntry>>,
    connection: Option<Res<crate::connection_profile::ActiveConnection>>,
    mut update: Option<ResMut<crate::update::ClientUpdate>>,
    (mut prompt, mut gallery, mut filter, mut notices, mut news, mut menu): (
        Option<ResMut<crate::career::protection::ProtectPrompt>>,
        Option<ResMut<crate::team::FavoritePicker>>,
        Option<ResMut<super::collection::CollectionFilter>>,
        Option<ResMut<Messages<ToastRequest>>>,
        Option<ResMut<News>>,
        Option<ResMut<ModeMenu>>,
    ),
) {
    let in_party = party.as_ref().is_some_and(|p| p.in_party());
    let leads = party.as_ref().is_some_and(|p| p.view.is_leader());
    for Activated { action, .. } in activated.read() {
        if matches!(
            action,
            HomeAction::Play | HomeAction::Ranked | HomeAction::BotPractice
        ) && (session.compatibility_issue.is_some()
            || session.directory_notice.is_some()
            || update
                .as_ref()
                .and_then(|u| u.offer(&session))
                .is_some_and(|offer| matches!(offer, crate::update::UpdateOffer::Required { .. })))
        {
            // A stale activation cannot bypass a newly required update. Resume
            // keeps its owning-worker compatibility checks; offline stays usable.
            continue;
        }
        if *action == HomeAction::Ranked && explain_ranked_lock(&mut career, notices.as_deref_mut())
        {
            continue;
        }
        if let Some(menu) = menu.as_deref_mut() {
            match action {
                HomeAction::Modes => {
                    menu.open = true;
                    return;
                }
                HomeAction::CloseModes => {
                    menu.open = false;
                    return;
                }
                _ if menu.open => {
                    if !matches!(
                        action,
                        HomeAction::Play
                            | HomeAction::OfflinePractice
                            | HomeAction::Aram
                            | HomeAction::BotPractice
                            | HomeAction::Ranked
                    ) {
                        continue;
                    }
                    if local_mode(*action) && (in_party || session.has_committed_join()) {
                        continue;
                    }
                    menu.open = false;
                    menu.selected = Some(*action);
                    // A mandatory update keeps its own CTA. The local options
                    // still enter the hero picker without contacting the lobby.
                    if !(local_mode(*action)
                        && update
                            .as_ref()
                            .and_then(|u| u.offer(&session))
                            .is_some_and(|offer| {
                                matches!(offer, crate::update::UpdateOffer::Required { .. })
                            }))
                    {
                        return;
                    }
                }
                _ => {}
            }
        }
        match action {
            HomeAction::Modes | HomeAction::CloseModes => {}
            HomeAction::Retry => {
                session_ui.write(crate::net::SessionUiCommand::Retry);
            }
            HomeAction::Resume => {
                session_ui.write(crate::net::SessionUiCommand::ResumeMatch);
                next.set(AppScreen::Searching);
            }
            HomeAction::Play | HomeAction::Ranked | HomeAction::BotPractice if in_party => {
                // A party plays together: the leader launches it, a member
                // waits for the leader in the lobby.
                if leads {
                    requests.write(NetworkCommand::Party(shared::party::PartyCommand::Launch {
                        preference: queue_of(*action),
                    }));
                } else {
                    next.set(AppScreen::Lobby);
                }
            }
            HomeAction::Party => next.set(AppScreen::Lobby),
            HomeAction::AcceptInvite(party_id) => {
                requests.write(NetworkCommand::Party(shared::party::PartyCommand::Accept {
                    party_id: *party_id,
                }));
                next.set(AppScreen::Lobby);
            }
            HomeAction::DeclineInvite(party_id) => {
                requests.write(NetworkCommand::Party(
                    shared::party::PartyCommand::Decline {
                        party_id: *party_id,
                    },
                ));
            }
            HomeAction::OfflinePractice | HomeAction::Aram => {
                if session.has_committed_join() {
                    continue;
                }
                selection.pick_class(card.main_class);
                session_ui.write(if *action == HomeAction::Aram {
                    crate::net::SessionUiCommand::StartAram
                } else {
                    crate::net::SessionUiCommand::StartOffline
                });
                next.set(AppScreen::HeroSelect);
            }
            HomeAction::Play | HomeAction::Ranked | HomeAction::BotPractice => {
                // Backing out of the practice picker restores the saved server first.
                if session.is_offline() {
                    session_ui.write(crate::net::SessionUiCommand::LeaveMatch);
                }

                matchmaking.preference = queue_of(*action);
                if career.view.match_service.is_some() && !session.is_offline() {
                    requests.write(selection.queue_from_card(&card));
                    next.set(AppScreen::Searching);
                } else {
                    selection.pick_class(card.main_class);
                    next.set(AppScreen::HeroSelect);
                }
            }
            HomeAction::Favorite if !session.has_committed_join() => {
                if let Some(gallery) = gallery.as_mut() {
                    gallery.0 = Some(card.main_class);
                    next.set(AppScreen::HeroSelect);
                }
            }
            HomeAction::Favorite => {}
            HomeAction::EditFace => {
                if let Some(filter) = filter.as_mut() {
                    **filter = super::collection::CollectionFilter::Face;
                }
                next.set(AppScreen::Collection);
            }
            HomeAction::Card => next.set(AppScreen::Card),
            HomeAction::Collection => next.set(AppScreen::Collection),
            HomeAction::History => crate::career::open_history_modal(&mut career, &mut requests),
            HomeAction::ViewRating => career.open_rating_profile(),
            HomeAction::Profile => career.open_profile_modal(),
            HomeAction::Help => {
                if let Some(help) = help.as_deref_mut() {
                    help.0 = true;
                }
            }
            HomeAction::Settings => {
                if let Some(pause) = pause.as_deref_mut() {
                    pause.open = true;
                    pause.in_settings = true;
                }
            }
            HomeAction::Server => {
                if let Some(entry) = server_entry.as_deref_mut() {
                    crate::mobile_ui::open_connection_panel(entry, &session, connection.as_deref());
                }
            }
            HomeAction::Update => {
                if let Some(update) = update.as_deref_mut() {
                    update.open_link(&session);
                }
            }
            HomeAction::DismissNews(id) => {
                if let Some(news) = news.as_deref_mut() {
                    news.dismiss(*id);
                }
            }
            HomeAction::DismissUpdate => {
                if let Some(update) = update.as_deref_mut() {
                    update.dismiss();
                }
            }
            HomeAction::Protect => career.open_protect_modal(),
            HomeAction::DeclineProtect => {
                if let (Some(prompt), Some(profile)) =
                    (prompt.as_deref_mut(), career.view.profile.as_ref())
                {
                    prompt.decline(profile);
                }
            }
        }
    }
}

/// A bounded invitation in the left column. On phones it replaces the recent
/// match chip, leaving both the top utility row and the hero stage clear.
fn spawn_invite_banner(
    parent: &mut ChildSpawnerCommands,
    party_id: u64,
    from: &str,
    phone: bool,
    mobile: bool,
    fit: f32,
) {
    spawn_choice_banner(
        parent,
        trf("home.invite", &[("name", &from)]),
        [
            (
                tr("home.button.accept"),
                HomeAction::AcceptInvite(party_id),
                "HomeAcceptInvite",
            ),
            (
                tr("home.button.decline"),
                HomeAction::DeclineInvite(party_id),
                "HomeDeclineInvite",
            ),
        ],
        ("HomePartyInvite", "HomePartyInviteLabel"),
        phone,
        mobile,
        fit,
    );
}

/// "Update available" (LR-14) in the invite's slot, when no invite is shown.
fn spawn_update_banner(
    parent: &mut ChildSpawnerCommands,
    version: &str,
    phone: bool,
    mobile: bool,
    fit: f32,
) {
    spawn_choice_banner(
        parent,
        trf("update.available", &[("version", &version)]),
        [
            (tr("update.button.get"), HomeAction::Update, "HomeUpdateGet"),
            (
                tr("update.button.later"),
                HomeAction::DismissUpdate,
                "HomeUpdateLater",
            ),
        ],
        ("HomeUpdateBanner", "HomeUpdateBannerLabel"),
        phone,
        mobile,
        fit,
    );
}

/// "Protect your progress" (LR-18) in the invite's slot, when no invite or
/// update offer is shown. The copy names the region's ways to protect it.
fn spawn_protect_banner(parent: &mut ChildSpawnerCommands, phone: bool, mobile: bool, fit: f32) {
    spawn_choice_banner(
        parent,
        tr(if crate::career::protection::vk_offered() {
            "protect.prompt.vk"
        } else {
            "protect.prompt.codes"
        })
        .to_owned(),
        [
            (
                tr("protect.prompt.protect"),
                HomeAction::Protect,
                "HomeProtect",
            ),
            (
                tr("protect.prompt.later"),
                HomeAction::DeclineProtect,
                "HomeProtectLater",
            ),
        ],
        ("HomeProtectBanner", "HomeProtectBannerLabel"),
        phone,
        mobile,
        fit,
    );
}

fn spawn_compatibility_detail(
    parent: &mut ChildSpawnerCommands,
    detail: &str,
    retry: bool,
    phone: bool,
    mobile: bool,
    fit: f32,
) {
    parent.spawn((
        widgets::label(
            detail.to_owned(),
            if phone { 12.0 } else { 13.0 },
            color::TEXT_DANGER,
        ),
        Node {
            width: Val::Percent(100.0),
            padding: UiRect::all(Val::Px(if phone { 8.0 } else { 4.0 })),
            ..default()
        },
        BackgroundColor(theme::perceptual(color::SURFACE_GLASS_STRONG)),
        Name::new("HomeCompatibilityDetail"),
    ));
    if retry {
        kit::spawn_button(
            parent,
            Node {
                width: Val::Percent(100.0),
                height: Val::Px(home_control_size(
                    if phone { 44.0 } else { 36.0 },
                    mobile,
                    fit,
                )),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            tr("net.retry"),
            TextStyle::keep_case(TextRole::Label),
            ButtonKind::Secondary,
            None,
            HomeAction::Retry,
            "HomeDirectoryRetry".into(),
            (),
        );
    }
}

/// "Update required" under the update button: what happened and, when there
/// is no download link, where the update comes from (the App Store or
/// TestFlight on iPhone, otherwise the official site).
fn spawn_update_required(
    column: &mut ChildSpawnerCommands,
    latest: Option<&str>,
    link: bool,
    phone: bool,
    unit: f32,
) {
    let version = env!("CARGO_PKG_VERSION");
    let mut body = trf(crate::update::required_body(link), &[("version", &version)]);
    if let Some(latest) = latest {
        body.push('\n');
        body.push_str(&trf("update.required.latest", &[("version", &latest)]));
    }
    column
        .spawn((
            Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(space::S4 * unit),
                padding: UiRect::all(Val::Px(if phone { 4.0 } else { 8.0 } * unit)),
                border: UiRect::all(Val::Px(border::HAIRLINE)),
                border_radius: BorderRadius::all(Val::Px(radius::MD)),
                ..default()
            },
            BackgroundColor(theme::PANEL),
            BorderColor::all(color::TEXT_DANGER),
            Name::new("HomeUpdateRequired"),
        ))
        .with_children(|panel| {
            panel.spawn((
                widgets::label(
                    tr("update.required.title"),
                    if phone { 12.0 * unit } else { 16.0 },
                    color::TEXT_DANGER,
                ),
                Name::new("HomeUpdateRequiredTitle"),
            ));
            panel.spawn((
                widgets::label(body, if phone { 10.0 * unit } else { 13.0 }, theme::IVORY),
                Node {
                    width: Val::Percent(100.0),
                    ..default()
                },
                Name::new("HomeUpdateRequiredBody"),
            ));
        });
}

/// A bounded two-choice banner in the left column (the party invite, the
/// update offer). On phones it replaces the recent match chip, leaving both
/// the top utility row and the hero stage clear.
fn spawn_choice_banner(
    parent: &mut ChildSpawnerCommands,
    text: String,
    choices: [(&str, HomeAction, &'static str); 2],
    (name, label_name): (&'static str, &'static str),
    phone: bool,
    mobile: bool,
    fit: f32,
) {
    let button_height = home_control_size(44.0, mobile, fit);
    parent
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(84.0),
                left: Val::Px(HOME_INSET),
                width: Val::Px(if phone { 230.0 } else { 300.0 }),
                height: Val::Px(66.0 + button_height),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(space::S8),
                padding: UiRect::all(Val::Px(space::S8)),
                border: UiRect::all(Val::Px(border::HAIRLINE)),
                border_radius: BorderRadius::all(Val::Px(radius::MD)),
                ..default()
            },
            BackgroundColor(theme::TILE_SELECTED),
            BorderColor::all(theme::GOLD),
            Name::new(name),
        ))
        .with_children(|banner| {
            banner.spawn((
                Text::new(text),
                theme::role_text(TextRole::Caption),
                TextLayout::new(Justify::Left, LineBreak::WordOrCharacter),
                Node {
                    width: Val::Percent(100.0),
                    height: Val::Px(40.0),
                    flex_shrink: 0.0,
                    overflow: Overflow::clip(),
                    ..default()
                },
                Name::new(label_name),
            ));
            banner
                .spawn(Node {
                    width: Val::Percent(100.0),
                    height: Val::Px(button_height),
                    flex_shrink: 0.0,
                    column_gap: Val::Px(space::S8),
                    ..default()
                })
                .with_children(|actions| {
                    for (label, action, id) in choices {
                        kit::spawn_button(
                            actions,
                            Node {
                                flex_grow: 1.0,
                                flex_basis: Val::Px(0.0),
                                min_width: Val::Px(0.0),
                                height: Val::Px(button_height),
                                justify_content: JustifyContent::Center,
                                align_items: AlignItems::Center,
                                padding: UiRect::horizontal(Val::Px(space::S4)),
                                ..default()
                            },
                            label,
                            TextStyle::keep_case(TextRole::Label).sized(Metric::new(13.0, 13.0)),
                            ButtonKind::Secondary,
                            None,
                            action,
                            id.into(),
                            (),
                        );
                    }
                });
        });
}

#[cfg(test)]
mod phone_notices;

#[cfg(test)]
mod tests {
    #[test]
    fn mode_emphasis_respects_admission_and_availability() {
        use super::{HomeAction::*, suggested_mode};
        assert_eq!(
            suggested_mode(None, true, true, true, false),
            OfflinePractice
        );
        assert_eq!(suggested_mode(Some("aram"), false, true, true, false), Aram);
        assert_eq!(
            suggested_mode(Some("practice"), false, false, true, false),
            Play
        );
        assert_eq!(
            suggested_mode(Some("ranked"), false, true, true, false),
            Play
        );
        assert_eq!(
            suggested_mode(Some("ranked"), false, true, true, true),
            Ranked
        );
        assert_eq!(
            suggested_mode(Some("bots"), false, true, true, false),
            BotPractice
        );
        assert_eq!(
            suggested_mode(Some("online"), true, true, false, false),
            Play
        );
    }

    use super::*;

    fn sample_identity() -> Identity {
        Identity {
            nickname: "Player".into(),
            level: 1,
            rating: rating_line(None),
            portrait: None,
        }
    }

    #[test]
    fn compact_home_photo_and_rating_are_separate_touch_targets() {
        use crate::ui::test_id::harness;
        let mut app = harness::kit_app();
        app.add_ui_action::<HomeAction>();
        harness::spawn_ui(app.world_mut(), |root| {
            spawn_home_identity(root, &sample_identity(), 48.);
        });
        app.update();
        let mut right = 0.0;
        for (id, action) in [
            ("HomeCustomizeCard", HomeAction::Card),
            ("HomeRatingProfile", HomeAction::ViewRating),
        ] {
            let entity = harness::press(app.world_mut(), id);
            let node = app.world().get::<Node>(entity).unwrap();
            let (Val::Px(left), Val::Px(width), Val::Px(height)) =
                (node.left, node.width, node.height)
            else {
                panic!("expected compact Home coordinates")
            };
            assert!(left >= right && width >= 44.0 && height >= 44.0);
            right = left + width;
            app.update();
            assert_eq!(
                harness::drain_actions::<HomeAction>(app.world_mut()),
                [action]
            );
        }
    }

    #[test]
    fn tablet_home_controls_retain_touch_size_and_invites_stay_between_header_and_profile() {
        use crate::ui::test_id::harness;
        for viewport in [
            Vec2::new(1024.0, 768.0),
            Vec2::new(1180.0, 820.0),
            Vec2::new(1366.0, 1024.0),
        ] {
            let fit = home_canvas(true, viewport, 1.).1.fit;
            let mut app = harness::kit_app();
            harness::spawn_ui(app.world_mut(), |root| {
                spawn_home_utilities(root, true, fit, true);
                spawn_home_identity(root, &sample_identity(), 54.);
                spawn_invite_banner(root, 1, "AReallyLongInviterName1234", false, true, fit);
            });
            for id in [
                "PhoneHelpButton",
                "PhoneMenuButton",
                "PhoneServerButton",
                "HomeAccount",
                "HomeCustomizeCard",
                "HomeAcceptInvite",
                "HomeDeclineInvite",
            ] {
                let entity = harness::find(app.world_mut(), id).unwrap();
                let node = app.world().get::<Node>(entity).unwrap();
                let Val::Px(height) = node.height else {
                    panic!("{id} has no explicit hit height")
                };
                assert!(
                    height * fit >= 43.99,
                    "{id} shrinks below44px on {viewport:?}"
                );
                if let Val::Px(width) = node.width {
                    assert!(width * fit >= 43.99, "{id} shrinks below44px wide");
                }
            }
            let (_, invite) = app
                .world_mut()
                .query::<(&Name, &Node)>()
                .iter(app.world())
                .find(|(name, _)| name.as_str() == "HomePartyInvite")
                .unwrap();
            let (Val::Px(top), Val::Px(height)) = (invite.top, invite.height) else {
                panic!()
            };
            assert!(top >= 72.0);
            assert!(top + height < 248.0, "invite must not cover the profile");
        }
    }

    #[test]
    fn phone_long_name_invite_stays_in_its_left_slot_and_wraps() {
        use crate::ui::test_id::harness;
        let mut app = harness::kit_app();
        let inviter = "AReallyLongInviterName1234";
        harness::spawn_ui(app.world_mut(), |root| {
            spawn_invite_banner(root, 1, inviter, true, true, 1.0);
        });
        let (_, invite) = app
            .world_mut()
            .query::<(&Name, &Node)>()
            .iter(app.world())
            .find(|(name, _)| name.as_str() == "HomePartyInvite")
            .unwrap();
        let (Val::Px(left), Val::Px(top), Val::Px(width)) = (invite.left, invite.top, invite.width)
        else {
            panic!()
        };
        assert!(
            left >= HOME_INSET && left + width < 300.0,
            "invite must stay left of the hero"
        );
        assert!(top >= 64.0, "invite must stay below identity and utilities");
        let (_, label, layout, node) = app
            .world_mut()
            .query::<(&Name, &Text, &TextLayout, &Node)>()
            .iter(app.world())
            .find(|(name, _, _, _)| name.as_str() == "HomePartyInviteLabel")
            .unwrap();
        assert!(label.0.contains(inviter));
        assert_eq!(layout.linebreak, LineBreak::WordOrCharacter);
        assert_eq!(node.width, Val::Percent(100.0));
        assert_eq!(node.overflow, Overflow::clip());
    }

    #[test]
    fn tablet_uses_the_spacious_canvas_centered_in_its_viewport() {
        for viewport in [
            Vec2::new(1024.0, 768.0),
            Vec2::new(1180.0, 820.0),
            Vec2::new(1366.0, 1024.0),
        ] {
            let (
                phone,
                MenuCanvas {
                    node, transform, ..
                },
            ) = home_canvas(true, viewport, 1.0);
            assert!(!phone, "tablet must not use the fixed phone composition");
            let (Val::Px(left), Val::Px(top)) = (node.left, node.top) else {
                panic!()
            };
            let (Val::Px(w), Val::Px(h)) = (node.width, node.height) else {
                panic!()
            };
            let center = Vec2::new(left, top) + Vec2::new(w, h) * 0.5;
            assert!(center.abs_diff_eq(viewport * 0.5, 0.01));
            assert!((Vec2::new(w, h) * transform.scale).abs_diff_eq(viewport, 0.01));
            assert!(h > 390.);
        }
        assert!(home_canvas(true, Vec2::new(844.0, 390.0), 1.0).0);
    }

    #[test]
    fn home_build_label_returns_only_after_the_last_modal_closes() {
        use crate::ui::ModalStack;
        let mut app = App::new();
        app.insert_resource(crate::ui::UiPlatform(crate::platform::UiProfile::Mobile))
            .init_resource::<ModalStack>()
            .init_resource::<UiScale>()
            .add_systems(Update, layout_home_chrome);
        let mut window = Window::default();
        window.resolution.set(791., 360.);
        app.world_mut().spawn((window, bevy::window::PrimaryWindow));
        let label = app.world_mut().spawn((Node::default(), BuildLabel)).id();
        for (id, open, shown) in [
            (ModalId::Career, false, true),
            (ModalId::Career, true, false),
            (ModalId::Help, true, false),
            (ModalId::Help, false, false),
            (ModalId::Career, false, true),
        ] {
            app.world_mut().resource_mut::<ModalStack>().set(id, open);
            app.update();
            assert_eq!(
                app.world().get::<Node>(label).unwrap().display != Display::None,
                shown
            );
        }
    }

    #[test]
    fn adaptive_canvas_covers_its_safe_columns_at_every_scale() {
        for viewport in [
            Vec2::new(791., 360.),
            Vec2::new(1024., 768.),
            Vec2::new(1280., 720.),
            Vec2::new(2560., 1080.),
        ] {
            for scale in [0.8, 1., 1.5] {
                let (
                    _,
                    MenuCanvas {
                        node: canvas,
                        transform,
                        ..
                    },
                ) = home_canvas(true, viewport, scale);
                let (Val::Px(w), Val::Px(h)) = (canvas.width, canvas.height) else {
                    panic!()
                };
                let covered = Vec2::new(w, h) * transform.scale * scale;
                assert!((covered.y - viewport.y).abs() < 0.01);
                assert!(covered.x <= viewport.x + 0.01);
                assert!(w >= 843.9 && h >= 389.9);
            }
        }
    }

    #[test]
    fn connection_line_reports_every_session_state() {
        for state in [
            ClientConnectionState::Connected,
            ClientConnectionState::Connecting,
            ClientConnectionState::WaitingForServer,
            ClientConnectionState::Disconnected,
        ] {
            let mut session = ClientSession::default();
            session.set_state_for_test(state);
            let (line, _) = connection_line(&session);
            assert!(!line.is_empty(), "{state:?} must have a status line");
        }
        // LR-09: a "server full" answer while not connected says so.
        let mut session = ClientSession::default();
        session.set_state_for_test(ClientConnectionState::WaitingForServer);
        session.set_server_full_for_test();
        assert_eq!(connection_line(&session).0, "The server is full. Retrying…");
        session.set_state_for_test(ClientConnectionState::Connected);
        assert_ne!(connection_line(&session).0, "The server is full. Retrying…");
    }

    /// The title row holds the brand and, only in a contour build, its badge.
    #[test]
    fn only_a_contour_build_marks_the_home_title() {
        use crate::ui::test_id::harness;
        let mut app = harness::kit_app();
        app.add_plugins(bevy::state::app::StatesPlugin)
            .init_state::<AppScreen>()
            .init_resource::<Assets<Image>>()
            .init_resource::<super::super::preview::AvatarPreview>()
            .init_resource::<CareerClient>()
            .init_resource::<ClientSession>()
            .init_resource::<ProfileCard>()
            .init_resource::<crate::team::TeamSelection>()
            .init_resource::<AvatarThumbnails>()
            .init_resource::<FacePicture>()
            .init_resource::<crate::party::PartyClient>()
            .insert_resource(crate::ui::UiPlatform(crate::platform::UiProfile::Desktop))
            .add_systems(Startup, sync_home);
        app.update();
        let names: Vec<String> = app
            .world_mut()
            .query::<&Name>()
            .iter(app.world())
            .map(|name| name.as_str().to_owned())
            .collect();
        assert!(names.iter().any(|name| name == "HomeBrandTitle"));
        assert_eq!(
            names.iter().any(|name| name == "ContourBadge"),
            crate::session_config::BUILD_CONTOUR.is_some()
        );
    }

    /// Production Home has no server button anywhere; a contour build's Home
    /// opens the connection panel and names its running profile beside DEV.
    #[test]
    fn player_builds_hide_server_configuration_and_keep_the_dev_badge() {
        use crate::connection_profile::ActiveConnection;
        use crate::ui::test_id::harness;
        for (contour, profile) in [
            (None, crate::platform::UiProfile::Desktop),
            (None, crate::platform::UiProfile::Mobile),
            (Some("dev"), crate::platform::UiProfile::Desktop),
            (Some("dev"), crate::platform::UiProfile::Mobile),
        ] {
            let mut app = harness::kit_app();
            app.add_plugins(bevy::state::app::StatesPlugin)
                .init_state::<AppScreen>()
                .init_resource::<Assets<Image>>()
                .init_resource::<super::super::preview::AvatarPreview>()
                .init_resource::<CareerClient>()
                .init_resource::<ClientSession>()
                .init_resource::<ProfileCard>()
                .init_resource::<crate::team::TeamSelection>()
                .init_resource::<AvatarThumbnails>()
                .init_resource::<FacePicture>()
                .init_resource::<crate::party::PartyClient>()
                .insert_resource(ActiveConnection::for_contour(contour, None))
                .insert_resource(crate::ui::UiPlatform(profile))
                .add_systems(Startup, sync_home);
            app.update();
            let names: Vec<String> = app
                .world_mut()
                .query::<crate::ui::test_id::NodeKey>()
                .iter(app.world())
                .map(|key| key.as_str().to_owned())
                .collect();
            let has = |id: &str| names.iter().any(|name| name == id);
            let dev = contour.is_some();
            assert!(
                !(has("HomeServer") || has("PhoneServerButton")),
                "{contour:?}"
            );
            assert_eq!(has("ContourBadge"), dev);
            assert_eq!(has("ConnectionProfileBadge"), dev);
            assert!(has("HomeHelp") || has("PhoneHelpButton"));
        }
    }

    #[test]
    fn legacy_server_action_cannot_open_configuration_in_any_player_build() {
        use crate::connection_profile::ActiveConnection;
        use crate::ui::test_id::harness;
        for contour in [None, Some("dev")] {
            let mut app = harness::kit_app();
            app.add_plugins(bevy::state::app::StatesPlugin)
                .init_state::<AppScreen>()
                .init_resource::<CareerClient>()
                .init_resource::<ClientSession>()
                .init_resource::<crate::match_service::MatchServiceClient>()
                .init_resource::<crate::mobile_ui::ServerEntry>()
                .init_resource::<ProfileCard>()
                .init_resource::<crate::team::TeamSelection>()
                .insert_resource(ActiveConnection::for_contour(contour, None))
                .add_message::<NetworkCommand>()
                .add_message::<crate::net::SessionUiCommand>()
                .add_ui_action::<HomeAction>()
                .add_systems(Update, home_actions.after(UiSet::Dispatch));
            app.world_mut().write_message(Activated {
                action: HomeAction::Server,
                source: Entity::PLACEHOLDER,
            });
            app.update();
            assert!(!app.world().resource::<crate::mobile_ui::ServerEntry>().open);
            assert!(
                app.world()
                    .resource::<Messages<crate::net::SessionUiCommand>>()
                    .is_empty()
            );
        }
    }

    /// The home screen is a render-key screen: a language change rebuilds it
    /// in the new language (buttons, headings and the status line).
    #[test]
    fn connected_home_offers_separate_server_and_socket_free_practice() {
        use crate::ui::test_id::harness;
        let mut app = harness::kit_app();
        app.add_plugins(bevy::state::app::StatesPlugin)
            .init_state::<AppScreen>()
            .init_resource::<Assets<Image>>()
            .init_resource::<super::super::preview::AvatarPreview>()
            .init_resource::<CareerClient>()
            .init_resource::<ClientSession>()
            .init_resource::<ProfileCard>()
            .init_resource::<crate::team::TeamSelection>()
            .init_resource::<AvatarThumbnails>()
            .init_resource::<FacePicture>()
            .init_resource::<crate::party::PartyClient>()
            .init_resource::<crate::match_service::MatchServiceClient>()
            .insert_resource(crate::ui::UiPlatform(crate::platform::UiProfile::Desktop))
            .add_message::<NetworkCommand>()
            .add_message::<crate::net::SessionUiCommand>()
            .add_ui_action::<HomeAction>()
            .add_systems(Startup, sync_home)
            .add_systems(Update, home_actions.after(UiSet::Dispatch));
        app.world_mut()
            .resource_mut::<CareerClient>()
            .view
            .match_service = Some(shared::match_service::MatchServiceView::Idle);
        app.world_mut()
            .resource_mut::<ClientSession>()
            .set_state_for_test(ClientConnectionState::Connected);
        let mut card = app.world_mut().resource_mut::<ProfileCard>();
        card.main_class = shared::HeroClass::Mage;
        card.showcase_avatar = Some("agnes".into());
        app.update();
        assert_eq!(
            app.world()
                .resource::<super::super::preview::AvatarPreview>()
                .slug
                .as_deref(),
            Some(shared::HeroClass::Mage.default_avatar_slug())
        );
        for (id, action) in [
            ("HomeBotPractice", HomeAction::BotPractice),
            ("HomeOfflinePractice", HomeAction::OfflinePractice),
            ("HomeAram", HomeAction::Aram),
        ] {
            let button = harness::find(app.world_mut(), id).unwrap();
            assert_eq!(
                app.world()
                    .get::<crate::ui::UiAction<HomeAction>>(button)
                    .unwrap()
                    .0,
                action,
            );
            assert!(
                !app.world()
                    .get::<Pressable>(button)
                    .is_some_and(|p| p.disabled)
            );
        }
        assert!(harness::find(app.world_mut(), "HomeOfflineNotice").is_none());
        harness::press(app.world_mut(), "HomeAram");
        app.update();
        assert_eq!(
            app.world()
                .resource::<crate::team::TeamSelection>()
                .hero_class,
            shared::HeroClass::Mage
        );
        assert!(
            app.world_mut()
                .resource_mut::<Messages<crate::net::SessionUiCommand>>()
                .drain()
                .any(|command| matches!(command, crate::net::SessionUiCommand::StartAram))
        );
        assert!(
            app.world()
                .resource::<Messages<NetworkCommand>>()
                .is_empty()
        );
    }

    /// LR-08: the public lobby's Home offers the three queues, Casual PvP as
    /// the main button with Ranked and vs Bots beside each other, in the
    /// active language; each button searches its own queue, and a party
    /// leader launches the party into it.
    #[test]
    fn mode_selection_revalidates_party_and_queue_eligibility() {
        use HomeAction::*;
        assert_eq!(
            available_mode(Some(Aram), Play, true, false, false, false),
            Aram
        );
        assert_eq!(
            available_mode(Some(Aram), Play, false, true, true, true),
            Play
        );
        assert_eq!(
            available_mode(Some(Ranked), Play, true, true, true, false),
            Play
        );
        assert_eq!(
            available_mode(Some(Ranked), Play, false, true, true, true),
            Ranked
        );
        assert_eq!(
            available_mode(Some(BotPractice), Play, true, false, true, false),
            OfflinePractice
        );
    }

    #[test]
    fn the_public_lobby_offers_ranked_casual_and_vs_bots() {
        if crate::i18n::testing::isolated(
            "frontend::home::tests::the_public_lobby_offers_ranked_casual_and_vs_bots",
        ) {
            return;
        }
        use crate::i18n::{I18nPlugin, LocaleId};
        use crate::ui::test_id::harness;
        use shared::match_service::MatchPreference;
        let home = |locale: &str, public: bool| {
            let mut app = harness::kit_app();
            app.add_plugins((bevy::state::app::StatesPlugin, I18nPlugin::default()))
                .init_state::<AppScreen>()
                .init_resource::<Assets<Image>>()
                .init_resource::<super::super::preview::AvatarPreview>()
                .init_resource::<CareerClient>()
                .init_resource::<ModeMenu>()
                .init_resource::<ClientSession>()
                .init_resource::<ProfileCard>()
                .init_resource::<crate::team::TeamSelection>()
                .init_resource::<AvatarThumbnails>()
                .init_resource::<FacePicture>()
                .init_resource::<crate::party::PartyClient>()
                .init_resource::<crate::match_service::MatchServiceClient>()
                .insert_resource(crate::ui::UiPlatform(crate::platform::UiProfile::Desktop))
                .add_message::<NetworkCommand>()
                .add_message::<crate::net::SessionUiCommand>()
                .add_ui_action::<HomeAction>()
                .add_systems(
                    Update,
                    (home_actions, sync_home).chain().after(UiSet::Dispatch),
                );
            app.world_mut()
                .resource_mut::<Locale>()
                .set(LocaleId::parse(locale).unwrap());
            app.world_mut()
                .resource_mut::<CareerClient>()
                .view
                .match_service = public.then_some(shared::match_service::MatchServiceView::Idle);
            app.world_mut()
                .resource_mut::<ClientSession>()
                .set_state_for_test(ClientConnectionState::Connected);
            let mut qualified =
                shared::career::ProfileSummary::new("a".repeat(64), "Qualified".into());
            qualified.completed_public_matches = 10;
            app.world_mut().resource_mut::<CareerClient>().view.profile = Some(qualified);
            app.add_systems(Startup, sync_home);
            app.update();
            app
        };
        let text_of = |app: &mut App, id: &str| -> String {
            let entity = harness::find(app.world_mut(), id).unwrap_or_else(|| panic!("no {id}"));
            let mut texts = vec![];
            let mut stack = vec![entity];
            while let Some(entity) = stack.pop() {
                if let Some(text) = app.world().get::<Text>(entity) {
                    texts.push(text.0.clone());
                }
                if let Some(children) = app.world().get::<Children>(entity) {
                    stack.extend(children.iter());
                }
            }
            texts.join(" ")
        };
        for (locale, casual, ranked, bots) in [
            ("en", "Casual PvP", "Ranked\nRating 1000", "vs Bots"),
            (
                "ru",
                "Обычный PvP",
                "Рейтинговый\nРейтинг 1000",
                "Против ботов",
            ),
        ] {
            let mut app = home(locale, true);
            assert_eq!(text_of(&mut app, "HomeCasual"), casual, "{locale}");
            assert_eq!(text_of(&mut app, "HomeRanked"), ranked, "{locale}");
            assert_eq!(text_of(&mut app, "HomeBotPractice"), bots, "{locale}");
            for id in ["HomePlay", "HomeRanked", "HomeBotPractice"] {
                let button = harness::find(app.world_mut(), id).unwrap();
                assert!(
                    !app.world()
                        .get::<Pressable>(button)
                        .is_some_and(|p| p.disabled),
                    "{id}"
                );
            }
        }
        for (id, queue) in [
            ("HomeRanked", MatchPreference::Ranked),
            ("HomeBotPractice", MatchPreference::BotPractice),
            ("HomeCasual", MatchPreference::Casual),
        ] {
            // Public queues commit a preferred presentation and go straight to search.
            let mut app = home("en", true);
            app.world_mut().resource_mut::<ProfileCard>().main_class = shared::HeroClass::Mage;
            app.world_mut()
                .resource_mut::<crate::team::TeamSelection>()
                .handheld = shared::handheld::HandheldSelection::Unequipped;
            harness::press(app.world_mut(), "HomeModePicker");
            app.update();
            assert!(app.world().resource::<ModeMenu>().open);
            harness::press(app.world_mut(), id);
            app.update();
            assert!(!app.world().resource::<ModeMenu>().open);
            assert!(
                app.world()
                    .resource::<Messages<NetworkCommand>>()
                    .is_empty()
            );
            assert!(matches!(
                *app.world().resource::<NextState<AppScreen>>(),
                NextState::Unchanged
            ));
            harness::press(app.world_mut(), "HomePlay");
            app.update();
            assert_eq!(
                app.world()
                    .resource::<crate::match_service::MatchServiceClient>()
                    .preference,
                queue,
                "{id}"
            );
            assert!(matches!(
                *app.world().resource::<NextState<AppScreen>>(),
                NextState::Pending(AppScreen::Searching)
            ));
            let sent: Vec<_> = app
                .world_mut()
                .resource_mut::<Messages<NetworkCommand>>()
                .drain()
                .collect();
            assert!(
                matches!(
                    &sent[..],
                    [NetworkCommand::JoinPrematch {
                        hero_class: shared::HeroClass::Mage,
                        handheld: shared::handheld::HandheldSelection::ClassDefault,
                        ..
                    }]
                ),
                "one public join from {id}"
            );
        }
        // No public lobby: one Play button, no queues to pick.
        let mut app = home("en", false);
        assert!(harness::find(app.world_mut(), "HomeRanked").is_none());
        assert!(harness::find(app.world_mut(), "HomeBotPractice").is_none());
        assert_eq!(text_of(&mut app, "HomePlay"), "PLAY");
        // A party leader launches the whole party into the chosen queue.
        let mut leader = home("en", true);
        leader
            .world_mut()
            .resource_mut::<crate::party::PartyClient>()
            .view = shared::party::PartyView {
            you: 1,
            party: Some(shared::party::PartyInfo {
                party_id: 4,
                leader: 1,
                members: Vec::new(),
                launch: None,
            }),
            invites: Vec::new(),
            online: Vec::new(),
            error: None,
        };
        harness::press(leader.world_mut(), "HomeRanked");
        leader.update();
        let launches: Vec<_> = leader
            .world_mut()
            .resource_mut::<Messages<NetworkCommand>>()
            .drain()
            .filter_map(|command| match command {
                NetworkCommand::Party(shared::party::PartyCommand::Launch { preference }) => {
                    Some(preference)
                }
                _ => None,
            })
            .collect();
        assert_eq!(launches, [MatchPreference::Ranked]);
    }

    #[test]
    fn a_language_change_rebuilds_the_home_screen_in_that_language() {
        if crate::i18n::testing::isolated(
            "frontend::home::tests::a_language_change_rebuilds_the_home_screen_in_that_language",
        ) {
            return;
        }
        use crate::i18n::{I18nPlugin, LocaleId};
        use crate::ui::test_id::harness;
        let mut app = harness::kit_app();
        app.add_plugins((bevy::state::app::StatesPlugin, I18nPlugin::default()))
            .init_state::<AppScreen>()
            .init_resource::<Assets<Image>>()
            .init_resource::<super::super::preview::AvatarPreview>()
            .init_resource::<CareerClient>()
            .init_resource::<ClientSession>()
            .init_resource::<ProfileCard>()
            .init_resource::<crate::team::TeamSelection>()
            .init_resource::<AvatarThumbnails>()
            .init_resource::<FacePicture>()
            .init_resource::<crate::party::PartyClient>()
            .insert_resource(crate::ui::UiPlatform(crate::platform::UiProfile::Desktop))
            .add_systems(Startup, (spawn_home_backdrop, sync_home))
            .add_systems(Update, sync_home);
        app.update();
        let backdrop = app
            .world_mut()
            .query::<(Entity, &Name)>()
            .iter(app.world())
            .find(|(_, name)| name.as_str() == "HomeBackdrop")
            .unwrap()
            .0;
        app.world_mut()
            .resource_mut::<ClientSession>()
            .set_state_for_test(ClientConnectionState::Connecting);
        app.update();
        assert!(
            app.world().get_entity(backdrop).is_ok(),
            "status refresh must preserve the painting and its fade"
        );
        let label = |app: &mut App, id: &str| {
            let button = harness::find(app.world_mut(), id).unwrap();
            if id == "HomeCustomizeCard" {
                return app
                    .world()
                    .get::<AccessibleLabel>(button)
                    .unwrap()
                    .0
                    .clone();
            }
            app.world()
                .get::<Children>(button)
                .unwrap()
                .iter()
                .find_map(|child| app.world().get::<Text>(child))
                .unwrap()
                .0
                .clone()
        };
        let status = |app: &mut App| {
            let (_, text) = app
                .world_mut()
                .query::<(&Name, &Text)>()
                .iter(app.world())
                .find(|(name, _)| name.as_str() == "HomeConnectionStatus")
                .map(|(name, text)| (name.clone(), text.0.clone()))
                .unwrap();
            text
        };
        assert_eq!(label(&mut app, "HomePlay"), "PLAY");
        assert_eq!(label(&mut app, "HomeCustomizeCard"), "Customize card");
        let english_status = status(&mut app);
        app.world_mut()
            .resource_mut::<Locale>()
            .set(LocaleId::parse("zh-Hans").unwrap());
        app.update();
        assert_eq!(label(&mut app, "HomePlay"), "开始游戏");
        assert_eq!(label(&mut app, "HomeCustomizeCard"), "自定义名片");
        assert_eq!(label(&mut app, "HomeHistory"), "对局记录");
        assert_ne!(status(&mut app), english_status);
        assert_eq!(
            status(&mut app),
            connection_line(app.world().resource::<ClientSession>()).0
        );
    }

    /// The Home app the LR-14 tests build: the screen, its actions and its
    /// rebuild, with the update state `update`.
    pub(super) fn update_home(update: crate::update::ClientUpdate, session: ClientSession) -> App {
        use crate::i18n::I18nPlugin;
        use crate::ui::test_id::harness;
        let mut app = harness::kit_app();
        app.add_plugins((bevy::state::app::StatesPlugin, I18nPlugin::default()))
            .init_state::<AppScreen>()
            .init_resource::<Assets<Image>>()
            .init_resource::<super::super::preview::AvatarPreview>()
            .init_resource::<CareerClient>()
            .insert_resource(session)
            .init_resource::<ProfileCard>()
            .init_resource::<crate::team::TeamSelection>()
            .init_resource::<AvatarThumbnails>()
            .init_resource::<FacePicture>()
            .init_resource::<crate::party::PartyClient>()
            .init_resource::<crate::match_service::MatchServiceClient>()
            .insert_resource(update)
            .insert_resource(crate::ui::UiPlatform(crate::platform::UiProfile::Desktop))
            .add_message::<NetworkCommand>()
            .add_message::<crate::net::SessionUiCommand>()
            .add_ui_action::<HomeAction>()
            .add_systems(Startup, sync_home)
            .add_systems(
                Update,
                (home_actions, sync_home).chain().after(UiSet::Dispatch),
            );
        app
    }

    #[test]
    fn home_updates_keep_unaffected_focus_and_preview_entities() {
        use crate::ui::test_id::harness;
        let mut app = update_home(
            crate::update::ClientUpdate::for_test(None, || Ok(vec![])),
            ClientSession::default(),
        );
        app.init_resource::<ModeMenu>();
        app.update();
        let stable = ["HomeHistory", "HomeModePicker", "HomeHelp", "HomeFavorite"]
            .map(|id| (id, harness::find(app.world_mut(), id).unwrap()));
        let model = |app: &mut App| {
            app.world_mut()
                .query_filtered::<Entity, With<super::super::preview::InteractivePreview>>()
                .single(app.world())
                .unwrap()
        };
        let stage = model(&mut app);
        let sheet = app
            .world_mut()
            .query_filtered::<Entity, With<ModeSheet>>()
            .single(app.world())
            .unwrap();
        let play = harness::find(app.world_mut(), "HomePlay").unwrap();
        app.world_mut().resource_mut::<ModeMenu>().open = true;
        app.update();
        assert_eq!(
            app.world().get::<Node>(sheet).unwrap().display,
            Display::Flex
        );
        app.world_mut().resource_mut::<CareerClient>().nickname = "New player".into();
        app.update();
        assert_eq!(harness::find(app.world_mut(), "HomePlay"), Some(play));
        assert_eq!(
            named_text(&mut app, "HomeNickname").as_deref(),
            Some("New player")
        );
        *app.world_mut().resource_mut::<ModeMenu>() = ModeMenu {
            open: false,
            selected: Some(HomeAction::Aram),
        };
        app.update();
        let changed = harness::find(app.world_mut(), "HomePlay").unwrap();
        assert_eq!(
            app.world()
                .get::<crate::ui::UiAction<HomeAction>>(changed)
                .unwrap()
                .0,
            HomeAction::Aram
        );
        app.world_mut()
            .resource_mut::<ClientSession>()
            .set_state_for_test(ClientConnectionState::Connected);
        app.update();
        for (id, entity) in stable {
            assert_eq!(harness::find(app.world_mut(), id), Some(entity), "{id}");
        }
        assert_eq!(model(&mut app), stage);
    }

    #[test]
    fn required_catalog_blocks_every_new_queue_and_stale_activation_but_keeps_offline() {
        use crate::ui::test_id::harness;
        let mut session = ClientSession::default();
        session.set_state_for_test(ClientConnectionState::Connected);
        session.server_contract = Some(shared::compatibility::ReleaseContract::current());
        let mut update =
            crate::update::ClientUpdate::for_test(Some("https://portal.example"), || Ok(vec![]));
        update.require_for_test("999.0.0");
        let mut app = update_home(update, session);
        let mut profile = shared::career::ProfileSummary::new("a".repeat(64), "Player".into());
        profile.completed_public_matches = 10;
        {
            let mut career = app.world_mut().resource_mut::<CareerClient>();
            career.view.profile = Some(profile);
            career.view.match_service = Some(shared::match_service::MatchServiceView::Idle);
        }
        app.update();
        app.update();
        assert!(
            app.world()
                .resource::<ClientSession>()
                .compatibility_issue
                .is_none(),
            "catalog minimum alone must enforce the update"
        );
        for (id, action) in [
            ("HomeRanked", HomeAction::Ranked),
            ("HomeBotPractice", HomeAction::BotPractice),
        ] {
            let source = harness::find(app.world_mut(), id).unwrap();
            assert!(app.world().get::<Pressable>(source).unwrap().disabled);
            app.world_mut().write_message(Activated { action, source });
        }
        app.world_mut().write_message(Activated {
            action: HomeAction::Play,
            source: Entity::PLACEHOLDER,
        });
        app.update();
        assert!(
            app.world_mut()
                .resource_mut::<Messages<NetworkCommand>>()
                .drain()
                .next()
                .is_none()
        );
        assert!(matches!(
            *app.world().resource::<NextState<AppScreen>>(),
            NextState::Unchanged
        ));
        harness::press(app.world_mut(), "HomeOfflinePractice");
        app.update();
        assert!(
            app.world_mut()
                .resource_mut::<Messages<crate::net::SessionUiCommand>>()
                .drain()
                .any(|command| matches!(command, crate::net::SessionUiCommand::StartOffline))
        );
        assert!(matches!(
            *app.world().resource::<NextState<AppScreen>>(),
            NextState::Pending(AppScreen::HeroSelect)
        ));
    }

    #[test]
    fn directory_policy_blocks_stale_queue_actions_and_offers_retry_without_blocking_offline() {
        use crate::net::directory::DirectoryNotice;
        use crate::ui::test_id::harness;
        let mut session = ClientSession::default();
        session.set_state_for_test(ClientConnectionState::Connected);
        session.directory_notice = Some(DirectoryNotice::Maintenance);
        let mut app = update_home(
            crate::update::ClientUpdate::for_test(None, || Ok(vec![])),
            session,
        );
        app.world_mut()
            .resource_mut::<CareerClient>()
            .view
            .match_service = Some(shared::match_service::MatchServiceView::Idle);
        app.update();
        app.update();
        assert!(harness::find(app.world_mut(), "HomeDirectoryRetry").is_some());
        for (id, action) in [
            ("HomeCasual", HomeAction::Play),
            ("HomeRanked", HomeAction::Ranked),
            ("HomeBotPractice", HomeAction::BotPractice),
        ] {
            let source = harness::find(app.world_mut(), id).unwrap();
            assert!(app.world().get::<Pressable>(source).unwrap().disabled);
            app.world_mut().write_message(Activated { action, source });
        }
        app.update();
        assert!(
            app.world_mut()
                .resource_mut::<Messages<NetworkCommand>>()
                .drain()
                .next()
                .is_none()
        );
        harness::press(app.world_mut(), "HomeDirectoryRetry");
        app.update();
        assert!(
            app.world_mut()
                .resource_mut::<Messages<crate::net::SessionUiCommand>>()
                .drain()
                .any(|command| matches!(command, crate::net::SessionUiCommand::Retry))
        );
        harness::press(app.world_mut(), "HomePlay");
        app.update();
        assert!(
            app.world_mut()
                .resource_mut::<Messages<crate::net::SessionUiCommand>>()
                .drain()
                .any(|command| matches!(command, crate::net::SessionUiCommand::StartOffline))
        );
    }

    /// LR-18 acceptance: a fresh install is asked to protect its progress
    /// after its first match. "Not now" hides the card for three completed
    /// matches or until the first ranked match; Protect opens Protect progress;
    /// a protected account is not asked.
    #[test]
    fn a_fresh_install_is_asked_to_protect_its_progress_after_the_first_match() {
        use crate::career::{CareerModal, protection::ProtectPrompt};
        use crate::ui::test_id::harness;
        use shared::device_account::AccountProtection;
        let mut session = ClientSession::default();
        session.set_state_for_test(ClientConnectionState::Connected);
        let mut app = update_home(
            crate::update::ClientUpdate::for_test(None, || Ok(vec![])),
            session,
        );
        app.insert_resource(ProtectPrompt::at(None));
        let set_profile = |app: &mut App, matches: u32, ranked: u32| {
            let mut profile = shared::career::ProfileSummary::new("a".repeat(64), "Hero".into());
            profile.matches_played = matches;
            profile.rated_matches = ranked;
            app.world_mut().resource_mut::<CareerClient>().view.profile = Some(profile);
        };
        let banner = |app: &mut App| harness::find(app.world_mut(), "HomeProtect").is_some();
        set_profile(&mut app, 0, 0);
        app.world_mut()
            .resource_mut::<CareerClient>()
            .protection
            .status = Some(AccountProtection {
            active_devices: 1,
            ..default()
        });
        app.update();
        assert!(!banner(&mut app), "no card before the first match");
        set_profile(&mut app, 1, 0);
        app.update();
        assert!(banner(&mut app));
        assert_eq!(
            named_text(&mut app, "HomeProtectBannerLabel").as_deref(),
            Some(if crate::career::protection::vk_offered() {
                "Protect your progress: link VK ID or save a recovery code."
            } else {
                "Protect your progress: save a recovery code."
            })
        );
        harness::press(app.world_mut(), "HomeProtectLater");
        app.update();
        app.update();
        assert!(!banner(&mut app));
        assert_eq!(app.world().resource::<ProtectPrompt>().record().declines, 1);
        set_profile(&mut app, 3, 0);
        app.update();
        assert!(
            !banner(&mut app),
            "two more casual matches do not bring it back"
        );
        set_profile(&mut app, 4, 0);
        app.update();
        assert!(banner(&mut app), "the third one does");
        harness::press(app.world_mut(), "HomeProtectLater");
        app.update();
        app.update();
        assert!(!banner(&mut app));
        assert_eq!(app.world().resource::<ProtectPrompt>().record().declines, 2);
        set_profile(&mut app, 5, 1);
        app.update();
        assert!(banner(&mut app), "the first ranked match comes sooner");
        harness::press(app.world_mut(), "HomeProtect");
        app.update();
        assert_eq!(
            app.world().resource::<CareerClient>().modal,
            CareerModal::Protect
        );
        app.world_mut()
            .resource_mut::<CareerClient>()
            .protection
            .status = Some(AccountProtection {
            recovery_codes_remaining: 8,
            active_devices: 1,
            ..default()
        });
        app.update();
        app.update();
        assert!(!banner(&mut app), "a protected account is not asked");
    }

    fn named_text(app: &mut App, name: &str) -> Option<String> {
        app.world_mut()
            .query::<(&Name, &Text)>()
            .iter(app.world())
            .find(|(found, _)| found.as_str() == name)
            .map(|(_, text)| text.0.clone())
    }

    #[test]
    fn phone_home_updates_placement_and_opens_profile_without_editing() {
        if crate::i18n::testing::isolated(
            "frontend::home::tests::phone_home_updates_placement_and_opens_profile_without_editing",
        ) {
            return;
        }
        use crate::ui::test_id::harness;
        let mut session = ClientSession::default();
        session.set_state_for_test(ClientConnectionState::Connected);
        let mut app = update_home(
            crate::update::ClientUpdate::for_test(None, || Ok(vec![])),
            session,
        );
        app.add_message::<ToastRequest>();
        app.insert_resource(crate::ui::UiPlatform(crate::platform::UiProfile::Mobile));
        app.world_mut().spawn((
            Window {
                resolution: (852, 393).into(),
                ..default()
            },
            bevy::window::PrimaryWindow,
        ));
        app.world_mut()
            .resource_mut::<Locale>()
            .set(crate::i18n::LocaleId::parse("ru").unwrap());
        let mut profile = shared::career::ProfileSummary::new("test".into(), "Игрок".into());
        profile.rating = 1199;
        profile.rated_matches = 19;
        profile.completed_public_matches = 10;
        let mut career = app.world_mut().resource_mut::<CareerClient>();
        career.view.profile = Some(profile);
        career.view.match_service = Some(shared::match_service::MatchServiceView::Idle);
        app.update();
        app.update();
        assert_eq!(
            named_text(&mut app, "HomeRating").as_deref(),
            Some("Рейтинг 1199 · Калибровка 19/20")
        );
        let button = harness::find(app.world_mut(), "HomeRanked").unwrap();
        assert!(
            app.world()
                .get::<Children>(button)
                .unwrap()
                .iter()
                .filter_map(|e| app.world().get::<Text>(e))
                .any(|t| t.0.contains("1199"))
        );
        for count in [0, 9, 10] {
            app.world_mut()
                .resource_mut::<CareerClient>()
                .view
                .profile
                .as_mut()
                .unwrap()
                .completed_public_matches = count;
            app.update();
            app.update();
            let button = harness::find(app.world_mut(), "HomeRanked").unwrap();
            let disabled = app
                .world()
                .get::<Pressable>(button)
                .is_some_and(|p| p.disabled);
            assert!(!disabled, "locked progress must be tappable");
            let label = app
                .world()
                .get::<Children>(button)
                .unwrap()
                .iter()
                .filter_map(|e| app.world().get::<Text>(e))
                .map(|t| t.0.as_str())
                .collect::<String>();
            let expected = if count < 10 {
                format!("{count}/10")
            } else {
                "1199".to_owned()
            };
            assert!(label.contains(&expected));
            if count < 10 {
                harness::press(app.world_mut(), "HomeRanked");
                app.update();
                let notices: Vec<_> = app
                    .world_mut()
                    .resource_mut::<Messages<ToastRequest>>()
                    .drain()
                    .collect();
                assert_eq!(notices.len(), 1);
                assert!(notices[0].text.contains(&expected));
                assert!(
                    app.world()
                        .resource::<Messages<NetworkCommand>>()
                        .is_empty()
                );
                assert_eq!(
                    *app.world().resource::<State<AppScreen>>().get(),
                    AppScreen::Home
                );
            }
        }
        harness::press(app.world_mut(), "HomeRatingProfile");
        app.update();
        let career = app.world().resource::<CareerClient>();
        assert_eq!(career.modal, crate::career::CareerModal::Profile);
        assert!(!career.nickname_editor_open());
        app.world_mut().resource_mut::<CareerClient>().modal = crate::career::CareerModal::Closed;
        // Only the count changes: the render signature must still refresh.
        app.world_mut()
            .resource_mut::<CareerClient>()
            .view
            .profile
            .as_mut()
            .unwrap()
            .rated_matches = 20;
        app.update();
        app.update();
        assert_eq!(
            named_text(&mut app, "HomeRating").as_deref(),
            Some("Рейтинг 1199 · Серебро")
        );
        {
            let mut career = app.world_mut().resource_mut::<CareerClient>();
            let profile = career.view.profile.as_mut().unwrap();
            profile.rating = 1200;
            profile.rated_matches = 40;
            profile.matches_played = 40;
            let start = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_millis() as u64;
            profile.ranked = Some(shared::ranked::SeasonProfile {
                season_id: 2,
                started_at_ms: start,
                ends_at_ms: start + shared::ranked::SEASON_DURATION_MS,
                rated_matches: 0,
                wins: 0,
                losses: 0,
                completed_matches: 0,
                latest_badge: None,
            });
        }
        app.update();
        app.update();
        assert_eq!(
            named_text(&mut app, "HomeRating").as_deref(),
            Some("Рейтинг 1200 · Калибровка 0/20")
        );
        {
            let mut career = app.world_mut().resource_mut::<CareerClient>();
            let profile = career.view.profile.as_mut().unwrap();
            profile.rating = 1500;
            profile.ranked.as_mut().unwrap().rated_matches = 20;
        }
        app.update();
        app.update();
        assert_eq!(
            named_text(&mut app, "HomeRating").as_deref(),
            Some("Рейтинг 1500 · Золото")
        );
        // Only the authoritative hint changes; neither local time nor the
        // seasonal/lifetime counters decide whether the server window is open.
        for open in [Some(false), Some(true), None] {
            app.world_mut()
                .resource_mut::<CareerClient>()
                .view
                .ranked_season_open = open;
            app.update();
            app.update();
            let button = harness::find(app.world_mut(), "HomeRanked").unwrap();
            let disabled = app
                .world()
                .get::<Pressable>(button)
                .is_some_and(|p| p.disabled);
            assert!(!disabled, "between-season details must be tappable");
            let label = app
                .world()
                .get::<Children>(button)
                .unwrap()
                .iter()
                .filter_map(|e| app.world().get::<Text>(e))
                .map(|t| t.0.as_str())
                .collect::<String>();
            assert!(label.contains(if open == Some(false) {
                "Межсезонье"
            } else {
                "1500"
            }));
        }
        app.world_mut()
            .resource_mut::<CareerClient>()
            .view
            .ranked_season_open = Some(false);
        app.update();
        app.update();
        let target = harness::find(app.world_mut(), "HomeRanked").unwrap();
        // A stale activation from before a rebuild must be refused as well.
        app.world_mut().write_message(Activated {
            action: HomeAction::Ranked,
            source: target,
        });
        app.update();
        assert_eq!(
            app.world()
                .resource::<CareerClient>()
                .view
                .error_code
                .as_deref(),
            Some(shared::career::error_code::RANKED_SEASON_ENDED)
        );
        assert!(
            app.world_mut()
                .resource_mut::<Messages<NetworkCommand>>()
                .drain()
                .next()
                .is_none()
        );
        harness::press(app.world_mut(), "HomePlay");
        app.update();
        assert!(
            app.world_mut()
                .resource_mut::<Messages<NetworkCommand>>()
                .drain()
                .any(|m| matches!(m, NetworkCommand::JoinPrematch { .. })),
            "Casual remains available"
        );
    }

    /// LR-14 acceptance: on a mismatch an outdated RU game shows «Требуется
    /// обновление», and its button opens the portal's download page for this
    /// platform (the portal compiled into the build; `https://omoba.ru` for RU).
    #[test]
    fn an_outdated_game_shows_update_required_with_a_download_button() {
        if crate::i18n::testing::isolated(
            "frontend::home::tests::an_outdated_game_shows_update_required_with_a_download_button",
        ) {
            return;
        }
        use crate::i18n::LocaleId;
        use crate::ui::test_id::harness;
        use shared::compatibility::{CompatibilityIssue, ReleaseContract, UpdateNotice};
        let portal = "https://portal.example";
        let mut session = ClientSession::default();
        session.set_state_for_test(ClientConnectionState::Disconnected);
        session.compatibility_issue = Some(CompatibilityIssue::Gameplay);
        session.server_contract = Some(ReleaseContract {
            release: "999.0.0".into(),
            ..ReleaseContract::current()
        });
        session.server_update = Some(UpdateNotice {
            min_release: "999.0.0".into(),
            url: Some(format!("{portal}/download")),
        });
        let mut update = crate::update::ClientUpdate::for_test(Some(portal), || Ok(vec![]));
        update.publish_for_test("999.0.0");
        let mut app = update_home(update, session);
        app.world_mut()
            .resource_mut::<Locale>()
            .set(LocaleId::parse("ru").unwrap());
        app.update();
        app.update();
        assert!(harness::find(app.world_mut(), "HomePlay").is_none());
        let button = harness::find(app.world_mut(), "HomeUpdate").unwrap();
        assert!(
            !app.world()
                .get::<Pressable>(button)
                .is_some_and(|pressable| pressable.disabled)
        );
        let label = app
            .world()
            .get::<Children>(button)
            .unwrap()
            .iter()
            .find_map(|child| app.world().get::<Text>(child))
            .unwrap()
            .0
            .clone();
        assert_eq!(label, "Скачать обновление");
        assert_eq!(
            named_text(&mut app, "HomeUpdateRequiredTitle").as_deref(),
            Some("Требуется обновление")
        );
        let body = named_text(&mut app, "HomeUpdateRequiredBody").unwrap();
        assert!(body.contains(env!("CARGO_PKG_VERSION")), "{body}");
        assert!(body.contains("Новая версия: 999.0.0"), "{body}");
        assert_eq!(
            named_text(&mut app, "HomeConnectionStatus").as_deref(),
            Some("Требуется обновление")
        );
        harness::press(app.world_mut(), "HomeUpdate");
        app.update();
        let opened = app
            .world()
            .resource::<crate::update::ClientUpdate>()
            .opened
            .clone()
            .unwrap();
        assert!(
            opened.starts_with(&format!("{portal}/download")),
            "{opened}"
        );
        assert_eq!(
            opened.contains("?platform="),
            cfg!(any(
                target_os = "macos",
                target_os = "windows",
                target_os = "linux",
                target_os = "android"
            ))
        );
    }

    /// A build without an Account API or portal (the global market) knows no
    /// update link. On a mismatch it still shows the panel, with Play off,
    /// and sends the player to the official site; only iPhone names the App
    /// Store or TestFlight.
    #[test]
    fn an_outdated_game_without_a_portal_names_the_official_site() {
        use crate::ui::test_id::harness;
        use shared::compatibility::{CompatibilityIssue, ReleaseContract, UpdateNotice};
        let mut session = ClientSession::default();
        session.set_state_for_test(ClientConnectionState::Disconnected);
        session.compatibility_issue = Some(CompatibilityIssue::Protocol);
        session.server_contract = Some(ReleaseContract {
            release: "999.0.0".into(),
            ..ReleaseContract::current()
        });
        session.server_update = Some(UpdateNotice {
            min_release: "999.0.0".into(),
            url: None,
        });
        let update = crate::update::ClientUpdate::for_test(None, || Ok(vec![]));
        let mut app = update_home(update, session);
        app.update();
        app.update();
        assert!(harness::find(app.world_mut(), "HomeUpdate").is_none());
        let play = harness::find(app.world_mut(), "HomePlay").unwrap();
        assert!(
            app.world()
                .get::<Pressable>(play)
                .is_some_and(|pressable| pressable.disabled)
        );
        assert_eq!(
            named_text(&mut app, "HomeUpdateRequiredTitle").as_deref(),
            Some("Update required")
        );
        let body = named_text(&mut app, "HomeUpdateRequiredBody").unwrap();
        let version = env!("CARGO_PKG_VERSION");
        let store = format!(
            "Version {version} can no longer play online. Update the game in the App Store or TestFlight."
        );
        let site = format!(
            "Version {version} can no longer play online. Download the new version from the official site."
        );
        if cfg!(target_os = "ios") {
            assert_eq!(body, store);
        } else {
            assert_eq!(body, site);
            assert!(!body.contains("App Store"), "{body}");
        }
    }

    /// A game newer than the servers is told they are updating, with no
    /// update button; a newer published release shows the banner until Later.
    #[test]
    fn news_yields_to_update_and_dismissal_leaves_play_available() {
        use crate::ui::test_id::harness;
        let mut session = ClientSession::default();
        session.set_state_for_test(ClientConnectionState::Connected);
        let mut update =
            crate::update::ClientUpdate::for_test(Some("https://portal.example"), || Ok(vec![]));
        update.publish_for_test("999.0.0");
        let mut app = update_home(update, session);
        let mut news = News::default();
        news.visible = Some((123, "Weekend event".into()));
        app.insert_resource(news);
        app.update();
        assert!(harness::find(app.world_mut(), "HomeDismissNews").is_none());
        harness::press(app.world_mut(), "HomeUpdateLater");
        app.update();
        app.update();
        assert_eq!(
            named_text(&mut app, "HomeNewsMessage").as_deref(),
            Some("Weekend event")
        );
        harness::press(app.world_mut(), "HomeDismissNews");
        app.update();
        app.update();
        assert!(named_text(&mut app, "HomeNewsMessage").is_none());
        assert!(harness::find(app.world_mut(), "HomePlay").is_some());
        assert!(harness::find(app.world_mut(), "HomeOfflinePractice").is_some());
    }

    #[test]
    fn servers_updating_and_the_dismissible_update_banner() {
        use crate::ui::test_id::harness;
        use shared::compatibility::{CompatibilityIssue, ReleaseContract};
        let mut session = ClientSession::default();
        session.set_state_for_test(ClientConnectionState::Disconnected);
        session.compatibility_issue = Some(CompatibilityIssue::Gameplay);
        session.server_contract = Some(ReleaseContract {
            release: "0.0.1".into(),
            ..ReleaseContract::current()
        });
        let update =
            crate::update::ClientUpdate::for_test(Some("https://portal.example"), || Ok(vec![]));
        let mut app = update_home(update, session);
        app.update();
        assert!(harness::find(app.world_mut(), "HomeUpdate").is_none());
        assert!(harness::find(app.world_mut(), "HomePlay").is_some());
        let detail = named_text(&mut app, "HomeCompatibilityDetail").unwrap();
        assert!(detail.contains("switching to your version"), "{detail}");
        assert_eq!(
            named_text(&mut app, "HomeConnectionStatus").as_deref(),
            Some("Servers updating")
        );

        let mut connected = ClientSession::default();
        connected.set_state_for_test(ClientConnectionState::Connected);
        *app.world_mut().resource_mut::<ClientSession>() = connected;
        app.world_mut()
            .resource_mut::<crate::update::ClientUpdate>()
            .publish_for_test("999.0.0");
        app.update();
        assert_eq!(
            named_text(&mut app, "HomeUpdateBannerLabel").as_deref(),
            Some("Update available: version 999.0.0")
        );
        assert!(harness::find(app.world_mut(), "HomeUpdateGet").is_some());
        harness::press(app.world_mut(), "HomeUpdateLater");
        app.update();
        app.update();
        assert!(named_text(&mut app, "HomeUpdateBannerLabel").is_none());
        assert!(harness::find(app.world_mut(), "HomePlay").is_some());
    }

    #[test]
    fn a_press_dispatches_its_action_once_and_a_disabled_button_does_nothing() {
        use crate::ui::test_id::harness;
        let mut app = harness::kit_app();
        app.add_plugins(bevy::state::app::StatesPlugin)
            .init_state::<AppScreen>()
            .init_resource::<CareerClient>()
            .init_resource::<ClientSession>()
            .init_resource::<ProfileCard>()
            .init_resource::<crate::team::TeamSelection>()
            .init_resource::<crate::match_service::MatchServiceClient>()
            .add_message::<NetworkCommand>()
            .add_message::<crate::net::SessionUiCommand>()
            .add_ui_action::<HomeAction>()
            .add_systems(Update, home_actions.after(UiSet::Dispatch));
        harness::spawn_ui(app.world_mut(), |root| {
            kit::screen_button(
                root,
                "Customize card",
                ButtonKind::Secondary,
                HomeAction::Card,
                "HomeCustomizeCard",
            );
            kit::screen_button(
                root,
                "Avatars",
                ButtonKind::Secondary,
                HomeAction::Collection,
                "HomeCollection",
            );
        });
        app.update();
        harness::press(app.world_mut(), "HomeCustomizeCard");
        app.update();
        assert_eq!(
            harness::drain_actions::<HomeAction>(app.world_mut()),
            [HomeAction::Card]
        );
        assert!(matches!(
            *app.world().resource::<NextState<AppScreen>>(),
            NextState::Pending(AppScreen::Card)
        ));
        app.update();
        assert!(harness::drain_actions::<HomeAction>(app.world_mut()).is_empty());
        assert_eq!(
            *app.world().resource::<State<AppScreen>>().get(),
            AppScreen::Card
        );
        harness::set_disabled(app.world_mut(), "HomeCollection", true);
        harness::press(app.world_mut(), "HomeCollection");
        app.update();
        assert!(harness::drain_actions::<HomeAction>(app.world_mut()).is_empty());
        assert!(matches!(
            *app.world().resource::<NextState<AppScreen>>(),
            NextState::Unchanged
        ));
    }
}
