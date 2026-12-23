//! Welcome screen: profile, navigation and match entry points.
//!
//! Text comes from the `home` dictionary; the render key includes the locale
//! generation, so a language change rebuilds the screen.
// i18n-strict

mod announcements;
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
            .add_systems(OnEnter(AppScreen::Home), (spawn_home_backdrop, spawn_home))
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
                    refresh_home,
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
struct HomeRoot;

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
fn home_canvas(mobile: bool, viewport: Vec2, ui_scale: f32) -> (bool, Node, UiTransform) {
    let fit = (viewport.x / 844.).min(viewport.y / 390.).max(0.1);
    let scale = ui_scale.max(0.1);
    let width = (viewport.x / fit).min(1080.);
    let height = viewport.y / fit;
    (
        mobile && viewport.y < 600.,
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px((viewport.x / scale - width) * 0.5),
            top: Val::Px((viewport.y / scale - height) * 0.5),
            width: Val::Px(width),
            height: Val::Px(height),
            ..default()
        },
        UiTransform::from_scale(Vec2::splat(fit / scale)),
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

/// What the home screen renders from. When it changes, the screen is rebuilt.
#[derive(PartialEq, Clone)]
struct HomeSignature {
    mode: ModeMenu,
    resume_available: bool,
    local_modes_available: bool,
    nickname: String,
    rating: i32,
    rated_matches: u32,
    completed_public_matches: u32,
    ranked_season_open: Option<bool>,
    matches: u32,
    wins: u32,
    losses: u32,
    connection: ClientConnectionState,
    compatibility_issue: Option<shared::compatibility::CompatibilityIssue>,
    directory_notice: Option<crate::net::directory::DirectoryNotice>,
    card: ProfileCard,
    portrait: Option<AssetId<Image>>,
    preferred_skin: Option<String>,
    last_result: Option<String>,
    public_matchmaking: bool,
    /// (party id, inviter) of the newest pending party invite.
    invite: Option<(u64, String)>,
    /// Party size and leader, when in a party.
    party: Option<(usize, String, bool)>,
    /// What the update path offers (LR-14, `crate::update`).
    update: Option<crate::update::UpdateOffer>,
    /// The protect-progress card is due (LR-18).
    protect: bool,
    news: Option<(u64, String)>,
    /// The locale generation: a language change rebuilds the screen.
    locale: u32,
    /// Phone menu scaling settles after the window exists; rebuild once it
    /// does so screen-owned redline geometry uses the final scale.
    ui_scale_bits: u32,
    viewport_bits: (u32, u32),
}

fn signature(
    career: &CareerClient,
    session: &ClientSession,
    card: &ProfileCard,
    party: &crate::party::PartyClient,
    locale: Option<&Locale>,
    ui_scale: f32,
    viewport: Vec2,
) -> HomeSignature {
    let profile = career.view.profile.as_ref();
    HomeSignature {
        mode: ModeMenu::default(),
        resume_available: false,
        update: None,
        protect: false,
        news: None,
        local_modes_available: !session.has_committed_join(),
        locale: locale.map_or(0, Locale::generation),
        ui_scale_bits: ui_scale.to_bits(),
        viewport_bits: (viewport.x.to_bits(), viewport.y.to_bits()),
        invite: party
            .view
            .invites
            .last()
            .map(|i| (i.party_id, i.from_nickname.clone())),
        party: party.view.party.as_ref().map(|p| {
            let leader = p
                .members
                .iter()
                .find(|m| m.leader)
                .map_or_else(String::new, |m| m.nickname.clone());
            (p.members.len(), leader, p.leader == party.view.you)
        }),
        nickname: profile.map_or_else(
            || career.nickname.clone(),
            |profile| profile.nickname.clone(),
        ),
        rating: profile.map_or(0, |profile| profile.rating),
        rated_matches: profile.map_or(0, |profile| profile.placement_matches()),
        completed_public_matches: profile.map_or(0, |profile| profile.completed_public_matches),
        ranked_season_open: career.view.ranked_season_open,
        matches: profile.map_or(0, |profile| profile.matches_played),
        wins: profile.map_or(0, |profile| profile.wins),
        losses: profile.map_or(0, |profile| profile.losses),
        connection: session.state(),
        compatibility_issue: session.compatibility_issue,
        directory_notice: session.directory_notice,
        card: card.clone(),
        portrait: None,
        preferred_skin: None,
        public_matchmaking: career.view.match_service.is_some(),
        last_result: career
            .view
            .last_result
            .as_ref()
            .map(|result| result.result_id.clone()),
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

#[allow(clippy::too_many_arguments)]
fn spawn_home(
    mut commands: Commands,
    career: Res<CareerClient>,
    session: Res<ClientSession>,
    card: Res<ProfileCard>,
    (thumbnails, face): (Res<AvatarThumbnails>, Res<FacePicture>),
    mut preview: ResMut<super::preview::AvatarPreview>,
    platform: Res<crate::ui::UiPlatform>,
    ui_scale: Option<Res<UiScale>>,
    party: Res<crate::party::PartyClient>,
    locale: Option<Res<Locale>>,
    windows: Query<&Window, With<bevy::window::PrimaryWindow>>,
    resume: Option<Res<crate::net::recovery::ResumeMatchState>>,
    connection: Option<Res<crate::connection_profile::ActiveConnection>>,
    update: Option<Res<crate::update::ClientUpdate>>,
    prompt: Option<Res<crate::career::protection::ProtectPrompt>>,
    (news, modes): (Option<Res<News>>, Option<Res<ModeMenu>>),
) {
    let can_resume = resume.as_ref().is_some_and(|resume| resume.saved.is_some());
    let connection = connection.as_deref();
    let offers_connection = crate::mobile_ui::offers_connection(connection);
    if automation_bypass() {
        return;
    }
    // A profile portrait is not a match skin. Keep the stage on the favorite hero.
    preview.show_portrait(
        face.preferred_skin(card.main_class)
            .unwrap_or(card.main_class.default_avatar_slug()),
    );
    let preview_image = preview.image.clone();
    let ui_scale_value = ui_scale.as_ref().map_or(1.0, |scale| scale.0);
    let viewport = windows.single().map_or(Vec2::new(1280.0, 720.0), |w| {
        Vec2::new(w.width(), w.height())
    });
    let (phone, canvas, transform) = home_canvas(platform.is_mobile(), viewport, ui_scale_value);
    let form = theme::Form::of(phone);
    let unit = 1.0;
    let fit = transform.scale.x * ui_scale_value.max(0.1);
    let reference = Vec2::new((viewport.x / fit).min(1080.), viewport.y / fit);
    let party_line = signature(
        &career,
        &session,
        &card,
        &party,
        locale.as_deref(),
        ui_scale_value,
        viewport,
    );
    let offer = update.as_ref().and_then(|update| update.offer(&session));
    // A party invite is time-bound: it keeps the banner slot first.
    let update_banner = match &offer {
        Some(crate::update::UpdateOffer::Available { version, .. })
            if party_line.invite.is_none() =>
        {
            Some(version.clone())
        }
        _ => None,
    };
    let required = match &offer {
        Some(crate::update::UpdateOffer::Required { latest, link }) => {
            Some((latest.clone(), link.is_some()))
        }
        _ => None,
    };
    // Protect progress (LR-18) waits for a free banner slot.
    let protect_banner = party_line.invite.is_none()
        && update_banner.is_none()
        && crate::career::protection::home_card(&career, prompt.as_deref());
    let announcement = news.as_ref().and_then(|n| n.visible.as_ref()).filter(|_| {
        required.is_none()
            && session.compatibility_issue.is_none()
            && session.directory_notice.is_none()
            && !can_resume
    });
    let has_banner = party_line.invite.is_some()
        || update_banner.is_some()
        || protect_banner
        || announcement.is_some();
    let (status, status_color) = connection_line(&session);
    let profile = career.view.profile.clone();
    let last_mode = crate::platform::settings_directory()
        .and_then(|dir| std::fs::read_to_string(dir.join("last-played-mode")).ok());
    let primary = if can_resume || required.is_some() || party_line.party.is_some() {
        HomeAction::Play
    } else {
        suggested_mode(
            last_mode.as_deref(),
            party_line.matches == 0,
            party_line.local_modes_available,
            party_line.public_matchmaking
                && session.is_connected()
                && session.directory_notice.is_none()
                && session.compatibility_issue.is_none(),
            party_line.ranked_season_open != Some(false)
                && profile.as_ref().is_some_and(|p| p.ranked_unlocked()),
        )
    };
    let online = session.is_connected()
        && required.is_none()
        && session.directory_notice.is_none()
        && session.compatibility_issue.is_none();
    let can_rank = party_line.ranked_season_open != Some(false)
        && profile.as_ref().is_some_and(|p| p.ranked_unlocked());
    let menu = modes.as_deref().copied().unwrap_or_default();
    let primary = if can_resume || required.is_some() {
        HomeAction::Play
    } else {
        available_mode(
            menu.selected,
            if party_line.party.is_some() {
                HomeAction::Play
            } else {
                primary
            },
            party_line.local_modes_available && party_line.party.is_none(),
            online,
            party_line.public_matchmaking,
            can_rank,
        )
    };
    let emphasis = |action| {
        if primary == action {
            ButtonKind::Primary
        } else {
            ButtonKind::Secondary
        }
    };
    let last_match = career
        .view
        .last_result
        .as_ref()
        .map(|result| last_match_line(result, career.public_profile_id.as_deref()));
    commands
        .spawn((
            widgets::screen_root(AppScreen::Home, "HomeScreen"),
            HomeRoot,
        ))
        .insert((canvas, transform, BackgroundColor(Color::NONE)))
        .with_children(|root| {
            let mobile = platform.is_mobile();
            let side = home_control_size(48., mobile, fit);
            let quiet_offline = session.compatibility_verdict()
                == Some(crate::net::CompatibilityVerdict::Unverified)
                && party_line.local_modes_available
                && !session.is_connected();
            let admission = required.is_some()
                || session.directory_notice.is_some()
                || (session.compatibility_issue.is_some() && !quiet_offline);
            let crowded = has_banner || admission || fit < 0.84;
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
                crate::contour_badge::spawn(buttons, connection);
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
                        Name::new("HomeConnectionPill"),
                    ))
                    .with_children(|pill| {
                        let (status, status_color) = if quiet_offline {
                            (tr("career.presence.offline").to_owned(), GOLD)
                        } else {
                            (status, status_color)
                        };
                        pill.spawn(terrace::icon(
                            Glyph::Signal,
                            15.,
                            if online { MINT } else { status_color },
                        ));
                        pill.spawn((
                            widgets::label(status, 12., if online { PAPER } else { status_color }),
                            Name::new("HomeConnectionStatus"),
                        ));
                    });
                spawn_home_utilities(buttons, mobile, fit, offers_connection);
            });
            spawn_home_identity(
                root,
                &career.nickname,
                profile.as_ref(),
                card.display_portrait(&thumbnails, face.profile_photo()),
                side,
            );
            let base = if phone {
                (20. / fit).max(21.)
            } else {
                reference.y * 0.065
            };
            spawn_showcase(
                root,
                card.main_class,
                preview_image,
                reference,
                side,
                base,
                crowded,
            );
            let play_label = match &party_line.party {
                Some((size, _, true)) => trf("home.play.party", &[("size", size)]),
                Some(_) => tr("home.play.party_lobby").to_owned(),
                _ => tr("home.play.play").to_owned(),
            };
            let download = required.as_ref().is_some_and(|(_, link)| *link) && !can_resume;
            spawn_match_entry(
                root,
                side,
                base,
                HomeEntry {
                    primary,
                    play_label,
                    can_resume,
                    download,
                    party: party_line.party.is_some(),
                    disabled: !can_resume && !download && !local_mode(primary) && !online,
                },
            );
            if !can_resume {
                let side = home_control_size(46., platform.is_mobile(), fit);
                root.spawn((
                            Node {
                                position_type: PositionType::Absolute,
                                left: Val::Px(-reference.x),
                                top: Val::Px(-reference.y),
                                width: Val::Px(reference.x * 3.),
                                height: Val::Px(reference.y * 3.),
                                display: if menu.open {
                                    Display::Flex
                                } else {
                                    Display::None
                                },
                                align_items: AlignItems::Center,
                                justify_content: JustifyContent::Center,
                                ..default()
                            },
                            BackgroundColor(crate::ui::theme::BACKDROP.with_alpha(0.82)),
                            ModalRoot(ModalId::GameMode),
                            GlobalZIndex(ModalId::GameMode.layer()),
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
                                if quiet_offline{spawn_compatibility_detail(sheet,&session,true,mobile,fit);}
                                if party_line.local_modes_available && party_line.party.is_none() {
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
                                                && !party_line.public_matchmaking
                                            {
                                                continue;
                                            }
                                            let name = if action == HomeAction::Ranked
                                                && party_line.ranked_season_open == Some(false)
                                            {
                                                tr("home.ranked.between_seasons").to_owned()
                                            } else if action == HomeAction::Ranked
                                                && let Some(p) = profile.as_ref()
                                            {
                                                if p.ranked_unlocked() {
                                                    trf("home.ranked.rating", &[("rating", &p.rating)])
                                                } else {
                                                    trf(
                                                        "home.ranked.locked",
                                                        &[
                                                            ("played", &p.completed_public_matches),
                                                            (
                                                                "total",
                                                                &shared::career::RANKED_REQUIRED_PUBLIC_MATCHES,
                                                            ),
                                                        ],
                                                    )
                                                }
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
                                                emphasis(action),
                                                (action == primary).then_some(Icon::NavCheck),
                                                action,
                                                id.into(),
                                                (),
                                            );
                                            let disabled = if local_mode(action) {
                                                !party_line.local_modes_available || party_line.party.is_some()
                                            } else {
                                                !online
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

            spawn_home_links(root, fit, reference, crowded, last_match.as_deref());
            if admission {
                // Long admission/update copy has its own left-hand slot. It
                // cannot displace Offline practice onto the bottom navigation.
                root.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(HOME_INSET * unit),
                        top: Val::Px(84.0 * unit),
                        width: Val::Px(300.0 * unit),
                        flex_direction: FlexDirection::Column,
                        ..default()
                    },
                    Name::new("HomeAdmissionNotice"),
                ))
                .with_children(|notice| {
                    if let Some((latest, link)) = &required {
                        spawn_update_required(notice, latest.as_deref(), *link, true, unit);
                    } else {
                        spawn_compatibility_detail(
                            notice,
                            &session,
                            true,
                            platform.is_mobile(),
                            fit,
                        );
                    }
                });
            } else if let Some((party_id, from)) = &party_line.invite {
                spawn_invite_banner(root, *party_id, from, phone, platform.is_mobile(), fit);
            } else if let Some(version) = &update_banner {
                spawn_update_banner(root, version, phone, platform.is_mobile(), fit);
            } else if protect_banner {
                spawn_protect_banner(root, phone, platform.is_mobile(), fit);
            } else if let Some((id, message)) = announcement {
                announcements::banner(root, *id, message, phone, platform.is_mobile(), fit);
            }
        });
}

fn spawn_showcase(
    root: &mut ChildSpawnerCommands,
    hero: shared::HeroClass,
    preview_image: Handle<Image>,
    reference: Vec2,
    side: f32,
    base: f32,
    crowded: bool,
) {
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
        Name::new("HomeShowcase"),
        Pickable::IGNORE,
    ))
    .with_children(|stage| {
        stage.spawn((
            ImageNode::new(preview_image),
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(poster_h * 0.977 - model_h * super::preview::PREVIEW_GROUND_ANCHOR),
                width: Val::Px(model_h * 460. / 620.),
                height: Val::Px(model_h),
                ..default()
            },
            Name::new("HomeShowcaseImage"),
            super::preview::InteractivePreview,
            super::stage_art::StageModel,
            Pickable::IGNORE,
        ));
        super::stage_art::poster(stage);
    });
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

struct HomeEntry {
    primary: HomeAction,
    play_label: String,
    can_resume: bool,
    download: bool,
    party: bool,
    disabled: bool,
}

fn spawn_match_entry(root: &mut ChildSpawnerCommands, side: f32, base: f32, entry: HomeEntry) {
    let HomeEntry {
        primary,
        play_label,
        can_resume,
        download,
        party,
        disabled,
    } = entry;
    root.spawn((
        Node {
            position_type: PositionType::Absolute,
            right: Val::Px(HOME_INSET),
            bottom: Val::Px(base),
            width: Val::Px(224.),
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(6.),
            ..default()
        },
        Name::new("HomePlayColumn"),
    ))
    .with_children(|column| {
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
                    AccessibleLabel(trf(
                        "home.modes.label",
                        &[("mode", &mode), ("context", &context)],
                    )),
                ))
                .with_children(|b| {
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
                                TextStyle::keep_case(TextRole::Label)
                                    .sized(Metric::new(size, size)),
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
                });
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
    });
}

fn spawn_home_identity(
    root: &mut ChildSpawnerCommands,
    fallback: &str,
    profile: Option<&shared::career::ProfileSummary>,
    portrait: Option<Handle<Image>>,
    side: f32,
) {
    let side = side.max(54.);
    let name = profile.map_or(fallback, |p| p.nickname.as_str());
    let level = profile.map_or(1, shared::career::ProfileSummary::level);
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
        if let Some(image) = portrait {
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
                row_gap: Val::Px(2.),
                ..default()
            },
            Name::new("HomeIdentityText"),
        ))
        .with_children(|text| {
            text.spawn((
                Text::new(super::lobby::plate_name(name, 200., 16.)),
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
                    widgets::label(rating_line(profile), 12., Color::srgb(0.82, 0.94, 0.96)),
                    Name::new("HomeRating"),
                ));
            });
        });
    });
}

fn spawn_home_links(
    root: &mut ChildSpawnerCommands,
    fit: f32,
    size: Vec2,
    crowded: bool,
    last: Option<&str>,
) {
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

/// The career view arrives over the network after the screen is already up, so
/// the screen rebuilds itself when the facts it renders change.
fn refresh_home(
    mut commands: Commands,
    career: Res<CareerClient>,
    session: Res<ClientSession>,
    card: Res<ProfileCard>,
    (thumbnails, face): (Res<AvatarThumbnails>, Res<FacePicture>),
    preview: ResMut<super::preview::AvatarPreview>,
    platform: Res<crate::ui::UiPlatform>,
    ui_scale: Option<Res<UiScale>>,
    party: Res<crate::party::PartyClient>,
    roots: Query<Entity, With<HomeRoot>>,
    locale: Option<Res<Locale>>,
    mut last: Local<Option<HomeSignature>>,
    windows: Query<&Window, With<bevy::window::PrimaryWindow>>,
    resume: Option<Res<crate::net::recovery::ResumeMatchState>>,
    connection: Option<Res<crate::connection_profile::ActiveConnection>>,
    // Grouped: a system takes at most 16 parameters.
    (update, prompt, news, modes): (
        Option<Res<crate::update::ClientUpdate>>,
        Option<Res<crate::career::protection::ProtectPrompt>>,
        Option<Res<News>>,
        Option<Res<ModeMenu>>,
    ),
) {
    let mut current = signature(
        &career,
        &session,
        &card,
        &party,
        locale.as_deref(),
        ui_scale.as_ref().map_or(1.0, |scale| scale.0),
        windows.single().map_or(Vec2::new(1280.0, 720.0), |w| {
            Vec2::new(w.width(), w.height())
        }),
    );
    current.resume_available = resume.as_ref().is_some_and(|resume| resume.saved.is_some());
    current.mode = modes.as_deref().copied().unwrap_or_default();
    current.news = news.as_ref().and_then(|n| n.visible.clone());
    current.update = update.as_ref().and_then(|update| update.offer(&session));
    current.protect = crate::career::protection::home_card(&career, prompt.as_deref());
    current.preferred_skin = face.preferred_skin(card.main_class).map(str::to_owned);
    current.portrait = card
        .display_portrait(&thumbnails, face.profile_photo())
        .map(|image| image.id());
    if last.as_ref() == Some(&current) {
        return;
    }
    *last = Some(current);
    let Ok(root) = roots.single() else {
        return;
    };
    commands
        .entity(root)
        .despawn_related::<Children>()
        .despawn();
    spawn_home(
        commands,
        career,
        session,
        card,
        (thumbnails, face),
        preview,
        platform,
        ui_scale,
        party,
        locale,
        windows,
        resume,
        connection,
        update,
        prompt,
        (news, modes),
    );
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
    session: &ClientSession,
    phone: bool,
    mobile: bool,
    fit: f32,
) {
    parent.spawn((
        widgets::label(
            crate::net::link_status(session)
                .detail()
                .unwrap_or_default(),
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
    if session.directory_notice.is_some() && crate::net::link_status(session).can_retry() {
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

    #[test]
    fn compact_home_photo_and_rating_are_separate_touch_targets() {
        use crate::ui::test_id::harness;
        let mut app = harness::kit_app();
        app.add_ui_action::<HomeAction>();
        harness::spawn_ui(app.world_mut(), |root| {
            spawn_home_identity(root, "Player", None, None, 48.);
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
            let fit = home_canvas(true, viewport, 1.).2.scale.x;
            let mut app = harness::kit_app();
            harness::spawn_ui(app.world_mut(), |root| {
                spawn_home_utilities(root, true, fit, true);
                spawn_home_identity(root, "Player", None, None, 54.);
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
            let (phone, node, transform) = home_canvas(true, viewport, 1.0);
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
                let (_, canvas, transform) = home_canvas(true, viewport, scale);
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
            .add_systems(Startup, spawn_home);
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
                .add_systems(Startup, spawn_home);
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
            .add_systems(Startup, spawn_home)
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
                    (home_actions, refresh_home).chain().after(UiSet::Dispatch),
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
            app.add_systems(Startup, spawn_home);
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
            .add_systems(Startup, (spawn_home_backdrop, spawn_home))
            .add_systems(Update, refresh_home);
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
            .add_systems(Startup, spawn_home)
            .add_systems(
                Update,
                (home_actions, refresh_home).chain().after(UiSet::Dispatch),
            );
        app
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
