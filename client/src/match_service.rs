//! Public lobby matchmaking and the handoff to one allocated arena.
//!
//! The status line shown while searching comes from the `searching`
//! dictionary (`searching.match.*`).
// i18n-strict
use std::time::{Duration, Instant};

use bevy::prelude::*;
use shared::{
    career::CareerView,
    match_service::{CapacityLine, InMatch, MatchAllocation, MatchPreference, MatchServiceView},
};

use crate::{
    career::CareerClient,
    career_identity::CareerIdentity,
    i18n::{tr, trf},
    net::{ClientSession, GameStateSnapshot, NetworkCommand, SessionUiCommand},
    persistence::ClientSessionId,
};

#[derive(Resource, Default)]
pub(crate) struct MatchServiceClient {
    resume_scope: Option<(u64, u64)>,
    pub preference: MatchPreference,
    pub pending_join: Option<NetworkCommand>,
    pub lobby_addr: Option<String>,
    pub allocation: Option<MatchAllocation>,
    pub active: bool,
    request_id: u64,
    ready_answer: Option<(String, bool)>,
    last_request: Option<Instant>,
    /// The lock-in that started the current search: Play again queues it
    /// again after an allocated match (DECISIONS R7.4).
    last_queue_join: Option<NetworkCommand>,
    /// Play again was pressed after an allocated match: queue again once the
    /// client is back on this lobby.
    requeue: Option<Requeue>,
    /// A fresh search must not re-enter a worker whose seat we already left.
    /// Its terminal disk receipt can lag the client result or reconnect cutoff.
    last_left_allocation: Option<String>,
    /// The player chose Resume on the lobby's in-match state (LR-13). Like a
    /// saved resume, a blocked join returns to the lobby instead of waiting.
    resuming: bool,
    /// This Ranked search took the offer to also search Casual PvP (LR-08,
    /// owner default O-1); every `FindMatch` of the search carries it.
    also_casual: bool,
    /// Why the current search started on its own (`queue.requeue.*`): the
    /// searching screen says so above the queue status. Cleared when the
    /// player leaves the queue or locks in afresh.
    notice: Option<&'static str>,
    /// The notice of a queued re-search, handed to the search that its
    /// lock-in starts (`intercept_join`).
    pending_notice: Option<&'static str>,
    /// Automatic re-searches since the player's own lock-in; bounded by
    /// [`MAX_AUTO_REQUEUES`] so a worker that keeps failing cannot loop.
    auto_requeues: u8,
}

/// The offer to also search Casual PvP on a Ranked search, as the searching
/// screen shows it (LR-08, owner default O-1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CasualOffer {
    /// Not a Ranked search, or too early.
    Hidden,
    /// The lobby offers it: show the button.
    Offered,
    /// Taken, but the lobby does not search Casual for this party yet: every
    /// member must take it (or the lobby has not answered yet).
    Pending,
    /// The lobby also searches Casual PvP for this player.
    Searching,
}

/// A queued re-search ("Play again", or a worker lost before its match
/// started): the lobby to return to and the lock-in to send.
#[derive(Clone, Debug)]
pub(crate) struct Requeue {
    lobby: String,
    join: NetworkCommand,
    since: Instant,
    /// What the searching screen says about the re-search, if anything.
    notice: Option<&'static str>,
}

/// How long a Play again waits for the lobby (reconnect + career view)
/// before it gives up and leaves the player on Home.
pub(crate) const REQUEUE_TIMEOUT: Duration = Duration::from_secs(20);

/// Automatic re-searches one lock-in may start before the client gives up and
/// leaves the player on Home: a worker that fails three times in a row is a
/// server incident, not something to retry for the player forever.
const MAX_AUTO_REQUEUES: u8 = 3;

/// The notice of a re-search after a worker rejected the join or vanished
/// before its match started.
const WORKER_LOST_NOTICE: &str = "queue.requeue.worker_lost";

impl MatchServiceClient {
    /// Refresh the same search after device sleep without changing FIFO identity
    /// or consent. An allocated handoff must keep its worker state instead.
    pub(crate) fn refresh_after_resume(&mut self) -> bool {
        if !self.active || self.allocation.is_some() {
            return false;
        }
        self.last_request = None;
        true
    }

    pub(crate) fn restore_resume(&mut self, saved: &crate::net::recovery::SavedResume) {
        self.allocation = Some(saved.allocation.clone());
        self.lobby_addr = Some(saved.lobby.clone());
        self.active = true;
        self.resume_scope = Some((saved.server_epoch, saved.match_id));
        self.pending_join = Some(NetworkCommand::JoinPrematch {
            handheld: crate::team::handheld_for_class(&saved.join.handheld, saved.join.hero_class),
            character: saved.join.character,
            hero_class: saved.join.hero_class,
            avatar: saved.join.avatar.clone(),
            sprite_character: saved.join.sprite_character.clone(),
        });
        self.last_queue_join = self.pending_join.clone();
        self.last_request = None;
    }

    pub(crate) fn queue_request_is_active(&self, request_id: u64) -> bool {
        self.active && self.request_id == request_id
    }

    pub fn intercept_join(
        &mut self,
        view: &CareerView,
        address: &str,
        command: &NetworkCommand,
    ) -> bool {
        if view.match_service.is_none()
            || self.allocation.is_some()
            || !matches!(command, NetworkCommand::JoinPrematch { .. })
        {
            return false;
        }
        if !self.active {
            self.request_id = self.request_id.saturating_add(1);
            self.last_request = None;
            self.also_casual = false;
            // A queued re-search carries its notice; the player's own lock-in
            // starts a clean search and a new automatic-retry budget.
            self.notice = self.pending_notice.take();
            if self.notice.is_none() {
                self.auto_requeues = 0;
            }
        }
        self.active = true;
        self.pending_join = Some(command.clone());
        self.last_queue_join = Some(command.clone());
        self.lobby_addr = Some(address.to_owned());
        true
    }

    /// Play again after an allocated match: remember to queue the same
    /// lock-in (same hero, same preference) once the client is back on the
    /// lobby. `false` when this is not an allocated match started from the
    /// queue (nothing to repeat).
    pub fn request_requeue(&mut self) -> bool {
        self.queue_again(None)
    }

    /// Repeat the hero actually played, even if the draft changed the proposal.
    /// Leave admission of cosmetics to the new match.
    pub(crate) fn repeat_hero(&mut self, class: shared::HeroClass) {
        if let Some(NetworkCommand::JoinPrematch {
            hero_class,
            avatar,
            handheld,
            ..
        }) = self.last_queue_join.as_mut()
            && *hero_class != class
        {
            *hero_class = class;
            *avatar = Some(class.default_avatar_slug().to_owned());
            *handheld = Default::default();
        }
    }

    /// The allocated worker rejected the join or vanished before its match
    /// started: the lobby re-queues the remaining humans with their queue
    /// age, and this client queues the same lock-in again once it is back on
    /// the lobby, telling the player why. `false` once the automatic budget
    /// is spent (the player then lands on Home) or when there is nothing to
    /// repeat.
    pub(crate) fn requeue_after_lost_worker(&mut self) -> bool {
        if self.auto_requeues >= MAX_AUTO_REQUEUES {
            return false;
        }
        let queued = self.queue_again(Some(WORKER_LOST_NOTICE));
        if queued {
            self.auto_requeues = self.auto_requeues.saturating_add(1);
        }
        queued
    }

    fn queue_again(&mut self, notice: Option<&'static str>) -> bool {
        let (Some(_), Some(lobby), Some(join)) = (
            self.allocation.as_ref(),
            self.lobby_addr.clone(),
            self.last_queue_join.clone(),
        ) else {
            return false;
        };
        self.requeue = Some(Requeue {
            lobby,
            join,
            since: Instant::now(),
            notice,
        });
        true
    }

    /// Why the current search started on its own, as a `queue.requeue.*`
    /// key, while it is still searching.
    pub(crate) fn notice(&self) -> Option<&'static str> {
        (self.active && self.allocation.is_none())
            .then_some(self.notice)
            .flatten()
    }

    /// A search that started on its own after a lost worker (test fixtures only).
    #[cfg(test)]
    pub(crate) fn set_worker_lost_notice_for_test(&mut self) {
        self.notice = Some(WORKER_LOST_NOTICE);
    }

    pub fn is_searching(&self) -> bool {
        self.active && (self.pending_join.is_some() || self.allocation.is_none())
    }

    /// The lobby's answer to this search, once it answered this request.
    fn answer<'a>(&self, view: &'a CareerView) -> Option<&'a MatchServiceView> {
        (self.active
            && self.allocation.is_none()
            && view.match_service_request_id == Some(self.request_id))
        .then_some(view.match_service.as_ref())
        .flatten()
    }

    pub(crate) fn ready_check<'a>(&self, view: &'a CareerView) -> Option<(&'a str, bool)> {
        match self.answer(view)? {
            MatchServiceView::ReadyCheck {
                check_id,
                accepted,
                remaining_secs,
                ..
            } if *remaining_secs > 0 => {
                let pending = self
                    .ready_answer
                    .as_ref()
                    .is_some_and(|(id, _)| id == check_id);
                Some((check_id, *accepted || pending))
            }
            _ => None,
        }
    }
    /// Called only by an explicit click on the current check. Never reused for a new roster.
    pub(crate) fn respond_ready(&mut self, view: &CareerView, accepted: bool) {
        if let Some((id, false)) = self.ready_check(view) {
            self.ready_answer = Some((id.to_owned(), accepted));
            self.last_request = None;
        }
    }

    /// The running match that still holds this player's seat, as the lobby
    /// answered this search (LR-13): the searching screen offers Resume.
    pub fn in_match<'a>(&self, view: &'a CareerView) -> Option<(&'a MatchAllocation, InMatch)> {
        self.answer(view)?.in_match()
    }

    /// The lobby still hands out the allocation this player left, which the
    /// search never re-enters: that match is closing, not connecting.
    pub fn closing_left_allocation(&self, view: &CareerView) -> bool {
        matches!(
            self.answer(view),
            Some(MatchServiceView::Assigned { allocation, in_match: None })
                if self.last_left_allocation.as_deref() == Some(allocation.allocation_id.as_str())
        )
    }

    /// Resume on the in-match state: go back to that seat with this search's
    /// lock-in, which the worker reads as a reclaim of the retained hero.
    /// Returns the endpoint to connect to, or `None` when nothing can be
    /// resumed.
    pub fn resume_in_match(&mut self, view: &CareerView) -> Option<String> {
        let allocation = self.in_match(view)?.0.clone();
        crate::persistence::validate_worker_addr(&allocation.endpoint)?;
        self.pending_join.as_ref()?;
        let endpoint = allocation.endpoint.clone();
        self.last_left_allocation = None;
        self.allocation = Some(allocation);
        self.last_request = None;
        self.resuming = true;
        Some(endpoint)
    }

    /// The offer to also search Casual PvP, from the lobby's answer to this
    /// search.
    pub fn casual_offer(&self, view: &CareerView) -> CasualOffer {
        let Some(MatchServiceView::Waiting {
            preference: MatchPreference::Ranked,
            elapsed_secs,
            casual_offer_after_secs: Some(after),
            also_casual,
            ..
        }) = self.answer(view)
        else {
            return CasualOffer::Hidden;
        };
        if *also_casual {
            CasualOffer::Searching
        } else if self.also_casual {
            CasualOffer::Pending
        } else if elapsed_secs >= after {
            CasualOffer::Offered
        } else {
            CasualOffer::Hidden
        }
    }

    /// The searching screen offers Offline practice in one tap (LR-09): every
    /// arena is busy and this search waits in the line for one, or the server
    /// is too full to sign in.
    pub fn offers_offline(&self, view: &CareerView) -> bool {
        self.active
            && self.allocation.is_none()
            && (matches!(
                self.answer(view),
                Some(MatchServiceView::Waiting {
                    capacity_wait: true,
                    ..
                })
            ) || view.error_code.as_deref() == Some(shared::career::error_code::SERVER_FULL))
    }

    /// Takes the offer: this Ranked search also searches Casual PvP from the
    /// next `FindMatch` on, which goes out at once.
    pub fn take_casual_offer(&mut self) {
        if self.active && self.preference == MatchPreference::Ranked {
            self.also_casual = true;
            self.last_request = None;
        }
    }

    /// The queue and Rated/Unrated badge of this search or of its match:
    /// the allocation once the lobby assigned one, otherwise the chosen
    /// queue. `None` away from the public lobby, which has no queues.
    pub fn badge(&self, view: &CareerView) -> Option<String> {
        if self.allocation.is_some() {
            return self.match_badge();
        }
        (self.active && view.match_service.is_some())
            .then(|| queue_badge(self.preference, self.preference.rated()))
    }

    /// The badge of the allocated match (draft and loading).
    pub fn match_badge(&self) -> Option<String> {
        self.allocation
            .as_ref()
            .map(|allocation| queue_badge(allocation.preference, allocation.rated))
    }

    pub fn take_return_to_lobby(&mut self) -> Option<String> {
        let allocation = self.allocation.take();
        if let Some(allocation) = &allocation {
            self.last_left_allocation = Some(allocation.allocation_id.clone());
        }
        let destination = allocation.and(self.lobby_addr.take());
        self.active = false;
        self.ready_answer = None;
        self.resume_scope = None;
        self.resuming = false;
        self.also_casual = false;
        self.pending_join = None;
        self.last_request = None;
        self.lobby_addr = None;
        self.notice = None;
        destination
    }
}

/// The match of this snapshot ran (or ended): a lost worker is then a seat
/// to reclaim, not a match that never started.
fn match_started(snapshot: &GameStateSnapshot) -> bool {
    matches!(
        snapshot.state,
        crate::net::GameState::Running | crate::net::GameState::Victory { .. }
    )
}

/// The allocated worker is gone before its match started: it rejected the
/// join (or the join budget ran out), its transport stayed lost for the
/// pre-start window, or it never answered the connection at all (the wait
/// budget tore the unjoined transport down). The lobby has already marked
/// that allocation Failed and re-queued the other humans.
fn worker_lost_before_start(
    allocation: &MatchAllocation,
    session: &ClientSession,
    snapshot: &GameStateSnapshot,
) -> bool {
    session.server_addr() == allocation.endpoint
        && !match_started(snapshot)
        && (snapshot
            .prematch
            .as_ref()
            .is_some_and(|p| p.error.as_deref() == Some("allocation_cancelled_or_expired"))
            || session.join_blocked()
            || session.reconnect_expired_before_start()
            || (session.state() == crate::net::ClientConnectionState::Disconnected
                && !session.has_committed_join()))
}

pub(crate) struct MatchServicePlugin;
impl Plugin for MatchServicePlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(crate::net::recovery_ui::RecoveryUiPlugin)
            .init_resource::<crate::net::recovery::ResumeMatchState>()
            .add_systems(
                Startup,
                crate::net::recovery::load_resume
                    .after(crate::persistence::load_persistent_client_settings),
            )
            .add_systems(
                Update,
                (
                    crate::net::recovery::remember_resume,
                    crate::net::recovery::resume_actions,
                )
                    .chain()
                    .after(crate::net::ClientNetPipeline::ApplySnapshot)
                    .before(crate::net::ClientNetPipeline::SessionLifecycle),
            )
            .init_resource::<MatchServiceClient>()
            .add_systems(
                Update,
                (
                    update_match_service
                        .after(crate::net::ClientNetPipeline::ApplySnapshot)
                        .before(crate::net::ClientNetPipeline::SessionLifecycle)
                        .before(crate::frontend::FrontendSet),
                    resume_requeue
                        .after(crate::net::ClientNetPipeline::ApplySnapshot)
                        .before(crate::frontend::FrontendSet),
                ),
            );
    }
}

fn update_match_service(
    mut flow: ResMut<MatchServiceClient>,
    career: Res<CareerClient>,
    mut session: ResMut<ClientSession>,
    identity: Res<CareerIdentity>,
    snapshot: Res<GameStateSnapshot>,
    session_id: Res<ClientSessionId>,
    mut requests: MessageWriter<NetworkCommand>,
    mut session_ui: MessageWriter<SessionUiCommand>,
    mut resume: Option<ResMut<crate::net::recovery::ResumeMatchState>>,
) {
    if !flow.active {
        return;
    }
    let authenticated = identity.authenticated_for_scope(
        session.server_addr(),
        snapshot.meta.server_epoch,
        &session_id.0,
    );
    if let Some(allocation) = &flow.allocation {
        if session.server_addr() == allocation.endpoint
            && session.is_connected()
            && flow
                .resume_scope
                .is_some_and(|scope| scope != (snapshot.meta.server_epoch, snapshot.meta.match_id))
        {
            if let Some(resume) = resume.as_mut() {
                resume.clear();
            }
            flow.pending_join = None;
            session_ui.write(SessionUiCommand::LeaveMatch);
            return;
        }
        if flow.resume_scope == Some((snapshot.meta.server_epoch, snapshot.meta.match_id))
            && authenticated
        {
            session.defer_active_seat_rejection();
        }
        if (flow.resume_scope.is_some() || flow.resuming) && session.join_blocked() {
            // Return through the normal cleanup once. The saved record remains
            // available for an explicit later attempt; no automatic loop from Home.
            session.abandon_join();
            flow.pending_join = None;
            flow.active = false;
            session_ui.write(SessionUiCommand::LeaveMatch);
            return;
        }
        // A terminal receipt ends gameplay even when its durable save is pending.
        // Keep the transport for receipt updates, but never rejoin this round.
        if career.view.last_result.as_ref().is_some_and(|result| {
            result.gameplay_started
                && result.server_epoch == snapshot.meta.server_epoch
                && result.match_id == snapshot.meta.match_id
        }) {
            session.abandon_join();
            return;
        }
        if worker_lost_before_start(allocation, &session, &snapshot) {
            // Back to the lobby with a clean client, and the same lock-in
            // again (the lobby kept the queue age of everyone it re-queued).
            // Dropping the dead join here keeps the shell from treating the
            // rejection as a picker return in the same frame.
            flow.requeue_after_lost_worker();
            flow.pending_join = None;
            // This is recovery, not the player's Cancel action. The session
            // shell sends CancelQueue only for an active search; do not turn
            // a rejected handoff into a Ranked dodge at a still-live worker.
            flow.active = false;
            session.abandon_join();
            session_ui.write(SessionUiCommand::LeaveMatch);
            return;
        }
        if session.server_addr() == allocation.endpoint
            && authenticated
            && let Some(join) = flow.pending_join.take()
        {
            requests.write(join);
        }
        return;
    }
    // A running match is never a handoff: the player resumes it explicitly,
    // and retries keep the search alive until it ends (LR-13).
    if career.view.match_service_request_id == Some(flow.request_id)
        && let Some(MatchServiceView::Assigned {
            allocation,
            in_match: None,
        }) = &career.view.match_service
        && flow.last_left_allocation.as_deref() != Some(allocation.allocation_id.as_str())
    {
        if crate::persistence::validate_worker_addr(&allocation.endpoint).is_some() {
            flow.allocation = Some(allocation.clone());
            session_ui.write(SessionUiCommand::ConnectAllocated(
                allocation.endpoint.clone(),
            ));
        }
        return;
    }
    if !authenticated {
        return;
    }
    let now = Instant::now();
    if flow
        .last_request
        .is_none_or(|last| now.duration_since(last) >= Duration::from_secs(2))
    {
        flow.last_request = Some(now);
        let ready = match flow.answer(&career.view) {
            Some(MatchServiceView::ReadyCheck {
                check_id,
                accepted: false,
                ..
            }) => flow
                .ready_answer
                .as_ref()
                .filter(|(id, _)| id == check_id)
                .cloned(),
            _ => None,
        };
        if let Some((check_id, accepted)) = ready {
            requests.write(NetworkCommand::Career(
                shared::career::CareerRequest::ReadyMatch {
                    request_id: flow.request_id,
                    check_id,
                    accepted,
                },
            ));
        } else {
            requests.write(NetworkCommand::Career(
                shared::career::CareerRequest::FindMatch {
                    request_id: flow.request_id,
                    preference: flow.preference,
                    also_casual: flow.also_casual,
                },
            ));
        }
    }
}

/// Sends the remembered lock-in once the client is back on the lobby after a
/// Play again: connected to that address with a career view that offers
/// matchmaking. The join is intercepted like a fresh lock-in (a new search),
/// and the shell shows the search screen. Leaving Home for another screen,
/// or waiting longer than [`REQUEUE_TIMEOUT`], drops it.
fn resume_requeue(
    mut flow: ResMut<MatchServiceClient>,
    career: Res<CareerClient>,
    session: Res<ClientSession>,
    screen: Option<Res<State<crate::frontend::AppScreen>>>,
    mut next: Option<ResMut<NextState<crate::frontend::AppScreen>>>,
    mut requests: MessageWriter<NetworkCommand>,
) {
    use crate::frontend::AppScreen;
    let Some(requeue) = flow.requeue.as_ref() else {
        return;
    };
    let screen = screen.map_or(AppScreen::Home, |screen| *screen.get());
    if requeue.since.elapsed() > REQUEUE_TIMEOUT {
        flow.requeue = None;
        return;
    }
    // An automatic return is requested while Searching/Draft/Loading is
    // still visible. Keep its lock-in until LeaveMatch clears the allocation
    // and the session shell brings the player back to Home.
    if flow.allocation.is_some() {
        return;
    }
    if !matches!(screen, AppScreen::PostMatch | AppScreen::Home) {
        flow.requeue = None;
        return;
    }
    if !requeue_ready(requeue, &flow, &career.view, &session, screen) {
        return;
    }
    let Some(requeue) = flow.requeue.take() else {
        return;
    };
    flow.pending_notice = requeue.notice;
    requests.write(requeue.join);
    if let Some(next) = next.as_mut() {
        next.set(AppScreen::Searching);
    }
}

/// The lobby is back: Home, the session connected to the remembered lobby,
/// no search or allocation left over, and matchmaking offered.
fn requeue_ready(
    requeue: &Requeue,
    flow: &MatchServiceClient,
    view: &CareerView,
    session: &ClientSession,
    screen: crate::frontend::AppScreen,
) -> bool {
    screen == crate::frontend::AppScreen::Home
        && !flow.active
        && flow.allocation.is_none()
        && session.state() == crate::net::ClientConnectionState::Connected
        && session.server_addr() == requeue.lobby
        && !session.has_committed_join()
        && view.match_service.is_some()
}

/// A queue's name in the active language (LR-08).
pub(crate) fn queue_name(preference: MatchPreference) -> &'static str {
    tr(match preference {
        MatchPreference::Ranked => "queue.ranked",
        MatchPreference::Casual => "queue.casual",
        MatchPreference::BotPractice => "queue.bots",
    })
}

/// "Ranked · Rated": the queue and whether its match changes rating.
pub(crate) fn queue_badge(preference: MatchPreference, rated: bool) -> String {
    trf(
        "queue.badge",
        &[
            ("queue", &queue_name(preference)),
            (
                "rating",
                &tr(if rated {
                    "queue.rated"
                } else {
                    "queue.unrated"
                }),
            ),
        ],
    )
}

/// The matchmaking status line for the searching screen, in the active language.
pub(crate) fn status_text(view: &MatchServiceView) -> String {
    match view {
        MatchServiceView::Idle => tr("searching.match.connecting").into(),
        MatchServiceView::Waiting {
            preference,
            humans,
            needed,
            elapsed_secs,
            bot_fill_after_secs,
            capacity_wait,
            searching,
            capacity_line,
            party_gathering,
            ..
        } => {
            if let Some(gathering) = party_gathering {
                return if gathering.missing.is_empty() {
                    trf(
                        "queue.party_wait",
                        &[
                            ("count", &gathering.needed),
                            ("seconds", &gathering.remaining_secs),
                        ],
                    )
                } else {
                    trf(
                        "queue.party_wait_named",
                        &[
                            ("names", &gathering.missing.join(", ")),
                            ("seconds", &gathering.remaining_secs),
                        ],
                    )
                };
            }
            if *capacity_wait {
                return capacity_text(capacity_line.as_ref());
            }
            let policy = match preference {
                MatchPreference::Casual => {
                    bot_fill_after_secs.map_or(tr("searching.match.preparing").into(), |seconds| {
                        trf(
                            "searching.match.bot_fill",
                            &[("seconds", &seconds.saturating_sub(*elapsed_secs))],
                        )
                    })
                }
                MatchPreference::Ranked => tr("searching.match.humans_only").into(),
                MatchPreference::BotPractice => tr("searching.match.bot_practice").into(),
            };
            let waiting = trf(
                "searching.match.waiting",
                &[
                    ("humans", humans),
                    ("needed", needed),
                    ("policy", &policy),
                    ("elapsed", elapsed_secs),
                ],
            );
            // Everyone searching this queue, whatever their cohort (O-1).
            match searching {
                Some(count) => {
                    format!("{waiting}\n{}", trf("queue.searching", &[("count", count)]))
                }
                None => waiting,
            }
        }
        MatchServiceView::ReadyCheck {
            accepted,
            accepted_count,
            needed,
            remaining_secs,
            ..
        } => trf(
            if *accepted {
                "queue.ready.accepted"
            } else {
                "queue.ready.found"
            },
            &[
                ("count", accepted_count),
                ("needed", needed),
                ("seconds", remaining_secs),
            ],
        ),
        MatchServiceView::Allocating => tr("searching.match.allocating").into(),
        MatchServiceView::Assigned {
            in_match: Some(state),
            ..
        } => in_match_text(*state),
        MatchServiceView::Assigned { .. } => tr("searching.match.assigned").into(),
        MatchServiceView::Failed { code } => failed_text(code),
    }
}

/// Every arena is busy (LR-09): the player's place in the line for the next
/// free arena and the estimated wait, when the lobby sent them.
fn capacity_text(line: Option<&CapacityLine>) -> String {
    let Some(line) = line else {
        return tr("searching.match.capacity").into();
    };
    match line.eta_minutes() {
        Some(minutes) => trf(
            "capacity.line_eta",
            &[("position", &line.position), ("minutes", &minutes)],
        ),
        None => trf("capacity.line", &[("position", &line.position)]),
    }
}

/// A lobby failure code: its own copy when the `queue` dictionary has one
/// (`queue.failed.<code>`), otherwise the generic line with the code.
fn failed_text(code: &str) -> String {
    let known = !code.is_empty()
        && code
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte == b'_');
    known
        .then(|| crate::i18n::lookup(&format!("queue.failed.{code}")))
        .flatten()
        .map_or_else(
            || trf("searching.match.failed", &[("code", &code)]),
            str::to_owned,
        )
}

/// The in-match state (LR-13): the player is still in a running match, which
/// ends by the given time at the latest.
pub(crate) fn in_match_text(state: InMatch) -> String {
    state.ends_within_minutes().map_or_else(
        || tr("rejoin.status_open").to_owned(),
        |minutes| trf("rejoin.status", &[("minutes", &minutes)]),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn device_resume_refreshes_the_same_queue_and_preserves_explicit_consent() {
        let mut flow = MatchServiceClient {
            active: true,
            request_id: 42,
            ready_answer: Some(("accepted-before-sleep".into(), true)),
            last_request: Some(Instant::now()),
            ..default()
        };
        assert!(flow.refresh_after_resume());
        assert!(flow.last_request.is_none());
        assert_eq!(flow.request_id, 42);
        assert_eq!(
            flow.ready_answer,
            Some(("accepted-before-sleep".into(), true))
        );
        flow.allocation = Some(allocation());
        flow.last_request = Some(Instant::now());
        assert!(!flow.refresh_after_resume());
        assert!(flow.last_request.is_some());
        flow.allocation = None;
        flow.active = false;
        assert!(!flow.refresh_after_resume());
    }

    #[test]
    fn cancellation_discards_pending_handoff() {
        let mut flow = MatchServiceClient {
            active: true,
            lobby_addr: Some("127.0.0.1:4000".into()),
            ..default()
        };
        assert!(flow.is_searching());
        assert_eq!(flow.take_return_to_lobby(), None);
        assert!(!flow.is_searching());
        assert!(flow.lobby_addr.is_none());
    }
    fn allocation() -> MatchAllocation {
        MatchAllocation {
            allocation_id: "allocated".into(),
            endpoint: "127.0.0.1:4001".into(),
            preference: MatchPreference::Casual,
            team: shared::map::Team::Green,
            human_count: 1,
            bot_count: 9,
            rated: false,
            join_deadline_ms: 0,
        }
    }

    fn lock_in() -> NetworkCommand {
        NetworkCommand::JoinPrematch {
            handheld: Default::default(),
            character: crate::team::CharacterChoice::default(),
            hero_class: shared::HeroClass::Mage,
            avatar: Some("agnes".into()),
            sprite_character: None,
        }
    }

    #[test]
    fn rematch_uses_the_confirmed_hero_without_reusing_the_previous_skin() {
        let mut flow = MatchServiceClient {
            last_queue_join: Some(lock_in()),
            ..Default::default()
        };
        flow.repeat_hero(shared::HeroClass::Cleric);
        assert!(matches!(
            flow.last_queue_join,
            Some(NetworkCommand::JoinPrematch {
                hero_class: shared::HeroClass::Cleric,
                avatar: Some(ref slug),
                ..
            }) if slug == "set01-healer"
        ));
    }

    /// DECISIONS R7.4: Play again after an allocated match remembers the
    /// lobby and the same lock-in, survives the return to the lobby, and is
    /// sent once that lobby offers matchmaking again on Home.
    #[test]
    fn play_again_after_an_allocated_match_queues_the_same_lock_in_on_the_lobby() {
        use crate::frontend::AppScreen;
        let view = CareerView {
            match_service: Some(MatchServiceView::Idle),
            ..default()
        };
        let mut flow = MatchServiceClient::default();
        assert!(!flow.request_requeue(), "nothing to repeat without a queue");
        assert!(flow.intercept_join(&view, "127.0.0.1:4000", &lock_in()));
        flow.allocation = Some(allocation());
        flow.pending_join = None;
        assert!(flow.request_requeue());
        // LeaveMatch returns to the lobby and ends the old search …
        assert_eq!(
            flow.take_return_to_lobby().as_deref(),
            Some("127.0.0.1:4000")
        );
        // … but not the Play again.
        let requeue = flow.requeue.clone().expect("kept across the return");
        assert!(matches!(requeue.join, NetworkCommand::JoinPrematch { .. }));
        let mut session = ClientSession::default();
        session.set_state_for_test(crate::net::ClientConnectionState::Connected);
        let ready =
            |flow: &MatchServiceClient, view: &CareerView, session: &ClientSession, screen| {
                requeue_ready(flow.requeue.as_ref().unwrap(), flow, view, session, screen)
            };
        // Still on the result screen, or on the worker, or before the lobby's
        // career view: wait.
        assert!(!ready(&flow, &view, &session, AppScreen::PostMatch));
        assert!(
            !ready(&flow, &view, &session, AppScreen::Home),
            "other address"
        );
        session.set_server_addr_for_test("127.0.0.1:4000");
        assert!(!ready(
            &flow,
            &CareerView::default(),
            &session,
            AppScreen::Home
        ));
        assert!(ready(&flow, &view, &session, AppScreen::Home));
    }

    #[test]
    fn play_again_follows_the_lobby_into_the_search_and_gives_up_elsewhere() {
        use crate::frontend::AppScreen;
        let mut app = App::new();
        app.add_plugins(bevy::state::app::StatesPlugin)
            .init_state::<AppScreen>()
            .init_resource::<CareerClient>()
            .add_message::<NetworkCommand>()
            .add_systems(Update, resume_requeue);
        let mut session = ClientSession::default();
        session.set_state_for_test(crate::net::ClientConnectionState::Connected);
        session.set_server_addr_for_test("127.0.0.1:4000");
        app.insert_resource(session);
        app.world_mut()
            .resource_mut::<CareerClient>()
            .view
            .match_service = Some(MatchServiceView::Idle);
        let mut flow = MatchServiceClient {
            requeue: Some(Requeue {
                lobby: "127.0.0.1:4000".into(),
                join: lock_in(),
                since: Instant::now(),
                notice: None,
            }),
            ..default()
        };
        app.insert_resource(flow);
        app.update();
        app.update();
        assert_eq!(
            *app.world().resource::<State<AppScreen>>().get(),
            AppScreen::Searching
        );
        let sent = app
            .world_mut()
            .resource_mut::<Messages<NetworkCommand>>()
            .drain()
            .filter(|command| matches!(command, NetworkCommand::JoinPrematch { .. }))
            .count();
        assert_eq!(sent, 1, "the same lock-in, once");
        assert!(
            app.world()
                .resource::<MatchServiceClient>()
                .requeue
                .is_none()
        );

        // Leaving Home for another screen drops it.
        flow = MatchServiceClient {
            requeue: Some(Requeue {
                lobby: "127.0.0.1:4000".into(),
                join: lock_in(),
                since: Instant::now(),
                notice: None,
            }),
            ..default()
        };
        app.insert_resource(flow);
        app.world_mut()
            .resource_mut::<NextState<AppScreen>>()
            .set(AppScreen::Collection);
        app.update();
        app.update();
        assert!(
            app.world()
                .resource::<MatchServiceClient>()
                .requeue
                .is_none()
        );
    }

    #[test]
    fn saved_resume_rejects_reused_endpoint_before_sending_hero_join() {
        let mut flow = MatchServiceClient {
            active: true,
            allocation: Some(allocation()),
            pending_join: Some(lock_in()),
            resume_scope: Some((7, 2)),
            ..default()
        };
        let endpoint = flow.allocation.as_ref().unwrap().endpoint.clone();
        flow.lobby_addr = Some("127.0.0.1:4000".into());
        let mut session = ClientSession::queued_for_test();
        session.set_server_addr_for_test(endpoint);
        let mut app = App::new();
        app.init_resource::<CareerClient>()
            .init_resource::<CareerIdentity>()
            .init_resource::<ClientSessionId>()
            .add_message::<NetworkCommand>()
            .add_message::<SessionUiCommand>()
            .insert_resource(flow)
            .insert_resource(session)
            .insert_resource(GameStateSnapshot {
                meta: shared::protocol::SnapshotMeta::new(8, 1, 1),
                ..default()
            })
            .add_systems(Update, update_match_service);
        app.update();
        assert!(
            app.world()
                .resource::<Messages<NetworkCommand>>()
                .is_empty()
        );
        assert!(
            app.world()
                .resource::<MatchServiceClient>()
                .pending_join
                .is_none()
        );
        assert!(
            app.world_mut()
                .resource_mut::<Messages<SessionUiCommand>>()
                .drain()
                .any(|event| matches!(event, SessionUiCommand::LeaveMatch))
        );
    }

    #[test]
    fn terminal_abandoned_allocation_stops_rejoin_without_a_victory_snapshot() {
        use shared::career::{MatchOutcome, MatchResult};
        let mut app = App::new();
        app.init_resource::<CareerClient>()
            .init_resource::<CareerIdentity>()
            .init_resource::<ClientSessionId>()
            .add_message::<NetworkCommand>()
            .add_message::<SessionUiCommand>()
            .insert_resource(ClientSession::reconnecting_for_test())
            .insert_resource(MatchServiceClient {
                active: true,
                allocation: Some(allocation()),
                pending_join: Some(lock_in()),
                ..default()
            })
            .insert_resource(GameStateSnapshot {
                meta: shared::protocol::SnapshotMeta::new(7, 2, 5),
                state: crate::net::GameState::Running,
                ..default()
            })
            .add_systems(Update, update_match_service);
        let result = MatchResult {
            ranked_season_id: None,
            gameplay_started: true,
            end_reason: None,
            result_id: "abandoned".into(),
            server_epoch: 7,
            match_id: 1,
            started_at_ms: 0,
            ended_at_ms: 1000,
            duration_ms: 1000,
            map_profile: "verdant_default".into(),
            ruleset: "public-casual-v1".into(),
            outcome: MatchOutcome::Abandoned,
            winner: None,
            rated: false,
            unrated_reason: None,
            participants: vec![],
            saved: false,
        };
        app.world_mut()
            .resource_mut::<CareerClient>()
            .view
            .last_result = Some(result);
        app.update();
        assert!(
            app.world().resource::<ClientSession>().has_committed_join(),
            "previous receipt must not stop a new match"
        );
        app.world_mut()
            .resource_mut::<CareerClient>()
            .view
            .last_result
            .as_mut()
            .unwrap()
            .match_id = 2;
        app.update();
        assert!(!app.world().resource::<ClientSession>().has_committed_join());
        assert!(
            app.world()
                .resource::<MatchServiceClient>()
                .allocation
                .is_some(),
            "Home/Play again still need the return address"
        );
        // The result can arrive before either the worker's disk receipt or the
        // lobby cache leaves Running. Leaving also covers the client's 180s
        // cutoff while the server still retains its seat until about 185s.
        let lobby = "127.0.0.1:4000";
        let lobby_view = CareerView {
            match_service: Some(MatchServiceView::Idle),
            ..default()
        };
        let request_id = {
            let mut flow = app.world_mut().resource_mut::<MatchServiceClient>();
            flow.lobby_addr = Some(lobby.into());
            assert_eq!(flow.take_return_to_lobby().as_deref(), Some(lobby));
            assert!(flow.intercept_join(&lobby_view, lobby, &lock_in()));
            flow.request_id
        };
        app.insert_resource(CareerIdentity::authenticated_for_test(
            lobby,
            9,
            "mobile-retired",
        ));
        app.insert_resource(ClientSessionId("mobile-retired".into()));
        {
            let mut session = app.world_mut().resource_mut::<ClientSession>();
            session.set_server_addr_for_test(lobby);
            session.set_state_for_test(crate::net::ClientConnectionState::Connected);
        }
        app.world_mut().resource_mut::<GameStateSnapshot>().meta =
            shared::protocol::SnapshotMeta::new(9, 1, 1);
        {
            let mut career = app.world_mut().resource_mut::<CareerClient>();
            career.view = CareerView {
                match_service_request_id: Some(request_id),
                match_service: Some(MatchServiceView::Assigned {
                    allocation: allocation(),
                    in_match: None,
                }),
                ..default()
            };
        }
        for _ in 0..2 {
            app.world_mut()
                .resource_mut::<MatchServiceClient>()
                .last_request = Some(Instant::now() - Duration::from_secs(3));
            app.update();
            assert!(
                app.world()
                    .resource::<MatchServiceClient>()
                    .allocation
                    .is_none()
            );
            assert!(app.world().resource::<MatchServiceClient>().is_searching());
            assert!(
                app.world()
                    .resource::<Messages<SessionUiCommand>>()
                    .is_empty(),
                "old allocation must not get a handoff even with a matching request ID"
            );
            assert_eq!(app.world_mut().resource_mut::<Messages<NetworkCommand>>().drain()
                .filter(|command| matches!(command, NetworkCommand::Career(shared::career::CareerRequest::FindMatch { request_id: id, .. }) if *id == request_id)).count(), 1,
                "rejecting the old worker must keep retrying matchmaking");
        }
        let mut next_allocation = allocation();
        next_allocation.allocation_id = "next-allocation".into();
        // Worker ports are reused; allocation identity, not endpoint, is the boundary.
        app.world_mut()
            .resource_mut::<CareerClient>()
            .view
            .match_service = Some(MatchServiceView::Assigned {
            allocation: next_allocation.clone(),
            in_match: None,
        });
        app.update();
        assert_eq!(
            app.world()
                .resource::<MatchServiceClient>()
                .allocation
                .as_ref()
                .unwrap()
                .allocation_id,
            next_allocation.allocation_id
        );
        assert!(app.world_mut().resource_mut::<Messages<SessionUiCommand>>().drain()
            .any(|command| matches!(command, SessionUiCommand::ConnectAllocated(endpoint) if endpoint == next_allocation.endpoint)));
    }

    /// The app and client state right after the lobby's handoff: searching
    /// from `lobby`, allocated `allocation()`, connected to its worker with the
    /// lock-in sent.
    fn allocated_app(session: ClientSession) -> App {
        let lobby_view = CareerView {
            match_service: Some(MatchServiceView::Idle),
            ..default()
        };
        let mut flow = MatchServiceClient::default();
        assert!(flow.intercept_join(&lobby_view, "127.0.0.1:4000", &lock_in()));
        flow.allocation = Some(allocation());
        flow.pending_join = None;
        let mut session = session;
        session.set_server_addr_for_test(allocation().endpoint);
        let mut app = App::new();
        app.add_plugins(bevy::state::app::StatesPlugin)
            .init_state::<crate::frontend::AppScreen>()
            .init_resource::<CareerClient>()
            .init_resource::<CareerIdentity>()
            .init_resource::<ClientSessionId>()
            .init_resource::<GameStateSnapshot>()
            .add_message::<NetworkCommand>()
            .add_message::<SessionUiCommand>()
            .insert_resource(flow)
            .insert_resource(session)
            .add_systems(Update, (update_match_service, resume_requeue).chain());
        app
    }

    fn leave_requested(app: &mut App) -> bool {
        app.world_mut()
            .resource_mut::<Messages<SessionUiCommand>>()
            .drain()
            .any(|command| matches!(command, SessionUiCommand::LeaveMatch))
    }

    /// A worker that rejects the join, never answers, or stays lost for the
    /// pre-start window before its match ran: the client drops the dead join,
    /// leaves through the shell's cleanup and, back on the lobby, sends the
    /// same lock-in with the "a player did not connect" notice.
    #[test]
    fn a_worker_lost_before_the_match_started_queues_the_same_lock_in_again() {
        use crate::frontend::AppScreen;
        use crate::net::ClientConnectionState;
        let rejected = || {
            let mut session = ClientSession::queued_for_test();
            session.reject_for_test(shared::protocol::JoinRejection::MatchFull);
            session
        };
        let never_answered = || {
            let mut session = ClientSession::default();
            session.set_state_for_test(ClientConnectionState::Disconnected);
            session
        };
        let lost = || ClientSession::lost_before_start_for_test(true);
        for (name, session) in [
            ("rejected", rejected()),
            ("never answered", never_answered()),
            ("transport lost", lost()),
        ] {
            let mut app = allocated_app(session);
            app.update();
            assert!(leave_requested(&mut app), "{name}: leaves the worker");
            let session = app.world().resource::<ClientSession>();
            assert!(!session.has_committed_join(), "{name}");
            assert!(!session.join_blocked(), "{name}");
            let flow = app.world().resource::<MatchServiceClient>();
            assert!(
                !flow.active,
                "{name}: automatic return must not send CancelQueue"
            );
            assert!(flow.pending_join.is_none(), "{name}");
            let requeue = flow.requeue.clone().expect("the re-search is queued");
            assert_eq!(requeue.lobby, "127.0.0.1:4000", "{name}");
            assert_eq!(requeue.notice, Some(WORKER_LOST_NOTICE), "{name}");
            assert!(
                matches!(requeue.join, NetworkCommand::JoinPrematch { .. }),
                "{name}"
            );
        }

        // The whole way back: LeaveMatch returns to the lobby, the lobby
        // offers matchmaking on Home, the lock-in goes out once and the new
        // search carries the notice until the player leaves it.
        let mut app = allocated_app(rejected());
        app.update();
        assert!(leave_requested(&mut app));
        {
            let mut flow = app.world_mut().resource_mut::<MatchServiceClient>();
            assert_eq!(
                flow.take_return_to_lobby().as_deref(),
                Some("127.0.0.1:4000")
            );
            assert!(flow.requeue.is_some(), "survives the return");
            assert_eq!(flow.notice(), None, "not searching yet");
            let mut session = app.world_mut().resource_mut::<ClientSession>();
            *session = ClientSession::default();
            session.set_state_for_test(ClientConnectionState::Connected);
            session.set_server_addr_for_test("127.0.0.1:4000");
            app.world_mut()
                .resource_mut::<CareerClient>()
                .view
                .match_service = Some(MatchServiceView::Idle);
        }
        app.update();
        app.update();
        assert_eq!(
            *app.world().resource::<State<AppScreen>>().get(),
            AppScreen::Searching
        );
        let joins: Vec<_> = app
            .world_mut()
            .resource_mut::<Messages<NetworkCommand>>()
            .drain()
            .filter(|command| matches!(command, NetworkCommand::JoinPrematch { .. }))
            .collect();
        assert_eq!(joins.len(), 1, "the same lock-in, once");
        let view = app.world().resource::<CareerClient>().view.clone();
        let mut flow = app.world_mut().resource_mut::<MatchServiceClient>();
        assert!(flow.intercept_join(&view, "127.0.0.1:4000", &joins[0]));
        assert_eq!(flow.notice(), Some(WORKER_LOST_NOTICE));
        assert!(flow.is_searching());
        // Cancelling the search drops the notice; a fresh lock-in never has one.
        flow.take_return_to_lobby();
        assert_eq!(flow.notice(), None);
        assert!(flow.intercept_join(&view, "127.0.0.1:4000", &lock_in()));
        assert_eq!(flow.notice(), None);
    }

    #[test]
    fn automatic_requeue_survives_the_old_screen_until_the_shell_returns_home() {
        use crate::frontend::AppScreen;
        for screen in [AppScreen::Searching, AppScreen::Draft, AppScreen::Loading] {
            let mut app = allocated_app(ClientSession::lost_before_start_for_test(true));
            app.world_mut()
                .resource_mut::<NextState<AppScreen>>()
                .set(screen);
            app.update();
            assert!(leave_requested(&mut app), "{screen:?}");
            app.update();
            let flow = app.world().resource::<MatchServiceClient>();
            assert!(
                flow.requeue.is_some(),
                "{screen:?}: keep the re-search during cleanup"
            );
            assert!(
                !flow.active,
                "{screen:?}: no cancellation on an automatic return"
            );
        }
    }

    /// A worker that ran (or finished) is a seat to reclaim, not a match that
    /// never started: no automatic re-search, the long reconnect stands. A
    /// resume of a saved seat keeps its own return path.
    #[test]
    fn a_lost_worker_after_the_match_started_is_not_requeued() {
        let mut session = ClientSession::queued_for_test();
        session.reject_for_test(shared::protocol::JoinRejection::MatchFull);
        let mut app = allocated_app(session);
        app.world_mut().resource_mut::<GameStateSnapshot>().state = crate::net::GameState::Running;
        app.update();
        assert!(!leave_requested(&mut app));
        assert!(
            app.world()
                .resource::<MatchServiceClient>()
                .requeue
                .is_none()
        );
        assert!(app.world().resource::<ClientSession>().has_committed_join());

        // Reconnecting within the pre-start window: still waiting.
        let mut app = allocated_app(ClientSession::lost_before_start_for_test(false));
        app.update();
        assert!(!leave_requested(&mut app));
        assert!(
            app.world()
                .resource::<MatchServiceClient>()
                .requeue
                .is_none()
        );

        // A saved resume whose join is refused returns without a re-search.
        let mut session = ClientSession::queued_for_test();
        session.reject_for_test(shared::protocol::JoinRejection::MatchFull);
        let mut app = allocated_app(session);
        app.world_mut()
            .resource_mut::<MatchServiceClient>()
            .resume_scope = Some((7, 2));
        app.update();
        assert!(leave_requested(&mut app));
        assert!(
            app.world()
                .resource::<MatchServiceClient>()
                .requeue
                .is_none()
        );
    }

    /// Automatic re-searches are bounded per lock-in: a worker that keeps
    /// failing leaves the player on Home instead of looping.
    #[test]
    fn automatic_requeues_are_bounded_per_lock_in() {
        let lobby_view = CareerView {
            match_service: Some(MatchServiceView::Idle),
            ..default()
        };
        let mut flow = MatchServiceClient::default();
        assert!(flow.intercept_join(&lobby_view, "127.0.0.1:4000", &lock_in()));
        for _ in 0..MAX_AUTO_REQUEUES {
            flow.allocation = Some(allocation());
            assert!(flow.requeue_after_lost_worker());
            flow.take_return_to_lobby();
            let requeue = flow.requeue.take().unwrap();
            flow.pending_notice = requeue.notice;
            assert!(flow.intercept_join(&lobby_view, "127.0.0.1:4000", &requeue.join));
            assert_eq!(flow.notice(), Some(WORKER_LOST_NOTICE));
        }
        flow.allocation = Some(allocation());
        assert!(!flow.requeue_after_lost_worker(), "budget spent");
        assert!(flow.requeue.is_none());
        // Play again is not automatic and always allowed.
        assert!(flow.request_requeue());
        // The player's own lock-in starts a new budget.
        flow.take_return_to_lobby();
        flow.requeue = None;
        assert!(flow.intercept_join(&lobby_view, "127.0.0.1:4000", &lock_in()));
        flow.allocation = Some(allocation());
        assert!(flow.requeue_after_lost_worker());
    }

    fn in_match(ends_within_secs: Option<u64>) -> MatchServiceView {
        MatchServiceView::Assigned {
            allocation: allocation(),
            in_match: Some(InMatch { ends_within_secs }),
        }
    }

    /// LR-13: Play after leaving a running match. The lobby answers with the
    /// in-match state: no handoff and no endless "connecting", the search
    /// keeps retrying (it queues once the match ends), and Resume goes back to
    /// that seat with this search's lock-in.
    #[test]
    fn play_after_leaving_a_running_match_offers_resume_instead_of_a_handoff() {
        let lobby = "127.0.0.1:4000";
        let mut app = App::new();
        app.init_resource::<CareerClient>()
            .init_resource::<crate::net::recovery::ResumeMatchState>()
            .add_message::<NetworkCommand>()
            .add_message::<SessionUiCommand>()
            .insert_resource(CareerIdentity::authenticated_for_test(lobby, 9, "seat-a"))
            .insert_resource(ClientSessionId("seat-a".into()))
            .insert_resource(GameStateSnapshot {
                meta: shared::protocol::SnapshotMeta::new(9, 1, 1),
                ..default()
            })
            .add_systems(
                Update,
                (crate::net::recovery::resume_actions, update_match_service).chain(),
            );
        let mut session = ClientSession::default();
        session.set_state_for_test(crate::net::ClientConnectionState::Connected);
        session.set_server_addr_for_test(lobby);
        app.insert_resource(session);
        // The player was in this allocation and pressed Leave …
        let mut flow = MatchServiceClient {
            active: true,
            allocation: Some(allocation()),
            lobby_addr: Some(lobby.into()),
            ..default()
        };
        assert_eq!(flow.take_return_to_lobby().as_deref(), Some(lobby));
        // … then Play on Home: a fresh search.
        let idle = CareerView {
            match_service: Some(MatchServiceView::Idle),
            ..default()
        };
        assert!(flow.intercept_join(&idle, lobby, &lock_in()));
        let request_id = flow.request_id;
        app.insert_resource(flow);
        app.world_mut().resource_mut::<CareerClient>().view = CareerView {
            match_service_request_id: Some(request_id),
            match_service: Some(in_match(Some(600))),
            ..default()
        };
        let drain_network = |app: &mut App| {
            app.world_mut()
                .resource_mut::<Messages<NetworkCommand>>()
                .drain()
                .collect::<Vec<_>>()
        };
        let drain_session = |app: &mut App| {
            app.world_mut()
                .resource_mut::<Messages<SessionUiCommand>>()
                .drain()
                .collect::<Vec<_>>()
        };
        for _ in 0..2 {
            app.world_mut()
                .resource_mut::<MatchServiceClient>()
                .last_request = Some(Instant::now() - Duration::from_secs(3));
            app.update();
            assert!(drain_session(&mut app).is_empty(), "never a handoff");
            let sent = drain_network(&mut app);
            assert!(
                matches!(sent[..], [NetworkCommand::Career(shared::career::CareerRequest::FindMatch { request_id: id, .. })] if id == request_id),
                "the search keeps retrying: {sent:?}"
            );
            let flow = app.world().resource::<MatchServiceClient>();
            assert!(flow.allocation.is_none() && flow.is_searching());
            let view = &app.world().resource::<CareerClient>().view;
            let (seat, state) = flow.in_match(view).expect("the in-match state");
            assert_eq!(seat.allocation_id, "allocated");
            assert_eq!(state.ends_within_minutes(), Some(10));
            assert!(!flow.closing_left_allocation(view));
        }
        // A stale answer (another request) offers nothing.
        let mut stale = app.world().resource::<CareerClient>().view.clone();
        stale.match_service_request_id = Some(request_id + 1);
        assert!(
            app.world()
                .resource::<MatchServiceClient>()
                .in_match(&stale)
                .is_none()
        );

        // Resume.
        app.world_mut().write_message(SessionUiCommand::ResumeMatch);
        app.update();
        let connect = drain_session(&mut app);
        assert!(
            connect.iter().any(|command| matches!(command, SessionUiCommand::ConnectAllocated(endpoint) if endpoint == "127.0.0.1:4001")),
            "{connect:?}"
        );
        assert!(
            drain_network(&mut app).is_empty(),
            "no FindMatch once resuming"
        );
        {
            let flow = app.world().resource::<MatchServiceClient>();
            assert_eq!(
                flow.allocation.as_ref().map(|a| a.allocation_id.as_str()),
                Some("allocated")
            );
            assert!(flow.resuming && flow.last_left_allocation.is_none());
        }
        // On the worker, the retained lock-in reclaims the seat.
        app.world_mut()
            .resource_mut::<ClientSession>()
            .set_server_addr_for_test("127.0.0.1:4001");
        app.insert_resource(CareerIdentity::authenticated_for_test(
            "127.0.0.1:4001",
            9,
            "seat-a",
        ));
        app.update();
        assert!(matches!(
            drain_network(&mut app)[..],
            [NetworkCommand::JoinPrematch { .. }]
        ));
        // A worker that refuses the seat sends the player back to the lobby.
        app.world_mut()
            .resource_mut::<ClientSession>()
            .reject_for_test(shared::protocol::JoinRejection::SessionActive);
        app.update();
        assert!(
            drain_session(&mut app)
                .iter()
                .any(|command| matches!(command, SessionUiCommand::LeaveMatch))
        );
        assert!(!app.world().resource::<MatchServiceClient>().active);
    }

    #[test]
    fn maintenance_keeps_the_same_search_and_never_reuses_old_consent() {
        let lobby = "127.0.0.1:4000";
        let mut session = ClientSession::default();
        session.set_state_for_test(crate::net::ClientConnectionState::Connected);
        session.set_server_addr_for_test(lobby);
        let mut app = App::new();
        app.insert_resource(session)
            .insert_resource(CareerIdentity::authenticated_for_test(lobby, 9, "seat-a"))
            .insert_resource(ClientSessionId("seat-a".into()))
            .insert_resource(GameStateSnapshot {
                meta: shared::protocol::SnapshotMeta::new(9, 1, 1),
                ..default()
            })
            .insert_resource(MatchServiceClient {
                active: true,
                request_id: 77,
                preference: MatchPreference::Casual,
                pending_join: Some(lock_in()),
                ready_answer: Some(("cancelled-by-maintenance".into(), true)),
                ..default()
            })
            .init_resource::<CareerClient>()
            .add_message::<NetworkCommand>()
            .add_message::<SessionUiCommand>()
            .add_systems(Update, update_match_service);
        app.world_mut().resource_mut::<CareerClient>().view = CareerView {
            match_service_request_id: Some(77),
            match_service: Some(MatchServiceView::Failed {
                code: "server_draining".into(),
            }),
            ..default()
        };
        for _ in 0..2 {
            app.world_mut()
                .resource_mut::<MatchServiceClient>()
                .last_request = None;
            app.update();
            let commands = app
                .world_mut()
                .resource_mut::<Messages<NetworkCommand>>()
                .drain()
                .collect::<Vec<_>>();
            assert!(matches!(
                commands.as_slice(),
                [NetworkCommand::Career(
                    shared::career::CareerRequest::FindMatch { request_id: 77, .. }
                )]
            ));
            assert!(
                app.world_mut()
                    .resource_mut::<Messages<SessionUiCommand>>()
                    .drain()
                    .next()
                    .is_none()
            );
            let flow = app.world().resource::<MatchServiceClient>();
            assert!(flow.is_searching() && flow.allocation.is_none());
            assert!(
                flow.ready_check(&app.world().resource::<CareerClient>().view)
                    .is_none()
            );
        }
        app.world_mut().resource_mut::<MatchServiceClient>().active = false;
        app.update();
        assert!(
            app.world_mut()
                .resource_mut::<Messages<NetworkCommand>>()
                .drain()
                .next()
                .is_none()
        );
    }

    /// The allocation this player left, while the lobby still hands it out
    /// before its match runs, reads as closing, never as connecting.
    #[test]
    fn a_left_allocation_still_handed_out_reads_as_closing() {
        let lobby = "127.0.0.1:4000";
        let idle = CareerView {
            match_service: Some(MatchServiceView::Idle),
            ..default()
        };
        let mut flow = MatchServiceClient {
            active: true,
            allocation: Some(allocation()),
            lobby_addr: Some(lobby.into()),
            ..default()
        };
        flow.take_return_to_lobby();
        assert!(flow.intercept_join(&idle, lobby, &lock_in()));
        let mut view = CareerView {
            match_service_request_id: Some(flow.request_id),
            match_service: Some(MatchServiceView::Assigned {
                allocation: allocation(),
                in_match: None,
            }),
            ..default()
        };
        assert!(flow.closing_left_allocation(&view));
        assert!(flow.in_match(&view).is_none());
        view.match_service = Some(MatchServiceView::Assigned {
            allocation: MatchAllocation {
                allocation_id: "another".into(),
                ..allocation()
            },
            in_match: None,
        });
        assert!(!flow.closing_left_allocation(&view), "a new match connects");
    }

    /// The in-match copy in every language, with and without a known end.
    #[test]
    fn the_in_match_state_is_localized() {
        if crate::i18n::testing::isolated("match_service::tests::the_in_match_state_is_localized") {
            return;
        }
        use crate::i18n::{I18nPlugin, Locale, LocaleId};
        let mut app = App::new();
        app.add_plugins(I18nPlugin::default());
        assert_eq!(
            status_text(&in_match(Some(121))),
            "You are still in a match · it ends in 3 min at the latest.\nResume it, or wait here: the search starts when it ends."
        );
        assert_eq!(
            status_text(&in_match(None)),
            "You are still in a match.\nResume it, or wait here: the search starts when it ends."
        );
        for (locale, ends) in [
            (
                "ru",
                "Вы всё ещё в матче · он закончится не позже чем через 3 мин.",
            ),
            ("zh-Hans", "你仍在一场对局中 · 最多 3 分钟后结束。"),
        ] {
            app.world_mut()
                .resource_mut::<Locale>()
                .set(LocaleId::parse(locale).unwrap());
            let text = status_text(&in_match(Some(121)));
            assert!(text.starts_with(ends), "{locale}: {text}");
            assert!(!text.contains("match ·"), "{locale}: {text}");
            assert_ne!(status_text(&in_match(None)), text);
            assert_eq!(
                tr("rejoin.resume"),
                if locale == "ru" {
                    "Вернуться в матч"
                } else {
                    "继续对局"
                }
            );
        }
    }

    #[test]
    fn human_only_copy_never_promises_bot_fallback() {
        let text = status_text(&MatchServiceView::Waiting {
            preference: MatchPreference::Ranked,
            humans: 3,
            needed: 10,
            elapsed_secs: 50,
            bot_fill_after_secs: None,
            capacity_wait: false,
            searching: Some(7),
            casual_offer_after_secs: Some(300),
            also_casual: false,
            capacity_line: None,
            party_gathering: None,
        });
        assert!(text.contains("3/10"));
        assert!(text.contains("no bots"));
        assert!(!text.contains("fill empty"));
        assert!(text.ends_with("\n7 searching this queue"), "{text}");
    }

    fn ranked_wait(elapsed_secs: u64, also_casual: bool) -> CareerView {
        CareerView {
            match_service_request_id: Some(0),
            match_service: Some(MatchServiceView::Waiting {
                preference: MatchPreference::Ranked,
                humans: 2,
                needed: 10,
                elapsed_secs,
                bot_fill_after_secs: None,
                capacity_wait: false,
                searching: Some(2),
                casual_offer_after_secs: Some(300),
                also_casual,
                capacity_line: None,
                party_gathering: None,
            }),
            ..default()
        }
    }

    /// O-1: after five minutes of Ranked the search may also search Casual
    /// PvP. Taking the offer goes out at once on the next `FindMatch`, keeps
    /// the Ranked preference, and a new search starts without it.
    #[test]
    fn a_ranked_search_takes_the_casual_offer_once_it_is_due() {
        let mut flow = MatchServiceClient {
            active: true,
            preference: MatchPreference::Ranked,
            ..default()
        };
        assert_eq!(
            flow.casual_offer(&ranked_wait(299, false)),
            CasualOffer::Hidden
        );
        assert_eq!(
            flow.casual_offer(&ranked_wait(300, false)),
            CasualOffer::Offered
        );
        flow.last_request = Some(Instant::now());
        flow.take_casual_offer();
        assert!(flow.also_casual && flow.last_request.is_none());
        assert_eq!(
            flow.casual_offer(&ranked_wait(301, false)),
            CasualOffer::Pending
        );
        assert_eq!(
            flow.casual_offer(&ranked_wait(302, true)),
            CasualOffer::Searching
        );
        // Another queue has no offer; a Casual search cannot take one.
        let mut casual = MatchServiceClient {
            active: true,
            preference: MatchPreference::Casual,
            ..default()
        };
        casual.take_casual_offer();
        assert!(!casual.also_casual);
        // Leaving ends it; the next search starts without it.
        flow.take_return_to_lobby();
        assert!(!flow.also_casual);
        flow.also_casual = true;
        let view = CareerView {
            match_service: Some(MatchServiceView::Idle),
            ..default()
        };
        flow.active = false;
        assert!(flow.intercept_join(&view, "127.0.0.1:4000", &lock_in()));
        assert!(!flow.also_casual, "a new search starts in Ranked only");
    }

    /// The offer reaches the lobby on the next `FindMatch`, signed with it.
    #[test]
    fn find_match_carries_the_casual_offer() {
        let lobby = "127.0.0.1:4000";
        let mut app = App::new();
        app.add_message::<NetworkCommand>()
            .add_message::<SessionUiCommand>()
            .init_resource::<CareerClient>()
            .insert_resource(CareerIdentity::authenticated_for_test(lobby, 9, "seat-a"))
            .insert_resource(ClientSessionId("seat-a".into()))
            .insert_resource(GameStateSnapshot {
                meta: shared::protocol::SnapshotMeta::new(9, 1, 1),
                ..default()
            })
            .add_systems(Update, update_match_service);
        let mut session = ClientSession::default();
        session.set_state_for_test(crate::net::ClientConnectionState::Connected);
        session.set_server_addr_for_test(lobby);
        app.insert_resource(session);
        app.insert_resource(MatchServiceClient {
            active: true,
            preference: MatchPreference::Ranked,
            ..default()
        });
        let sent = |app: &mut App| -> Vec<(MatchPreference, bool)> {
            app.world_mut()
                .resource_mut::<Messages<NetworkCommand>>()
                .drain()
                .filter_map(|command| match command {
                    NetworkCommand::Career(shared::career::CareerRequest::FindMatch {
                        preference,
                        also_casual,
                        ..
                    }) => Some((preference, also_casual)),
                    _ => None,
                })
                .collect()
        };
        app.update();
        assert_eq!(sent(&mut app), [(MatchPreference::Ranked, false)]);
        app.world_mut()
            .resource_mut::<MatchServiceClient>()
            .take_casual_offer();
        app.update();
        assert_eq!(sent(&mut app), [(MatchPreference::Ranked, true)]);
    }

    /// LR-08: the badge names the queue and whether it is rated, from the
    /// allocation once there is one; a failure code the queue dictionary
    /// knows gets its own copy.
    #[test]
    fn the_queue_badge_and_failures_are_localized() {
        if crate::i18n::testing::isolated(
            "match_service::tests::the_queue_badge_and_failures_are_localized",
        ) {
            return;
        }
        use crate::i18n::{I18nPlugin, Locale, LocaleId};
        let mut app = App::new();
        app.add_plugins(I18nPlugin::default());
        let lobby = CareerView {
            match_service: Some(MatchServiceView::Idle),
            ..default()
        };
        let mut flow = MatchServiceClient {
            active: true,
            preference: MatchPreference::Ranked,
            ..default()
        };
        assert_eq!(flow.badge(&CareerView::default()), None, "no public lobby");
        assert_eq!(flow.badge(&lobby).as_deref(), Some("Ranked · Rated"));
        flow.preference = MatchPreference::Casual;
        assert_eq!(flow.badge(&lobby).as_deref(), Some("Casual PvP · Unrated"));
        flow.allocation = Some(allocation());
        assert_eq!(
            flow.badge(&CareerView::default()).as_deref(),
            Some("Casual PvP · Unrated")
        );
        let party = MatchServiceView::Failed {
            code: "ranked_party_cohort".into(),
        };
        assert_eq!(
            status_text(&party),
            "Your party's ratings are too far apart for Ranked.\nCancel and play Casual PvP together."
        );
        for (locale, ranked, bots) in [
            (
                "ru",
                "Рейтинговый · С рейтингом",
                "Против ботов · Без рейтинга",
            ),
            ("zh-Hans", "排位赛 · 计入排位", "人机对战 · 不计排位"),
        ] {
            app.world_mut()
                .resource_mut::<Locale>()
                .set(LocaleId::parse(locale).unwrap());
            assert_eq!(queue_badge(MatchPreference::Ranked, true), ranked);
            assert_eq!(queue_badge(MatchPreference::BotPractice, false), bots);
            assert!(!status_text(&party).contains("ranked_party_cohort"));
        }
        // Every code the lobby answers a search with has its own text in every
        // language (never the generic "could not start: <code>" line), as do
        // the re-search notice, the prematch reset codes and the unrated
        // reason the career store sends.
        const LOBBY_CODES: [&str; 15] = [
            "ranked_party_cohort",
            "ranked_locked",
            "ranked_season_ended",
            "arena_limit",
            "practice_cooldown",
            "queue_full",
            "already_queued",
            "allocation_cancelled_or_expired",
            "profile_has_another_session",
            "worker_spawn_failed",
            "lobby_busy",
            "dodge_cooldown",
            "party_member_left",
            "capacity_busy",
            "server_draining",
        ];
        const OTHER_KEYS: [&str; 5] = [
            WORKER_LOST_NOTICE,
            "draft.error.roster_changed",
            "draft.error.loading_timeout",
            "draft.error.start_timeout",
            "career.unrated.not_completed",
        ];
        for locale in ["en", "ru", "zh-Hans"] {
            let id = LocaleId::parse(locale).unwrap();
            app.world_mut().resource_mut::<Locale>().set(id);
            for code in LOBBY_CODES {
                let key = format!("queue.failed.{code}");
                let text = crate::i18n::lookup_in(id, &key)
                    .unwrap_or_else(|| panic!("{locale} lacks {key}"));
                assert!(!text.is_empty(), "{locale} {key}");
                let shown = status_text(&MatchServiceView::Failed { code: code.into() });
                assert_eq!(shown, text, "{locale} {key}");
                assert!(!shown.contains(code), "{locale} {key} shows the code");
            }
            for key in OTHER_KEYS {
                assert!(
                    crate::i18n::lookup_in(id, key).is_some_and(|text| !text.is_empty()),
                    "{locale} lacks {key}"
                );
            }
        }
        // The codes that keep retrying on their own say so; the ones that need
        // the player's hand do not pretend to retry (Russian, the launch language).
        app.world_mut()
            .resource_mut::<Locale>()
            .set(LocaleId::parse("ru").unwrap());
        for code in [
            "queue_full",
            "already_queued",
            "worker_spawn_failed",
            "lobby_busy",
            "capacity_busy",
            "server_draining",
        ] {
            let text = status_text(&MatchServiceView::Failed { code: code.into() });
            assert!(
                text.contains("Повторяем") || text.contains("Продолжаем поиск"),
                "{code}: {text}"
            );
        }
        assert!(
            status_text(&MatchServiceView::Failed {
                code: "allocation_cancelled_or_expired".into()
            })
            .contains("Ищем матч снова")
        );
        for code in [
            "dodge_cooldown",
            "party_member_left",
            "profile_has_another_session",
        ] {
            let text = status_text(&MatchServiceView::Failed { code: code.into() });
            assert!(!text.contains("Повторяем"), "{code}: {text}");
        }
    }
    /// The searching status follows the active language.
    #[test]
    fn status_text_follows_the_language() {
        if crate::i18n::testing::isolated("match_service::tests::status_text_follows_the_language")
        {
            return;
        }
        use crate::i18n::{I18nPlugin, Locale, LocaleId};
        let waiting = MatchServiceView::Waiting {
            preference: MatchPreference::Casual,
            humans: 4,
            needed: 10,
            elapsed_secs: 12,
            bot_fill_after_secs: Some(30),
            capacity_wait: false,
            searching: None,
            casual_offer_after_secs: None,
            also_casual: false,
            capacity_line: None,
            party_gathering: None,
        };
        let failed = MatchServiceView::Failed {
            code: "no_capacity".into(),
        };
        let mut app = App::new();
        app.add_plugins(I18nPlugin::default());
        assert_eq!(
            status_text(&waiting),
            "Players found · 4/10\nBots fill empty seats in 18s · waiting 12s"
        );
        assert_eq!(
            status_text(&failed),
            "Could not start the match: no_capacity\nCancel and try again."
        );
        app.world_mut()
            .resource_mut::<Locale>()
            .set(LocaleId::parse("zh-Hans").unwrap());
        assert_eq!(
            status_text(&waiting),
            "已找到玩家 · 4/10\n18 秒后由电脑玩家补满空位 · 已等待 12 秒"
        );
        assert_eq!(
            status_text(&failed),
            "无法开始对局：no_capacity\n请取消后重试。"
        );
        assert_eq!(
            status_text(&MatchServiceView::Allocating),
            "已找到对局 · 正在准备竞技场…"
        );
    }

    fn capacity_wait(line: Option<CapacityLine>) -> MatchServiceView {
        MatchServiceView::Waiting {
            preference: MatchPreference::BotPractice,
            humans: 1,
            needed: 1,
            elapsed_secs: 20,
            bot_fill_after_secs: None,
            capacity_wait: true,
            searching: None,
            casual_offer_after_secs: None,
            also_casual: false,
            capacity_line: line,
            party_gathering: None,
        }
    }

    /// LR-09: with every arena busy the status names the player's place in
    /// the line and, once known, the estimated wait, in the active language;
    /// an older lobby without the line keeps the plain capacity copy.
    #[test]
    fn a_capacity_wait_shows_the_place_in_line_and_the_estimate() {
        if crate::i18n::testing::isolated(
            "match_service::tests::a_capacity_wait_shows_the_place_in_line_and_the_estimate",
        ) {
            return;
        }
        use crate::i18n::{I18nPlugin, Locale, LocaleId};
        let mut app = App::new();
        app.add_plugins(I18nPlugin::default());
        let place = capacity_wait(Some(CapacityLine {
            position: 3,
            eta_secs: None,
        }));
        let estimate = capacity_wait(Some(CapacityLine {
            position: 2,
            eta_secs: Some(130),
        }));
        assert_eq!(
            status_text(&place),
            "All arenas are busy · you are number 3 in line"
        );
        assert_eq!(
            status_text(&estimate),
            "All arenas are busy · you are number 2 in line · about 3 min"
        );
        assert_eq!(
            status_text(&capacity_wait(None)),
            "All arenas are busy. Your place in the queue is reserved."
        );
        app.world_mut()
            .resource_mut::<Locale>()
            .set(LocaleId::parse("ru").unwrap());
        assert_eq!(
            status_text(&place),
            "Все арены заняты · ваше место в очереди: 3"
        );
        assert_eq!(
            status_text(&estimate),
            "Все арены заняты · ваше место в очереди: 2 · примерно 3 мин."
        );
    }

    /// LR-09: the searching screen offers Offline practice while this search
    /// waits for a free arena, or while the server is too full to sign in;
    /// never for an ordinary wait or another request's answer.
    #[test]
    fn offline_practice_is_offered_only_while_arenas_or_the_server_are_full() {
        let flow = MatchServiceClient {
            active: true,
            ..default()
        };
        let answered = |view: MatchServiceView| CareerView {
            match_service_request_id: Some(0),
            match_service: Some(view),
            ..default()
        };
        assert!(
            flow.offers_offline(&answered(capacity_wait(Some(CapacityLine {
                position: 1,
                eta_secs: None
            }))))
        );
        assert!(flow.offers_offline(&answered(capacity_wait(None))));
        assert!(!flow.offers_offline(&ranked_wait(10, false)));
        let mut stale = answered(capacity_wait(None));
        stale.match_service_request_id = Some(7);
        assert!(!flow.offers_offline(&stale), "another request's answer");
        let full = CareerView {
            match_service: Some(MatchServiceView::Idle),
            error_code: Some(shared::career::error_code::SERVER_FULL.into()),
            ..default()
        };
        assert!(flow.offers_offline(&full));
        assert!(
            !MatchServiceClient::default().offers_offline(&full),
            "not searching"
        );
    }
    #[test]
    fn ready_is_explicit_and_an_answer_cannot_accept_another_roster() {
        let lobby = "127.0.0.1:4000";
        let mut app = App::new();
        app.add_message::<NetworkCommand>()
            .add_message::<SessionUiCommand>()
            .init_resource::<CareerClient>()
            .insert_resource(CareerIdentity::authenticated_for_test(lobby, 9, "seat-a"))
            .insert_resource(ClientSessionId("seat-a".into()))
            .insert_resource(GameStateSnapshot {
                meta: shared::protocol::SnapshotMeta::new(9, 1, 1),
                ..default()
            })
            .add_systems(Update, update_match_service);
        let mut session = ClientSession::default();
        session.set_state_for_test(crate::net::ClientConnectionState::Connected);
        session.set_server_addr_for_test(lobby);
        app.insert_resource(session);
        app.insert_resource(MatchServiceClient {
            active: true,
            ..default()
        });
        let ready = |id: &str, accepted| CareerView {
            match_service_request_id: Some(0),
            match_service: Some(MatchServiceView::ReadyCheck {
                check_id: id.into(),
                preference: MatchPreference::Ranked,
                accepted,
                accepted_count: u32::from(accepted),
                needed: 10,
                remaining_secs: 15,
            }),
            ..default()
        };
        let sent = |app: &mut App| {
            app.world_mut()
                .resource_mut::<Messages<NetworkCommand>>()
                .drain()
                .filter_map(|c| match c {
                    NetworkCommand::Career(shared::career::CareerRequest::ReadyMatch {
                        check_id,
                        accepted,
                        ..
                    }) => Some((check_id, accepted)),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        app.world_mut().resource_mut::<CareerClient>().view = ready("first", false);
        app.update();
        assert!(
            sent(&mut app).is_empty(),
            "a found match never auto-accepts"
        );
        app.world_mut()
            .resource_mut::<MatchServiceClient>()
            .respond_ready(&ready("first", false), true);
        app.update();
        assert_eq!(sent(&mut app), [("first".into(), true)]);
        assert_eq!(
            app.world()
                .resource::<MatchServiceClient>()
                .ready_check(&ready("first", false)),
            Some(("first", true))
        );
        app.world_mut().resource_mut::<CareerClient>().view = ready("second", false);
        app.world_mut()
            .resource_mut::<MatchServiceClient>()
            .last_request = None;
        app.update();
        assert!(sent(&mut app).is_empty(), "a new roster needs a new click");
        assert_eq!(
            app.world()
                .resource::<MatchServiceClient>()
                .ready_check(&ready("second", false)),
            Some(("second", false))
        );
        let mut stale = ready("second", false);
        stale.match_service_request_id = Some(99);
        app.world_mut()
            .resource_mut::<MatchServiceClient>()
            .respond_ready(&stale, true);
        assert_eq!(
            app.world().resource::<MatchServiceClient>().ready_answer,
            Some(("first".into(), true))
        );
    }
}
