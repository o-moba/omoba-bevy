//! Front-end shell: the screens a player sees before and between matches.
//!
//! The client used to boot straight into the live map with the class/avatar
//! picker floating on top of it, so a player picked a hero inside a running
//! world. The shell introduces an explicit screen state machine:
//!
//! `Home -> HeroSelect -> Searching -> Loading -> InMatch -> PostMatch -> Home`
//!
//! `Home -> Lobby` groups a party; the leader's launch sends every member to
//! `HeroSelect` together (`crate::party`).
//!
//! Gameplay plugins keep running underneath; menu screens paint an opaque
//! full-screen root above them and [`crate::input_context`] treats every menu
//! screen as a modal so world input stays inert.
//!
//! The screens read their text from one dictionary namespace each (`home`,
//! `lobby`, `draft`, …); the shell's own text is in `frontend`.
// i18n-strict

pub(crate) mod boot;
pub mod card;
pub mod collection;
pub mod draft;
pub mod home;
pub mod loading;
pub mod lobby;
pub mod party_stage;
pub mod postmatch;
pub mod preview;
mod preview_interaction;
pub mod searching;
pub(crate) mod stage_art;
pub mod widgets;

use bevy::prelude::*;

use crate::net::{
    ClientSession, GameState, GameStateSnapshot, SessionEvent, SessionReactions, SessionUiCommand,
};
use crate::player::Player;

/// The screen the player is looking at. Menus and the match are mutually
/// exclusive: exactly one screen is active at a time.
#[derive(States, Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum AppScreen {
    /// Welcome screen: profile card, PLAY, navigation.
    #[default]
    Home,
    /// Party lobby: invite players, see the party's avatars, play together.
    Lobby,
    /// Profile card customization (main class, showcase avatar, accent).
    Card,
    /// Avatar collection with the 3D preview.
    Collection,
    /// Initial class/avatar selection before automatic team assignment.
    HeroSelect,
    /// Matchmaking search driven by `QueueView`.
    Searching,
    /// Shared team roster, intended roles and authoritative lock-in.
    Draft,
    /// Match found: the map is coming up.
    Loading,
    /// Live match; the shell is out of the way.
    InMatch,
    /// Result screen shown after the match ends.
    PostMatch,
}

impl AppScreen {
    /// Menu screens hide the world and block gameplay input.
    pub fn is_menu(self) -> bool {
        !matches!(self, Self::InMatch | Self::PostMatch)
    }
}

/// Screen change requested from code that cannot hold `NextState` (the
/// reaction to leaving a match, for example); applied at the start of the
/// next frame's `FrontendSet`.
#[derive(Resource, Default)]
pub struct PendingScreen(pub Option<AppScreen>);

/// Stops the session-driven screen transitions. Only the screenshot harness
/// sets this, so it can hold a screen that the live session would leave
/// immediately (the search screen without a real queue entry, for example).
#[derive(Resource, Default)]
pub struct ScreenDriverPaused(pub bool);

#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FrontendSet;

pub struct FrontendPlugin;

impl Plugin for FrontendPlugin {
    fn build(&self, app: &mut App) {
        app.init_state::<AppScreen>()
            .init_resource::<PendingScreen>()
            .init_resource::<ScreenDriverPaused>()
            .init_resource::<JoinNotice>()
            .add_systems(Startup, bypass_shell_for_automation)
            // The menus reconnect only once the region's legal documents are
            // accepted (LR-06).
            .add_systems(
                Update,
                retry_connection_from_menus.run_if(crate::legal::bound_and_accepted),
            )
            .add_systems(
                Update,
                scale_menus_to_the_window
                    .after(crate::pause_menu::PauseMenuSet::Visuals)
                    .in_set(crate::ui::viewport::ScaleMenus),
            )
            .add_systems(
                Update,
                (apply_pending_screen, drive_screen_from_session)
                    .chain()
                    .in_set(FrontendSet)
                    .after(crate::net::ClientNetPipeline::ApplySnapshot)
                    .before(crate::input_context::InputContextSet::Resolve),
            )
            .add_systems(Update, return_home_on_leave.in_set(SessionReactions))
            .add_plugins((
                widgets::FrontendWidgetsPlugin,
                home::HomeScreenPlugin,
                card::ProfileCardPlugin,
                collection::CollectionScreenPlugin,
                preview::AvatarPreviewPlugin,
                lobby::LobbyScreenPlugin,
                party_stage::PartyStagePlugin,
                searching::SearchingScreenPlugin,
                draft::DraftScreenPlugin,
                loading::LoadingScreenPlugin,
                postmatch::PostMatchScreenPlugin,
            ));
    }
}

/// Headless evidence runs and the screenshot harnesses expect the old
/// "boot straight into the world" behaviour, so the shell steps aside for
/// them. Decided once: the environment does not change under a running client.
pub fn automation_bypass() -> bool {
    static BYPASS: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *BYPASS.get_or_init(|| {
        bypass_for(
            std::env::vars_os()
                .filter(|(_, value)| !value.is_empty())
                .map(|(key, _)| key.to_string_lossy().into_owned()),
        )
    })
}

/// These harnesses exercise the actual menu controls as well as match states.
const SHELL_HARNESSES: [&str; 5] = [
    "OMOBA_FRONTEND_QA_OUTPUT",
    "OMOBA_RECOVERY_QA_OUTPUT",
    "OMOBA_DAGGER_QA_DIR",
    "OMOBA_EQUIPPED_SKILLS_QA_DIR",
    "OMOBA_FAIR_PLAY_QA_OUTPUT",
];

fn bypass_for(keys: impl Iterator<Item = String>) -> bool {
    keys.into_iter().any(|key| {
        key == "OMOBA_AUTOJOIN"
            || (key.starts_with("OMOBA_")
                && !SHELL_HARNESSES.contains(&key.as_str())
                && (key.ends_with("_QA_DIR") || key.ends_with("_QA_OUTPUT")))
    })
}

fn bypass_shell_for_automation(mut next: ResMut<NextState<AppScreen>>) {
    if crate::sandbox::requested() {
        next.set(if crate::sandbox::launch().hero.is_some() {
            AppScreen::InMatch
        } else {
            AppScreen::HeroSelect
        });
    } else if automation_bypass() {
        next.set(AppScreen::InMatch);
    }
}

fn apply_pending_screen(
    mut pending: ResMut<PendingScreen>,
    mut next: ResMut<NextState<AppScreen>>,
) {
    if let Some(screen) = pending.0.take() {
        next.set(screen);
    }
}

/// Leaving the match or the queue ([`SessionEvent::Left`]) returns the shell
/// to Home. Runs in `SessionReactions`, after the lifecycle that queued the
/// event; `apply_pending_screen` picks the request up next frame.
pub(crate) fn return_home_on_leave(
    mut session_events: MessageReader<SessionEvent>,
    mut pending: ResMut<PendingScreen>,
) {
    let mut left = false;
    for event in session_events.read() {
        left |= matches!(event, SessionEvent::Left { .. });
    }
    if left {
        pending.0 = Some(AppScreen::Home);
    }
}

/// Why the last lock-in did not become a match. The picker shows it until the
/// player locks in again.
#[derive(Resource, Default)]
pub struct JoinNotice(pub Option<String>);

/// Frames a screen may sit in `Searching` without a committed join before the
/// shell treats the lock-in as lost. The picker is ordered before the network
/// send, so this is only a guard against a future ordering change.
const UNCOMMITTED_GRACE_FRAMES: u8 = 3;

/// Seconds between connection retries while the player is in the menus with
/// nothing committed. A joined session has its own reconnect cadence.
const MENU_RETRY_SECS: f32 = 5.0;

/// Seconds between retries while this game is newer than the servers (LR-14:
/// clients ship before the server), so it connects once they are updated.
const SERVERS_UPDATING_RETRY_SECS: f32 = 30.0;

/// Advances the shell from what the session and the server actually report.
/// Screens never guess: `Searching` leaves only once the server admits the
/// join, `Loading` leaves only once the local hero exists in a running match.
///
/// "Still mine" is [`ClientSession::has_committed_join`], not
/// `join_flow_committed`: a transport teardown clears the latter while the
/// session reconnects, and a reconnect must not look like leaving the match.
fn drive_screen_from_session(
    screen: Res<State<AppScreen>>,
    mut next: ResMut<NextState<AppScreen>>,
    mut session: ResMut<ClientSession>,
    game: Res<GameStateSnapshot>,
    paused: Res<ScreenDriverPaused>,
    mut notice: ResMut<JoinNotice>,
    local_player: Query<(), With<Player>>,
    mut uncommitted_frames: Local<u8>,
    matchmaking: Option<Res<crate::match_service::MatchServiceClient>>,
    career: Option<Res<crate::career::CareerClient>>,
    result_latch: Option<Res<postmatch::PostMatchLatch>>,
    mut session_ui: MessageWriter<SessionUiCommand>,
) {
    if paused.0 || automation_bypass() {
        return;
    }
    // Explicit navigation wins over a late terminal snapshot in the same frame.
    if matches!(
        *next,
        NextState::Pending(AppScreen::Home | AppScreen::HeroSelect)
    ) {
        return;
    }
    let current = *screen.get();
    let admitted = session.join_confirmed();
    let committed = session.has_committed_join();
    let in_world = !local_player.is_empty();
    if current != AppScreen::Searching {
        *uncommitted_frames = 0;
    }
    // Workers may report abandonment/interruption while their final snapshot
    // still says Running. The scoped terminal receipt is the stronger verdict.
    let terminal = career
        .as_ref()
        .is_some_and(|career| postmatch::current_result(career, &game).is_some());
    if terminal
        && (committed || admitted || in_world || current == AppScreen::PostMatch)
        && matches!(
            current,
            AppScreen::Searching
                | AppScreen::Draft
                | AppScreen::Loading
                | AppScreen::InMatch
                | AppScreen::PostMatch
        )
    {
        if current != AppScreen::PostMatch {
            next.set(AppScreen::PostMatch);
        }
        return;
    }
    if committed
        && admitted
        && let Some(prematch) = &game.prematch
    {
        let destination = match prematch.phase {
            shared::prematch::PrematchPhase::Draft => AppScreen::Draft,
            shared::prematch::PrematchPhase::Countdown
            | shared::prematch::PrematchPhase::Loading => AppScreen::Loading,
        };
        if current != destination {
            next.set(destination);
        }
        return;
    }
    match current {
        AppScreen::Searching => {
            if session.join_blocked() {
                if matchmaking
                    .as_ref()
                    .is_some_and(|flow| flow.allocation.is_some())
                {
                    // The join an allocated worker refused belongs to the
                    // lobby's handoff, not to the picker: leave the worker
                    // through the shell's cleanup, which returns the client
                    // to the lobby transport without the dead allocation
                    // (`match_service` has queued the re-search when the
                    // match had not started).
                    session.abandon_join();
                    session_ui.write(SessionUiCommand::LeaveMatch);
                } else {
                    // Keep the reason, drop the dead join: the picker must be
                    // usable again and the player must know why they are
                    // back on it.
                    notice.0 = Some(
                        crate::net::link_status(&session)
                            .detail()
                            .unwrap_or_else(|| {
                                crate::i18n::tr("frontend.join.no_answer").to_owned()
                            }),
                    );
                    session.abandon_join();
                    next.set(AppScreen::HeroSelect);
                }
            } else if !committed && matchmaking.as_ref().is_some_and(|flow| flow.is_searching()) {
                *uncommitted_frames = 0;
            } else if !committed {
                *uncommitted_frames = uncommitted_frames.saturating_add(1);
                if *uncommitted_frames > UNCOMMITTED_GRACE_FRAMES {
                    next.set(AppScreen::HeroSelect);
                }
            } else {
                *uncommitted_frames = 0;
                if admitted
                    && matches!(
                        game.state,
                        GameState::Starting { .. } | GameState::Running | GameState::Victory { .. }
                    )
                {
                    next.set(AppScreen::Loading);
                }
            }
        }
        AppScreen::Draft | AppScreen::Loading => {
            if !committed && !admitted {
                next.set(AppScreen::Home);
            } else if in_world && matches!(game.state, GameState::Running) {
                next.set(AppScreen::InMatch);
            }
        }
        AppScreen::InMatch => {
            if matches!(game.state, GameState::Victory { .. }) {
                next.set(AppScreen::PostMatch);
            } else if !committed && !admitted && !in_world {
                next.set(AppScreen::Home);
            }
        }
        AppScreen::PostMatch => {
            if matches!(game.state, GameState::Running)
                && in_world
                && committed
                && admitted
                && !result_latch
                    .as_ref()
                    .is_some_and(|latch| latch.contains_round(&game))
            {
                next.set(AppScreen::InMatch);
            }
        }
        // Home, Card, Collection and HeroSelect: a player whose committed join
        // lands in a live match anyway (a reconnect that completed mid-round)
        // must not be left in the menus. Without a committed join nothing here
        // may pull them in: that is what "back to menu" and "cancel" mean.
        _ => {
            if committed && admitted && in_world && matches!(game.state, GameState::Running) {
                next.set(AppScreen::InMatch);
            }
        }
    }
}

/// Clear colour of the avatar preview and party stage cameras: transparent,
/// so the menu background shows behind the models (DECISIONS R2.4).
pub const PREVIEW_CLEAR: bevy::camera::ClearColorConfig =
    bevy::camera::ClearColorConfig::Custom(Color::NONE);

/// Height the front-end screens are laid out for. Everything was checked at
/// 1280x720 and 1024x640; a phone in landscape is ~400 logical pixels tall.
const MENU_DESIGN_HEIGHT: f32 = 640.0;
/// Below this the text would stop being readable on a phone.
const MIN_MENU_SCALE: f32 = 0.55;

/// Scale for the front-end screens on a window this tall. Never above 1: a
/// big window gets more room, not bigger buttons.
pub fn menu_scale(logical_height: f32) -> f32 {
    if logical_height <= 0.0 {
        return 1.0;
    }
    (logical_height / MENU_DESIGN_HEIGHT).clamp(MIN_MENU_SCALE, 1.0)
}

/// Shrinks the whole UI while a menu is on screen and restores it for the
/// match, whose HUD and touch controls are laid out for the real size. On a
/// phone the menus are otherwise taller than the screen.
fn scale_menus_to_the_window(
    screen: Res<State<AppScreen>>,
    windows: Query<&Window, With<bevy::window::PrimaryWindow>>,
    mobile: Option<Res<crate::mobile_controls::MobileControls>>,
    pause: Option<Res<crate::pause_menu::PauseMenuState>>,
    career: Option<Res<crate::career::CareerClient>>,
    server: Option<Res<crate::mobile_ui::ServerEntry>>,
    help: Option<Res<crate::help_overlay::HelpOverlayVisible>>,
    mut ui_scale: ResMut<UiScale>,
) {
    let Ok(window) = windows.single() else {
        return;
    };
    // Phone pickers and overlays own their layout in logical window
    // pixels, like the match HUD. Leave the UI scale at one.
    let phone = mobile.as_ref().is_some_and(|mobile| mobile.enabled);
    let phone_picker = phone
        && (*screen.get() == AppScreen::HeroSelect
            || pause.as_ref().is_some_and(|state| state.open)
            || career.as_ref().is_some_and(|state| state.modal_open())
            || server.as_ref().is_some_and(|state| state.open)
            || help.as_ref().is_some_and(|state| state.0));
    // Draft/loading/party own their viewport layout and touch controls.
    let shared_prematch = matches!(
        screen.get(),
        AppScreen::Draft | AppScreen::Loading | AppScreen::Collection | AppScreen::Lobby
    );
    let unscaled_pause = pause.as_ref().is_some_and(|state| state.open);
    let wanted = if !phone {
        // Desktop menus follow the 1280×720 reference (DECISIONS R2.3). The
        // match does too above the reference (R2.3a, F8.1): the HUD lays out
        // in logical UI pixels from the handoff and every world-anchored
        // overlay (nameplates, floating combat numbers, chat bubbles, the
        // lock frame, the aim preview) divides its viewport point by
        // `UiScale`; below the reference it stays 1.0 (the HUD fits 1024 ×
        // 640 as drawn). Draft/loading size themselves from the real window
        // width, so they stay at 1.0. Below the reference size the legacy
        // height shrink still applies, so short windows keep fitting the menus.
        if *screen.get() == AppScreen::InMatch {
            crate::ui::theme::metric::desktop_ui_scale(
                window.resolution.width(),
                window.resolution.height(),
            )
        } else if screen.get().is_menu() && !shared_prematch {
            let up = crate::ui::theme::metric::desktop_ui_scale(
                window.resolution.width(),
                window.resolution.height(),
            );
            if up > 1.0 {
                up
            } else {
                menu_scale(window.resolution.height())
            }
        } else if *screen.get() == AppScreen::PostMatch
            && !pause.as_ref().is_some_and(|state| state.open)
            && !career.as_ref().is_some_and(|state| state.modal_open())
            && !help.as_ref().is_some_and(|state| state.0)
        {
            // The result screen is laid out on the reference in text roles
            // only (never below 11 rendered px), so it takes the full R2.3
            // range down to 0.8. The legacy pages opened over it (game menu,
            // career detail, help) keep 1.0.
            postmatch::result_ui_scale(window.resolution.width(), window.resolution.height())
        } else {
            1.0
        }
    } else if screen.get().is_menu()
        && *screen.get() != AppScreen::Home
        && !phone_picker
        && !shared_prematch
        && !unscaled_pause
    {
        menu_scale(window.resolution.height())
    } else {
        1.0
    };
    if (ui_scale.0 - wanted).abs() > f32::EPSILON {
        ui_scale.0 = wanted;
    }
}

/// Before anything is committed nobody reconnects for the player, so the
/// menus do: the career profile and the PLAY path come back on their own when
/// the server does. An older game stops (it must update); a newer game keeps
/// checking, slower, until the servers run its release.
fn retry_connection_from_menus(
    time: Res<Time>,
    screen: Res<State<AppScreen>>,
    session: Res<ClientSession>,
    mut retry: MessageWriter<crate::net::SessionUiCommand>,
    mut since_last: Local<f32>,
) {
    if automation_bypass() {
        return;
    }
    use crate::net::CompatibilityVerdict;
    let offline = session.state() == crate::net::ClientConnectionState::Disconnected;
    let verdict = session.compatibility_verdict();
    let servers_updating = verdict == Some(CompatibilityVerdict::ServersUpdating);
    // A confirmed mismatch also records `ProtocolMismatch` as the join error.
    let incompatible = !servers_updating
        && (verdict == Some(CompatibilityVerdict::UpdateRequired)
            || matches!(
                session.join_rejection(),
                Some(
                    shared::protocol::JoinRejection::ProtocolMismatch
                        | shared::protocol::JoinRejection::MapGeometryMismatch
                )
            ));
    if !screen.get().is_menu() || !offline || session.has_committed_join() || incompatible {
        *since_last = 0.0;
        return;
    }
    *since_last += time.delta_secs();
    let interval = if servers_updating {
        SERVERS_UPDATING_RETRY_SECS
    } else {
        MENU_RETRY_SECS
    };
    if *since_last >= interval {
        *since_last = 0.0;
        retry.write(crate::net::SessionUiCommand::Retry);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// LR-06: the menus reconnect to the lobby only after the region's legal
    /// acceptance.
    #[test]
    fn the_menus_reconnect_only_after_the_legal_acceptance() {
        use crate::legal::gate_tests::{assert_carries, gate};
        let mut app = App::new();
        // The avatar preview makes its render target at build.
        app.init_resource::<Assets<Image>>()
            .add_plugins((bevy::state::app::StatesPlugin, FrontendPlugin));
        assert_carries(
            &app,
            Update,
            IntoSystem::system_type_id(&retry_connection_from_menus),
            gate(),
            "retry_connection_from_menus",
        );
    }

    /// LR-14: a game newer than the servers retries on the slow cadence (the
    /// servers are about to switch); an older one never does.
    #[test]
    fn menu_retry_waits_for_updating_servers_but_not_for_an_outdated_game() {
        use shared::compatibility::{CompatibilityIssue, ReleaseContract};
        for (server_release, elapsed, retries) in [
            ("0.0.1", MENU_RETRY_SECS + 1.0, 0),
            ("0.0.1", SERVERS_UPDATING_RETRY_SECS + 1.0, 1),
            ("999.0.0", SERVERS_UPDATING_RETRY_SECS + 1.0, 0),
        ] {
            let mut app = App::new();
            let mut time: Time = Time::default();
            time.advance_by(std::time::Duration::from_secs_f32(elapsed));
            let mut session = ClientSession::default();
            session.set_state_for_test(crate::net::ClientConnectionState::Disconnected);
            session.compatibility_issue = Some(CompatibilityIssue::Gameplay);
            session.server_contract = Some(ReleaseContract {
                release: server_release.into(),
                ..ReleaseContract::current()
            });
            session.reject_for_test(shared::protocol::JoinRejection::ProtocolMismatch);
            app.insert_resource(time)
                .insert_resource(State::new(AppScreen::Home))
                .insert_resource(session)
                .add_message::<crate::net::SessionUiCommand>()
                .add_systems(Update, retry_connection_from_menus);
            app.update();
            assert_eq!(
                app.world()
                    .resource::<Messages<crate::net::SessionUiCommand>>()
                    .len(),
                retries,
                "{server_release} after {elapsed}s"
            );
        }
    }

    #[test]
    fn menu_retry_preserves_confirmed_incompatibility_but_retries_unavailable_servers() {
        use shared::compatibility::CompatibilityIssue;
        for issue in [
            None,
            Some(CompatibilityIssue::Unavailable),
            Some(CompatibilityIssue::Catalog),
            Some(CompatibilityIssue::Protocol),
        ] {
            let mut app = App::new();
            let mut time: Time = Time::default();
            time.advance_by(std::time::Duration::from_secs_f32(MENU_RETRY_SECS + 1.0));
            let mut session = ClientSession::default();
            session.set_state_for_test(crate::net::ClientConnectionState::Disconnected);
            session.compatibility_issue = issue;
            app.insert_resource(time)
                .insert_resource(State::new(AppScreen::Home))
                .insert_resource(session)
                .add_message::<crate::net::SessionUiCommand>()
                .add_systems(Update, retry_connection_from_menus);
            app.update();
            assert_eq!(
                app.world()
                    .resource::<Messages<crate::net::SessionUiCommand>>()
                    .len(),
                usize::from(issue.is_none() || issue == Some(CompatibilityIssue::Unavailable)),
                "{issue:?}"
            );
        }
    }

    #[test]
    fn menu_screens_hide_the_world_and_match_screens_do_not() {
        for screen in [
            AppScreen::Home,
            AppScreen::Lobby,
            AppScreen::Card,
            AppScreen::Collection,
            AppScreen::HeroSelect,
            AppScreen::Searching,
            AppScreen::Draft,
            AppScreen::Loading,
        ] {
            assert!(screen.is_menu(), "{screen:?} must hide the world");
        }
        assert!(!AppScreen::InMatch.is_menu());
        assert!(!AppScreen::PostMatch.is_menu());
    }

    #[test]
    fn every_world_harness_bypasses_the_shell_and_menu_harnesses_do_not() {
        let keys = |names: &[&str]| {
            names
                .iter()
                .map(|name| (*name).to_owned())
                .collect::<Vec<_>>()
        };
        for harness in [
            "OMOBA_AUTOJOIN",
            "OMOBA_VISUAL_QA_DIR",
            "OMOBA_CAREER_QA_OUTPUT",
            "OMOBA_AUDIO_QA_OUTPUT",
        ] {
            assert!(bypass_for(keys(&[harness]).into_iter()), "{harness}");
        }
        for harness in [
            "OMOBA_FRONTEND_QA_OUTPUT",
            "OMOBA_RECOVERY_QA_OUTPUT",
            "OMOBA_EQUIPPED_SKILLS_QA_DIR",
            "OMOBA_FAIR_PLAY_QA_OUTPUT",
        ] {
            assert!(
                !bypass_for(keys(&[harness, "HOME"]).into_iter()),
                "{harness}"
            );
        }
        assert!(!bypass_for(keys(&["OMOBA_QA_WIDTH"]).into_iter()));
        assert!(!bypass_for(
            keys(&["OMOBA_DAGGER_QA_DIR", "OMOBA_QA_SYNTHETIC_FOCUS"]).into_iter()
        ));
    }

    #[test]
    fn menus_shrink_on_a_phone_and_never_grow_on_a_big_screen() {
        // iPhone 16 Pro in landscape is 874x402 logical pixels.
        let phone = menu_scale(402.0);
        assert!((MIN_MENU_SCALE..0.7).contains(&phone), "{phone}");
        assert_eq!(menu_scale(640.0), 1.0);
        // iPad Air 11" landscape and desktop windows keep the designed size.
        assert_eq!(menu_scale(820.0), 1.0);
        assert_eq!(menu_scale(1440.0), 1.0);
        assert_eq!(menu_scale(100.0), MIN_MENU_SCALE);
        assert_eq!(menu_scale(0.0), 1.0);
    }

    #[test]
    fn phone_modals_restore_real_pixel_touch_targets_and_menu_scale_after_close() {
        let mut app = App::new();
        app.add_plugins(bevy::state::app::StatesPlugin)
            .init_state::<AppScreen>()
            .init_resource::<UiScale>()
            .init_resource::<crate::pause_menu::PauseMenuState>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ClientSession>()
            .init_resource::<GameStateSnapshot>()
            .add_plugins(crate::help_overlay::HelpOverlayPlugin)
            .init_resource::<crate::mobile_controls::MobileControls>()
            .add_systems(
                Update,
                scale_menus_to_the_window.after(crate::help_overlay::HelpOverlaySet::Input),
            );
        app.world_mut()
            .resource_mut::<crate::mobile_controls::MobileControls>()
            .enabled = true;
        app.world_mut().spawn((
            Window {
                resolution: (844, 390).into(),
                ..default()
            },
            bevy::window::PrimaryWindow,
        ));
        app.update();
        let shell_scale = app.world().resource::<UiScale>().0;
        assert_eq!(
            shell_scale, 1.0,
            "Home owns its fitted canvas; touch coordinates stay unscaled"
        );
        app.world_mut()
            .resource_mut::<crate::pause_menu::PauseMenuState>()
            .open = true;
        app.update();
        assert_eq!(app.world().resource::<UiScale>().0, 1.0);
        app.world_mut()
            .resource_mut::<crate::pause_menu::PauseMenuState>()
            .open = false;
        app.world_mut()
            .resource_mut::<crate::help_overlay::HelpOverlayVisible>()
            .0 = true;
        app.update();
        assert_eq!(app.world().resource::<UiScale>().0, 1.0);
        let mut roots = app.world_mut().query::<(&Name, &Node, &Visibility)>();
        let (_, node, visibility) = roots
            .iter(app.world())
            .find(|(name, _, _)| name.as_str() == "HelpOverlayRoot")
            .unwrap();
        assert_eq!(node.display, Display::Flex);
        assert_eq!(*visibility, Visibility::Visible);
        app.world_mut()
            .resource_mut::<crate::help_overlay::HelpOverlayVisible>()
            .0 = false;
        app.update();
        assert_eq!(app.world().resource::<UiScale>().0, shell_scale);
        let (_, node, visibility) = roots
            .iter(app.world())
            .find(|(name, _, _)| name.as_str() == "HelpOverlayRoot")
            .unwrap();
        assert_eq!(node.display, Display::None);
        assert_eq!(*visibility, Visibility::Hidden);
    }

    /// R2.3: desktop menus follow the 1280×720 reference up to 2.0 (floor
    /// `DESKTOP_SCALE_MIN`); since F8.1 (world-anchored overlays divide by
    /// `UiScale`) the desktop match does too, without the menus' shrink
    /// below the reference.
    #[test]
    fn desktop_menus_and_the_match_scale_to_the_reference() {
        for ((width, height), expected) in [
            ((1280, 720), 1.0),
            ((1920, 1080), 1.5),
            // Below the reference the legacy height shrink keeps menus fitting.
            ((1024, 640), menu_scale(640.0)),
            ((1280, 480), menu_scale(480.0)),
            ((3840, 2160), 2.0),
        ] {
            let mut app = App::new();
            app.add_plugins(bevy::state::app::StatesPlugin)
                .init_state::<AppScreen>()
                .init_resource::<UiScale>()
                .init_resource::<crate::mobile_controls::MobileControls>()
                .add_systems(Update, scale_menus_to_the_window);
            app.world_mut().spawn((
                Window {
                    resolution: (width, height).into(),
                    ..default()
                },
                bevy::window::PrimaryWindow,
            ));
            app.update();
            assert_eq!(
                app.world().resource::<UiScale>().0,
                expected,
                "{width}x{height} home"
            );
            app.world_mut()
                .resource_mut::<NextState<AppScreen>>()
                .set(AppScreen::InMatch);
            app.update();
            app.update();
            assert_eq!(
                app.world().resource::<UiScale>().0,
                crate::ui::theme::metric::desktop_ui_scale(width as f32, height as f32),
                "{width}x{height} in match"
            );
            // Draft and loading lay out from the real window width.
            for prematch in [AppScreen::Draft, AppScreen::Loading, AppScreen::Lobby] {
                app.world_mut()
                    .resource_mut::<NextState<AppScreen>>()
                    .set(prematch);
                app.update();
                app.update();
                assert_eq!(
                    app.world().resource::<UiScale>().0,
                    1.0,
                    "{width}x{height} {prematch:?}"
                );
            }
        }
    }

    /// R2.4: the preview and party stage cameras clear to transparent.
    #[test]
    fn preview_cameras_clear_to_transparent() {
        let mut app = App::new();
        app.init_resource::<Assets<Image>>()
            .init_resource::<preview::AvatarPreview>()
            .init_resource::<party_stage::PartyStage>()
            .add_systems(Startup, (preview::setup_preview, party_stage::setup_stage));
        app.update();
        let clears: Vec<_> = app
            .world_mut()
            .query::<&Camera>()
            .iter(app.world())
            .map(|camera| camera.clear_color)
            .collect();
        assert_eq!(clears.len(), 2);
        for clear in clears {
            assert!(
                matches!(clear, bevy::camera::ClearColorConfig::Custom(color) if color == Color::NONE)
            );
        }
    }

    #[test]
    fn pending_screen_requests_are_applied_once() {
        let mut app = App::new();
        app.add_plugins(bevy::state::app::StatesPlugin)
            .init_state::<AppScreen>()
            .init_resource::<PendingScreen>()
            .add_systems(Update, apply_pending_screen);
        app.world_mut().resource_mut::<PendingScreen>().0 = Some(AppScreen::HeroSelect);
        // The request is consumed in `Update`; the state machine applies it in
        // the following frame's `StateTransition`.
        app.update();
        assert!(app.world().resource::<PendingScreen>().0.is_none());
        app.update();
        assert_eq!(
            *app.world().resource::<State<AppScreen>>().get(),
            AppScreen::HeroSelect
        );
    }

    #[test]
    fn leaving_requests_home_and_other_session_events_do_not() {
        let mut app = App::new();
        app.init_resource::<PendingScreen>()
            .add_message::<SessionEvent>()
            .add_systems(Update, return_home_on_leave);
        app.world_mut().write_message(SessionEvent::Connected);
        app.world_mut()
            .write_message(SessionEvent::ServerScopeReset);
        app.update();
        assert!(app.world().resource::<PendingScreen>().0.is_none());
        app.world_mut().write_message(SessionEvent::Left {
            returning_to: Some("127.0.0.1:4000".into()),
        });
        app.update();
        assert_eq!(
            app.world().resource::<PendingScreen>().0,
            Some(AppScreen::Home)
        );
    }

    /// Builds the smallest app that can exercise the screen driver.
    fn driver_app() -> App {
        let mut app = App::new();
        app.add_plugins(bevy::state::app::StatesPlugin)
            .init_state::<AppScreen>()
            .init_resource::<PendingScreen>()
            .init_resource::<ScreenDriverPaused>()
            .init_resource::<JoinNotice>()
            .init_resource::<ClientSession>()
            .init_resource::<GameStateSnapshot>()
            .add_message::<SessionUiCommand>()
            .add_systems(
                Update,
                (apply_pending_screen, drive_screen_from_session).chain(),
            );
        app
    }

    fn screen(app: &App) -> AppScreen {
        *app.world().resource::<State<AppScreen>>().get()
    }

    /// Puts the app on `wanted` with `session`, the way the shell gets there.
    fn enter(app: &mut App, wanted: AppScreen, session: ClientSession) {
        *app.world_mut().resource_mut::<ClientSession>() = session;
        app.world_mut().resource_mut::<PendingScreen>().0 = Some(wanted);
        app.update();
        app.update();
    }

    fn settle(app: &mut App) {
        for _ in 0..(UNCOMMITTED_GRACE_FRAMES as usize + 3) {
            app.update();
        }
    }

    #[test]
    fn the_shell_only_leaves_the_search_when_the_server_admitted_the_join() {
        let mut app = driver_app();
        enter(
            &mut app,
            AppScreen::Searching,
            ClientSession::queued_for_test(),
        );
        settle(&mut app);
        // Queued, but no admission and no match start yet: the screen holds.
        assert_eq!(screen(&app), AppScreen::Searching);

        // Admitted and the match is starting: loading takes over.
        *app.world_mut().resource_mut::<ClientSession>() = ClientSession::admitted_for_test();
        app.world_mut().resource_mut::<GameStateSnapshot>().state = GameState::Starting {
            countdown_ms: 3_000,
        };
        settle(&mut app);
        assert_eq!(screen(&app), AppScreen::Loading);

        // The world is only entered once the local hero actually exists.
        app.world_mut().resource_mut::<GameStateSnapshot>().state = GameState::Running;
        settle(&mut app);
        assert_eq!(screen(&app), AppScreen::Loading);
        app.world_mut().spawn(Player);
        settle(&mut app);
        assert_eq!(screen(&app), AppScreen::InMatch);

        // The result screen follows the server's verdict.
        app.world_mut().resource_mut::<GameStateSnapshot>().state = GameState::Victory {
            winner: shared::map::Team::Green,
        };
        settle(&mut app);
        assert_eq!(screen(&app), AppScreen::PostMatch);
    }

    #[test]
    fn abandoned_receipt_leaves_running_gameplay_and_does_not_poison_the_next_match() {
        let mut app = driver_app();
        app.init_resource::<crate::career::CareerClient>();
        app.world_mut().spawn(Player);
        {
            let mut game = app.world_mut().resource_mut::<GameStateSnapshot>();
            game.meta = shared::protocol::SnapshotMeta::new(7, 2, 20);
            game.state = GameState::Running;
        }
        enter(
            &mut app,
            AppScreen::InMatch,
            ClientSession::admitted_for_test(),
        );
        assert_eq!(screen(&app), AppScreen::InMatch);
        app.world_mut()
            .resource_mut::<crate::career::CareerClient>()
            .view
            .last_result = Some(
            serde_json::from_value(serde_json::json!({
                "result_id":"abandoned", "server_epoch":7, "match_id":2,
                "started_at_ms":0,"ended_at_ms":1000,"duration_ms":1000,
                "map_profile":"verdant_default","ruleset":"public-casual-v1",
                "outcome":"abandoned","winner":null,"rated":false,
                "unrated_reason":"abandoned","participants":[],"saved":true
            }))
            .unwrap(),
        );
        settle(&mut app);
        assert_eq!(screen(&app), AppScreen::PostMatch);
        // The old Running snapshot must not immediately push the result away.
        settle(&mut app);
        assert_eq!(screen(&app), AppScreen::PostMatch);
        // A real new round has its own scope; an old receipt is irrelevant.
        app.world_mut()
            .resource_mut::<GameStateSnapshot>()
            .meta
            .match_id = 3;
        settle(&mut app);
        assert_eq!(screen(&app), AppScreen::InMatch);
    }

    #[test]
    fn authoritative_draft_countdown_loading_and_timeout_drive_shared_screens() {
        use shared::prematch::{PrematchPhase, PrematchSnapshot};
        let mut app = driver_app();
        app.world_mut().resource_mut::<GameStateSnapshot>().prematch = Some(PrematchSnapshot {
            join_remaining_ms: None,
            unique_classes_across_teams: false,
            ranked_stage: None,
            generation: 1,
            phase: PrematchPhase::Draft,
            remaining_ms: 0,
            needed: 2,
            players: Vec::new(),
            last_request_id: 0,
            error: None,
        });
        enter(
            &mut app,
            AppScreen::Searching,
            ClientSession::admitted_for_test(),
        );
        settle(&mut app);
        assert_eq!(screen(&app), AppScreen::Draft);
        for phase in [PrematchPhase::Countdown, PrematchPhase::Loading] {
            app.world_mut()
                .resource_mut::<GameStateSnapshot>()
                .prematch
                .as_mut()
                .unwrap()
                .phase = phase;
            settle(&mut app);
            assert_eq!(screen(&app), AppScreen::Loading);
        }
        // A timed-out asset barrier returns every participant to the same draft.
        app.world_mut()
            .resource_mut::<GameStateSnapshot>()
            .prematch
            .as_mut()
            .unwrap()
            .phase = PrematchPhase::Draft;
        settle(&mut app);
        assert_eq!(screen(&app), AppScreen::Draft);
        app.world_mut().resource_mut::<GameStateSnapshot>().prematch = None;
        app.world_mut().resource_mut::<GameStateSnapshot>().state = GameState::Running;
        app.world_mut().spawn(Player);
        settle(&mut app);
        assert_eq!(screen(&app), AppScreen::InMatch);
    }

    #[test]
    fn a_rejected_join_returns_to_a_working_picker_with_the_reason() {
        let mut app = driver_app();
        let mut session = ClientSession::queued_for_test();
        session.reject_for_test(shared::protocol::JoinRejection::MatchFull);
        enter(&mut app, AppScreen::Searching, session);
        settle(&mut app);
        assert_eq!(screen(&app), AppScreen::HeroSelect);
        // The reason survives for the picker...
        assert_eq!(
            app.world().resource::<JoinNotice>().0.as_deref(),
            Some(shared::protocol::JoinRejection::MatchFull.message())
        );
        // ...and the dead join does not: the lock-in must work again.
        let session = app.world().resource::<ClientSession>();
        assert!(!session.join_in_flight());
        assert!(!session.has_committed_join());
        assert!(!session.join_blocked());
    }

    /// A join refused by the lobby's allocated worker is not a picker return:
    /// the shell leaves the worker through `LeaveMatch` (back to the lobby,
    /// allocation dropped, re-search queued by `match_service`) and shows no
    /// picker notice.
    #[test]
    fn a_rejected_handoff_join_leaves_through_the_lobby_instead_of_the_picker() {
        let mut app = driver_app();
        let mut flow = crate::match_service::MatchServiceClient::default();
        flow.active = true;
        flow.lobby_addr = Some("127.0.0.1:4000".into());
        flow.allocation = Some(shared::match_service::MatchAllocation {
            allocation_id: "allocated".into(),
            endpoint: "127.0.0.1:4001".into(),
            preference: shared::match_service::MatchPreference::Casual,
            team: shared::map::Team::Green,
            human_count: 1,
            bot_count: 9,
            rated: false,
            join_deadline_ms: 0,
        });
        app.insert_resource(flow);
        let mut session = ClientSession::queued_for_test();
        session.reject_for_test(shared::protocol::JoinRejection::MatchFull);
        enter(&mut app, AppScreen::Searching, session);
        assert_ne!(screen(&app), AppScreen::HeroSelect);
        assert!(app.world().resource::<JoinNotice>().0.is_none());
        let session = app.world().resource::<ClientSession>();
        assert!(!session.has_committed_join());
        assert!(!session.join_blocked());
        assert!(
            app.world_mut()
                .resource_mut::<Messages<SessionUiCommand>>()
                .drain()
                .any(|command| matches!(command, SessionUiCommand::LeaveMatch))
        );
    }

    #[test]
    fn a_lost_lock_in_falls_back_to_the_picker_after_the_grace_frames() {
        let mut app = driver_app();
        enter(&mut app, AppScreen::Searching, ClientSession::default());
        settle(&mut app);
        assert_eq!(screen(&app), AppScreen::HeroSelect);
        assert!(app.world().resource::<JoinNotice>().0.is_none());
    }

    #[test]
    fn a_reconnect_in_the_middle_of_a_match_keeps_the_match_on_screen() {
        let mut app = driver_app();
        app.world_mut().resource_mut::<GameStateSnapshot>().state = GameState::Running;
        app.world_mut().spawn(Player);
        enter(
            &mut app,
            AppScreen::InMatch,
            ClientSession::admitted_for_test(),
        );
        assert_eq!(screen(&app), AppScreen::InMatch);

        // Transport teardown: hero despawned, snapshot reset, reconnect armed.
        let players: Vec<Entity> = app
            .world_mut()
            .query_filtered::<Entity, With<Player>>()
            .iter(app.world())
            .collect();
        for player in players {
            app.world_mut().despawn(player);
        }
        *app.world_mut().resource_mut::<GameStateSnapshot>() = GameStateSnapshot::default();
        *app.world_mut().resource_mut::<ClientSession>() = ClientSession::reconnecting_for_test();
        settle(&mut app);
        assert_eq!(
            screen(&app),
            AppScreen::InMatch,
            "a reconnect must not look like leaving the match"
        );

        // The same holds while still loading into the match.
        enter(
            &mut app,
            AppScreen::Loading,
            ClientSession::reconnecting_for_test(),
        );
        settle(&mut app);
        assert_eq!(screen(&app), AppScreen::Loading);
    }

    #[test]
    fn leaving_the_match_goes_home_and_stale_snapshots_cannot_pull_back() {
        let mut app = driver_app();
        app.world_mut().resource_mut::<GameStateSnapshot>().state = GameState::Running;
        enter(
            &mut app,
            AppScreen::InMatch,
            ClientSession::admitted_for_test(),
        );

        // "Back to menu": the join is abandoned, the hero is gone.
        let mut session = ClientSession::admitted_for_test();
        session.abandon_join();
        *app.world_mut().resource_mut::<ClientSession>() = session;
        settle(&mut app);
        assert_eq!(screen(&app), AppScreen::Home);

        // A snapshot still in flight re-lists the player and even a hero: with
        // nothing committed, the menus keep the player.
        let mut stale = ClientSession::admitted_for_test();
        stale.clear_last_join_for_test();
        *app.world_mut().resource_mut::<ClientSession>() = stale;
        app.world_mut().spawn(Player);
        settle(&mut app);
        assert_eq!(screen(&app), AppScreen::Home);
    }

    #[test]
    fn a_paused_driver_never_moves_the_screen() {
        let mut app = driver_app();
        app.world_mut().resource_mut::<ScreenDriverPaused>().0 = true;
        app.world_mut().resource_mut::<GameStateSnapshot>().state = GameState::Running;
        enter(
            &mut app,
            AppScreen::Searching,
            ClientSession::admitted_for_test(),
        );
        settle(&mut app);
        assert_eq!(screen(&app), AppScreen::Searching);
    }
}
