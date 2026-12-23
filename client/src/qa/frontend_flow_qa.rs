//! Opt-in end-to-end capture of the front-end flow against a real server.
//!
//! Unlike [`super::frontend_qa`], which sets each screen directly, this harness
//! presses the actual buttons (a `SyntheticPress` on UI-kit buttons, which the
//! recognizer turns into the same activation a click or tap produces) and then
//! lets the session drive the shell. It
//! exists to prove the ordering the shell promises: nothing is sent to the
//! server from the home screen, and the match world only appears after a hero
//! is locked in.
//!
//! Run it against a practice server:
//! `OMOBA_MATCH_MODE=practice cargo run -p server` then
//! `OMOBA_FRONTEND_QA_FLOW=1 OMOBA_FRONTEND_QA_OUTPUT=<dir> cargo run -p client`.
//! Set `OMOBA_FRONTEND_QA_CLASS_DEFAULTS=1` to verify shipped class appearances.

use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

use bevy::{
    app::AppExit, prelude::*, render::view::screenshot::save_to_disk, window::PrimaryWindow,
};

use crate::frontend::AppScreen;
use crate::net::{ClientSession, NetworkAvatar, NetworkHeroClass};
use crate::player::Player;

/// Frames to hold the home screen before pressing PLAY, so the "no join was
/// sent from the menus" observation covers more than a single tick.
const HOME_FRAMES: u32 = 45;
/// Frames to spend on hero select before locking in.
const SELECT_FRAMES: u32 = 20;
/// Frames to let the match settle before the in-match capture.
const MATCH_FRAMES: u32 = 45;

pub(crate) struct FrontendFlowQaPlugin;

impl Plugin for FrontendFlowQaPlugin {
    fn build(&self, app: &mut App) {
        let Some(directory) = std::env::var_os("OMOBA_FRONTEND_QA_OUTPUT")
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
        else {
            return;
        };
        app.insert_resource(FlowQa {
            directory,
            started: Instant::now(),
            step: FlowStep::Home,
            frames: 0,
            trace: Vec::new(),
            join_committed_on_home: false,
            world_before_lock_in: false,
            captured: false,
            rejoined_after_leave: false,
            finished: false,
            verify_class_defaults: std::env::var("OMOBA_FRONTEND_QA_CLASS_DEFAULTS").as_deref()
                == Ok("1"),
            verified_class_avatars: Vec::new(),
            measured_loading_rows: [None; 2],
        })
        .insert_resource(bevy::winit::WinitSettings::continuous())
        .add_systems(Update, drive_flow)
        .add_systems(
            PostUpdate,
            (observe_phone_roster, capture_loading)
                .chain()
                .after(bevy::ui::UiSystems::Layout)
                .after(bevy::transform::TransformSystems::Propagate),
        );
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum FlowStep {
    Home,
    HeroSelect,
    AwaitMatch,
    Capture,
    /// "Back to menu" from inside the match.
    Leave,
    /// Home again, with the seat released; then PLAY a second time.
    HomeAgain,
    /// Pick another class and accept an automatically assigned side.
    SecondSelect,
    /// The second lock-in must reach a match too: no `SessionActive`, no
    /// reclaimed old seat, no dead picker.
    AwaitSecondMatch,
    Done,
}

#[derive(Resource)]
struct FlowQa {
    directory: PathBuf,
    started: Instant,
    step: FlowStep,
    frames: u32,
    /// Screen sequence the session actually produced, in order.
    trace: Vec<String>,
    /// Set if a join was committed while the player was still in the menus.
    join_committed_on_home: bool,
    /// Set if a local hero existed before the lock-in.
    world_before_lock_in: bool,
    captured: bool,
    /// The session left the match and reached a second one with a new pick.
    rejoined_after_leave: bool,
    finished: bool,
    verify_class_defaults: bool,
    verified_class_avatars: Vec<(&'static str, &'static str)>,
    measured_loading_rows: [Option<[usize; 2]>; 2],
}

impl FlowQa {
    fn record(&mut self, screen: AppScreen) {
        let name = format!("{screen:?}");
        if self.trace.last() != Some(&name) {
            self.trace.push(name);
        }
    }

    fn verify_class_avatar(
        &mut self,
        class: &NetworkHeroClass,
        avatar: Option<&NetworkAvatar>,
        exit: &mut MessageWriter<AppExit>,
    ) -> bool {
        if !self.verify_class_defaults {
            return true;
        }
        let expected = class.0.default_avatar_slug();
        let received = avatar.and_then(|avatar| avatar.0.as_deref());
        if received != Some(expected) {
            self.finish(
                "failed",
                Some(&format!(
                    "{} expected {expected}, received {received:?}",
                    class.0.id()
                )),
                exit,
            );
            return false;
        }
        self.verified_class_avatars.push((class.0.id(), expected));
        true
    }

    fn finish(&mut self, status: &str, reason: Option<&str>, exit: &mut MessageWriter<AppExit>) {
        self.finished = true;
        let _ = std::fs::create_dir_all(&self.directory);
        let passed = status == "passed";
        let value = serde_json::json!({
            "status": status,
            "step": format!("{:?}", self.step),
            "reason": reason,
            "scenario": "frontend-flow",
            "version": env!("CARGO_PKG_VERSION"),
            "method": "synthetic presses (SyntheticPress on UI-kit buttons) on the real buttons, live UDP server",
            "screen_trace": self.trace,
            "join_committed_from_the_menus": self.join_committed_on_home,
            "local_hero_before_lock_in": self.world_before_lock_in,
            "rejoined_after_leave": self.rejoined_after_leave,
            "verified_class_avatars": self.verified_class_avatars,
            "coordinated_peer_run": std::env::var("OMOBA_FRONTEND_QA_PEER").as_deref() == Ok("1"),
            "fully_visible_phone_roster_rows": {
                "countdown": self.measured_loading_rows[0],
                "loading": self.measured_loading_rows[1],
            },
            "prematch_captures": (["04-team-draft.png", "05-team-countdown.png", "06-team-loading.png"].map(|name| serde_json::json!({"file":name,"exists":self.directory.join(name).is_file()}))),
            "in_match_capture": passed.then(|| "07-in-match.png".to_owned()),
            "manual_input_verified": false,
        });
        let _ = std::fs::write(
            self.directory.join("qa-flow.json"),
            serde_json::to_vec_pretty(&value).unwrap(),
        );
        if passed {
            exit.write(AppExit::Success);
        } else {
            error!("FRONTEND_FLOW_QA failed: {}", reason.unwrap_or(status));
            exit.write(AppExit::error());
        }
    }
}

// Sample each phase once, after the UI has consumed the same network snapshot.
// Disk writes are asynchronous, so testing for a file on every Update would
// issue multiple captures and let a later frame overwrite the roster.
fn capture_loading(
    mut commands: Commands,
    qa: Res<FlowQa>,
    screen: Res<State<AppScreen>>,
    snapshot: Res<crate::net::GameStateSnapshot>,
    surface: Option<Res<super::offscreen::Surface>>,
    mut issued: Local<[bool; 2]>,
) {
    if qa.finished
        || *screen.get() != AppScreen::Loading
        || !matches!(qa.step, FlowStep::AwaitMatch | FlowStep::AwaitSecondMatch)
    {
        return;
    }
    use shared::prematch::PrematchPhase;
    let (index, file) = match snapshot.prematch.as_ref().map(|p| p.phase) {
        Some(PrematchPhase::Countdown) => (0, "05-team-countdown.png"),
        Some(PrematchPhase::Loading) => (1, "06-team-loading.png"),
        _ => return,
    };
    if !issued[index] {
        issued[index] = true;
        let target = surface.as_ref().map(|s| &s.image);
        commands
            .spawn(super::offscreen::screenshot(target))
            .observe(save_to_disk(qa.directory.join(file)));
    }
}

// A completed match still passes when the final players are clipped. Check the
// rendered row rectangles against their scrolling parent and the status strip.
fn observe_phone_roster(
    mut qa: ResMut<FlowQa>,
    screen: Res<State<AppScreen>>,
    snapshot: Res<crate::net::GameStateSnapshot>,
    windows: Query<&Window, With<PrimaryWindow>>,
    nodes: Query<(&Name, &ComputedNode, &UiGlobalTransform, Option<&Children>)>,
    mut exit: MessageWriter<AppExit>,
) {
    if qa.finished || *screen.get() != AppScreen::Loading {
        return;
    }
    let Some(prematch) = snapshot.prematch.as_ref() else {
        return;
    };
    use shared::prematch::PrematchPhase;
    let phase = match prematch.phase {
        PrematchPhase::Countdown => 0,
        PrematchPhase::Loading => 1,
        PrematchPhase::Draft => return,
    };
    if !windows.single().is_ok_and(|w| w.height() < 500.) || prematch.players.is_empty() {
        return;
    }
    let Some(me) = prematch
        .players
        .iter()
        .find(|p| p.player_id == snapshot.your_id)
    else {
        return;
    };
    let allies = prematch
        .players
        .iter()
        .filter(|p| p.team == me.team)
        .count();
    let expected = [allies, prematch.players.len() - allies];
    let bounds = |node: &ComputedNode, pos: &UiGlobalTransform| {
        Rect::from_center_size(pos.translation, node.size())
    };
    let find = |key: &str| nodes.iter().find(|(name, _, _, _)| name.as_str() == key);
    let Some((_, footer, transform, _)) = find("LoadingFooter") else {
        qa.finish("failed", Some("Missing loading status strip"), &mut exit);
        return;
    };
    let footer_top = bounds(footer, transform).min.y;
    let mut counts = [0; 2];
    for (index, name) in ["LoadingAllies", "LoadingOpponents"].iter().enumerate() {
        if expected[index] == 0 {
            continue;
        }
        let Some((_, panel, pos, Some(children))) = find(name) else {
            qa.finish("failed", Some(&format!("Missing {name} rows")), &mut exit);
            return;
        };
        let area = bounds(panel, pos);
        let mut edge = area.min.y;
        let mut slots = Vec::new();
        for child in children.iter() {
            let Ok((name, node, pos, _)) = nodes.get(child) else {
                continue;
            };
            if name.as_str().starts_with("DraftPlayer-") {
                slots.push(bounds(node, pos));
            }
        }
        // Very short windows intentionally retain the scrollable fallback.
        let count = slots.len();
        if count != expected[index] {
            qa.finish(
                "failed",
                Some(&format!(
                    "{name} has {count} rows, expected {}",
                    expected[index]
                )),
                &mut exit,
            );
            return;
        }
        if area.height() * panel.inverse_scale_factor() + 1. < (30 * count - 2) as f32 {
            return;
        }
        for row in slots {
            if row.height() <= 0.
                || row.min.y < edge - 1.
                || row.max.y > footer_top + 1.
                || !area.inflate(1.).contains(row.min)
                || !area.inflate(1.).contains(row.max)
            {
                qa.finish(
                    "failed",
                    Some(&format!("Clipped {name} row {row:?}, previous edge {edge}, panel {area:?}, footer {footer_top}")),
                    &mut exit,
                );
                return;
            }
            edge = row.max.y;
            counts[index] += 1;
        }
    }
    qa.measured_loading_rows[phase] = Some(counts);
}

/// Presses the button with this name, if it is on screen.
fn press(buttons: &mut crate::qa::TestIdPresses, wanted: &str) {
    buttons.press(wanted);
}

fn drive_flow(
    mut commands: Commands,
    mut qa: ResMut<FlowQa>,
    screen: Res<State<AppScreen>>,
    session: Res<ClientSession>,
    players: Query<(&NetworkHeroClass, Option<&NetworkAvatar>), With<Player>>,
    snapshot: Res<crate::net::GameStateSnapshot>,
    mut draft_since: Local<Option<Instant>>,
    mut buttons: crate::qa::TestIdPresses,
    mut session_ui: MessageWriter<crate::net::SessionUiCommand>,
    mut windows: Query<(Entity, &mut Window), With<PrimaryWindow>>,
    surface: Option<Res<super::offscreen::Surface>>,
    help: Res<crate::help_overlay::HelpOverlayVisible>,
    mut exit: MessageWriter<AppExit>,
) {
    if qa.finished {
        return;
    }
    let screenshot =
        || super::offscreen::screenshot(surface.as_ref().map(|surface| &surface.image));
    for (_, mut window) in &mut windows {
        let dimension = |key: &str, fallback: u32| {
            std::env::var(key)
                .ok()
                .and_then(|v| v.parse::<u32>().ok())
                .unwrap_or(fallback)
        };
        window.resolution.set_scale_factor_override(Some(1.0));
        let (width, height) = (
            dimension("OMOBA_QA_WIDTH", 1280),
            dimension("OMOBA_QA_HEIGHT", 720),
        );
        if window.physical_width() != width || window.physical_height() != height {
            window.resolution.set_physical_resolution(width, height);
        }
    }
    let current = *screen.get();
    qa.record(current);
    if qa.started.elapsed() > Duration::from_secs(180) {
        qa.finish("failed", Some("180-second flow deadline"), &mut exit);
        return;
    }
    qa.frames += 1;
    if qa.verify_class_defaults && current == AppScreen::HeroSelect && qa.frames == SELECT_FRAMES {
        let capture = match qa.step {
            FlowStep::HeroSelect => Some("03-class-default.png"),
            FlowStep::SecondSelect => Some("08-class-default-after-switch.png"),
            _ => None,
        };
        if let Some(filename) = capture {
            let _ = std::fs::create_dir_all(&qa.directory);
            commands
                .spawn(screenshot())
                .observe(save_to_disk(qa.directory.join(filename)));
            return;
        }
    }
    if matches!(qa.step, FlowStep::AwaitMatch | FlowStep::AwaitSecondMatch) {
        if current == AppScreen::Draft {
            let since = draft_since.get_or_insert_with(Instant::now);
            if !players.is_empty() {
                qa.finish(
                    "failed",
                    Some("world hero spawned before the team locked its draft"),
                    &mut exit,
                );
                return;
            }
            if since.elapsed() < Duration::from_secs(2) {
                press(&mut buttons, "DraftRole-Jungle");
            }
            if since.elapsed() > Duration::from_secs(2) {
                let path = qa.directory.join("04-team-draft.png");
                if !path.exists() {
                    let _ = std::fs::create_dir_all(&qa.directory);
                    commands.spawn(screenshot()).observe(save_to_disk(path));
                }
            }
            if since.elapsed() > Duration::from_secs(4) {
                press(&mut buttons, "DraftLock");
            }
        } else {
            *draft_since = None;
        }
    }
    match qa.step {
        FlowStep::Home => {
            // The promise under test: the menus never talk to the match.
            if session.join_in_flight() {
                qa.join_committed_on_home = true;
            }
            if !players.is_empty() {
                qa.world_before_lock_in = true;
            }
            if qa.frames < HOME_FRAMES {
                return;
            }
            if qa.join_committed_on_home || qa.world_before_lock_in {
                qa.finish(
                    "failed",
                    Some("the client joined a match from the home screen"),
                    &mut exit,
                );
                return;
            }
            // Keep pressing until the screen actually changes: the UI focus
            // pass clears a synthetic press that no system read that frame.
            buttons.play_mode(
                if std::env::var("OMOBA_BETA_FLOW_QA").as_deref() == Ok("1") {
                    "HomeBotPractice"
                } else {
                    "HomeCasual"
                },
            );
            if current == AppScreen::HeroSelect {
                qa.step = FlowStep::HeroSelect;
                qa.frames = 0;
            }
        }
        FlowStep::HeroSelect => {
            // The lock-in is what commits the join; once it lands, the session
            // owns the flow and this step is done.
            if session.join_in_flight()
                || matches!(
                    current,
                    AppScreen::Searching | AppScreen::Draft | AppScreen::Loading
                )
            {
                qa.step = FlowStep::AwaitMatch;
                qa.frames = 0;
                return;
            }
            if current != AppScreen::HeroSelect {
                return;
            }
            if !players.is_empty() {
                qa.world_before_lock_in = true;
            }
            if qa.frames < SELECT_FRAMES {
                if qa.verify_class_defaults {
                    press(&mut buttons, "ClassButton-warden");
                }
                return;
            }
            press(&mut buttons, "FindMatchButton");
        }
        FlowStep::AwaitMatch => {
            if current == AppScreen::InMatch {
                info!("[omoba:qa] flow reached the match; capturing");
                qa.step = FlowStep::Capture;
                qa.frames = 0;
            }
        }
        FlowStep::Capture => {
            // A fresh profile sees the controls guide over the first match.
            // Dismiss it through the actual button before testing re-entry.
            if help.0 {
                press(&mut buttons, "HelpDismissButton");
                qa.frames = 0;
                return;
            }
            if qa.frames < MATCH_FRAMES {
                return;
            }
            if !qa.captured {
                let Ok((class, avatar)) = players.single() else {
                    return;
                };
                if !qa.verify_class_avatar(class, avatar, &mut exit) {
                    return;
                }
                if std::fs::create_dir_all(&qa.directory).is_err() {
                    qa.finish("failed", Some("cannot create capture directory"), &mut exit);
                    return;
                }
                // A leftover file from an earlier run must not pass for this
                // run's evidence.
                let _ = std::fs::remove_file(qa.directory.join("07-in-match.png"));
                commands
                    .spawn(screenshot())
                    .observe(save_to_disk(qa.directory.join("07-in-match.png")));
                qa.captured = true;
                return;
            }
            if qa
                .directory
                .join("07-in-match.png")
                .metadata()
                .is_ok_and(|file| file.len() > 32)
            {
                if std::env::var("OMOBA_BETA_FLOW_QA").as_deref() == Ok("1") {
                    let _ = std::fs::write(qa.directory.join("remote-session.json"), serde_json::to_vec_pretty(&serde_json::json!({
                        "endpoint":session.server_addr(), "server_epoch":snapshot.meta.server_epoch,
                        "match_id":snapshot.meta.match_id, "protocol":snapshot.meta.protocol_version,
                        "your_id":snapshot.your_id, "local_hero_entities":players.iter().count(), "state":format!("{:?}", snapshot.state),
                    })).unwrap());
                }
                qa.step = if std::env::var("OMOBA_FRONTEND_QA_PEER").as_deref() == Ok("1")
                    || std::env::var("OMOBA_BETA_FLOW_QA").as_deref() == Ok("1")
                {
                    FlowStep::Done
                } else {
                    FlowStep::Leave
                };
                qa.frames = 0;
            }
        }
        FlowStep::Leave => {
            // The same command the result screen's "Back to menu" sends.
            session_ui.write(crate::net::SessionUiCommand::LeaveMatch);
            qa.step = FlowStep::HomeAgain;
            qa.frames = 0;
        }
        FlowStep::HomeAgain => {
            if current != AppScreen::Home && current != AppScreen::HeroSelect {
                return;
            }
            // Give stale snapshots time to try (and fail) to pull us back in.
            if qa.frames < HOME_FRAMES {
                return;
            }
            if current == AppScreen::Home && (session.has_committed_join() || !players.is_empty()) {
                qa.finish(
                    "failed",
                    Some("the match still held the player after leaving"),
                    &mut exit,
                );
                return;
            }
            buttons.play_mode(
                if std::env::var("OMOBA_BETA_FLOW_QA").as_deref() == Ok("1") {
                    "HomeBotPractice"
                } else {
                    "HomeCasual"
                },
            );
            if current == AppScreen::HeroSelect {
                qa.step = FlowStep::SecondSelect;
                qa.frames = 0;
            }
        }
        FlowStep::SecondSelect => {
            if session.join_in_flight() {
                qa.step = FlowStep::AwaitSecondMatch;
                qa.frames = 0;
                return;
            }
            if current != AppScreen::HeroSelect {
                return;
            }
            // Another class first, then an automatically assigned side.
            if qa.frames < SELECT_FRAMES {
                press(&mut buttons, "ClassButton-cleric");
                return;
            }
            press(&mut buttons, "FindMatchButton");
        }
        FlowStep::AwaitSecondMatch => {
            if let Some(rejection) = session.join_rejection() {
                qa.finish("failed", Some(rejection.message()), &mut exit);
                return;
            }
            if current == AppScreen::InMatch
                && let Ok((class, avatar)) = players.single()
                && qa.verify_class_avatar(class, avatar, &mut exit)
            {
                qa.rejoined_after_leave = true;
                qa.step = FlowStep::Done;
            }
        }
        FlowStep::Done => {
            for (window, _) in &windows {
                commands.entity(window).despawn();
            }
            qa.finish("passed", None, &mut exit);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_trace_keeps_order_without_repeating_a_held_screen() {
        let mut qa = FlowQa {
            directory: PathBuf::from("/tmp"),
            started: Instant::now(),
            step: FlowStep::Home,
            frames: 0,
            trace: Vec::new(),
            join_committed_on_home: false,
            world_before_lock_in: false,
            captured: false,
            rejoined_after_leave: false,
            finished: false,
            verify_class_defaults: false,
            verified_class_avatars: Vec::new(),
            measured_loading_rows: [None; 2],
        };
        qa.record(AppScreen::Home);
        qa.record(AppScreen::Home);
        qa.record(AppScreen::HeroSelect);
        qa.record(AppScreen::Home);
        assert_eq!(qa.trace, ["Home", "HeroSelect", "Home"]);
    }
}
