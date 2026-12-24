//! Opt-in screenshot capture of the front-end shell.
//!
//! This proves the screens actually render and stay inside a 1280x720 window
//! (the smallest resolution the playtest audit flagged for clipping). It drives
//! the real screens, not fixtures: only the career view behind the profile card
//! is stubbed, exactly like the career UI harness does.

use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

use crate::ui::Button;
use bevy::{
    app::AppExit,
    prelude::*,
    render::view::screenshot::{Screenshot, ScreenshotCaptured, save_to_disk},
    ui::FocusPolicy,
    window::PrimaryWindow,
};

use crate::frontend::{AppScreen, ScreenDriverPaused, preview::AvatarPreview};

mod avatar;
mod face;
mod gallery;
mod hero;
mod party;

/// Frames each screen is given to lay out. The collection also waits for a
/// glTF to load, so it gets its own budget.
const SETTLE_FRAMES: u32 = 32;
const COLLECTION_SETTLE_FRAMES: u32 = 240;

const VIEWS: [(&str, AppScreen, &str); 14] = [
    ("01-home.png", AppScreen::Home, "HomeScreen"),
    ("02-profile-card.png", AppScreen::Card, "CardScreen"),
    (
        "03-collection.png",
        AppScreen::Collection,
        "CollectionScreen",
    ),
    (
        "04-hero-select.png",
        AppScreen::HeroSelect,
        "TeamSelectOverlay",
    ),
    ("05-searching.png", AppScreen::Searching, "SearchingScreen"),
    ("06-loading.png", AppScreen::Loading, "LoadingScreen"),
    ("07-post-match.png", AppScreen::PostMatch, "PostMatchScreen"),
    ("08-menu.png", AppScreen::Home, "PauseMenuPanel"),
    ("09-settings-sound.png", AppScreen::Home, "PauseMenuPanel"),
    (
        "10-settings-graphics.png",
        AppScreen::Home,
        "PauseMenuPanel",
    ),
    ("11-server.png", AppScreen::Home, "ServerEntryPanel"),
    ("12-home-help.png", AppScreen::Home, "HelpOverlayRoot"),
    ("13-home-help-closed.png", AppScreen::Home, "HomeScreen"),
    ("14-party-lobby.png", AppScreen::Lobby, "LobbyScreen"),
];

pub(crate) struct FrontendQaPlugin;

impl Plugin for FrontendQaPlugin {
    fn build(&self, app: &mut App) {
        let Some(directory) = std::env::var_os("OMOBA_FRONTEND_QA_OUTPUT")
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
        else {
            return;
        };
        if std::env::var("OMOBA_GALLERY_QA").as_deref() == Ok("1") {
            gallery::register(app, directory);
            return;
        }
        if std::env::var_os("OMOBA_HERO_QA").is_some() {
            hero::register(app, directory);
            return;
        }
        if std::env::var("OMOBA_PARTY_QA").as_deref() == Ok("1") {
            app.add_plugins(party::PartyQaPlugin { directory });
            return;
        }
        if std::env::var("OMOBA_AVATAR_QA").is_ok_and(|value| value == "1") {
            app.add_plugins(avatar::AvatarQaPlugin { directory });
            return;
        }
        if std::env::var("OMOBA_FACE_PICTURE_QA").as_deref() == Ok("1") {
            face::register(app, directory);
            return;
        }
        if std::env::var("OMOBA_FRONTEND_QA_FLOW").is_ok_and(|value| value == "1") {
            // Live-flow capture owns the screens instead of this harness.
            app.add_plugins(super::frontend_flow_qa::FrontendFlowQaPlugin);
            return;
        }
        let dimension = |name: &str, fallback| {
            std::env::var(name)
                .ok()
                .and_then(|value| value.parse::<u32>().ok())
                .unwrap_or(fallback)
                .clamp(200, 3840)
        };
        app.insert_resource(FrontendQa {
            directory,
            started: Instant::now(),
            pixels: UVec2::new(
                dimension("OMOBA_QA_WIDTH", 1280),
                dimension("OMOBA_QA_HEIGHT", 720),
            ),
            stage: if std::env::var("OMOBA_READY_CHECK_QA").as_deref() == Ok("1") {
                4
            } else if std::env::var("OMOBA_SERVER_ENTRY_QA").as_deref() == Ok("1")
                && crate::connection_profile::selectable()
            {
                10
            } else {
                0
            },
            applied_stage: None,
            settled: 0,
            in_flight: false,
            readbacks: Vec::new(),
            captures: Vec::new(),
            finished: false,
        })
        .insert_resource(bevy::winit::WinitSettings::continuous())
        // The capture drives the screens itself; the session must not pull a
        // screen away (the search screen has no real queue entry behind it).
        .insert_resource(ScreenDriverPaused(true))
        .add_systems(Startup, (watermark, result_fixture_label))
        .add_systems(
            PreUpdate,
            prepare_help_buttons.after(bevy::ui::UiSystems::Focus),
        )
        .add_systems(Update, accept_party_invite)
        .add_systems(
            Update,
            seed_home_fixture
                .after(crate::net::ClientNetPipeline::ApplySnapshot)
                .before(crate::frontend::home::HomeViews),
        )
        .add_systems(
            Update,
            seed_ready_fixture
                .after(crate::net::SessionReactions)
                .before(crate::frontend::searching::SearchingViews),
        )
        .add_systems(
            Update,
            drive
                .after(crate::pause_menu::PauseMenuSet::Close)
                .before(crate::pause_menu::PauseMenuSet::Visuals),
        )
        .add_systems(
            PostUpdate,
            observe
                .after(bevy::ui::UiSystems::Layout)
                .after(bevy::transform::TransformSystems::Propagate),
        );
    }
}

#[derive(Resource)]
struct FrontendQa {
    directory: PathBuf,
    started: Instant,
    pixels: UVec2,
    stage: usize,
    applied_stage: Option<usize>,
    settled: u32,
    in_flight: bool,
    readbacks: Vec<usize>,
    captures: Vec<serde_json::Value>,
    finished: bool,
}

impl FrontendQa {
    fn settle_target(&self) -> u32 {
        if matches!(
            VIEWS[self.stage].1,
            AppScreen::Collection | AppScreen::Lobby
        ) {
            COLLECTION_SETTLE_FRAMES
        } else {
            SETTLE_FRAMES
        }
    }
}

#[derive(Component)]
struct Shot(usize);

fn prepare_help_buttons(
    qa: Res<FrontendQa>,
    help: Res<crate::help_overlay::HelpOverlayVisible>,
    mut buttons: crate::qa::TestIdPresses,
) {
    if qa.finished || qa.applied_stage != Some(qa.stage) {
        return;
    }
    let wanted = match qa.stage {
        11 if !help.0 => "PhoneHelpButton",
        12 if help.0 => "HelpDismissButton",
        _ => return,
    };
    buttons.press(wanted);
}

fn watermark(mut commands: Commands) {
    // Showcase captures record the offline-shell provenance in their manifest
    // instead of burning it into the published frame.
    if std::env::var("OMOBA_QA_CLEAN_FRAME").is_ok_and(|value| value == "1") {
        return;
    }
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            top: Val::Px(2.0),
            right: Val::Px(8.0),
            ..default()
        },
        Text::new("QA CAPTURE · offline shell, no live match"),
        TextFont {
            font_size: (8.0).into(),
            ..default()
        },
        TextColor(Color::WHITE),
        BackgroundColor(Color::BLACK),
        FocusPolicy::Pass,
        ZIndex(300),
        Name::new("FrontendQaWatermark"),
    ));
}

/// Marks the result screen capture as a layout fixture (post-match.md: no
/// match, no Victory, no result behind it), also in clean frames.
#[derive(Component)]
struct ResultFixtureLabel;

fn result_fixture_label(mut commands: Commands) {
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            top: Val::Px(12.0),
            right: Val::Px(12.0),
            padding: UiRect::axes(Val::Px(6.0), Val::Px(2.0)),
            display: Display::None,
            ..default()
        },
        Text::new("07-result-fixture · layout only"),
        TextFont {
            font_size: (11.0).into(),
            ..default()
        },
        TextColor(Color::srgb(1.0, 0.8, 0.3)),
        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.7)),
        FocusPolicy::Pass,
        ZIndex(300),
        ResultFixtureLabel,
        Name::new("FrontendQaResultFixture"),
    ));
}

fn seed_ready_fixture(
    mut commands: Commands,
    mut session: ResMut<crate::net::ClientSession>,
    mut matchmaking: ResMut<crate::match_service::MatchServiceClient>,
    mut career: ResMut<crate::career::CareerClient>,
) {
    if std::env::var("OMOBA_READY_CHECK_QA").as_deref() == Ok("1") {
        // The disconnected status must win in the real UI. Like the fair-play
        // fixtures, detach the transport for this presentation-only sample.
        session.hold_presentation_fixture(&mut commands);
        career.view.storage_enabled = true;
        career.view.error = None;
        career.view.error_code = None;
        matchmaking.active = true;
        matchmaking.preference = shared::match_service::MatchPreference::Ranked;
        career.view.match_service_request_id = Some(0);
        career.view.match_service = Some(shared::match_service::MatchServiceView::ReadyCheck {
            check_id: "qa-only".into(),
            preference: shared::match_service::MatchPreference::Ranked,
            accepted: false,
            accepted_count: 6,
            needed: 10,
            remaining_secs: 15,
        });
    }
}

/// The returning-player capture has no live account. A known admitted profile
/// is a render fixture only; no key, server admission or career credit is made.
fn seed_home_fixture(mut career: ResMut<crate::career::CareerClient>) {
    if std::env::var("OMOBA_HOME_ONLY_QA").as_deref() != Ok("1")
        || std::env::var("OMOBA_PUBLIC_MVP_QA").as_deref() != Ok("1")
    {
        return;
    }
    let mut profile = shared::career::ProfileSummary::new("qa-render-only".into(), "Игрок".into());
    profile.rating = 1234;
    profile.completed_public_matches = std::env::var("OMOBA_HOME_COMPLETED_PUBLIC_QA")
        .ok()
        .and_then(|value| value.parse::<u32>().ok())
        .filter(|count| *count <= 10)
        .unwrap_or(10);
    profile.rated_matches = 19;
    profile.matches_played = 19;
    profile.wins = 10;
    profile.losses = 9;
    profile.progression_xp = 1900;
    super::ranked_fixture::apply_profile(&mut profile);
    career.view.ranked_season_open = super::ranked_fixture::season_open_hint();
    career.view.profile = Some(profile);
    career.view.storage_enabled = true;
    career.view.error = None;
    career.view.error_code = None;
    career.view.match_service = Some(shared::match_service::MatchServiceView::Idle);
    career.protection.status = Some(shared::device_account::AccountProtection {
        recovery_codes_remaining: 8,
        active_devices: 1,
        ..default()
    });
}

fn drive(
    session: Res<crate::net::ClientSession>,
    mut qa: ResMut<FrontendQa>,
    screen: Res<State<AppScreen>>,
    mut next: ResMut<NextState<AppScreen>>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
    mut pause: ResMut<crate::pause_menu::PauseMenuState>,
    mut settings_tab: ResMut<crate::pause_menu::SelectedSettingsTab>,
    server: Option<ResMut<crate::mobile_ui::ServerEntry>>,
    connection: Option<Res<crate::connection_profile::ActiveConnection>>,
    mut scrolls: Query<(crate::qa::QaName, &ComputedNode, &mut ScrollPosition)>,
    mut career: ResMut<crate::career::CareerClient>,
    mut fixture_labels: Query<&mut Node, With<ResultFixtureLabel>>,
) {
    for mut node in &mut fixture_labels {
        let display = if VIEWS
            .get(qa.stage)
            .is_some_and(|view| view.1 == AppScreen::PostMatch)
        {
            Display::Flex
        } else {
            Display::None
        };
        if node.display != display {
            node.display = display;
        }
    }
    if qa.finished || qa.stage >= VIEWS.len() {
        return;
    }
    if std::env::var("OMOBA_PUBLIC_MVP_QA").as_deref() == Ok("1") {
        career.view.match_service = Some(shared::match_service::MatchServiceView::Idle);
    }
    if let Ok(mut window) = windows.single_mut()
        && (window.resolution.physical_width() != qa.pixels.x
            || window.resolution.physical_height() != qa.pixels.y)
    {
        window.resolution.set_scale_factor_override(Some(1.0));
        window
            .resolution
            .set_physical_resolution(qa.pixels.x, qa.pixels.y);
    }
    // Only this explicitly enabled screenshot harness drives the modal fixture.
    // The production modal visibility, scrolling and input gates still render it.
    pause.open = (7..=9).contains(&qa.stage);
    pause.in_settings = (8..=9).contains(&qa.stage);
    settings_tab.0 = if qa.stage == 9 {
        crate::pause_menu::SettingsTab::Graphics
    } else {
        crate::pause_menu::SettingsTab::Sound
    };
    if let Some(mut server) = server {
        if qa.stage == 10 && !server.open {
            crate::mobile_ui::open_connection_panel(&mut server, &session, connection.as_deref());
        } else if qa.stage != 10 {
            server.open = false;
        }
    }
    for (name, node, mut scroll) in &mut scrolls {
        if name.as_str() == "PauseMenuSettingsSection" {
            scroll.y = if qa.stage == 9 {
                ((node.content_size().y - node.size().y) * node.inverse_scale_factor()).max(0.0)
            } else {
                0.0
            };
        }
    }
    let wanted = VIEWS[qa.stage].1;
    if qa.applied_stage != Some(qa.stage) {
        if *screen.get() != wanted {
            next.set(wanted);
            return;
        }
        qa.applied_stage = Some(qa.stage);
        qa.settled = 0;
    }
}

/// `OMOBA_FRONTEND_QA_ACCEPT_PARTY=1`: on the lobby stage, accept the first
/// pending party invite (from a scripted friend on the same server) so the
/// capture shows a real two-member line-up.
fn accept_party_invite(
    qa: Res<FrontendQa>,
    party: Res<crate::party::PartyClient>,
    mut requests: MessageWriter<crate::net::NetworkCommand>,
    mut sent: Local<bool>,
) {
    if *sent
        || std::env::var("OMOBA_FRONTEND_QA_ACCEPT_PARTY").as_deref() != Ok("1")
        || VIEWS
            .get(qa.stage)
            .is_none_or(|view| view.1 != AppScreen::Lobby)
    {
        return;
    }
    if let Some(invite) = party.view.invites.first() {
        requests.write(crate::net::NetworkCommand::Party(
            shared::party::PartyCommand::Accept {
                party_id: invite.party_id,
            },
        ));
        *sent = true;
    }
}

fn fits(min: Vec2, size: Vec2, viewport: Vec2) -> bool {
    size.x > 0.0
        && size.y > 0.0
        && min.cmpge(-Vec2::ONE).all()
        && (min + size).cmple(viewport + Vec2::ONE).all()
}

fn fail(qa: &mut FrontendQa, reason: &str, exit: &mut MessageWriter<AppExit>) {
    qa.finished = true;
    let _ = std::fs::create_dir_all(&qa.directory);
    let value = serde_json::json!({
        "status": "failed",
        "reason": reason,
        "stage": qa.stage,
        "captures": qa.captures,
    });
    let _ = std::fs::write(
        qa.directory.join("qa-failure.json"),
        serde_json::to_vec_pretty(&value).unwrap(),
    );
    error!("FRONTEND_QA failed: {reason}");
    exit.write(AppExit::error());
}

fn observe(
    surface: Option<Res<crate::qa::offscreen::Surface>>,
    mut commands: Commands,
    mut qa: ResMut<FrontendQa>,
    screen: Res<State<AppScreen>>,
    preview: Res<AvatarPreview>,
    ui_scale: Res<UiScale>,
    mobile: Res<crate::mobile_controls::MobileControls>,
    windows: Query<(Entity, &Window), With<PrimaryWindow>>,
    nodes: Query<(
        crate::qa::QaName,
        &ComputedNode,
        &UiGlobalTransform,
        Option<&InheritedVisibility>,
        Option<&ZIndex>,
    )>,
    buttons: Query<crate::qa::QaName, With<Button>>,
    preview_cameras: Query<&Camera, With<crate::frontend::preview::PreviewCamera>>,
    career: Res<crate::career::CareerClient>,
    text: Query<(&Name, &Text)>,
    mut exit: MessageWriter<AppExit>,
) {
    if qa.finished {
        return;
    }
    if qa.started.elapsed() > Duration::from_secs(180) {
        let reason = format!(
            "180-second capture deadline (profile={}, preview={:?})",
            career.view.profile.is_some(),
            preview.status
        );
        fail(&mut qa, &reason, &mut exit);
        return;
    }
    if qa.in_flight {
        if !qa.readbacks.contains(&qa.stage)
            || !qa
                .directory
                .join(VIEWS[qa.stage].0)
                .metadata()
                .is_ok_and(|file| file.len() > 32)
        {
            return;
        }
        qa.stage += 1;
        // Production builds have no connection panel to capture.
        if qa.stage == 10 && !crate::connection_profile::selectable() {
            qa.stage += 1;
        }
        if std::env::var("OMOBA_PLAYTEST_UI_QA").as_deref() == Ok("1") {
            while qa.stage < VIEWS.len() && ![0, 1, 2, 6, 7, 11, 12, 13].contains(&qa.stage) {
                qa.stage += 1;
            }
        }
        qa.in_flight = false;
        qa.applied_stage = None;
        if std::env::var("OMOBA_SERVER_ENTRY_QA").as_deref() == Ok("1")
            || std::env::var("OMOBA_HOME_ONLY_QA").as_deref() == Ok("1")
            || std::env::var("OMOBA_READY_CHECK_QA").as_deref() == Ok("1")
        {
            qa.stage = VIEWS.len();
        } else if qa.stage == 11 && !mobile.enabled {
            // The shared server editor is available on desktop too; phone help
            // transitions still use phone-specific controls.
            qa.stage = VIEWS.len() - 1;
        }
        if qa.stage == VIEWS.len() {
            let summary = serde_json::json!({
                "status": "passed",
                "scenario": "frontend-shell",
                "version": env!("CARGO_PKG_VERSION"),
                "method": "Bevy ScreenshotCaptured + save_to_disk",
                "live_match_evidence": false,
                "manual_input_verified": false,
                "captures": qa.captures,
            });
            let saved = std::fs::write(
                qa.directory.join("qa-summary.json"),
                serde_json::to_vec_pretty(&summary).unwrap(),
            );
            qa.finished = true;
            if let Ok((entity, _)) = windows.single() {
                commands.entity(entity).despawn();
            }
            exit.write(if saved.is_ok() {
                AppExit::Success
            } else {
                AppExit::error()
            });
        }
        return;
    }
    if qa.applied_stage != Some(qa.stage) || *screen.get() != VIEWS[qa.stage].1 {
        return;
    }
    if std::env::var("OMOBA_READY_CHECK_QA").as_deref() == Ok("1")
        && !text.iter().any(|(name, label)| {
            name.as_str() == "SearchingStatus" && label.0.contains("6/10") && label.0.contains("15")
        })
    {
        // Correct controls alone do not prove the timer: a backend error may
        // have replaced the actual ready status. Wait for the complete state.
        return;
    }
    if qa.stage == 0
        && std::env::var("OMOBA_PUBLIC_MVP_QA").as_deref() == Ok("1")
        && career.view.profile.is_none()
    {
        return;
    }
    if qa.stage == 0
        && std::env::var("OMOBA_HOME_ONLY_QA").as_deref() == Ok("1")
        && !matches!(
            preview.status,
            crate::frontend::preview::PreviewStatus::Ready
                | crate::frontend::preview::PreviewStatus::NoAnimations
        )
    {
        return;
    }
    qa.settled += 1;
    if qa.settled < qa.settle_target() {
        return;
    }
    let Ok((_, window)) = windows.single() else {
        return;
    };
    let viewport = Vec2::new(
        window.resolution.physical_width() as f32,
        window.resolution.physical_height() as f32,
    );
    if viewport.as_uvec2() != qa.pixels {
        return;
    }
    let root_name = VIEWS[qa.stage].2;
    let mut root_fit = false;
    let mut root_bounds = None;
    let mut nodes_json = Vec::new();
    for (name, node, transform, inherited, z_index) in &nodes {
        let size = node.size() * transform.to_scale_angle_translation().0.abs();
        let min = transform.translation - size * 0.5;
        let visible = inherited.is_none_or(|visibility| visibility.get());
        if name.as_str() == root_name || (qa.stage == 3 && name.as_str() == "PracticePickerRoot") {
            root_fit = visible && fits(min, size, viewport);
            root_bounds = Some((min, size));
        }
        if name.as_str() == root_name
            || name.as_str().starts_with("Avatar")
            || name.as_str().starts_with("Home")
            || name.as_str().starts_with("Lobby")
            || name.as_str().starts_with("Card")
            || name.as_str().starts_with("Collection")
            || name.as_str().starts_with("Searching")
            || name.as_str().starts_with("PostMatch")
            || name.as_str().starts_with("Server")
            || name.as_str().starts_with("Connection")
            || name.as_str().starts_with("Help")
            || matches!(name.as_str(), "PhoneHelpButton" | "PhoneMenuButton")
            || name.as_str().starts_with("HeroSelect")
            || matches!(name.as_str(), "FindMatchButton")
            || name.as_str().starts_with("PauseMenu")
            || matches!(name.as_str(), "SettingsButton" | "BackButton")
        {
            nodes_json.push(serde_json::json!({
                "name": name.as_str(),
                "min": min.to_array(),
                "size": size.to_array(),
                "visible": visible,
                "z_index": z_index.map_or(0, |z| z.0),
            }));
        }
    }
    let required: &[&str] = match qa.stage {
        0 if mobile.enabled && viewport.y < 600.0 => &[
            "HomePlay",
            "HomeModePicker",
            "HomeFavorite",
            "HomeAccount",
            "HomeCollection",
            "HomeHistory",
            "HomeParty",
            "HomeRatingProfile",
            "HomeRating",
        ],
        0 => &[
            "HomePlay",
            "HomeModePicker",
            "HomeFavorite",
            "HomeCustomizeCard",
            "HomeAccount",
            "HomeCollection",
            "HomeHistory",
            "HomeParty",
        ],
        1 => &["CardBack", "CardOpenCollection"],
        2 if viewport.y < 600.0 => &["CollectionBack", "AvatarShowcase", "AvatarEquip"],
        2 => &[
            "CollectionBack",
            "AvatarAutoSpin",
            "AvatarShowcase",
            "AvatarEquip",
        ],
        3 => &["HeroSelectBack", "FindMatchButton"],
        4 if std::env::var("OMOBA_READY_CHECK_QA").as_deref() == Ok("1") => {
            &["SearchingAccept", "SearchingDecline"]
        }
        4 => &["SearchingCancel"],
        6 => &["PostMatchPlayAgain", "PostMatchBackToMenu"],
        7 if mobile.enabled => &[
            "PauseMenuResumeButton",
            "SettingsButton",
            "PauseMenuHelpButton",
        ],
        7 => &[
            "PauseMenuResumeButton",
            "SettingsButton",
            "PauseMenuHelpButton",
            "PauseMenuExitButton",
        ],
        8 => &[
            "PauseMenuAudioMasterControls",
            "PauseMenuAudioMusicControls",
        ],
        9 => &[
            "PauseMenuScaleControls",
            "PauseMenuResetGraphicsButton",
            "BackButton",
        ],
        // A contour build's connection panel (production builds skip stage 10).
        10 => &[
            "ConnectionProfileDev",
            "ConnectionProfileLocal",
            "ConnectionProfileCustom",
            "ConnectionUse",
            "ServerEntryClose",
        ],
        11 => &["HelpDismissButton"],
        12 if mobile.enabled && viewport.y < 600.0 => &[
            "HomePlay",
            "HomeAccount",
            "HomeCollection",
            "HomeHistory",
            "HomeParty",
        ],
        12 => &[
            "HomePlay",
            "HomeCustomizeCard",
            "HomeAccount",
            "HomeCollection",
            "HomeHistory",
            "HomeParty",
        ],
        13 => &["LobbyBack"],
        _ => &[],
    };
    let mut required = required.to_vec();
    if matches!(qa.stage, 0 | 12) {
        required.extend(if mobile.enabled {
            ["PhoneHelpButton", "PhoneMenuButton"]
        } else {
            ["HomeHelp", "HomeSettings"]
        });
    }
    let controls_fit = required.iter().all(|required| {
        nodes_json.iter().any(|record| {
            record["name"] == *required
                && record["visible"] == true
                && fits(
                    Vec2::new(
                        record["min"][0].as_f64().unwrap() as f32,
                        record["min"][1].as_f64().unwrap() as f32,
                    ),
                    Vec2::new(
                        record["size"][0].as_f64().unwrap() as f32,
                        record["size"][1].as_f64().unwrap() as f32,
                    ),
                    viewport,
                )
        })
    });
    // A control can fit the viewport yet be clipped by its parent panel.
    let menu_controls_fit_panel = qa.stage != 7
        || root_bounds.is_some_and(|(panel_min, panel_size)| {
            required.iter().all(|required| {
                nodes_json.iter().any(|record| {
                    let min = Vec2::new(
                        record["min"][0].as_f64().unwrap() as f32,
                        record["min"][1].as_f64().unwrap() as f32,
                    );
                    let size = Vec2::new(
                        record["size"][0].as_f64().unwrap() as f32,
                        record["size"][1].as_f64().unwrap() as f32,
                    );
                    record["name"] == *required
                        && record["visible"] == true
                        && fits(min - panel_min, size, panel_size)
                        && (!mobile.enabled || size.cmpge(Vec2::splat(44.0)).all())
                })
            })
        });
    let interactive: Vec<String> = buttons
        .iter()
        .map(|name| name.as_str().to_owned())
        .filter(|name| !name.is_empty())
        .collect();
    let help_transition_scale_correct = match qa.stage {
        11 => (ui_scale.0 - 1.0).abs() < 0.001,
        12 => (ui_scale.0 - 1.0).abs() < 0.001,
        _ => true,
    };
    let help_above_shell = qa.stage != 11
        || nodes_json
            .iter()
            .find(|node| node["name"] == "HelpOverlayRoot")
            .and_then(|node| node["z_index"].as_i64())
            .is_some_and(|help_z| {
                nodes_json
                    .iter()
                    .find(|node| node["name"] == "HomeScreen")
                    .and_then(|node| node["z_index"].as_i64())
                    .is_some_and(|home_z| help_z > home_z)
            });
    let record = serde_json::json!({
        "file": VIEWS[qa.stage].0,
        "screen": format!("{:?}", VIEWS[qa.stage].1),
        "root": root_name,
        "root_fits_viewport": root_fit,
        "required_controls": required,
        "required_controls_fit": controls_fit,
        "menu_controls_fit_panel": menu_controls_fit_panel,
        "help_transition_scale_correct": help_transition_scale_correct,
        "help_above_shell": help_above_shell,
        "production_help_button_transition": qa.stage >= 11,
        "ui_profile": if mobile.enabled { "Mobile" } else { "Desktop" },
        "ui_scale": ui_scale.0,
        "pixels": viewport.to_array(),
        "buttons": interactive,
        "modal_fixture": qa.stage >= 7,
        "preview_avatar": preview.slug,
        "preview_status": format!("{:?}", preview.status),
        "preview_camera_active": preview_cameras.iter().any(|camera| camera.is_active),
        "preview_clips": preview.clips.iter().map(|clip| clip.name.clone()).collect::<Vec<_>>(),
        "nodes": nodes_json,
    });
    qa.captures.push(record);
    if !root_fit
        || !controls_fit
        || !menu_controls_fit_panel
        || !help_transition_scale_correct
        || !help_above_shell
    {
        fail(
            &mut qa,
            "screen root or essential controls are missing or leave their viewport/panel",
            &mut exit,
        );
        return;
    }
    if std::fs::create_dir_all(&qa.directory).is_err() {
        fail(&mut qa, "cannot create capture directory", &mut exit);
        return;
    }
    let stage = qa.stage;
    commands
        .spawn((
            crate::qa::offscreen::screenshot(surface.as_deref().map(|s| &s.image)),
            Shot(stage),
        ))
        .observe(save_to_disk(qa.directory.join(VIEWS[stage].0)))
        .observe(readback);
    qa.in_flight = true;
}

fn has_rendered_rgba_pixels(bytes: &[u8]) -> bool {
    bytes
        .chunks_exact(4)
        .any(|pixel| pixel[..3].iter().any(|&value| value != 0))
}

fn readback(
    captured: On<ScreenshotCaptured>,
    shots: Query<&Shot>,
    mut qa: ResMut<FrontendQa>,
    mut exit: MessageWriter<AppExit>,
) {
    if let Ok(shot) = shots.get(captured.entity)
        && captured.image.width() == qa.pixels.x
        && captured.image.height() == qa.pixels.y
        && !qa.readbacks.contains(&shot.0)
    {
        if !captured
            .image
            .data
            .as_deref()
            .is_some_and(has_rendered_rgba_pixels)
        {
            fail(
                &mut qa,
                "capture has no rendered color pixels; unlock the display and verify renderer readiness",
                &mut exit,
            );
            return;
        }
        qa.readbacks.push(shot.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn black_or_alpha_only_readback_is_not_successful_visual_evidence() {
        for bytes in [
            vec![],
            vec![0; 16],
            vec![0, 0, 0, 255, 0, 0, 0, 255],
            vec![0, 0, 0, 1],
        ] {
            assert!(!has_rendered_rgba_pixels(&bytes));
        }
        assert!(has_rendered_rgba_pixels(&[
            0, 0, 0, 255, 240, 200, 160, 255
        ]));
    }

    #[test]
    fn every_captured_screen_has_a_distinct_file_and_root() {
        let mut files: Vec<&str> = VIEWS.iter().map(|(file, _, _)| *file).collect();
        files.sort_unstable();
        let before = files.len();
        files.dedup();
        assert_eq!(before, files.len());
        assert!(VIEWS.iter().all(|(_, _, root)| !root.is_empty()));
    }

    #[test]
    fn bounds_reject_clipped_and_empty_roots() {
        assert!(fits(Vec2::ZERO, Vec2::splat(10.0), Vec2::splat(10.0)));
        assert!(!fits(Vec2::ZERO, Vec2::ZERO, Vec2::splat(10.0)));
        assert!(!fits(
            Vec2::splat(5.0),
            Vec2::splat(10.0),
            Vec2::splat(10.0)
        ));
    }
}
