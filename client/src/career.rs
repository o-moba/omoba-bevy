//! Authoritative career UI. Match receipts outlive live entities and connections.
// i18n-strict
use crate::ui::Button;
use crate::ui::backdrop::{Backdrop, ScreenRoots};
use crate::ui::viewport::{MenuViewport, ScaleMenus};
#[path = "career_presentation.rs"]
mod presentation;
use crate::{
    i18n::{Locale, data, lookup, tr, trf},
    input_context::InputContextSet,
    net::{GameState, GameStateSnapshot, NetworkCommand, SessionEvent, SessionReactions},
    platform::UiProfile,
    sprite::{PlayerVisualMode, SpriteVisualAssets},
    ui::{
        Activated, TestId, UiAction, UiActionAppExt, UiSet, theme as ui, theme::ButtonKind,
        widgets::ButtonStyle,
    },
};
use bevy::{
    ecs::system::SystemParam,
    input::keyboard::{Key, KeyboardInput},
    prelude::*,
    window::PrimaryWindow,
};
use presentation::{Entry, Frame, Presentation, Scroll};
use shared::career::{
    CareerRequest, CareerView, FriendAction, FriendPresence, FriendProfile, MatchOutcome,
    MatchResult, ParticipantResult, ProfileSummary, QueueView,
};
use std::time::{Duration, Instant};
#[path = "career_devices.rs"]
mod devices;
#[path = "career_protection.rs"]
pub(crate) mod protection;
#[path = "ranked_presentation.rs"]
pub(crate) mod ranked;
#[path = "career_web.rs"]
mod web;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum CareerModal {
    #[default]
    Closed,
    Profile,
    History,
    Result,
    Friends,
    FriendProfile,
    WebLink,
    SignIn,
    Devices,
    /// Protect progress (LR-18): status, recovery codes, VK ID.
    Protect,
}

#[derive(Clone, PartialEq)]
enum PendingKind {
    History,
    Detail(String),
    Nickname(String),
    Friends,
    Friend(String, FriendAction),
    Profile(String),
    Lookup(String),
}

#[derive(Resource, Clone, PartialEq)]
pub(crate) struct CareerClient {
    pub view: CareerView,
    web: web::WebState,
    devices: devices::DeviceState,
    pub(crate) protection: protection::ProtectionState,
    pub public_profile_id: Option<String>,
    pub nickname: String,
    pub local_player_id: Option<u64>,
    pub modal: CareerModal,
    /// Set while the result screen is up: a new match result is recorded
    /// (Details opens it) but does not open the career page over the screen
    /// that already shows it (post-match.md).
    pub hold_result_modal: bool,
    draft: String,
    preedit: String,
    form_error: Option<String>,
    nickname_focused: bool,
    friend_code: String,
    friend_code_focused: bool,
    visited_profile_id: Option<String>,
    ime_owned: bool,
    announced_result: Option<String>,
    announced_player_id: Option<u64>,
    selected_result: Option<String>,
    expanded_player: Option<u64>,
    history_before: Option<u64>,
    history_back: Vec<Option<u64>>,
    request_sequence: u64,
    latest_query: Option<(PendingKind, u64)>,
    pending: Option<(PendingKind, u64, Instant, Instant)>,
    request_error: Option<String>,
}
impl Default for CareerClient {
    fn default() -> Self {
        Self {
            view: CareerView::default(),
            web: web::WebState::default(),
            devices: devices::DeviceState::default(),
            protection: protection::ProtectionState::default(),
            public_profile_id: None,
            nickname: "Player".into(), // i18n-allow: protocol default nickname
            local_player_id: None,
            modal: CareerModal::Closed,
            hold_result_modal: false,
            draft: String::new(),
            preedit: String::new(),
            form_error: None,
            nickname_focused: false,
            friend_code: String::new(),
            friend_code_focused: false,
            visited_profile_id: None,
            ime_owned: false,
            announced_result: None,
            announced_player_id: None,
            selected_result: None,
            expanded_player: None,
            history_before: None,
            history_back: Vec::new(),
            request_sequence: 0,
            latest_query: None,
            pending: None,
            request_error: None,
        }
    }
}
impl CareerClient {
    fn begin_request(&mut self, kind: PendingKind) -> u64 {
        self.request_sequence = self
            .request_sequence
            .checked_add(1)
            .expect("career request sequence exhausted");
        let request_id = self.request_sequence;
        self.latest_query = Some((kind.clone(), request_id));
        let now = Instant::now();
        self.pending = Some((
            kind,
            request_id,
            now + Duration::from_secs(8),
            now + Duration::from_secs(2),
        ));
        self.request_error = None;
        self.view.error = None;
        self.view.loading = true;
        request_id
    }
    fn expire_request(&mut self, now: Instant) {
        if self
            .pending
            .as_ref()
            .is_some_and(|(_, _, deadline, _)| now >= *deadline)
        {
            self.pending = None;
            self.view.loading = false;
            self.request_error = Some(tr("career.error.progress_unavailable").into());
        }
    }
    pub fn modal_open(&self) -> bool {
        self.modal != CareerModal::Closed
    }
    pub fn nickname_editor_open(&self) -> bool {
        self.modal == CareerModal::Profile && self.nickname_focused
    }
    pub(crate) fn request_failed(&mut self, error: String) {
        self.pending = None;
        self.view.loading = false;
        self.request_error = Some(error);
    }
    pub(crate) fn rename_request_id(&mut self) -> u64 {
        if let Some((PendingKind::Nickname(_), request_id, _, _)) = &self.pending {
            *request_id
        } else {
            self.begin_request(PendingKind::Nickname(self.nickname.clone()))
        }
    }
    fn retry_request(&mut self, now: Instant) -> Option<CareerRequest> {
        let (kind, request_id, deadline, next) = self.pending.as_mut()?;
        if now < *next || now >= *deadline {
            return None;
        }
        *next = now + Duration::from_secs(2);
        Some(match kind {
            PendingKind::History => CareerRequest::History {
                request_id: *request_id,
                before: self.history_before,
            },
            PendingKind::Detail(id) => CareerRequest::Detail {
                request_id: *request_id,
                result_id: id.clone(),
            },
            PendingKind::Nickname(name) => CareerRequest::Rename {
                request_id: *request_id,
                nickname: name.clone(),
            },
            PendingKind::Friends => CareerRequest::Friends {
                request_id: *request_id,
            },
            PendingKind::Friend(id, action) => CareerRequest::Friend {
                request_id: *request_id,
                profile_id: id.clone(),
                action: *action,
            },
            PendingKind::Lookup(handle) => CareerRequest::LookupPlayer {
                request_id: *request_id,
                handle: handle.clone(),
            },
            PendingKind::Profile(id) => CareerRequest::Profile {
                request_id: *request_id,
                profile_id: id.clone(),
            },
        })
    }
    /// Only the explicitly enabled native visual QA plugin calls this fixture
    /// boundary. It bypasses networking and is never an authoritative result.
    #[cfg(feature = "qa")]
    pub(crate) fn present_visual_fixture(&mut self, view: CareerView, modal: CareerModal) {
        *self = Self::default();
        self.public_profile_id = view
            .profile
            .as_ref()
            .map(|profile| profile.profile_id.clone());
        self.nickname = view
            .profile
            .as_ref()
            .map_or_else(|| "QA Player".into(), |profile| profile.nickname.clone()); // i18n-allow
        self.draft.clone_from(&self.nickname);
        self.selected_result = view
            .last_result
            .as_ref()
            .map(|result| result.result_id.clone());
        self.announced_result.clone_from(&self.selected_result);
        self.visited_profile_id = view
            .visited_profile
            .as_ref()
            .map(|profile| profile.profile_id.clone());
        self.view = view;
        self.modal = modal;
        // Profile and Protect progress show an account not protected yet.
        self.protection.status = Some(shared::device_account::AccountProtection {
            active_devices: 1,
            ..default()
        });
    }
    /// Call on an account OR server namespace change before applying a new view.
    /// Never mix another server's history with this server's authenticated profile.
    pub fn clear_account(&mut self) {
        // A late response from the old namespace must never share a new ID.
        let request_sequence = self.request_sequence;
        // Native enrollment belongs to the account service, not a match server.
        // Reconnecting while its HTTP worker runs must not discard its new key proof.
        let mut devices = std::mem::take(&mut self.devices);
        devices.focused = false;
        devices.recovery_code.clear();
        // Protection belongs to this installation's key, which a server scope
        // never changes; issued codes leave with the closed modal.
        let mut protection = std::mem::take(&mut self.protection);
        protection.codes.clear();
        protection.confirm_replace = false;
        protection.confirm_delete = false;
        *self = Self::default();
        self.request_sequence = request_sequence;
        self.devices = devices;
        self.protection = protection;
    }
    /// A default/live snapshot does not erase the last immutable result receipt.
    pub fn apply_view(&mut self, mut next: CareerView) {
        if let Some(profile) = &next.profile {
            if self
                .public_profile_id
                .as_ref()
                .is_some_and(|id| id != &profile.profile_id)
            {
                self.clear_account();
            }
            self.public_profile_id = Some(profile.profile_id.clone());
            self.nickname.clone_from(&profile.nickname);
        }
        let query_kind = self
            .latest_query
            .as_ref()
            .and_then(|(kind, request_id)| (next.response_id == Some(*request_id)).then_some(kind));
        let history_response = matches!(query_kind, Some(PendingKind::History))
            && next.history_loaded
            && !next.loading
            && next.error.is_none();
        let detail_response = match query_kind {
            Some(PendingKind::Detail(id)) => {
                next.detail
                    .as_ref()
                    .is_some_and(|result| &result.result_id == id)
                    && !next.loading
                    && next.error.is_none()
            }
            _ => false,
        };
        let friends_response = matches!(
            query_kind,
            Some(PendingKind::Friends | PendingKind::Friend(_, _))
        ) && next.friends.is_some()
            && !next.loading
            && next.error.is_none();
        let lookup_response = matches!(query_kind, Some(PendingKind::Lookup(_)))
            && next.found_player.is_some()
            && !next.loading
            && next.error.is_none();
        if !lookup_response {
            next.found_player.clone_from(&self.view.found_player);
        }
        let profile_response = matches!(query_kind, Some(PendingKind::Profile(id)) if next.visited_profile.as_ref().is_some_and(|profile| &profile.profile_id == id))
            && !next.loading
            && next.error.is_none();
        let nickname_response = matches!(query_kind, Some(PendingKind::Nickname(name)) if next.profile.as_ref().is_some_and(|profile| &profile.nickname == name))
            && !next.loading
            && next.error.is_none();
        // Query payloads are correlated independently of live queue/profile/result
        // updates. A repeated prior page or a normal snapshot cannot replace them.
        if !history_response {
            next.history.clone_from(&self.view.history);
            next.history_loaded = self.view.history_loaded;
            next.history_next = self.view.history_next;
        }
        if !detail_response {
            next.detail.clone_from(&self.view.detail);
        }
        if !friends_response {
            next.friends.clone_from(&self.view.friends);
        }
        if !profile_response {
            next.visited_profile.clone_from(&self.view.visited_profile);
        }
        if next.response_id.is_some() && query_kind.is_none() {
            next.error = None;
            next.loading = false;
        }
        if history_response
            || detail_response
            || friends_response
            || profile_response
            || nickname_response
            || lookup_response
        {
            self.request_error = None;
        }
        if let Some((kind, request_id, _, _)) = &self.pending {
            let matched = next.response_id == Some(*request_id);
            let complete = !next.loading
                && match kind {
                    PendingKind::History => matched && history_response,
                    PendingKind::Detail(_) => matched && detail_response,
                    PendingKind::Nickname(_) => matched && nickname_response,
                    PendingKind::Friends | PendingKind::Friend(_, _) => matched && friends_response,
                    PendingKind::Profile(_) => matched && profile_response,
                    PendingKind::Lookup(_) => matched && lookup_response,
                };
            if complete || (matched && next.error.is_some()) {
                self.request_error.clone_from(&next.error);
                self.pending = None;
            } else {
                next.loading = true;
                next.error = None;
            }
        }
        if next.supporter.is_none() {
            next.supporter.clone_from(&self.view.supporter);
        }
        if next.last_result.is_none() {
            next.last_result.clone_from(&self.view.last_result);
        }
        if let Some(result) = &next.last_result
            && self.announced_result.as_deref() != Some(result.result_id.as_str())
        {
            self.announced_result = Some(result.result_id.clone());
            self.announced_player_id = self.local_player_id;
            self.selected_result = Some(result.result_id.clone());
            // A last_result is account history, not a navigation event. The
            // scoped PostMatch screen owns live results; history/details open
            // this modal explicitly. Never interrupt launch or another menu.
            self.expanded_player = None;
        }
        if self.view != next {
            self.view = next;
        }
    }
    fn result(&self) -> Option<&MatchResult> {
        let selected = self.selected_result.as_deref()?;
        self.view
            .detail
            .as_ref()
            .filter(|r| r.result_id == selected)
            .or_else(|| {
                self.view
                    .last_result
                    .as_ref()
                    .filter(|r| r.result_id == selected)
            })
    }
    fn open_profile(&mut self) {
        self.modal = CareerModal::Profile;
        self.draft.clone_from(&self.nickname);
        self.preedit.clear();
        self.form_error = None;
        self.nickname_focused = true;
        self.friend_code_focused = false;
        // Profile shows the account's protection: read it afresh.
        self.protection.wanted = true;
    }
    /// Opens Protect progress (LR-18) from the Home card or Profile.
    pub(crate) fn open_protect_modal(&mut self) {
        self.modal = CareerModal::Protect;
        self.nickname_focused = false;
        self.friend_code_focused = false;
        self.preedit.clear();
        self.protection.confirm_replace = false;
        self.protection.confirm_delete = false;
        self.protection.message = None;
        self.protection.wanted = true;
    }
    /// Opens the exact receipt accepted by the result screen. A late live
    /// snapshot may already have replaced `last_result` with another outcome.
    pub(crate) fn open_result_modal(&mut self, result: &MatchResult) {
        self.selected_result = Some(result.result_id.clone());
        self.view.detail = Some(result.clone());
        self.expanded_player = None;
        self.modal = CareerModal::Result;
    }
    /// Opens the profile modal from outside the career UI (front-end shell).
    pub(crate) fn open_profile_modal(&mut self) {
        self.open_profile();
    }

    /// Reading the season summary must not focus the rename field.
    pub(crate) fn open_rating_profile(&mut self) {
        self.open_profile();
        self.nickname_focused = false;
    }

    fn close(&mut self) {
        self.web.dismiss();
        self.devices.focused = false;
        self.devices.recovery_code.clear();
        // Recovery codes are shown once: closing the modal forgets them.
        self.protection.codes.clear();
        self.protection.confirm_replace = false;
        self.protection.confirm_delete = false;
        self.modal = CareerModal::Closed;
        self.nickname_focused = false;
        self.friend_code_focused = false;
        self.preedit.clear();
        self.pending = None;
        self.view.loading = false;
    }
}

#[derive(Message, Clone, Debug)]
pub(crate) struct NicknameChanged(pub String);
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct CareerUiSet;
/// Wheel step (UI px per line) of the career body on desktop; on a phone it
/// scrolls by touch drag past the tap slop.
const CAREER_WHEEL_STEP: f32 = 28.0;
pub(crate) struct CareerPlugin;
impl Plugin for CareerPlugin {
    fn build(&self, app: &mut App) {
        if !app.world().contains_resource::<protection::ProtectPrompt>() {
            app.insert_resource(protection::ProtectPrompt::load());
        }
        app.init_resource::<CareerClient>()
            .init_resource::<web::Worker>()
            .init_resource::<devices::Worker>()
            .init_resource::<protection::Worker>()
            .init_resource::<crate::career_identity::CareerIdentity>()
            .add_message::<NicknameChanged>()
            .add_message::<crate::legal::FirstAccountRegionConfirmed>()
            .add_message::<bevy::input::touch::TouchInput>()
            .add_ui_action::<Action>()
            .add_systems(
                Update,
                (
                    web::poll,
                    devices::load_sign_in_options,
                    devices::poll,
                    protection::poll,
                    bump_gesture_epoch_on_navigation,
                    actions,
                    dismiss_with_escape,
                    nickname_input,
                )
                    .chain()
                    // VK sign-in, device links, website pairing and account
                    // protection wait for the region's legal acceptance (LR-06).
                    .distributive_run_if(crate::legal::bound_and_accepted)
                    .after(UiSet::Dispatch)
                    .after(crate::mobile_ui::address_keyboard)
                    .after(crate::net::ClientNetPipeline::ApplySnapshot)
                    .before(crate::pause_menu::toggle_pause_menu)
                    .in_set(InputContextSet::Modal)
                    .in_set(CareerUiSet),
            )
            .add_systems(
                Update,
                render
                    .after(ScaleMenus)
                    .after(CareerUiSet)
                    .after(crate::pause_menu::PauseMenuSet::Visuals),
            )
            .add_systems(
                Update,
                clear_account_on_scope_reset.in_set(SessionReactions),
            );
    }
}

/// Another server scope (offline practice, a new address, an allocated
/// arena, the lobby after a leave) makes the account view stale: clear
/// transport-local views until the destination server authenticates this
/// account against its configured backend. Runs in `SessionReactions`, in the
/// frame the session announced [`SessionEvent::ServerScopeReset`], so the
/// next frame's ingest applies the new server's view to a cleared client.
pub(crate) fn clear_account_on_scope_reset(
    mut session_events: MessageReader<SessionEvent>,
    mut career: ResMut<CareerClient>,
) {
    let mut scope_reset = false;
    for event in session_events.read() {
        scope_reset |= *event == SessionEvent::ServerScopeReset;
    }
    if scope_reset {
        career.clear_account();
    }
}
#[derive(Component)]
struct CareerRoot;
#[derive(Component)]
struct CareerScroll;
/// Every career press; buttons carry `UiAction<Action>` and `actions`
/// handles `Activated<Action>`.
#[derive(Clone, Debug, PartialEq)]
enum Action {
    Supporter,
    WebLeaderboard,
    DevicesOpen,
    DevicesStart,
    DevicesPoll,
    EmailLogin,
    EmailRegister,
    EmailLink,
    EmailSubmit,
    DevicesRecoveryEdit,
    DevicesRecover,
    DevicesConfirm,
    /// «Enter a recovery code»: a device request that asks for a saved code.
    DevicesRecoveryStart,
    /// Sign in with VK ID: a device request whose code opens the portal in a browser.
    SocialStart,
    SignInWith(shared::region::SignInMethod),
    /// Link the waiting VK sign-in to this game profile.
    SocialLink,
    /// Protect progress (LR-18).
    ProtectOpen,
    /// Create or replace the recovery codes in the game.
    ProtectRotate,
    DeleteStart,
    DeleteConfirm,
    DeleteCancel,
    WebOpen,
    WebEdit,
    WebLookup,
    WebApprove,
    WebDeny,
    Profile,
    History,
    Close,
    EditName,
    SaveName,
    Detail(String),
    Expand(u64),
    Next,
    Previous,
    Refresh,
    PlayAgain,
    CancelQueue,
    LastResult,
    Friends,
    EditFriendCode,
    AddFriend,
    LookupFriend,
    Friend(String, FriendAction),
    VisitProfile(String),
}

fn profile_id(raw: &str) -> Result<String, &'static str> {
    let value = raw.trim();
    if value.len() != 64 || !value.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(tr("career.error.invalid_player"));
    }
    Ok(value.to_ascii_lowercase())
}

fn lookup_player(career: &mut CareerClient, requests: &mut MessageWriter<NetworkCommand>) {
    let handle = match shared::career::normalize_player_handle(&career.friend_code) {
        Ok(handle) => handle,
        Err(e) => {
            career.form_error = Some(e.into());
            return;
        }
    };
    career.form_error = None;
    career.friend_code_focused = false;
    career.friend_code.clone_from(&handle);
    career.preedit.clear();
    career.view.found_player = None;
    let request_id = career.begin_request(PendingKind::Lookup(handle.clone()));
    requests.write(NetworkCommand::Career(CareerRequest::LookupPlayer {
        request_id,
        handle,
    }));
}

fn request_friends(career: &mut CareerClient, requests: &mut MessageWriter<NetworkCommand>) {
    career.modal = CareerModal::Friends;
    career.nickname_focused = false;
    career.friend_code_focused = false;
    career.preedit.clear();
    let request_id = career.begin_request(PendingKind::Friends);
    requests.write(NetworkCommand::Career(CareerRequest::Friends {
        request_id,
    }));
}

/// Opens the match-history modal from outside the career UI (front-end shell),
/// reusing the same request path the in-career button uses.
pub(crate) fn open_history_modal(
    career: &mut CareerClient,
    requests: &mut MessageWriter<NetworkCommand>,
) {
    career.history_back.clear();
    request_history(career, None, requests);
}

/// Opens the friends modal from outside the career UI (front-end shell).
pub(crate) fn open_friends_modal(
    career: &mut CareerClient,
    requests: &mut MessageWriter<NetworkCommand>,
) {
    request_friends(career, requests);
}

fn friend_action(
    career: &mut CareerClient,
    id: &str,
    action: FriendAction,
    requests: &mut MessageWriter<NetworkCommand>,
) {
    let id = match profile_id(id) {
        Ok(id) => id,
        Err(error) => {
            career.form_error = Some(error.into());
            return;
        }
    };
    if career.public_profile_id.as_deref() == Some(&id) {
        career.form_error = Some(tr("career.error.own_tag").into());
        return;
    }
    career.form_error = None;
    career.friend_code_focused = false;
    career.preedit.clear();
    career.modal = CareerModal::Friends;
    let request_id = career.begin_request(PendingKind::Friend(id.clone(), action));
    requests.write(NetworkCommand::Career(CareerRequest::Friend {
        request_id,
        profile_id: id,
        action,
    }));
}

fn visit_profile(
    career: &mut CareerClient,
    id: &str,
    requests: &mut MessageWriter<NetworkCommand>,
) {
    let id = match profile_id(id) {
        Ok(id) => id,
        Err(error) => {
            career.form_error = Some(error.into());
            return;
        }
    };
    career.form_error = None;
    career.friend_code_focused = false;
    career.nickname_focused = false;
    career.preedit.clear();
    career.visited_profile_id = Some(id.clone());
    career.modal = CareerModal::FriendProfile;
    let request_id = career.begin_request(PendingKind::Profile(id.clone()));
    requests.write(NetworkCommand::Career(CareerRequest::Profile {
        request_id,
        profile_id: id,
    }));
}

fn request_history(
    career: &mut CareerClient,
    before: Option<u64>,
    requests: &mut MessageWriter<NetworkCommand>,
) {
    career.modal = CareerModal::History;
    career.nickname_focused = false;
    career.friend_code_focused = false;
    career.history_before = before;
    let request_id = career.begin_request(PendingKind::History);
    requests.write(NetworkCommand::Career(CareerRequest::History {
        request_id,
        before,
    }));
}
fn save_name(career: &mut CareerClient, changed: &mut MessageWriter<NicknameChanged>) {
    match shared::career::normalize_player_handle(&career.draft) {
        Ok(name) => {
            career.nickname = name.clone();
            career.draft = name.clone();
            career.form_error = None;
            career.nickname_focused = false;
            career.preedit.clear();
            career.begin_request(PendingKind::Nickname(name.clone()));
            changed.write(NicknameChanged(name));
        }
        Err(error) => career.form_error = Some(error.into()),
    }
}
/// A modal page change drops the tap held across it (see `ui::gesture`).
fn bump_gesture_epoch_on_navigation(
    career: Res<CareerClient>,
    mut epoch: ResMut<crate::ui::GestureEpoch>,
    mut last: Local<Option<CareerModal>>,
) {
    if *last != Some(career.modal) {
        if last.is_some() {
            epoch.bump();
        }
        *last = Some(career.modal);
    }
}

fn actions(
    mut activated: MessageReader<Activated<Action>>,
    mut career: ResMut<CareerClient>,
    mut requests: MessageWriter<NetworkCommand>,
    mut changed: MessageWriter<NicknameChanged>,
    mut server_entry: Option<ResMut<crate::mobile_ui::ServerEntry>>,
    social: Option<Res<crate::social::SocialClient>>,
    identity: Res<crate::career_identity::CareerIdentity>,
    mut web_worker: ResMut<web::Worker>,
    mut device_worker: ResMut<devices::Worker>,
    mut protection_worker: ResMut<protection::Worker>,
    mut supporter: Option<ResMut<crate::supporter::SupporterUiState>>,
) {
    if social
        .as_ref()
        .is_some_and(|social| social.blocks_gameplay())
    {
        // Gated: drop the presses so none fires once social lets go.
        activated.clear();
        return;
    }
    // A mutable borrow marks the resource changed. Merely waiting for a
    // reply must not make the renderer copy the visible page every frame.
    let now = Instant::now();
    if career
        .pending
        .as_ref()
        .is_some_and(|(_, _, deadline, _)| now >= *deadline)
    {
        career.expire_request(now);
    }
    for Activated { action, .. } in activated.read() {
        web::act(action, &mut career, &identity, &mut web_worker);
        devices::act(action, &mut career, &identity, &mut device_worker);
        protection::act(action, &mut career, &identity, &mut protection_worker);
        match action {
            Action::WebLeaderboard => {
                if career.modal == CareerModal::Profile
                    && career.view.profile.is_some()
                    && show_web_leaderboard(cfg!(target_os = "ios"), crate::account_region::bound())
                {
                    let result =
                        omoba_passport::web_account::WebAccountApi::from_env().and_then(|api| {
                            let link = format!("{}/leaderboard", api.origin.trim_end_matches('/'));
                            crate::platform::open_external_url(&link)
                        });
                    if result.is_err() {
                        career.form_error = Some(tr("home.leaderboard.error").to_owned());
                    }
                }
            }
            // A build without Supporter has no panel to open.
            Action::Supporter if !crate::account_region::features().supporter => {}
            Action::Supporter => {
                career.close();
                if let Some(state) = supporter.as_deref_mut() {
                    state.open = true;
                }
                requests.write(NetworkCommand::Career(CareerRequest::SupporterStatus {
                    request_id: 0,
                }));
            }
            Action::DevicesOpen
            | Action::DevicesStart
            | Action::EmailLogin
            | Action::EmailRegister
            | Action::EmailLink
            | Action::EmailSubmit
            | Action::DevicesPoll
            | Action::DevicesRecoveryEdit
            | Action::DevicesRecover
            | Action::DevicesConfirm
            | Action::DevicesRecoveryStart
            | Action::SocialStart
            | Action::SignInWith(_)
            | Action::SocialLink
            | Action::ProtectOpen
            | Action::ProtectRotate
            | Action::DeleteStart
            | Action::DeleteConfirm
            | Action::DeleteCancel => {}
            Action::WebOpen
            | Action::WebEdit
            | Action::WebLookup
            | Action::WebApprove
            | Action::WebDeny => {}
            Action::Profile => career.open_profile(),
            Action::Friends => request_friends(&mut career, &mut requests),
            Action::EditFriendCode => {
                career.friend_code_focused = true;
                career.nickname_focused = false;
                career.form_error = None;
            }
            Action::AddFriend => {
                let found = career.view.found_player.clone().filter(|p| {
                    p.nickname.to_lowercase() == career.friend_code.trim().to_lowercase()
                });
                if let Some(found) = found {
                    friend_action(
                        &mut career,
                        &found.profile_id,
                        FriendAction::Request,
                        &mut requests,
                    );
                } else {
                    lookup_player(&mut career, &mut requests);
                }
            }
            Action::LookupFriend => lookup_player(&mut career, &mut requests),
            Action::Friend(id, action) => friend_action(&mut career, id, *action, &mut requests),
            Action::VisitProfile(id) => visit_profile(&mut career, id, &mut requests),
            Action::History | Action::Refresh => {
                career.history_back.clear();
                request_history(&mut career, None, &mut requests);
            }
            Action::Close => career.close(),
            Action::EditName => career.nickname_focused = true,
            Action::SaveName => save_name(&mut career, &mut changed),
            Action::Detail(id) => {
                career.selected_result = Some(id.clone());
                career.modal = CareerModal::Result;
                career.expanded_player = None;
                let request_id = career.begin_request(PendingKind::Detail(id.clone()));
                requests.write(NetworkCommand::Career(CareerRequest::Detail {
                    request_id,
                    result_id: id.clone(),
                }));
            }
            Action::Expand(id) => {
                career.expanded_player = if career.expanded_player == Some(*id) {
                    None
                } else {
                    Some(*id)
                }
            }
            Action::Next => {
                if let Some(next) = career.view.history_next {
                    let previous = career.history_before;
                    career.history_back.push(previous);
                    request_history(&mut career, Some(next), &mut requests);
                }
            }
            Action::Previous => {
                if let Some(previous) = career.history_back.pop() {
                    request_history(&mut career, previous, &mut requests);
                }
            }
            Action::PlayAgain => {
                career.close();
                requests.write(NetworkCommand::RequestRematch);
            }
            Action::CancelQueue => {
                career.pending = None;
                career.view.loading = false;
                requests.write(NetworkCommand::Career(CareerRequest::CancelQueue));
            }
            Action::LastResult => {
                if let Some(id) = career
                    .view
                    .last_result
                    .as_ref()
                    .map(|r| r.result_id.clone())
                {
                    career.selected_result = Some(id);
                    career.modal = CareerModal::Result;
                }
            }
        }
        if career.modal_open()
            && let Some(entry) = server_entry.as_deref_mut()
        {
            entry.open = false;
        }
    }
    if career
        .pending
        .as_ref()
        .is_some_and(|(_, _, _, next)| now >= *next)
        && let Some(request) = career.retry_request(now)
    {
        requests.write(NetworkCommand::Career(request));
    }
}
fn append_name(current: &mut String, text: &str) -> Result<(), &'static str> {
    let next = format!("{current}{text}");
    if next.chars().count() > shared::career::MAX_PLAYER_HANDLE_CHARS || next.len() > 85 {
        return Err(tr("career.error.name_too_long"));
    }
    if next.chars().any(char::is_control) {
        return Err(tr("career.error.name_control"));
    }
    *current = next;
    Ok(())
}
fn append_friend_code(current: &mut String, text: &str) -> Result<(), &'static str> {
    append_name(current, text)
}
fn field_text(value: &str, preedit: &str, focused: bool, placeholder: &str) -> String {
    format!(
        "{}{}{}",
        if value.is_empty() { placeholder } else { value },
        preedit,
        if focused { " |" } else { "" }
    )
}
/// Invoked only by an explicit native paste shortcut. Phone keyboard paste is
/// received as an IME commit; no clipboard polling or extra backend dependency.
pub(crate) fn clipboard_text() -> Result<String, &'static str> {
    #[cfg(target_os = "macos")]
    let output = std::process::Command::new("/usr/bin/pbpaste").output();
    #[cfg(target_os = "windows")]
    let output = std::process::Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",           // i18n-allow: shell arguments
            "Get-Clipboard -Raw", // i18n-allow
        ])
        .output();
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    {
        let output = output.map_err(|_| tr("career.clipboard.unavailable"))?;
        if !output.status.success() || output.stdout.len() > 4096 {
            return Err(tr("career.clipboard.too_long"));
        }
        String::from_utf8(output.stdout).map_err(|_| tr("career.clipboard.invalid"))
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    Err(tr("career.clipboard.use_keyboard"))
}
fn dismiss_with_escape(mut career: ResMut<CareerClient>, mut back: crate::ui::BackInput) {
    if career.modal_open() && back.just_pressed() {
        career.close();
        back.consume();
    }
}
fn nickname_input(
    mut career: ResMut<CareerClient>,
    mut keys: MessageReader<KeyboardInput>,
    mut ime: MessageReader<Ime>,
    keyboard: Res<ButtonInput<KeyCode>>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
    mut changed: MessageWriter<NicknameChanged>,
    mut requests: MessageWriter<NetworkCommand>,
) {
    let friend_input = career.modal == CareerModal::Friends && career.friend_code_focused;
    let web_input = career.modal == CareerModal::WebLink && career.web.focused;
    let device_input = career.modal == CareerModal::Devices && career.devices.focused;
    let active = career.nickname_editor_open() || friend_input || web_input || device_input;
    if let Ok(mut window) = windows.single_mut() {
        if active {
            if !window.ime_enabled {
                window.ime_enabled = true;
            }
            if !career.ime_owned {
                career.ime_owned = true;
            }
        } else if career.ime_owned {
            if window.ime_enabled {
                window.ime_enabled = false;
            }
            career.ime_owned = false;
        }
    }
    let mut committed = false;
    for event in ime.read() {
        if !active {
            continue;
        }
        match event {
            Ime::Preedit { value, .. } => career.preedit = value.clone(),
            Ime::Commit { value, .. } => {
                let result = if device_input {
                    devices::append_input(&mut career.devices, value)
                } else if web_input {
                    web::append(&mut career.web.code, value)
                } else if friend_input {
                    append_friend_code(&mut career.friend_code, value)
                } else {
                    append_name(&mut career.draft, value)
                };
                career.form_error = result.err().map(str::to_owned);
                career.preedit.clear();
                committed = true;
            }
            _ => {}
        }
    }
    for event in keys.read() {
        if !active || !event.state.is_pressed() || committed || !career.preedit.is_empty() {
            continue;
        }
        match &event.logical_key {
            Key::Character(value)
                if value.eq_ignore_ascii_case("v")
                    && keyboard.any_pressed([
                        KeyCode::ControlLeft,
                        KeyCode::ControlRight,
                        KeyCode::SuperLeft,
                        KeyCode::SuperRight,
                    ]) =>
            {
                let result = clipboard_text().and_then(|text| {
                    if device_input {
                        devices::append_input(&mut career.devices, &text)
                    } else if web_input {
                        web::append(&mut career.web.code, &text)
                    } else if friend_input {
                        append_friend_code(&mut career.friend_code, text.trim())
                    } else {
                        append_name(&mut career.draft, text.trim())
                    }
                });
                career.form_error = result.err().map(str::to_owned);
            }
            Key::Backspace => {
                if device_input {
                    career.devices.recovery_code.pop();
                } else if web_input {
                    career.web.code.pop();
                } else if friend_input {
                    career.friend_code.pop();
                } else {
                    career.draft.pop();
                }
                career.form_error = None;
            }
            Key::Escape => {
                career.nickname_focused = false;
                career.friend_code_focused = false;
                career.preedit.clear();
            }
            Key::Enter => {
                if device_input {
                    career.devices.focused = false;
                } else if web_input {
                    career.web.focused = false;
                } else if friend_input {
                    lookup_player(&mut career, &mut requests);
                } else {
                    save_name(&mut career, &mut changed);
                }
            }
            _ => {
                if keyboard.any_pressed([
                    KeyCode::ControlLeft,
                    KeyCode::ControlRight,
                    KeyCode::SuperLeft,
                    KeyCode::SuperRight,
                ]) {
                    continue;
                }
                if let Some(text) = event.text.as_deref().or_else(|| match &event.logical_key {
                    Key::Character(text) => Some(text.as_str()),
                    _ => None,
                }) {
                    let result = if device_input {
                        devices::append_input(&mut career.devices, text)
                    } else if web_input {
                        web::append(&mut career.web.code, text)
                    } else if friend_input {
                        append_friend_code(&mut career.friend_code, text)
                    } else {
                        append_name(&mut career.draft, text)
                    };
                    career.form_error = result.err().map(str::to_owned);
                }
            }
        }
    }
}

#[derive(Component, Clone, Copy)]
enum LiveField {
    Nickname,
    FriendCode,
    Device,
    Website,
    Error,
}

impl LiveField {
    fn value(self, career: &CareerClient) -> String {
        match self {
            Self::Nickname => field_text(
                &career.draft,
                &career.preedit,
                career.nickname_focused,
                tr("career.friends.placeholder"),
            ),
            Self::FriendCode => field_text(
                &career.friend_code,
                &career.preedit,
                career.friend_code_focused,
                tr("career.friends.placeholder"),
            ),
            Self::Device => devices::recovery_field(&career.devices),
            Self::Website => format!(
                "{}{}",
                trf("web.code_field", &[("code", &career.web.code)]),
                if career.web.focused { " |" } else { "" }
            ),
            Self::Error => career.form_error.clone().unwrap_or_default(),
        }
    }
}

fn input_error(parent: &mut ChildSpawnerCommands, career: &CareerClient, size: f32, name: &str) {
    parent.spawn((
        LiveField::Error,
        label_bundle(LiveField::Error.value(career), size, ui::GOLD, name),
    ));
}

fn label(
    parent: &mut ChildSpawnerCommands,
    value: impl Into<String>,
    size: f32,
    color: Color,
    name: &str,
) {
    parent.spawn(label_bundle(value, size, color, name));
}
fn label_bundle(value: impl Into<String>, size: f32, color: Color, name: &str) -> impl Bundle {
    (
        Text::new(value),
        ui::styled_text(
            ui::TextStyle::keep_case(if size >= 20. {
                crate::ui::tokens::TextRole::Heading
            } else {
                crate::ui::tokens::TextRole::Body
            })
            .sized(crate::ui::tokens::Metric::new(size, size)),
        ),
        TextColor(color),
        Name::new(name.to_owned()),
    )
}
fn button(parent: &mut ChildSpawnerCommands, value: &str, action: Action, name: &str) {
    let binding = match &action {
        Action::EditName => Some(LiveField::Nickname),
        Action::EditFriendCode => Some(LiveField::FriendCode),
        Action::WebEdit => Some(LiveField::Website),
        Action::DevicesRecoveryEdit => Some(LiveField::Device),
        _ => None,
    };
    let input = binding.is_some();
    let emphasis = matches!(
        &action,
        Action::SaveName | Action::AddFriend | Action::LookupFriend | Action::PlayAgain
    );
    let style = ButtonStyle::new(if emphasis {
        ButtonKind::Primary
    } else if matches!(&action, Action::WebDeny) {
        ButtonKind::Danger
    } else {
        ButtonKind::Secondary
    });
    let mut control = parent.spawn((
        Button,
        style,
        Node {
            min_height: Val::Px(if input { 52.0 } else { 44.0 }),
            height: if input { Val::Px(52.0) } else { Val::Auto },
            width: if input {
                Val::Percent(100.0)
            } else {
                Val::Auto
            },
            overflow: if input {
                Overflow::clip()
            } else {
                Overflow::default()
            },
            min_width: Val::Px(44.0),
            padding: UiRect::axes(Val::Px(12.0), Val::Px(8.0)),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            border: UiRect::all(Val::Px(1.0)),
            border_radius: BorderRadius::all(Val::Px(7.0)),
            flex_shrink: 0.0,
            ..default()
        },
        BackgroundColor(style.idle_color()),
        BorderColor::all(ui::EDGE),
        UiAction(action),
        TestId::new(name.to_owned()),
    ));
    if !emphasis {
        control.insert(crate::ui::widgets::NoSlab);
    }
    let ink = ui::button_label_color(style.kind, false, ui::ButtonState::Idle);
    control.with_children(|parent| {
        let mut text = parent.spawn(label_bundle(value, 15.0, ink, &label_name(name)));
        if let Some(binding) = binding {
            text.insert(binding);
        }
    });
}
/// `Name` of a button's label: an identity, never display text.
fn label_name(name: &str) -> String {
    format!("{name}Label") // i18n-allow
}
fn row_node() -> Node {
    Node {
        flex_direction: FlexDirection::Row,
        align_items: AlignItems::Center,
        column_gap: Val::Px(8.0),
        flex_wrap: FlexWrap::Wrap,
        flex_shrink: 0.0,
        ..default()
    }
}
fn column_node() -> Node {
    Node {
        flex_direction: FlexDirection::Column,
        row_gap: Val::Px(8.0),
        flex_shrink: 0.0,
        ..default()
    }
}
fn duration(ms: u64) -> String {
    let seconds = ms / 1000;
    format!("{}:{:02}", seconds / 60, seconds % 60)
}
fn timestamp(ms: u64) -> String {
    let seconds = ms.min(253_402_300_799_999) / 1000;
    let z = (seconds / 86400) as i64 + 719468;
    let era = z / 146097;
    let day_of_era = z - era * 146097;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36524 - day_of_era / 146096) / 365;
    let year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_index + 2) / 5 + 1;
    let month = month_index + if month_index < 10 { 3 } else { -9 };
    let year = year + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02} {:02}:{:02} UTC", // i18n-allow: ISO date and UTC
        (seconds % 86400) / 3600,
        (seconds % 3600) / 60
    )
}
pub(crate) fn number(value: f64) -> String {
    if value.is_finite() && value >= 0.0 {
        format!("{value:.0}")
    } else {
        "—".into()
    }
}
fn rating(change: Option<&shared::career::RatingChange>) -> String {
    change.map_or_else(
        || tr("career.rating.unrated").into(),
        |r| format!("{} ({:+})", r.after, r.delta),
    )
}
fn player_nickname(player: &ParticipantResult) -> String {
    if player.is_bot {
        trf("career.player.bot", &[("name", &player.nickname)])
    } else {
        player.nickname.clone()
    }
}
fn player_progress(player: &ParticipantResult) -> String {
    let args: [(&str, &dyn std::fmt::Display); 2] = [
        ("rating", &rating(player.rating.as_ref())),
        ("xp", &player.progression_xp_gained),
    ];
    if player.participation.is_some_and(|p| p.abandoned) {
        trf("career.player.progress_abandoned", &args)
    } else if player.disconnected {
        trf("career.player.progress_disconnected", &args)
    } else {
        trf("career.player.progress", &args)
    }
}
fn profile_progress(profile: &ProfileSummary) -> String {
    trf(
        "career.profile.progress",
        &[
            ("level", &profile.level()),
            ("xp", &profile.progression_xp),
            ("rating", &profile.rating),
            ("rated", &profile.rated_matches),
            ("wins", &profile.wins),
            ("losses", &profile.losses),
            ("played", &profile.matches_played),
            ("abandons", &profile.abandons),
        ],
    )
}
/// A server reason code (`allocated_bots`) shows its dictionary text; any
/// other reason is server-authored prose and stays as sent.
pub(crate) fn unrated_reason(reason: &str) -> &str {
    let code = !reason.is_empty()
        && reason
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte == b'_');
    code.then(|| lookup(&format!("career.unrated.{reason}")))
        .flatten()
        .unwrap_or(reason)
}
/// The local player's row in a result: by career profile, else the player
/// id recorded when the result was announced (guests).
pub(crate) fn local_participant<'a>(
    result: &'a MatchResult,
    career: &CareerClient,
) -> Option<&'a ParticipantResult> {
    result
        .participants
        .iter()
        .find(|p| {
            career
                .public_profile_id
                .as_ref()
                .is_some_and(|id| p.profile_id.as_ref() == Some(id))
        })
        .or_else(|| {
            result.participants.iter().find(|p| {
                career.announced_result.as_deref() == Some(result.result_id.as_str())
                    && career.announced_player_id == Some(p.player_id)
            })
        })
}
fn result_title(result: &MatchResult, career: &CareerClient) -> &'static str {
    if let Some(won) = local_participant(result, career).and_then(|p| result.participant_won(p)) {
        return tr(if won {
            "career.result.victory"
        } else {
            "career.result.defeat"
        });
    }
    tr(match result.outcome {
        MatchOutcome::Abandoned => "career.result.abandoned",
        MatchOutcome::Interrupted => "career.result.interrupted",
        MatchOutcome::Remade => "career.result.remade",
        MatchOutcome::Completed => "career.result.complete",
    })
}

/// The server's refusal in the player's language: its own copy for a code
/// the client knows (`admission.error.<code>`, LR-16), otherwise the
/// server's text.
pub(crate) fn server_error_text(view: &CareerView) -> Option<String> {
    let error = view.error.as_ref()?;
    let code = view.error_code.as_deref();
    for (known, key) in [
        (
            shared::career::error_code::DODGE_COOLDOWN,
            "queue.failed.dodge_cooldown",
        ),
        (
            shared::career::error_code::PROFILE_HAS_ANOTHER_SESSION,
            "queue.failed.profile_has_another_session",
        ),
        (
            shared::career::error_code::ALLOCATION_CANCELLED_OR_EXPIRED,
            "queue.failed.allocation_cancelled_or_expired",
        ),
    ] {
        if code == Some(known) || error == known {
            return Some(tr(key).into());
        }
    }
    if code == Some(shared::career::error_code::PLAY_COOLDOWN)
        || error == shared::career::error_code::PLAY_COOLDOWN
    {
        return Some(play_cooldown_text(view));
    }
    if code == Some(shared::career::error_code::RANKED_LOCKED)
        || error == shared::career::error_code::RANKED_LOCKED
    {
        return Some(ranked_locked_text(view));
    }
    // A moderation refusal (LR-15) names its end from the view's sanctions.
    if let Some(text) = code.and_then(|code| crate::moderation::refusal_text(code, &view.sanctions))
    {
        return Some(text);
    }
    Some(
        code.and_then(admission_error)
            .map_or_else(|| error.clone(), str::to_owned),
    )
}

pub(crate) fn ranked_locked_text(view: &CareerView) -> String {
    let played = view
        .profile
        .as_ref()
        .map_or(0, |p| p.completed_public_matches);
    trf(
        "queue.ranked_locked.progress",
        &[
            ("played", &played),
            ("total", &shared::career::RANKED_REQUIRED_PUBLIC_MATCHES),
        ],
    )
}

pub(crate) fn play_cooldown_text(view: &CareerView) -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs().min(i64::MAX as u64) as i64);
    match view.play_cooldown {
        Some(p) => trf(
            "queue.play_cooldown.remaining",
            &[("seconds", &p.until.saturating_sub(now).max(0))],
        ),
        None => tr("queue.failed.play_cooldown").into(),
    }
}

fn admission_error(code: &str) -> Option<&'static str> {
    let known = !code.is_empty()
        && code
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte == b'_');
    known
        .then(|| lookup(&format!("admission.error.{code}")))
        .flatten()
}

/// A sign-in refusal that retrying at once cannot change: no new profile for
/// this device today (LR-16), or a suspended account (LR-15, which signs in
/// again after `moderation::SUSPENDED_RETRY`).
pub(crate) fn refuses_sign_in(code: &str) -> bool {
    use shared::career::error_code;
    matches!(
        code,
        error_code::NEW_PROFILE_LIMIT
            | error_code::NEW_PROFILES_PAUSED
            | error_code::ACCOUNT_BANNED
    )
}

pub(crate) fn queue_text(queue: &QueueView) -> Option<String> {
    match queue {
        QueueView::Waiting {
            compatible,
            needed,
            elapsed_secs,
            newcomer,
        } => Some(trf(
            "career.queue.waiting",
            &[
                ("compatible", compatible),
                ("needed", needed),
                ("elapsed", &duration(elapsed_secs.saturating_mul(1000))),
                (
                    "hint",
                    &tr(if *newcomer {
                        "career.queue.hint_newcomer"
                    } else {
                        "career.queue.hint_rating"
                    }),
                ),
            ],
        )),
        QueueView::Full => Some(tr("career.queue.full").into()),
        QueueView::Selected => Some(tr("career.queue.selected").into()),
        _ => None,
    }
}
/// Asset path of a career portrait's avatar thumbnail. `thumbnail` is the
/// passport resolver, so store avatars load from `ekza://` like everywhere
/// else instead of a bundled `avatars/` file that does not exist.
fn avatar_portrait_path(
    avatar: Option<&str>,
    thumbnail: impl Fn(&omoba_passport::avatars::AvatarDefinition) -> Option<String>,
) -> Option<String> {
    avatar
        .and_then(omoba_passport::avatars::avatar_definition)
        .and_then(thumbnail)
}

fn portrait(
    parent: &mut ChildSpawnerCommands,
    bot_portrait: Option<String>,
    avatar: Option<&str>,
    sprite: Option<&str>,
    mode: PlayerVisualMode,
    assets: Option<&AssetServer>,
    sprites: Option<&SpriteVisualAssets>,
    size: f32,
) {
    let image = bot_portrait
        .zip(assets)
        .map(|(path, assets)| ImageNode::new(assets.load(path)))
        .or_else(|| {
            if mode != PlayerVisualMode::Sprite2d {
                return None;
            }
            sprite
                .and_then(|id| {
                    crate::sprite_roster::sprite_character_roster()
                        .iter()
                        .position(|entry| entry.id == id)
                })
                .zip(sprites)
                .map(|(index, sprites)| {
                    let (image, layout, index) = sprites.portrait(index);
                    ImageNode::from_atlas_image(image, TextureAtlas { layout, index })
                })
        })
        .or_else(|| {
            avatar_portrait_path(avatar, crate::passport::thumbnail_asset_path)
                .zip(assets)
                .map(|(path, assets)| ImageNode::new(assets.load(path)))
        });
    let mut entity = parent.spawn((
        Node {
            width: Val::Px(size),
            height: Val::Px(size),
            flex_shrink: 0.0,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            ..default()
        },
        BackgroundColor(ui::TILE),
        Name::new("CareerPortrait"),
    ));
    if let Some(image) = image {
        entity.insert(image);
    } else {
        entity.with_children(|p| label(p, "H", 22.0, ui::GOLD, "CareerPortraitFallback"));
    }
}
fn hero_name(player: &ParticipantResult) -> String {
    let cosmetic = player
        .avatar
        .as_deref()
        .and_then(omoba_passport::avatars::avatar_definition)
        .map(|a| a.display_name.as_str())
        .or(player.sprite_character.as_deref())
        .unwrap_or(&player.character);
    format!("{} · {}", data::hero_name(player.hero_class), cosmetic)
}
fn player_detail(parent: &mut ChildSpawnerCommands, player: &ParticipantResult) {
    let s = &player.stats;
    label(
        parent,
        trf(
            "career.player.stats",
            &[
                ("hero_damage", &number(s.damage_to_heroes)),
                ("creep_damage", &number(s.damage_to_creeps)),
                ("structure_damage", &number(s.damage_to_structures)),
                ("taken", &number(s.damage_taken)),
                ("minion_last_hits", &s.minion_last_hits),
                ("jungle_last_hits", &s.jungle_last_hits),
                ("structures_destroyed", &s.structures_destroyed),
                ("level", &s.final_level),
            ],
        ),
        14.0,
        ui::IVORY,
        "CareerPlayerStats",
    );
}
fn desktop_team(
    parent: &mut ChildSpawnerCommands,
    result: &MatchResult,
    team: shared::map::Team,
    assets: Option<&AssetServer>,
    sprites: Option<&SpriteVisualAssets>,
    mode: PlayerVisualMode,
) {
    team_label(parent, result, team);
    parent
        .spawn((row_node(), Name::new("CareerDesktopTableHeader")))
        .with_children(|p| {
            for (title, width) in [
                ("career.table.player_hero", 280.0),
                ("career.table.kda", 90.0),
                ("career.table.hero_damage", 100.0),
                ("career.table.creep_damage", 100.0),
                ("career.table.structure", 100.0),
                ("career.table.taken", 90.0),
            ] {
                cell(p, tr(title).into(), width, ui::MUTED);
            }
        });
    for player in result.participants.iter().filter(|p| p.team == team) {
        parent
            .spawn((
                Node {
                    padding: UiRect::all(Val::Px(8.0)),
                    ..row_node()
                },
                BackgroundColor(ui::TILE),
                Name::new(format!("CareerDesktopPlayer-{}", player.player_id)),
            ))
            .with_children(|p| {
                p.spawn(Node {
                    width: Val::Px(280.0),
                    flex_shrink: 0.0,
                    ..row_node()
                })
                .with_children(|p| {
                    portrait(
                        p,
                        shared::bot_personas::portrait_asset_path(
                            player.is_bot,
                            player.bot_persona.as_deref(),
                        ),
                        player.avatar.as_deref(),
                        player.sprite_character.as_deref(),
                        mode,
                        assets,
                        sprites,
                        38.0,
                    );
                    p.spawn(Node {
                        width: Val::Px(220.0),
                        ..column_node()
                    })
                    .with_children(|p| {
                        label(
                            p,
                            player_nickname(player),
                            16.0,
                            ui::IVORY,
                            "CareerPlayerNickname",
                        );
                        label(p, hero_name(player), 12.0, ui::MUTED, "CareerPlayerHero");
                    });
                });
                cell(
                    p,
                    format!(
                        "{} / {} / {}",
                        player.stats.kills, player.stats.deaths, player.stats.assists
                    ),
                    90.0,
                    ui::IVORY,
                );
                for (v, w) in [
                    (player.stats.damage_to_heroes, 100.0),
                    (player.stats.damage_to_creeps, 100.0),
                    (player.stats.damage_to_structures, 100.0),
                    (player.stats.damage_taken, 90.0),
                ] {
                    cell(p, number(v), w, ui::IVORY);
                }
                label(
                    p,
                    player_progress(player),
                    12.0,
                    ui::MUTED,
                    "CareerPlayerProgress",
                );
            });
    }
}
fn cell(parent: &mut ChildSpawnerCommands, text: String, width: f32, color: Color) {
    parent
        .spawn(Node {
            width: Val::Px(width),
            flex_shrink: 0.0,
            ..default()
        })
        .with_children(|p| label(p, text, 14.0, color, "CareerCell"));
}
fn team_label(parent: &mut ChildSpawnerCommands, result: &MatchResult, team: shared::map::Team) {
    let name = tr(if team == shared::map::Team::Green {
        "career.team.green"
    } else {
        "career.team.blue"
    });
    let text = match result.winner {
        Some(winner) if winner == team => trf("career.team.winners", &[("team", &name)]),
        Some(_) => trf("career.team.defeated", &[("team", &name)]),
        None => name.to_owned(),
    };
    label(parent, text, 18.0, ui::GOLD, "CareerTeamLabel");
}
fn mobile_team(
    parent: &mut ChildSpawnerCommands,
    result: &MatchResult,
    team: shared::map::Team,
    career: &CareerClient,
    assets: Option<&AssetServer>,
    sprites: Option<&SpriteVisualAssets>,
    mode: PlayerVisualMode,
) {
    team_label(parent, result, team);
    for player in result.participants.iter().filter(|p| p.team == team) {
        parent
            .spawn((
                Node {
                    padding: UiRect::all(Val::Px(8.0)),
                    ..column_node()
                },
                BackgroundColor(ui::TILE),
                Name::new(format!("CareerMobilePlayer-{}", player.player_id)),
            ))
            .with_children(|p| {
                p.spawn(row_node()).with_children(|p| {
                    portrait(
                        p,
                        shared::bot_personas::portrait_asset_path(
                            player.is_bot,
                            player.bot_persona.as_deref(),
                        ),
                        player.avatar.as_deref(),
                        player.sprite_character.as_deref(),
                        mode,
                        assets,
                        sprites,
                        34.0,
                    );
                    p.spawn(Node {
                        flex_grow: 1.0,
                        flex_basis: Val::Px(160.0),
                        ..column_node()
                    })
                    .with_children(|p| {
                        label(
                            p,
                            player_nickname(player),
                            16.0,
                            ui::IVORY,
                            "CareerPlayerNickname",
                        );
                        label(p, hero_name(player), 12.0, ui::MUTED, "CareerPlayerHero");
                    });
                    button(
                        p,
                        tr(if career.expanded_player == Some(player.player_id) {
                            "career.button.less"
                        } else {
                            "career.button.stats"
                        }),
                        Action::Expand(player.player_id),
                        "CareerPlayerDetails",
                    );
                });
                label(
                    p,
                    trf(
                        "career.player.summary",
                        &[
                            ("kills", &player.stats.kills),
                            ("deaths", &player.stats.deaths),
                            ("assists", &player.stats.assists),
                            ("damage", &number(player.stats.damage_to_heroes)),
                            ("progress", &player_progress(player)),
                        ],
                    ),
                    14.0,
                    ui::IVORY,
                    "CareerPlayerSummary",
                );
                if career.expanded_player == Some(player.player_id) {
                    player_detail(p, player);
                }
            });
    }
}
fn result_body(
    parent: &mut ChildSpawnerCommands,
    career: &CareerClient,
    profile: UiProfile,
    assets: Option<&AssetServer>,
    sprites: Option<&SpriteVisualAssets>,
    mode: PlayerVisualMode,
) {
    let Some(result) = career.result() else {
        label(
            parent,
            tr(
                if career.view.error.is_some() || career.request_error.is_some() {
                    "career.result.load_failed"
                } else {
                    "career.result.loading"
                },
            ),
            18.0,
            ui::MUTED,
            "CareerResultLoading",
        );
        return;
    };
    label(
        parent,
        result_title(result, career),
        if profile == UiProfile::Mobile {
            26.0
        } else {
            34.0
        },
        ui::GOLD,
        "CareerResultTitle",
    );
    label(
        parent,
        trf(
            "career.result.meta",
            &[
                ("duration", &duration(result.duration_ms)),
                (
                    "rating",
                    &tr(if result.rated {
                        "career.result.rated"
                    } else {
                        "career.result.unrated"
                    }),
                ),
                (
                    "saved",
                    &tr(if result.saved {
                        "career.result.saved"
                    } else if result.ruleset != "practice-bots-v1" && career.view.storage_enabled {
                        "career.result.saving"
                    } else {
                        "career.result.local"
                    }),
                ),
            ],
        ),
        15.0,
        ui::IVORY,
        "CareerResultMeta",
    );
    if let Some(reason) = result.unrated_reason.as_ref() {
        label(
            parent,
            unrated_reason(reason),
            14.0,
            ui::MUTED,
            "CareerUnratedReason",
        );
    }
    if let Some(me) = local_participant(result, career) {
        label(
            parent,
            trf(
                "career.result.my_progress",
                &[
                    ("rating", &rating(me.rating.as_ref())),
                    ("xp", &me.progression_xp_gained),
                ],
            ),
            17.0,
            ui::JADE,
            "CareerMyProgress",
        );
    }
    for team in [shared::map::Team::Green, shared::map::Team::Blue] {
        if profile == UiProfile::Mobile {
            mobile_team(parent, result, team, career, assets, sprites, mode)
        } else {
            desktop_team(parent, result, team, assets, sprites, mode)
        }
    }
}
fn show_web_leaderboard(ios: bool, bound: bool) -> bool {
    !ios && bound
}

/// A single scrolling body keeps focused fields and keyboard navigation
/// in the same coordinate space even when the two panels stack.
fn profile_body(
    parent: &mut ChildSpawnerCommands,
    career: &CareerClient,
    width: f32,
    portrait: Option<Handle<Image>>,
) {
    let wide = width >= 600.;
    let pane = |share| Node {
        flex_grow: if wide { share } else { 0. },
        flex_basis: if wide { Val::ZERO } else { Val::Auto },
        min_width: Val::ZERO,
        padding: UiRect::all(Val::Px(12.)),
        border: UiRect::all(Val::Px(1.)),
        border_radius: BorderRadius::all(Val::Px(9.)),
        ..column_node()
    };
    parent
        .spawn(Node {
            width: Val::Percent(100.),
            flex_direction: if wide {
                FlexDirection::Row
            } else {
                FlexDirection::Column
            },
            flex_shrink: 0.,
            column_gap: Val::Px(12.),
            row_gap: Val::Px(12.),
            align_items: if wide {
                AlignItems::FlexStart
            } else {
                AlignItems::Stretch
            },
            ..default()
        })
        .with_children(|panels| {
            panels
                .spawn((
                    pane(0.46),
                    BackgroundColor(ui::TILE),
                    BorderColor::all(crate::ui::tokens::color::BORDER_HAIRLINE),
                    Name::new("CareerIdentity"),
                ))
                .with_children(|parent| {
                    parent
                        .spawn(Node {
                            column_gap: Val::Px(12.),
                            align_items: AlignItems::Center,
                            ..default()
                        })
                        .with_children(|row| {
                            let mut face = row.spawn((
                                Node {
                                    width: Val::Px(54.),
                                    height: Val::Px(54.),
                                    flex_shrink: 0.,
                                    border: UiRect::all(Val::Px(2.)),
                                    border_radius: BorderRadius::MAX,
                                    align_items: AlignItems::Center,
                                    justify_content: JustifyContent::Center,
                                    ..default()
                                },
                                BorderColor::all(ui::GOLD),
                                BackgroundColor(ui::BACKDROP),
                                Name::new("CareerProfilePortrait"),
                            ));
                            if let Some(image) = portrait {
                                face.insert(ImageNode::new(image));
                            } else {
                                face.with_child(crate::ui::terrace::icon(
                                    crate::ui::terrace::Glyph::Account,
                                    30.,
                                    ui::GOLD,
                                ));
                            }
                            label(
                                row,
                                tr("career.profile.title"),
                                22.0,
                                ui::GOLD,
                                "CareerProfileTitle",
                            );
                        });
                    if let Some(profile) = &career.view.profile {
                        friend_code_label(parent, &profile.nickname);
                        label(
                            parent,
                            profile_progress(profile),
                            15.0,
                            ui::IVORY,
                            "CareerProfileProgress",
                        );
                        ranked_profile_labels(parent, profile);
                        if show_web_leaderboard(
                            cfg!(target_os = "ios"),
                            crate::account_region::bound(),
                        ) {
                            button(
                                parent,
                                tr("home.button.leaderboard"),
                                Action::WebLeaderboard,
                                "CareerLeaderboard",
                            );
                        }
                    } else {
                        label(
                            parent,
                            tr(if career.view.loading {
                                "career.profile.connecting"
                            } else {
                                "career.profile.unavailable"
                            }),
                            16.0,
                            ui::MUTED,
                            "CareerProfilePending",
                        );
                    }
                });
            panels
                .spawn((
                    pane(0.54),
                    BackgroundColor(ui::PANEL_OPAQUE),
                    BorderColor::all(ui::EDGE),
                    Name::new("CareerAccount"),
                ))
                .with_children(|parent| {
                    // The account's protection (LR-18); Protect progress is in the row below.
                    if career.view.profile.is_some() {
                        let protected = career
                            .protection
                            .status
                            .as_ref()
                            .is_some_and(|status| status.protected());
                        label(
                            parent,
                            protection::profile_line(&career.protection),
                            15.0,
                            if protected { ui::JADE } else { ui::GOLD },
                            "CareerProtection",
                        );
                    }
                    parent
                        .spawn(Node {
                            margin: UiRect::top(Val::Px(2.0)),
                            column_gap: Val::Px(8.0),
                            row_gap: Val::Px(8.0),
                            flex_wrap: FlexWrap::Wrap,
                            ..default()
                        })
                        .with_children(|row| {
                            devices::sign_in_buttons(row, career, false);
                            for (key, action, name) in
                                account_links(crate::account_region::features())
                            {
                                if action != Action::SocialStart {
                                    button(row, tr(key), action, name);
                                }
                            }
                        });
                    label(
                        parent,
                        tr("career.profile.tag_prompt"),
                        15.0,
                        ui::IVORY,
                        "CareerNicknamePrompt",
                    );
                    button(
                        parent,
                        &LiveField::Nickname.value(career),
                        Action::EditName,
                        "CareerNicknameField",
                    );
                    input_error(parent, career, 14., "CareerNicknameError");
                    button(
                        parent,
                        tr("career.button.save_tag"),
                        Action::SaveName,
                        "CareerSaveNickname",
                    );
                    label(
                        parent,
                        tr("career.profile.rating_explanation"),
                        14.0,
                        ui::MUTED,
                        "CareerRatingExplanation",
                    );
                });
        });
}

/// The Profile's account buttons: «Sign in with VK ID» first where the market
/// signs in with VK, then Protect progress, devices and the website, and
/// Supporter where sold.
fn account_links(features: shared::market::Features) -> Vec<(&'static str, Action, &'static str)> {
    let mut links = Vec::new();
    if devices::vk_button_visible(features) {
        links.push(("devices.button.vk", Action::SocialStart, "CareerVkSignIn"));
    }
    links.extend([
        ("protect.button.open", Action::ProtectOpen, "CareerProtect"),
        (
            "career.button.devices",
            Action::DevicesOpen,
            "CareerDevices",
        ),
        ("career.button.website", Action::WebOpen, "CareerWebsite"),
    ]);
    if features.supporter {
        links.push((
            "career.button.supporter",
            Action::Supporter,
            "CareerSupporter",
        ));
    }
    links
}

fn friend_code_label(parent: &mut ChildSpawnerCommands, handle: &str) {
    label(
        parent,
        tr("career.profile.tag_share"),
        13.0,
        ui::MUTED,
        "CareerFriendCodePrompt",
    );
    label(parent, handle, 20.0, ui::JADE, "CareerFriendCode");
}

fn ranked_badge(parent: &mut ChildSpawnerCommands, profile: &ProfileSummary, name: &'static str) {
    use crate::ui::widgets::surfaces::{BadgeKind, badge};
    let kind = if profile.newcomer() {
        BadgeKind::Muted
    } else {
        BadgeKind::Gold
    };
    let entity = badge(parent, ranked::progress_text(profile), kind, false);
    parent.commands().entity(entity).insert(Name::new(name));
}

fn ranked_profile_labels(parent: &mut ChildSpawnerCommands, profile: &ProfileSummary) {
    ranked_badge(parent, profile, "CareerRankedProgress");
    for (name, text) in ranked::profile_lines(profile) {
        label(parent, text, 14.0, ui::JADE, name);
    }
}

fn profile_summary(parent: &mut ChildSpawnerCommands, profile: &ProfileSummary) {
    label(
        parent,
        &profile.nickname,
        24.0,
        ui::IVORY,
        "CareerVisitedNickname",
    );
    label(
        parent,
        profile_progress(profile),
        17.0,
        ui::IVORY,
        "CareerVisitedStats",
    );
    ranked_profile_labels(parent, profile);
    friend_code_label(parent, &profile.nickname);
}

fn friend_row(
    parent: &mut ChildSpawnerCommands,
    friend: &FriendProfile,
    actions: &[(&'static str, FriendAction)],
) {
    parent
        .spawn((
            Node {
                padding: UiRect::all(Val::Px(8.0)),
                ..column_node()
            },
            BackgroundColor(ui::TILE),
            Name::new(format!("CareerFriend-{}", friend.profile.profile_id)),
        ))
        .with_children(|row| {
            let presence = tr(match friend.presence {
                FriendPresence::Offline => "career.presence.offline",
                FriendPresence::Online => "career.presence.online",
                FriendPresence::Playing => "career.presence.playing",
            });
            label(
                row,
                &friend.profile.nickname,
                18.0,
                ui::IVORY,
                "CareerFriendNickname",
            );
            label(
                row,
                trf(
                    "career.friend.presence",
                    &[
                        ("presence", &presence),
                        ("rating", &friend.profile.rating),
                        ("level", &friend.profile.level()),
                    ],
                ),
                14.0,
                if friend.presence == FriendPresence::Offline {
                    ui::MUTED
                } else {
                    ui::JADE
                },
                "CareerFriendPresence",
            );
            ranked_badge(row, &friend.profile, "CareerFriendRanked");
            row.spawn(row_node()).with_children(|buttons| {
                button(
                    buttons,
                    tr("career.button.profile"),
                    Action::VisitProfile(friend.profile.profile_id.clone()),
                    "CareerFriendProfile",
                );
                for &(title, action) in actions {
                    button(
                        buttons,
                        tr(title),
                        Action::Friend(friend.profile.profile_id.clone(), action),
                        &format!("CareerFriend{action:?}"),
                    );
                }
            });
        });
}

fn friends_body(parent: &mut ChildSpawnerCommands, career: &CareerClient, width: f32) {
    // The code and lookup are peers. Narrow windows stack them in reading order.
    let wide = width >= 600.;
    parent
        .spawn((
            Node {
                width: Val::Percent(100.),
                flex_direction: if wide {
                    FlexDirection::Row
                } else {
                    FlexDirection::Column
                },
                column_gap: Val::Px(16.),
                ..column_node()
            },
            Name::new("CareerFriendLookup"),
        ))
        .with_children(|row| {
            let column = |share| Node {
                flex_grow: if wide { share } else { 0. },
                flex_basis: if wide { Val::ZERO } else { Val::Auto },
                min_width: Val::ZERO,
                ..column_node()
            };
            row.spawn(column(0.42)).with_children(|identity| {
                label(
                    identity,
                    tr("career.friends.title"),
                    26.,
                    ui::GOLD,
                    "CareerFriendsTitle",
                );
                label(
                    identity,
                    tr("career.friends.scope"),
                    14.,
                    ui::MUTED,
                    "CareerFriendsScope",
                );
                if let Some(profile) = &career.view.profile {
                    friend_code_label(identity, &profile.nickname);
                }
            });
            row.spawn(column(0.58)).with_children(|lookup| {
                label(
                    lookup,
                    tr("career.friends.find_prompt"),
                    15.,
                    ui::IVORY,
                    "CareerFriendInputPrompt",
                );
                button(
                    lookup,
                    &LiveField::FriendCode.value(career),
                    Action::EditFriendCode,
                    "CareerFriendCodeField",
                );
                lookup.spawn(row_node()).with_children(|buttons| {
                    button(
                        buttons,
                        tr("career.button.find_player"),
                        Action::LookupFriend,
                        "CareerLookupProfile",
                    );
                    button(
                        buttons,
                        tr("career.button.refresh"),
                        Action::Friends,
                        "CareerFriendsRefresh",
                    );
                });
                input_error(lookup, career, 14., "CareerFriendCodeError");
            });
        });
    if let Some(found) = &career.view.found_player {
        label(
            parent,
            trf("career.friends.found", &[("name", &found.nickname)]),
            17.0,
            ui::JADE,
            "CareerFoundPlayer",
        );
        if career.public_profile_id.as_ref() != Some(&found.profile_id) {
            button(
                parent,
                tr("career.button.send_request"),
                Action::AddFriend,
                "CareerSendFriendRequest",
            );
        }
    }
    if career.view.loading {
        label(
            parent,
            tr("career.friends.updating"),
            16.0,
            ui::MUTED,
            "CareerFriendsLoading",
        );
    }
    if career.request_error.is_some() || career.view.error.is_some() {
        label(
            parent,
            tr("career.friends.stale"),
            15.0,
            ui::MUTED,
            "CareerFriendsUnavailable",
        );
    }
    let Some(friends) = &career.view.friends else {
        if !career.view.loading {
            label(
                parent,
                tr("career.friends.unloaded"),
                16.0,
                ui::MUTED,
                "CareerFriendsUnloaded",
            );
        }
        return;
    };
    label(
        parent,
        trf(
            "career.friends.incoming",
            &[("count", &friends.incoming.len())],
        ),
        18.0,
        ui::GOLD,
        "CareerIncomingTitle",
    );
    for friend in &friends.incoming {
        friend_row(
            parent,
            friend,
            &[
                ("career.friend.accept", FriendAction::Accept),
                ("career.friend.decline", FriendAction::Reject),
            ],
        );
    }
    label(
        parent,
        trf("career.friends.list", &[("count", &friends.friends.len())]),
        18.0,
        ui::GOLD,
        "CareerFriendsListTitle",
    );
    if friends.friends.is_empty() {
        label(
            parent,
            tr("career.friends.empty"),
            15.0,
            ui::MUTED,
            "CareerFriendsEmpty",
        );
    }
    for friend in &friends.friends {
        friend_row(
            parent,
            friend,
            &[("career.friend.remove", FriendAction::Remove)],
        );
    }
    label(
        parent,
        trf(
            "career.friends.outgoing",
            &[("count", &friends.outgoing.len())],
        ),
        18.0,
        ui::GOLD,
        "CareerOutgoingTitle",
    );
    for friend in &friends.outgoing {
        friend_row(
            parent,
            friend,
            &[("career.friend.cancel", FriendAction::Cancel)],
        );
    }
}

fn visited_profile_body(parent: &mut ChildSpawnerCommands, career: &CareerClient) {
    label(
        parent,
        tr("career.visited.title"),
        26.0,
        ui::GOLD,
        "CareerVisitedTitle",
    );
    if career.view.loading {
        label(
            parent,
            tr("career.visited.loading"),
            17.0,
            ui::MUTED,
            "CareerVisitedLoading",
        );
        return;
    }
    let profile = career.view.visited_profile.as_ref().filter(|profile| {
        career.visited_profile_id.as_deref() == Some(profile.profile_id.as_str())
    });
    if let Some(profile) = profile {
        profile_summary(parent, profile);
        if career.public_profile_id.as_deref() != Some(profile.profile_id.as_str()) {
            let known = career.view.friends.as_ref().is_some_and(|friends| {
                friends
                    .friends
                    .iter()
                    .chain(&friends.incoming)
                    .chain(&friends.outgoing)
                    .any(|friend| friend.profile.profile_id == profile.profile_id)
            });
            if !known {
                button(
                    parent,
                    tr("career.button.send_request"),
                    Action::Friend(profile.profile_id.clone(), FriendAction::Request),
                    "CareerVisitedAddFriend",
                );
            }
        }
    } else {
        label(
            parent,
            tr("career.visited.unavailable"),
            17.0,
            ui::MUTED,
            "CareerVisitedUnavailable",
        );
    }
    button(
        parent,
        tr("career.button.back_to_friends"),
        Action::Friends,
        "CareerVisitedBack",
    );
}
fn history_body(
    parent: &mut ChildSpawnerCommands,
    career: &CareerClient,
    assets: Option<&AssetServer>,
    sprites: Option<&SpriteVisualAssets>,
    mode: PlayerVisualMode,
) {
    label(
        parent,
        tr("career.history.title"),
        26.0,
        ui::GOLD,
        "CareerHistoryTitle",
    );
    if career.view.loading {
        label(
            parent,
            tr("career.history.loading"),
            17.0,
            ui::MUTED,
            "CareerHistoryLoading",
        );
        return;
    }
    if career.view.error.is_some() || career.request_error.is_some() {
        label(
            parent,
            tr("career.history.unavailable"),
            17.0,
            ui::MUTED,
            "CareerHistoryUnavailable",
        );
        return;
    }
    if !career.view.history_loaded {
        label(
            parent,
            tr("career.history.unloaded"),
            17.0,
            ui::MUTED,
            "CareerHistoryUnloaded",
        );
        return;
    }
    if career.view.history.is_empty() {
        label(
            parent,
            tr("career.history.empty"),
            17.0,
            ui::MUTED,
            "CareerHistoryEmpty",
        );
    }
    for (index, item) in career.view.history.iter().enumerate() {
        parent
            .spawn((
                Node {
                    padding: UiRect::all(Val::Px(8.0)),
                    border: UiRect::left(Val::Px(3.0)),
                    border_radius: BorderRadius::all(Val::Px(6.0)),
                    ..row_node()
                },
                BorderColor::all(match item.won {
                    Some(true) => ui::JADE,
                    Some(false) => ui::DANGER,
                    None => ui::EDGE,
                }),
                BackgroundColor(ui::TILE),
                Name::new(format!("CareerHistoryRow-{index}")),
            ))
            .with_children(|p| {
                portrait(
                    p,
                    None,
                    item.avatar.as_deref(),
                    item.sprite_character.as_deref(),
                    mode,
                    assets,
                    sprites,
                    36.0,
                );
                p.spawn(Node {
                    flex_grow: 1.0,
                    flex_basis: Val::Px(180.0),
                    ..column_node()
                })
                .with_children(|p| {
                    let outcome = tr(match (item.outcome, item.won) {
                        (_, Some(true)) => "career.result.victory",
                        (_, Some(false)) => "career.result.defeat",
                        (MatchOutcome::Abandoned, None) => "career.history.abandoned",
                        (MatchOutcome::Interrupted, None) => "career.history.interrupted",
                        (MatchOutcome::Remade, None) => "career.result.remade",
                        (MatchOutcome::Completed, None) => "career.history.complete",
                    });
                    label(
                        p,
                        trf(
                            "career.history.outcome",
                            &[
                                ("outcome", &outcome),
                                ("hero", &data::hero_name(item.hero_class)),
                                ("duration", &duration(item.duration_ms)),
                            ],
                        ),
                        16.0,
                        ui::IVORY,
                        "CareerHistoryOutcome",
                    );
                    label(
                        p,
                        timestamp(item.ended_at_ms),
                        12.0,
                        ui::MUTED,
                        "CareerHistoryDate",
                    );
                    label(
                        p,
                        trf(
                            "career.history.stats",
                            &[
                                ("kills", &item.kills),
                                ("deaths", &item.deaths),
                                ("assists", &item.assists),
                                ("damage", &number(item.damage_to_heroes)),
                                ("rating", &rating(item.rating.as_ref())),
                            ],
                        ),
                        14.0,
                        ui::MUTED,
                        "CareerHistoryStats",
                    );
                });
                button(
                    p,
                    tr("career.button.details"),
                    Action::Detail(item.result_id.clone()),
                    "CareerHistoryDetail",
                );
            });
    }
    parent.spawn(row_node()).with_children(|p| {
        if !career.history_back.is_empty() {
            button(
                p,
                tr("career.button.previous"),
                Action::Previous,
                "CareerHistoryPrevious",
            );
        }
        if career.view.history_next.is_some() {
            button(
                p,
                tr("career.button.older"),
                Action::Next,
                "CareerHistoryNext",
            );
        }
        button(
            p,
            tr("career.button.refresh"),
            Action::Refresh,
            "CareerHistoryRefresh",
        );
    });
}

#[derive(SystemParam)]
struct CareerArt<'w> {
    mode: Option<Res<'w, PlayerVisualMode>>,
    card: Option<Res<'w, crate::frontend::card::ProfileCard>>,
    thumbnails: Option<Res<'w, crate::team::AvatarThumbnails>>,
    face: Option<Res<'w, crate::face_picture::FacePicture>>,
    assets: Option<Res<'w, AssetServer>>,
    sprites: Option<Res<'w, SpriteVisualAssets>>,
}

fn render(
    mut commands: Commands,
    career: Res<CareerClient>,
    profile: Res<crate::ui::UiPlatform>,
    menu: MenuViewport,
    pause: Option<Res<crate::pause_menu::PauseMenuState>>,
    practice: Option<Res<crate::debug::tools_page::PracticeSandboxState>>,
    game: Option<Res<GameStateSnapshot>>,
    session: Option<Res<crate::net::ClientSession>>,
    locale: Option<Res<Locale>>,
    art: CareerArt,
    screen: Option<Res<State<crate::frontend::AppScreen>>>,
    roots: ScreenRoots<CareerRoot>,
    pause_sections: Query<Entity, With<crate::pause_menu::MainMenuSection>>,
    scrolls: Query<&ScrollPosition, With<CareerScroll>>,
    mut previous: Local<Presentation>,
    mut texts: Query<(&LiveField, &mut Text)>,
) {
    let locale = locale.as_ref().map_or(0, |locale| locale.generation());
    if career.is_changed() && career.modal_open() {
        for (binding, mut text) in &mut texts {
            let value = binding.value(&career);
            if text.0 != value {
                text.0 = value;
            }
        }
    }
    let viewport = menu.current();
    let selection_recovery = matches!(career.view.queue, QueueView::Idle)
        && career.view.error.is_some()
        && session
            .as_ref()
            .is_some_and(|session| session.join_in_flight() && !session.join_confirmed());
    // The front end has its own navigation; the in-match career bar would
    // otherwise float over the menus. The result screen reaches the career
    // through Details (post-match.md: the bar covered its footer hint).
    let front_end_menu = screen.as_ref().is_some_and(|screen| {
        screen.get().is_menu() || *screen.get() == crate::frontend::AppScreen::PostMatch
    });
    let in_match = game
        .as_ref()
        .is_some_and(|game| matches!(game.state, GameState::Running))
        && !front_end_menu;
    let show_entry = !front_end_menu
        && pause.as_ref().is_none_or(|pause| !pause.in_settings)
        && !practice.as_ref().is_some_and(|practice| practice.open)
        && (selection_recovery
            || matches!(
                career.view.queue,
                QueueView::Waiting { .. } | QueueView::Full | QueueView::Selected
            )
            || !game
                .as_ref()
                .is_some_and(|g| matches!(g.state, GameState::Running))
            || pause.as_ref().is_some_and(|p| p.open));
    if !career.modal_open() {
        let parent = pause
            .as_ref()
            .filter(|p| p.open)
            .and_then(|_| pause_sections.single().ok());
        let entry = show_entry.then_some(Entry {
            parent,
            locale,
            safe: viewport.safe,
            selection_recovery,
            can_leave: matches!(career.view.queue, QueueView::Waiting { .. }),
        });
        if !previous.show_entry(entry, !roots.is_empty()) {
            return;
        }
        roots.close(&mut commands);
        if show_entry {
            // The pause menu owns the navigation row when present.
            let node = if parent.is_some() {
                Node {
                    width: Val::Percent(100.0),
                    justify_content: JustifyContent::Center,
                    row_gap: Val::Px(8.0),
                    ..row_node()
                }
            } else {
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(viewport.safe.left + 6.0),
                    bottom: Val::Px(viewport.safe.bottom + 8.0),
                    ..row_node()
                }
            };
            let entry = commands
                .spawn((
                    node,
                    ZIndex(110),
                    CareerRoot,
                    Name::new("CareerEntryActions"),
                ))
                .with_children(|p| {
                    button(
                        p,
                        tr("career.button.profile"),
                        Action::Profile,
                        "CareerProfileButton",
                    );
                    button(
                        p,
                        tr("career.button.history"),
                        Action::History,
                        "CareerHistoryButton",
                    );
                    button(
                        p,
                        tr("career.button.friends"),
                        Action::Friends,
                        "CareerFriendsButton",
                    );
                    if selection_recovery {
                        button(
                            p,
                            tr("career.button.back_to_selection"),
                            Action::CancelQueue,
                            "CareerBackToSelection",
                        );
                    }
                    if matches!(career.view.queue, QueueView::Waiting { .. }) {
                        button(
                            p,
                            tr("career.button.leave_queue"),
                            Action::CancelQueue,
                            "CareerQueueLeaveButton",
                        );
                    }
                })
                .id();
            if let Some(parent) = parent {
                commands.entity(entry).insert(ChildOf(parent));
            }
        }
        return;
    }
    let phone = profile.is_mobile();
    let CareerArt {
        mode,
        card,
        thumbnails,
        face,
        assets,
        sprites,
    } = art;
    let mode = mode
        .as_deref()
        .copied()
        .unwrap_or(PlayerVisualMode::Models3d);
    let portrait = if career.modal == CareerModal::Profile {
        card.as_deref()
            .zip(thumbnails.as_deref())
            .and_then(|(card, thumbnails)| {
                card.display_portrait(thumbnails, face.as_deref().and_then(|f| f.profile_photo()))
            })
    } else {
        None
    };
    let frame = Frame {
        modal: career.modal,
        viewport,
        profile: profile.0,
        locale,
        mode,
        in_match,
        selection_recovery,
        portrait: portrait.as_ref().map(Handle::id),
    };
    let scroll_position =
        match previous.show_panel(frame, &career, career.is_changed(), !roots.is_empty()) {
            None => return,
            Some(Scroll::Preserve) => scrolls.single().cloned().unwrap_or_default(),
            Some(Scroll::Reset) => ScrollPosition::default(),
        };
    let available = viewport.available();
    // Profile, History and Friends share one frame, including on large windows.
    let compact = matches!(
        career.modal,
        CareerModal::WebLink
            | CareerModal::SignIn
            | CareerModal::Devices
            | CareerModal::Protect
            | CareerModal::FriendProfile
    );
    let width = (available.x - if phone { 12.0 } else { 48.0 })
        .max(180.0)
        .min(if phone {
            f32::MAX
        } else if compact {
            760.0
        } else {
            1120.0
        });
    let height = (available.y - if phone { 12.0 } else { 40.0 })
        .max(160.0)
        .min(if phone {
            f32::MAX
        } else {
            match career.modal {
                CareerModal::WebLink | CareerModal::SignIn => 420.0,
                CareerModal::Devices | CareerModal::FriendProfile => 560.0,
                CareerModal::Protect => 640.0,
                _ => f32::MAX,
            }
        });
    let backdrop = (!in_match).then(|| Backdrop::arena(ui::Form::of(phone), 104.0));
    roots
        .rebuild(&mut commands, CareerRoot, backdrop)
        .insert((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                right: Val::Px(0.0),
                top: Val::Px(0.0),
                bottom: Val::Px(0.0),
                padding: viewport.padding(0.),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            BackgroundColor(ui::BACKDROP.with_alpha(0.94)),
            ZIndex(120),
            crate::ui::ModalRoot(crate::ui::ModalId::Career),
            Name::new(if phone {
                "CareerMobileRoot"
            } else {
                "CareerDesktopRoot"
            }),
        ))
        .with_children(|outer| {
            outer
                .spawn((
                    Node {
                        width: Val::Px(width),
                        height: Val::Px(height),
                        padding: UiRect::all(Val::Px(if phone { 10.0 } else { 24.0 })),
                        border_radius: BorderRadius::all(Val::Px(12.0)),
                        border: UiRect::all(Val::Px(1.0)),
                        ..column_node()
                    },
                    crate::ui::terrace::window_wash(),
                    BorderColor::all(ui::EDGE),
                    Name::new("CareerPanel"),
                ))
                .with_children(|panel| {
                    if career.modal != CareerModal::SignIn {
                        panel
                            .spawn((
                                Node {
                                    width: Val::Percent(100.0),
                                    column_gap: Val::Px(if phone { 4.0 } else { 8.0 }),
                                    row_gap: Val::Px(4.0),
                                    ..row_node()
                                },
                                Name::new("CareerTabs"),
                            ))
                            .with_children(|p| {
                                for (title, action, name, selected) in [
                                    (
                                        "career.button.profile",
                                        Action::Profile,
                                        "CareerProfileTab",
                                        career.modal == CareerModal::Profile,
                                    ),
                                    (
                                        "career.button.history",
                                        Action::History,
                                        "CareerHistoryTab",
                                        career.modal == CareerModal::History,
                                    ),
                                    (
                                        "career.button.friends",
                                        Action::Friends,
                                        "CareerFriendsTab",
                                        matches!(
                                            career.modal,
                                            CareerModal::Friends | CareerModal::FriendProfile
                                        ),
                                    ),
                                ] {
                                    let style = ButtonStyle {
                                        kind: ButtonKind::Tile,
                                        selected,
                                    };
                                    p.spawn((
                                        Button,
                                        style,
                                        UiAction(action),
                                        TestId::new(name),
                                        Node {
                                            min_height: Val::Px(44.0),
                                            padding: UiRect::axes(
                                                Val::Px(if phone { 10. } else { 16. }),
                                                Val::Px(8.0),
                                            ),
                                            align_items: AlignItems::Center,
                                            border: UiRect::bottom(Val::Px(2.0)),
                                            border_radius: BorderRadius::top(Val::Px(6.0)),
                                            ..default()
                                        },
                                        BackgroundColor(style.idle_color()),
                                        BorderColor::all(if selected {
                                            ui::GOLD
                                        } else {
                                            ui::EDGE
                                        }),
                                    ))
                                    .with_children(|p| {
                                        label(p, tr(title), 15.0, ui::IVORY, &label_name(name))
                                    });
                                }
                                if career.view.last_result.is_some() {
                                    button(
                                        p,
                                        tr("career.button.last_match"),
                                        Action::LastResult,
                                        "CareerLastResultButton",
                                    );
                                }
                                if career.modal == CareerModal::History {
                                    button(
                                        p,
                                        tr("career.button.refresh"),
                                        Action::Refresh,
                                        "CareerHistoryRetry",
                                    );
                                }
                                p.spawn(Node {
                                    flex_grow: 1.0,
                                    ..default()
                                });
                                button(p, tr("career.button.close"), Action::Close, "CareerClose");
                            });
                    }
                    panel
                        .spawn((
                            Node {
                                flex_grow: 1.0,
                                flex_shrink: 1.0,
                                flex_basis: Val::Px(0.0),
                                min_height: Val::Px(0.0),
                                overflow: Overflow::scroll_y(),
                                ..column_node()
                            },
                            scroll_position,
                            CareerScroll,
                            crate::ui::ScrollArea::menu(CAREER_WHEEL_STEP),
                            Name::new("CareerBody"),
                        ))
                        .with_children(|body| {
                            if let Some(error) = career
                                .request_error
                                .clone()
                                .or_else(|| server_error_text(&career.view))
                            {
                                label(body, error, 14.0, ui::GOLD, "CareerServerError");
                            }
                            if selection_recovery {
                                button(
                                    body,
                                    tr("career.button.back_to_selection"),
                                    Action::CancelQueue,
                                    "CareerBackToSelection",
                                );
                            }
                            if let Some(queue) = queue_text(&career.view.queue) {
                                label(body, queue, 16.0, ui::IVORY, "CareerQueueStatus");
                                button(
                                    body,
                                    tr("career.button.leave_queue"),
                                    Action::CancelQueue,
                                    "CareerCancelQueue",
                                );
                            }
                            match career.modal {
                                CareerModal::Profile => {
                                    profile_body(body, &career, width, portrait)
                                }
                                CareerModal::WebLink => web::body(body, &career),
                                CareerModal::SignIn => devices::sign_in_body(body, &career),
                                CareerModal::Devices => devices::body(body, &career),
                                CareerModal::Protect => protection::body(body, &career),
                                CareerModal::Friends => friends_body(body, &career, width),
                                CareerModal::FriendProfile => visited_profile_body(body, &career),
                                CareerModal::History => history_body(
                                    body,
                                    &career,
                                    assets.as_deref(),
                                    sprites.as_deref(),
                                    mode,
                                ),
                                CareerModal::Result => result_body(
                                    body,
                                    &career,
                                    profile.0,
                                    assets.as_deref(),
                                    sprites.as_deref(),
                                    mode,
                                ),
                                CareerModal::Closed => {}
                            }
                        });
                    if career.modal == CareerModal::Result {
                        panel.spawn(row_node()).with_children(|p| {
                            button(
                                p,
                                tr("career.button.play_again"),
                                Action::PlayAgain,
                                "CareerPlayAgain",
                            );
                            button(
                                p,
                                tr("career.button.match_history"),
                                Action::History,
                                "CareerResultHistory",
                            );
                        });
                    }
                });
        });
}
#[cfg(test)]
mod tests {
    use super::*;

    /// LR-06 acceptance: a fresh profile cannot start a VK sign-in, a device
    /// link, website pairing or an account-protection read (or poll the
    /// Account API for them) before it accepted the region's legal documents.
    #[test]
    fn vk_sign_in_devices_and_pairing_wait_for_the_legal_acceptance() {
        use crate::legal::gate_tests::{assert_carries, gate};
        let mut app = App::new();
        app.add_plugins(CareerPlugin);
        for (system, what) in [
            (IntoSystem::system_type_id(&actions), "career actions"),
            (IntoSystem::system_type_id(&devices::poll), "device poll"),
            (
                IntoSystem::system_type_id(&protection::poll),
                "protection poll",
            ),
            (IntoSystem::system_type_id(&web::poll), "pairing poll"),
        ] {
            assert_carries(&app, Update, system, gate(), what);
        }
    }

    /// LR-16: a refused new profile and the lobby's per-source refusals read
    /// in the player's language; an unknown code keeps the server's text.
    #[test]
    fn admission_refusals_follow_the_language() {
        if crate::i18n::testing::isolated("career::tests::admission_refusals_follow_the_language") {
            return;
        }
        use crate::i18n::{I18nPlugin, Locale, LocaleId};
        use shared::career::error_code;
        use shared::match_service::MatchServiceView;
        let refused = CareerView {
            error: Some("server text".into()),
            error_code: Some(error_code::NEW_PROFILE_LIMIT.into()),
            ..default()
        };
        let paused = CareerView {
            error_code: Some(error_code::NEW_PROFILES_PAUSED.into()),
            ..refused.clone()
        };
        let unknown = CareerView {
            error: Some("server text".into()),
            error_code: Some("not_a_known_code".into()),
            ..default()
        };
        let failed = |code: &str| {
            crate::match_service::status_text(&MatchServiceView::Failed { code: code.into() })
        };
        assert!(refuses_sign_in(error_code::NEW_PROFILE_LIMIT));
        assert!(refuses_sign_in(error_code::NEW_PROFILES_PAUSED));
        assert!(refuses_sign_in(error_code::ACCOUNT_BANNED));
        assert!(!refuses_sign_in("queue_full"));
        assert_eq!(server_error_text(&unknown).as_deref(), Some("server text"));
        assert_eq!(server_error_text(&CareerView::default()), None);
        let mut app = App::new();
        app.add_plugins(I18nPlugin::default());
        for (locale, limit, pause, arena, cooldown) in [
            (
                "en",
                "Too many new profiles",
                "New profiles are paused",
                "A match from your network",
                "Several vs Bots matches",
            ),
            (
                "ru",
                "Сегодня из вашей сети",
                "Создание новых профилей",
                "Из вашей сети уже идёт матч",
                "Несколько матчей против ботов",
            ),
            (
                "zh-Hans",
                "你的网络在一天内",
                "新资料的创建已暂停",
                "你的网络已有一场对局",
                "多场人机对战",
            ),
        ] {
            app.world_mut()
                .resource_mut::<Locale>()
                .set(LocaleId::parse(locale).unwrap());
            assert!(
                server_error_text(&refused).unwrap().starts_with(limit),
                "{locale}"
            );
            assert!(
                server_error_text(&paused).unwrap().starts_with(pause),
                "{locale}"
            );
            let mut profile = ProfileSummary::new("a".repeat(64), "Player".into());
            profile.completed_public_matches = 9;
            let locked = CareerView {
                profile: Some(profile),
                error_code: Some(error_code::RANKED_LOCKED.into()),
                ..refused.clone()
            };
            let rendered = server_error_text(&locked).unwrap();
            assert_eq!(rendered, ranked_locked_text(&locked));
            assert!(
                rendered.contains("9/10") && !rendered.contains('{'),
                "{locale}: {rendered}"
            );
            assert!(
                !failed(error_code::RANKED_LOCKED).contains('{'),
                "generic refusal cannot expose placeholders"
            );
            assert!(failed("arena_limit").starts_with(arena), "{locale}");
            assert!(
                failed("practice_cooldown").starts_with(cooldown),
                "{locale}"
            );
        }
        app.world_mut()
            .resource_mut::<Locale>()
            .set(LocaleId::parse("ru").unwrap());
        for (known, key) in [
            (
                shared::career::error_code::DODGE_COOLDOWN,
                "queue.failed.dodge_cooldown",
            ),
            (
                shared::career::error_code::PROFILE_HAS_ANOTHER_SESSION,
                "queue.failed.profile_has_another_session",
            ),
            (
                shared::career::error_code::ALLOCATION_CANCELLED_OR_EXPIRED,
                "queue.failed.allocation_cancelled_or_expired",
            ),
        ] {
            for error_code in [None, Some(known.into())] {
                let view = CareerView {
                    error: Some(known.into()),
                    error_code,
                    ..Default::default()
                };
                assert_eq!(server_error_text(&view).unwrap(), tr(key));
            }
        }
    }

    #[test]
    fn web_leaderboard_requires_a_bound_non_apple_client() {
        assert!(!show_web_leaderboard(true, true));
        assert!(!show_web_leaderboard(true, false));
        assert!(!show_web_leaderboard(false, false));
        assert!(show_web_leaderboard(false, true));
    }

    #[test]
    fn profile_buttons_follow_the_market_supporter_and_vk_sign_in() {
        use shared::market::Market;
        let names = |market: Market| -> Vec<&str> {
            account_links(market.default_features())
                .into_iter()
                .map(|(_, _, name)| name)
                .collect()
        };
        assert_eq!(
            names(Market::Global),
            [
                "CareerProtect",
                "CareerDevices",
                "CareerWebsite",
                "CareerSupporter"
            ]
        );
        // RU sells supporter auras through YooKassa on the portal (LR-67).
        assert_eq!(
            names(Market::Ru),
            [
                "CareerVkSignIn",
                "CareerProtect",
                "CareerDevices",
                "CareerWebsite",
                "CareerSupporter"
            ]
        );
        assert_eq!(
            names(Market::Cn),
            ["CareerProtect", "CareerDevices", "CareerWebsite"]
        );
    }

    /// O11: a store avatar's portrait resolves through the passport path
    /// (`ekza://avatars/...`), not a bundled `avatars/` file.
    #[test]
    fn career_portrait_loads_store_avatars_from_the_ekza_source() {
        let avatar = omoba_passport::avatars::avatar_roster()
            .iter()
            .find(|a| a.thumbnail.is_some())
            .expect("a roster avatar with a thumbnail");
        let file = avatar.thumbnail.as_deref().unwrap();
        let store = avatar_portrait_path(Some(&avatar.slug), |a| {
            crate::passport::thumbnail_asset_path_in(a, true)
        });
        assert_eq!(store, Some(format!("ekza://avatars/{file}")));
        let bundled = avatar_portrait_path(Some(&avatar.slug), |a| {
            crate::passport::thumbnail_asset_path_in(a, false)
        });
        assert_eq!(bundled, Some(format!("avatars/{file}")));
        assert_eq!(
            avatar_portrait_path(Some(&avatar.slug), crate::passport::thumbnail_asset_path),
            bundled,
            "without a store runtime the roster avatar stays bundled"
        );
        assert_eq!(
            avatar_portrait_path(None, crate::passport::thumbnail_asset_path),
            None
        );
    }
    #[test]
    fn career_touch_actions_wait_for_release_and_cancel_after_scroll() {
        use bevy::input::touch::{TouchInput, TouchPhase};
        let mut app = App::new();
        app.init_resource::<CareerClient>()
            .insert_resource(crate::ui::UiPlatform(UiProfile::Mobile))
            .add_message::<TouchInput>()
            .add_systems(Update, crate::ui::gesture::recognize_presses);
        let mut window = Window::default();
        window.resolution.set_scale_factor_override(Some(2.0));
        let window = app.world_mut().spawn((window, PrimaryWindow)).id();
        let button = app
            .world_mut()
            .spawn((
                crate::ui::Pressable::default(),
                ComputedNode {
                    size: Vec2::new(160.0, 88.0),
                    inverse_scale_factor: 0.5,
                    ..default()
                },
                UiGlobalTransform::from(bevy::math::Affine2::from_translation(Vec2::splat(400.0))),
            ))
            .id();
        let e = |id, phase, position| TouchInput {
            id,
            phase,
            position,
            window,
            force: None,
        };
        app.world_mut()
            .write_message(e(1, TouchPhase::Started, Vec2::splat(200.0)));
        app.update();
        assert!(
            !app.world()
                .get::<crate::ui::Pressable>(button)
                .unwrap()
                .activated
        );
        app.world_mut()
            .write_message(e(1, TouchPhase::Moved, Vec2::new(200.0, 140.0)));
        app.world_mut()
            .write_message(e(1, TouchPhase::Ended, Vec2::splat(200.0)));
        app.update();
        assert!(
            !app.world()
                .get::<crate::ui::Pressable>(button)
                .unwrap()
                .activated
        );
        app.world_mut()
            .write_message(e(2, TouchPhase::Started, Vec2::splat(200.0)));
        app.world_mut()
            .write_message(e(2, TouchPhase::Ended, Vec2::splat(201.0)));
        app.update();
        assert!(
            app.world()
                .get::<crate::ui::Pressable>(button)
                .unwrap()
                .activated
        );
        app.update();
        assert!(
            !app.world()
                .get::<crate::ui::Pressable>(button)
                .unwrap()
                .activated
        );
    }

    fn result() -> MatchResult {
        MatchResult {
            ranked_season_id: None,
            gameplay_started: true,
            end_reason: None,
            result_id: "r1".into(),
            server_epoch: 1,
            match_id: 1,
            started_at_ms: 0,
            ended_at_ms: 90000,
            duration_ms: 90000,
            map_profile: "verdant_default".into(),
            ruleset: "default".into(),
            outcome: MatchOutcome::Completed,
            winner: Some(shared::map::Team::Green),
            rated: false,
            unrated_reason: Some("Practice match".into()),
            participants: vec![ParticipantResult {
                input_kind: Default::default(),
                participation: None,
                is_bot: false,
                bot_persona: None,
                player_id: 7,
                profile_id: Some("a".repeat(64)),
                nickname: "Дмитрий".into(),
                team: shared::map::Team::Green,
                hero_class: shared::HeroClass::Mage,
                character: "ipfs".into(),
                avatar: Some("agnes".into()),
                sprite_character: None,
                stats: shared::career::MatchStats {
                    kills: 2,
                    damage_to_heroes: 123.0,
                    ..default()
                },
                disconnected: false,
                rating: None,
                progression_xp_gained: 50,
            }],
            saved: true,
        }
    }
    #[test]
    fn accepted_result_modal_uses_its_receipt_after_conflicting_live_updates() {
        let accepted = result();
        let mut conflicting = accepted.clone();
        conflicting.outcome = MatchOutcome::Abandoned;
        conflicting.winner = None;
        let mut career = CareerClient {
            public_profile_id: Some("a".repeat(64)),
            hold_result_modal: true,
            ..default()
        };
        career.apply_view(CareerView {
            last_result: Some(conflicting.clone()),
            ..default()
        });
        career.open_result_modal(&accepted);
        assert_eq!(career.result(), Some(&accepted));
        career.apply_view(CareerView {
            last_result: Some(conflicting),
            ..default()
        });
        assert_eq!(career.result(), Some(&accepted));
        assert_eq!(result_title(career.result().unwrap(), &career), "Victory");
    }

    #[test]
    fn historical_abandonment_does_not_interrupt_home_or_an_open_profile() {
        for modal in [CareerModal::Closed, CareerModal::Profile] {
            let mut career = CareerClient { modal, ..default() };
            let mut abandoned = result();
            abandoned.outcome = MatchOutcome::Abandoned;
            career.apply_view(CareerView {
                last_result: Some(abandoned),
                ..default()
            });
            assert_eq!(career.modal, modal);
        }
    }

    #[test]
    fn results_survive_live_reset_and_close_without_reopening() {
        let mut career = CareerClient {
            public_profile_id: Some("a".repeat(64)),
            ..default()
        };
        career.apply_view(CareerView {
            last_result: Some(result()),
            ..default()
        });
        assert!(
            !career.modal_open(),
            "historical results must never open at login"
        );
        career.open_result_modal(&result());
        assert_eq!(career.modal, CareerModal::Result);
        assert_eq!(result_title(career.result().unwrap(), &career), "Victory");
        career.close();
        career.apply_view(CareerView::default());
        assert!(!career.modal_open());
        assert!(career.view.last_result.is_some());
        career.clear_account();
        assert!(career.view.last_result.is_none());
        assert!(career.public_profile_id.is_none());
    }
    #[test]
    fn absent_live_player_is_not_a_false_defeat_and_detail_never_reuses_wrong_match() {
        let mut career = CareerClient::default();
        assert_eq!(result_title(&result(), &career), "Match complete");
        career.apply_view(CareerView {
            last_result: Some(result()),
            ..default()
        });
        career.selected_result = Some("other".into());
        assert!(career.result().is_none());
    }
    #[test]
    fn unicode_editor_is_bounded_and_does_not_split_utf8() {
        let mut value = "Дми".to_string();
        append_name(&mut value, "трий").unwrap();
        assert_eq!(
            shared::career::normalize_nickname(&value).unwrap(),
            "Дмитрий"
        );
        value.pop();
        assert_eq!(value, "Дмитри");
        let before = value.clone();
        assert!(append_name(&mut value, &"界".repeat(20)).is_err());
        assert_eq!(value, before);
    }
    fn render_app(profile: UiProfile, modal: CareerModal) -> App {
        let mut app = App::new();
        app.insert_resource(crate::ui::UiPlatform(profile))
            .insert_resource(CareerClient { modal, ..default() })
            .add_systems(Update, render);
        app
    }

    #[test]
    fn friend_lookup_actions_fit_the_short_phone_without_scrolling() {
        use crate::ui::test_id::harness;
        let mut app = render_app(UiProfile::Mobile, CareerModal::Friends);
        harness::install_layout(&mut app, 791., 360.);
        let mut mobile = crate::mobile_controls::MobileControls::default();
        mobile.enabled = true;
        app.insert_resource(mobile);
        app.world_mut().resource_mut::<CareerClient>().view.profile =
            Some(ProfileSummary::new("p1".into(), "Northstar#2104".into()));
        app.finish();
        app.cleanup();
        for _ in 0..5 {
            app.update();
        }
        for id in [
            "CareerFriendCodeField",
            "CareerLookupProfile",
            "CareerFriendsRefresh",
        ] {
            let entity = harness::find(app.world_mut(), id).unwrap();
            let node = app.world().get::<ComputedNode>(entity).unwrap();
            let center = app
                .world()
                .get::<UiGlobalTransform>(entity)
                .unwrap()
                .translation;
            let rect = Rect::from_center_size(center, node.size());
            let visible =
                crate::ui::clipped_ui_rect(rect, app.world().get::<CalculatedClip>(entity));
            assert!(
                visible.width() >= 44. && visible.height() >= 44.,
                "{id} {visible:?}"
            );
            assert!(
                (visible.size() - rect.size()).abs().max_element() < 1.,
                "{id} {rect:?} {visible:?}"
            );
        }
    }

    #[test]
    fn unrelated_snapshots_preserve_live_controls_and_a_new_scale_refits_the_panel() {
        use crate::ui::test_id::harness;
        let mut app = render_app(UiProfile::Desktop, CareerModal::Friends);
        app.insert_resource(UiScale(1.0));
        app.update();
        let field = harness::find(app.world_mut(), "CareerFriendCodeField").unwrap();
        app.world_mut()
            .resource_mut::<CareerClient>()
            .view
            .history_loaded = true;
        app.update();
        assert_eq!(
            harness::find(app.world_mut(), "CareerFriendCodeField"),
            Some(field)
        );
        app.world_mut().resource_mut::<UiScale>().0 = 2.;
        app.update();
        let world = app.world_mut();
        let panel = world
            .query::<(&Name, &Node)>()
            .iter(world)
            .find(|(n, _)| n.as_str() == "CareerPanel")
            .unwrap()
            .1;
        assert_eq!(panel.width, Val::Px(592.));
        assert_eq!(panel.height, Val::Px(320.));
    }

    #[test]
    fn live_fields_use_bindings_and_ignore_unrelated_debug_names() {
        let mut app = render_app(UiProfile::Mobile, CareerModal::WebLink);
        let unrelated = app
            .world_mut()
            .spawn((
                Text::new("unchanged"),
                Name::new("CareerFriendCodeFieldLabel"),
            ))
            .id();
        app.update();
        let field = crate::ui::test_id::harness::find(app.world_mut(), "WebLinkCode").unwrap();
        {
            let mut c = app.world_mut().resource_mut::<CareerClient>();
            c.web.focused = true;
            c.web.code = "ZX32".into();
            c.form_error = Some("input notice".into());
        }
        app.update();
        assert!(app.world().get_entity(field).is_ok());
        assert_eq!(app.world().get::<Text>(unrelated).unwrap().0, "unchanged");
        assert!(texts(&mut app).iter().any(|value| value.contains("ZX32")));
        assert!(texts(&mut app).contains(&"input notice".to_owned()));
    }

    #[test]
    fn career_tabs_and_refresh_keep_the_painted_scene_until_close() {
        use crate::ui::{
            backdrop::single_layer, kit_assets::KitImage, living_background::LivingBackgroundPlugin,
        };
        for profile in [UiProfile::Mobile, UiProfile::Desktop] {
            let mut app = render_app(profile, CareerModal::History);
            app.init_resource::<Time>()
                .add_plugins(LivingBackgroundPlugin);
            app.world_mut().spawn((Window::default(), PrimaryWindow));
            for _ in 0..20 {
                app.world_mut()
                    .resource_mut::<Time>()
                    .advance_by(Duration::from_millis(40));
                app.update();
            }
            let backdrop = single_layer(&mut app);
            let owner = app.world().get::<ChildOf>(backdrop).unwrap().parent();
            let plate = app.world().get::<Children>(backdrop).unwrap()[0];
            let panel_size = |app: &mut App| {
                let world = app.world_mut();
                let (_, node) = world
                    .query::<(&Name, &Node)>()
                    .iter(world)
                    .find(|(name, _)| name.as_str() == "CareerPanel")
                    .unwrap();
                (node.width, node.height)
            };
            let size = panel_size(&mut app);
            for modal in [
                CareerModal::History,
                CareerModal::Friends,
                CareerModal::Profile,
                CareerModal::History,
            ] {
                app.world_mut().resource_mut::<CareerClient>().modal = modal;
                for loading in [true, false] {
                    app.world_mut().resource_mut::<CareerClient>().view.loading = loading;
                    app.update();
                    assert_eq!(single_layer(&mut app), backdrop);
                    assert_eq!(
                        app.world().get::<ChildOf>(backdrop).unwrap().parent(),
                        owner
                    );
                    assert_eq!(
                        app.world().get::<KitImage>(plate).unwrap().tint.alpha(),
                        1.0
                    );
                    assert_eq!(panel_size(&mut app), size);
                }
            }
            app.world_mut().resource_mut::<CareerClient>().close();
            app.update();
            assert!(app.world().get_entity(backdrop).is_err());
            assert!(app.world().get_entity(plate).is_err());
            app.world_mut().resource_mut::<CareerClient>().modal = CareerModal::Friends;
            app.update();
            let reopened = single_layer(&mut app);
            assert_ne!(reopened, backdrop);
            app.insert_resource(GameStateSnapshot {
                state: GameState::Running,
                ..default()
            });
            app.update();
            assert!(app.world().get_entity(reopened).is_err());
            assert!(
                app.world_mut()
                    .query::<&Backdrop>()
                    .iter(app.world())
                    .next()
                    .is_none()
            );
        }
    }

    #[test]
    fn career_body_scrolls_by_wheel_on_desktop_and_by_touch_drag_on_a_phone() {
        use crate::ui::scroll::harness;
        for (profile, expected) in [(UiProfile::Desktop, 28.0), (UiProfile::Mobile, 60.0)] {
            let mut app = render_app(profile, CareerModal::History);
            let window = harness::install(&mut app, profile);
            app.update();
            let body = app
                .world_mut()
                .query_filtered::<Entity, With<CareerScroll>>()
                .single(app.world())
                .unwrap();
            let center = Vec2::new(400.0, 300.0);
            harness::measure(&mut app, body, center);
            harness::wheel_lines(&mut app, window, -1.0);
            harness::drag(&mut app, window, 1, center, 60.0);
            assert_eq!(harness::offset(&app, body), expected, "{profile:?}");
        }
    }
    fn texts(app: &mut App) -> Vec<String> {
        app.world_mut()
            .query::<&Text>()
            .iter(app.world())
            .map(|t| t.0.clone())
            .collect()
    }
    #[test]
    fn result_save_status_distinguishes_local_practice_pending_storage_and_saved() {
        for profile in [UiProfile::Desktop, UiProfile::Mobile] {
            let mut app = render_app(profile, CareerModal::Result);
            let mut local_result = result();
            local_result.saved = false;
            app.world_mut()
                .resource_mut::<CareerClient>()
                .apply_view(CareerView {
                    last_result: Some(local_result),
                    ..default()
                });
            app.update();
            assert!(
                texts(&mut app)
                    .iter()
                    .any(|text| { text.contains("Local practice result · not saved") })
            );
            {
                let mut career = app.world_mut().resource_mut::<CareerClient>();
                career.view.storage_enabled = true;
                career.view.error = Some("The database is temporarily unavailable.".into());
            }
            app.update();
            assert!(
                texts(&mut app)
                    .iter()
                    .any(|text| text.contains("Saving result…"))
            );
            app.world_mut()
                .resource_mut::<CareerClient>()
                .view
                .last_result
                .as_mut()
                .unwrap()
                .saved = true;
            app.update();
            assert!(
                texts(&mut app)
                    .iter()
                    .any(|text| text.contains("Result saved"))
            );
        }
    }
    #[test]
    fn history_unloaded_and_loaded_empty_are_distinct() {
        let mut app = render_app(UiProfile::Desktop, CareerModal::History);
        app.update();
        assert!(
            texts(&mut app)
                .iter()
                .any(|t| t.contains("Load your history"))
        );
        app.world_mut()
            .resource_mut::<CareerClient>()
            .view
            .history_loaded = true;
        app.update();
        assert!(texts(&mut app).iter().any(|t| t == "No saved matches yet."));
        app.world_mut().resource_mut::<CareerClient>().view.loading = true;
        app.update();
        assert!(texts(&mut app).iter().any(|t| t == "Loading history…"));
    }
    #[test]
    fn same_viewport_keeps_target_specific_results_and_scroll_ownership() {
        for (profile, expected, other) in [
            (
                UiProfile::Desktop,
                "CareerDesktopPlayer-7",
                "CareerMobilePlayer-7",
            ),
            (
                UiProfile::Mobile,
                "CareerMobilePlayer-7",
                "CareerDesktopPlayer-7",
            ),
        ] {
            let mut app = render_app(profile, CareerModal::Closed);
            app.world_mut()
                .resource_mut::<CareerClient>()
                .apply_view(CareerView {
                    last_result: Some(result()),
                    ..default()
                });
            app.world_mut()
                .resource_mut::<CareerClient>()
                .open_result_modal(&result());
            app.update();
            let names: Vec<_> = app
                .world_mut()
                .query::<crate::ui::test_id::NodeKey>()
                .iter(app.world())
                .map(|n| n.as_str().to_owned())
                .collect();
            assert!(names.iter().any(|n| n == expected));
            assert!(!names.iter().any(|n| n == other));
            assert_eq!(
                app.world_mut()
                    .query_filtered::<Entity, (With<CareerScroll>, With<ScrollPosition>)>()
                    .iter(app.world())
                    .count(),
                1
            );
        }
    }
    #[test]
    fn guest_result_identity_is_frozen_before_live_player_changes() {
        let mut career = CareerClient {
            local_player_id: Some(7),
            ..default()
        };
        career.apply_view(CareerView {
            last_result: Some(result()),
            ..default()
        });
        career.local_player_id = Some(999);
        assert_eq!(result_title(career.result().unwrap(), &career), "Victory");
    }
    #[test]
    fn native_ime_commit_is_not_duplicated_by_keyboard_text() {
        let mut app = App::new();
        app.init_resource::<CareerClient>()
            .init_resource::<ButtonInput<KeyCode>>()
            .add_message::<KeyboardInput>()
            .add_message::<Ime>()
            .add_message::<NicknameChanged>()
            .add_message::<NetworkCommand>()
            .add_systems(Update, nickname_input);
        let window = app
            .world_mut()
            .spawn((Window::default(), PrimaryWindow))
            .id();
        {
            let mut career = app.world_mut().resource_mut::<CareerClient>();
            career.nickname.clear();
            career.open_profile();
        }
        app.world_mut().write_message(Ime::Commit {
            window,
            value: "小明".into(),
        });
        app.world_mut().write_message(KeyboardInput {
            window,
            key_code: KeyCode::KeyA,
            logical_key: Key::Character("小明".into()),
            text: Some("小明".into()),
            state: bevy::input::ButtonState::Pressed,
            repeat: false,
        });
        app.update();
        assert_eq!(app.world().resource::<CareerClient>().draft, "小明");
        assert!(app.world().get::<Window>(window).unwrap().ime_enabled);
        app.world_mut().resource_mut::<CareerClient>().close();
        app.update();
        assert!(!app.world().get::<Window>(window).unwrap().ime_enabled);
    }
    #[test]
    fn history_dates_use_authoritative_utc_timestamps() {
        assert_eq!(timestamp(0), "1970-01-01 00:00 UTC");
        assert_eq!(timestamp(951_782_400_000), "2000-02-29 00:00 UTC");
    }
    #[test]
    fn legacy_or_silent_backend_cannot_leave_history_loading_forever() {
        let mut career = CareerClient::default();
        career.begin_request(PendingKind::History);
        career.apply_view(CareerView::default());
        assert!(career.view.loading);
        career.expire_request(Instant::now() + Duration::from_secs(9));
        assert!(!career.view.loading);
        assert!(career.request_error.is_some());
        career.apply_view(CareerView::default());
        assert!(career.request_error.is_some());
        let request_id = career.begin_request(PendingKind::History);
        career.apply_view(CareerView {
            response_id: Some(request_id),
            history_loaded: true,
            ..default()
        });
        assert!(!career.view.loading);
        assert!(career.pending.is_none());
        assert!(career.request_error.is_none());
    }
    fn history_page(request_id: u64, name: &str, next: u64) -> CareerView {
        CareerView {
            response_id: Some(request_id),
            history_loaded: true,
            history_next: Some(next),
            history: vec![shared::career::MatchSummary {
                result_id: name.into(),
                ended_at_ms: next,
                duration_ms: 1000,
                outcome: MatchOutcome::Completed,
                won: Some(true),
                hero_class: shared::HeroClass::Mage,
                avatar: None,
                sprite_character: None,
                kills: 1,
                deaths: 0,
                assists: 0,
                damage_to_heroes: 12.0,
                rating: None,
            }],
            ..default()
        }
    }
    #[test]
    fn late_history_page_cannot_complete_or_replace_a_newer_page() {
        let mut career = CareerClient::default();
        let a = career.begin_request(PendingKind::History);
        let page_a = history_page(a, "page-a", 100);
        career.apply_view(page_a.clone());
        assert!(career.pending.is_none());
        let b = career.begin_request(PendingKind::History);
        assert!(b > a);
        career.apply_view(page_a.clone());
        assert!(career.pending.is_some());
        assert!(career.view.loading);
        career.apply_view(history_page(b, "page-b", 50));
        assert!(career.pending.is_none());
        assert!(!career.view.loading);

        let mut late_a = page_a;
        late_a.error = Some("an old request failed".into());
        late_a.queue = QueueView::Waiting {
            compatible: 3,
            needed: 10,
            elapsed_secs: 12,
            newcomer: true,
        };
        late_a.profile = Some(shared::career::ProfileSummary::new(
            "a".repeat(64),
            "Updated".into(),
        ));
        late_a.last_result = Some(result());
        career.apply_view(late_a);
        assert_eq!(career.view.history[0].result_id, "page-b");
        assert_eq!(career.view.history_next, Some(50));
        assert!(career.view.error.is_none());
        assert!(career.request_error.is_none());
        assert!(matches!(
            career.view.queue,
            QueueView::Waiting { compatible: 3, .. }
        ));
        assert_eq!(career.view.profile.as_ref().unwrap().nickname, "Updated");
        assert!(career.view.last_result.is_some());
        career.apply_view(CareerView::default());
        assert_eq!(career.view.history[0].result_id, "page-b");
    }
    #[test]
    fn detail_requires_matching_request_and_result_and_survives_live_snapshots() {
        let mut career = CareerClient::default();
        let a = career.begin_request(PendingKind::Detail("a".into()));
        let b = career.begin_request(PendingKind::Detail("b".into()));
        let mut result_a = result();
        result_a.result_id = "a".into();
        let mut result_b = result();
        result_b.result_id = "b".into();
        for response_id in [a, b] {
            career.apply_view(CareerView {
                response_id: Some(response_id),
                detail: Some(result_a.clone()),
                ..default()
            });
            assert!(career.pending.is_some());
            assert!(career.view.detail.is_none());
        }
        career.apply_view(CareerView {
            response_id: Some(b),
            detail: Some(result_b.clone()),
            ..default()
        });
        assert!(career.pending.is_none());
        career.apply_view(CareerView {
            response_id: Some(a),
            detail: Some(result_a),
            ..default()
        });
        assert_eq!(career.view.detail.as_ref(), Some(&result_b));
        career.apply_view(CareerView::default());
        assert_eq!(career.view.detail.as_ref(), Some(&result_b));
    }
    #[test]
    fn namespace_reset_does_not_reuse_query_ids_or_accept_old_history() {
        let mut career = CareerClient::default();
        let old = career.begin_request(PendingKind::History);
        career.clear_account();
        let current = career.begin_request(PendingKind::History);
        assert!(current > old);
        career.apply_view(history_page(old, "old-server", 100));
        assert!(career.view.history.is_empty());
        assert!(career.pending.is_some());
        career.apply_view(history_page(current, "new-server", 50));
        assert_eq!(career.view.history[0].result_id, "new-server");
        assert!(career.pending.is_none());
    }
    #[test]
    fn career_entry_and_dashboard_are_above_the_pause_overlay() {
        let mut app = render_app(UiProfile::Desktop, CareerModal::Closed);
        app.update();
        let entry_layer = app
            .world_mut()
            .query_filtered::<&ZIndex, With<CareerRoot>>()
            .single(app.world())
            .unwrap()
            .0;
        assert!(entry_layer > 100, "pause overlay uses layer 100");
        app.world_mut().resource_mut::<CareerClient>().modal = CareerModal::History;
        app.update();
        let modal_layer = app
            .world_mut()
            .query_filtered::<&ZIndex, With<CareerRoot>>()
            .single(app.world())
            .unwrap()
            .0;
        assert!(modal_layer > entry_layer);
    }
    #[test]
    fn career_navigation_hides_inside_settings_and_practice_then_returns_to_pause() {
        let mut app = render_app(UiProfile::Mobile, CareerModal::Closed);
        app.init_resource::<crate::debug::tools_page::PracticeSandboxState>();
        app.insert_resource(GameStateSnapshot {
            state: GameState::Running,
            ..default()
        });
        app.insert_resource(crate::pause_menu::PauseMenuState {
            open: true,
            in_settings: false,
        });
        let nav_count = |app: &mut App| {
            app.world_mut()
                .query::<&TestId>()
                .iter(app.world())
                .filter(|name| {
                    matches!(
                        name.0.as_ref(),
                        "CareerProfileButton" | "CareerHistoryButton" | "CareerFriendsButton"
                    )
                })
                .count()
        };
        app.update();
        assert_eq!(
            nav_count(&mut app),
            3,
            "normal pause keeps career navigation"
        );
        app.world_mut()
            .resource_mut::<crate::pause_menu::PauseMenuState>()
            .in_settings = true;
        app.update();
        assert_eq!(
            nav_count(&mut app),
            0,
            "settings own the panel without floating career buttons"
        );
        app.world_mut()
            .resource_mut::<crate::pause_menu::PauseMenuState>()
            .in_settings = false;
        app.update();
        assert_eq!(nav_count(&mut app), 3);
        app.world_mut()
            .resource_mut::<crate::debug::tools_page::PracticeSandboxState>()
            .open = true;
        app.update();
        assert_eq!(
            nav_count(&mut app),
            0,
            "practice tools own the panel without floating career buttons"
        );
        app.world_mut()
            .resource_mut::<crate::debug::tools_page::PracticeSandboxState>()
            .open = false;
        app.update();
        assert_eq!(nav_count(&mut app), 3, "Back restores main-menu entries");
    }

    #[test]
    fn escape_closes_career_without_toggling_the_underlying_pause_menu() {
        let mut app = App::new();
        app.insert_resource(CareerClient {
            modal: CareerModal::History,
            ..default()
        })
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<crate::pause_menu::PauseMenuState>()
        .add_systems(
            Update,
            (dismiss_with_escape, crate::pause_menu::toggle_pause_menu).chain(),
        );
        app.world_mut()
            .resource_mut::<crate::pause_menu::PauseMenuState>()
            .open = true;
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Escape);
        app.update();
        assert!(!app.world().resource::<CareerClient>().modal_open());
        assert!(
            app.world()
                .resource::<crate::pause_menu::PauseMenuState>()
                .open
        );
        assert!(
            !app.world()
                .resource::<ButtonInput<KeyCode>>()
                .just_pressed(KeyCode::Escape)
        );
        {
            let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keys.reset(KeyCode::Escape);
            keys.press(KeyCode::Escape);
        }
        app.update();
        assert!(
            !app.world()
                .resource::<crate::pause_menu::PauseMenuState>()
                .open
        );
    }
    #[test]
    fn player_handle_input_is_unicode_bounded_and_atomic() {
        let mut field = String::new();
        append_friend_code(&mut field, "Лесная Лиса#0042").unwrap();
        assert_eq!(field, "Лесная Лиса#0042");
        assert!(shared::career::normalize_player_handle(&field).is_ok());
        let before = field.clone();
        assert!(append_friend_code(&mut field, "\ninvalid").is_err());
        assert_eq!(field, before);
        assert!(append_friend_code(&mut field, &"a".repeat(30)).is_err());
        assert_eq!(field, before);
    }
    #[test]
    fn focused_friend_field_keeps_its_entity_and_scroll_on_every_keystroke() {
        for profile in [UiProfile::Desktop, UiProfile::Mobile] {
            let mut app = render_app(profile, CareerModal::Friends);
            app.update();
            let root = app
                .world_mut()
                .query_filtered::<Entity, With<CareerRoot>>()
                .single(app.world())
                .unwrap();
            let field = app
                .world_mut()
                .query::<(Entity, crate::ui::test_id::NodeKey)>()
                .iter(app.world())
                .find(|(_, n)| n.as_str() == "CareerFriendCodeField")
                .unwrap()
                .0;
            let scroll = app
                .world_mut()
                .query_filtered::<Entity, With<CareerScroll>>()
                .single(app.world())
                .unwrap();
            app.world_mut()
                .entity_mut(scroll)
                .insert(ScrollPosition(Vec2::new(0.0, 37.0)));
            app.world_mut()
                .resource_mut::<CareerClient>()
                .friend_code_focused = true;
            for ch in "MossFox#0427".chars() {
                {
                    let mut c = app.world_mut().resource_mut::<CareerClient>();
                    c.friend_code.push(ch);
                    c.ime_owned = true;
                }
                app.update();
                assert!(app.world().get_entity(root).is_ok());
                assert!(app.world().get_entity(field).is_ok());
                assert_eq!(app.world().get::<ScrollPosition>(scroll).unwrap().y, 37.0);
                let draft = app.world().resource::<CareerClient>().friend_code.clone();
                assert!(texts(&mut app).contains(&format!("{draft} |")));
            }
            assert_eq!(
                app.world().get::<Node>(field).unwrap().height,
                Val::Px(52.0)
            );
        }
    }
    #[test]
    fn handle_lookup_ignores_stale_reply_and_preserves_stable_account_id() {
        let mut c = CareerClient::default();
        let old = c.begin_request(PendingKind::Lookup("Old#0001".into()));
        let current = c.begin_request(PendingKind::Lookup("New#0002".into()));
        let found = shared::career::PlayerReference {
            profile_id: "a".repeat(64),
            nickname: "New#0002".into(),
        };
        c.apply_view(CareerView {
            response_id: Some(old),
            found_player: Some(found.clone()),
            ..default()
        });
        assert!(c.view.found_player.is_none());
        c.apply_view(CareerView {
            response_id: Some(current),
            found_player: Some(found.clone()),
            ..default()
        });
        assert_eq!(c.view.found_player, Some(found));
        assert!(c.pending.is_none());
    }
    #[test]
    fn friends_and_profile_payloads_are_correlated_and_survive_live_snapshots() {
        let mut career = CareerClient::default();
        let friend = FriendProfile {
            profile: ProfileSummary::new("b".repeat(64), "小明".into()),
            presence: FriendPresence::Playing,
        };
        let stale = career.begin_request(PendingKind::Friends);
        let latest = career.begin_request(PendingKind::Friends);
        let friends = shared::career::FriendsView {
            friends: vec![friend.clone()],
            ..default()
        };
        career.apply_view(CareerView {
            response_id: Some(stale),
            friends: Some(friends.clone()),
            ..default()
        });
        assert!(career.view.friends.is_none());
        assert!(career.pending.is_some());
        career.apply_view(CareerView {
            response_id: Some(latest),
            friends: Some(friends.clone()),
            ..default()
        });
        assert!(career.pending.is_none());
        let request = career.begin_request(PendingKind::Profile(friend.profile.profile_id.clone()));
        let mut other = friend.profile.clone();
        other.profile_id = "c".repeat(64);
        career.apply_view(CareerView {
            response_id: Some(request),
            visited_profile: Some(other),
            ..default()
        });
        assert!(career.pending.is_some());
        assert!(career.view.visited_profile.is_none());
        career.apply_view(CareerView {
            response_id: Some(request),
            visited_profile: Some(friend.profile.clone()),
            ..default()
        });
        assert!(career.pending.is_none());
        career.apply_view(CareerView::default());
        assert_eq!(career.view.friends, Some(friends));
        assert_eq!(career.view.visited_profile, Some(friend.profile));
        career.clear_account();
        assert!(career.view.friends.is_none());
        assert!(career.view.visited_profile.is_none());
    }
    #[test]
    fn friends_render_real_names_presence_and_all_relationship_actions_in_both_modes() {
        for mode in [UiProfile::Desktop, UiProfile::Mobile] {
            let mut app = render_app(mode, CareerModal::Friends);
            let make = |id: &str, name: &str, presence| FriendProfile {
                profile: ProfileSummary::new(id.repeat(64), name.into()),
                presence,
            };
            app.world_mut().resource_mut::<CareerClient>().view = CareerView {
                profile: Some(ProfileSummary::new("a".repeat(64), "Дмитрий".into())),
                friends: Some(shared::career::FriendsView {
                    friends: vec![make("b", "小明", FriendPresence::Playing)],
                    incoming: vec![make("c", "Мария", FriendPresence::Online)],
                    outgoing: vec![make("d", "Alex", FriendPresence::Offline)],
                }),
                ..default()
            };
            app.update();
            let text = texts(&mut app).join("\n");
            for expected in [
                "小明",
                "Мария",
                "Alex",
                "In a match",
                "Online",
                "Offline",
                "Accept",
                "Decline",
                "Remove",
                "Cancel request",
                "Find player",
            ] {
                assert!(text.contains(expected), "{expected}");
            }
            assert!(!text.contains("Copy code"));
            assert_eq!(
                app.world_mut()
                    .query_filtered::<Entity, (With<CareerScroll>, With<ScrollPosition>)>()
                    .iter(app.world())
                    .count(),
                1
            );
        }
    }
    #[test]
    fn retries_keep_request_and_payload_and_stop_on_reply_close_or_deadline() {
        let mut career = CareerClient {
            history_before: Some(55),
            ..default()
        };
        let id = career.begin_request(PendingKind::History);
        let (_, _, deadline, next) = career.pending.as_ref().unwrap();
        let next = *next;
        let deadline = *deadline;
        assert!(
            career
                .retry_request(next - Duration::from_millis(1))
                .is_none()
        );
        assert!(
            matches!(career.retry_request(next), Some(CareerRequest::History { request_id, before: Some(55) }) if request_id == id)
        );
        assert!(career.retry_request(deadline).is_none());
        career.apply_view(history_page(id, "reply", 40));
        assert!(
            career
                .retry_request(next + Duration::from_secs(2))
                .is_none()
        );
        career.begin_request(PendingKind::Friend("b".repeat(64), FriendAction::Accept));
        let next = career.pending.as_ref().unwrap().3;
        assert!(
            matches!(career.retry_request(next), Some(CareerRequest::Friend { profile_id, action: FriendAction::Accept, .. }) if profile_id == "b".repeat(64))
        );
        career.close();
        assert!(
            career
                .retry_request(next + Duration::from_secs(2))
                .is_none()
        );
    }
    #[test]
    fn rejected_unadmitted_selection_exposes_recovery_but_admitted_query_errors_do_not() {
        for admitted in [false, true] {
            let mut app = render_app(UiProfile::Desktop, CareerModal::Profile);
            let mut session = if admitted {
                crate::net::ClientSession::admitted_for_test()
            } else {
                crate::net::ClientSession::default()
            };
            session.set_join_in_flight_for_test(true);
            app.insert_resource(session);
            app.world_mut().resource_mut::<CareerClient>().view.error = Some("start failed".into());
            app.update();
            let names: Vec<_> = app
                .world_mut()
                .query::<crate::ui::test_id::NodeKey>()
                .iter(app.world())
                .map(|name| name.as_str().to_owned())
                .collect();
            assert_eq!(
                names.iter().any(|name| name == "CareerBackToSelection"),
                !admitted
            );
        }
    }
    #[test]
    fn recovery_input_stays_mounted_and_never_renders_the_secret() {
        let mut app = render_app(UiProfile::Mobile, CareerModal::Devices);
        {
            let mut career = app.world_mut().resource_mut::<CareerClient>();
            career.devices.status = Some(shared::device_account::DeviceEnrollmentStatus {
                account_region: None,
                state: "pending".into(),
                code: Some("ABCDEFGH".into()),
                profile_id: None,
                nickname: None,
                social: None,
            });
            career.devices.focused = true;
        }
        app.update();
        let field = |app: &mut App| {
            app.world_mut()
                .query::<(Entity, crate::ui::test_id::NodeKey)>()
                .iter(app.world())
                .find(|(_, n)| n.as_str() == "DeviceRecoveryField")
                .map(|(e, _)| e)
                .unwrap()
        };
        let original = field(&mut app);
        let secret = "a1234567".repeat(8);
        for character in secret.chars() {
            app.world_mut()
                .resource_mut::<CareerClient>()
                .devices
                .recovery_code
                .push(character);
            app.update();
            assert_eq!(field(&mut app), original);
        }
        let displayed = texts(&mut app).join(" ");
        assert!(displayed.contains("64 / 64 characters"));
        assert!(!displayed.contains(&secret));
        app.world_mut().resource_mut::<CareerClient>().close();
        assert!(
            app.world()
                .resource::<CareerClient>()
                .devices
                .recovery_code
                .is_empty()
        );
    }

    #[test]
    fn queue_updates_preserve_scroll_but_screen_and_history_page_navigation_reset_it() {
        let mut app = render_app(UiProfile::Mobile, CareerModal::Friends);
        app.update();
        {
            let world = app.world_mut();
            world
                .query_filtered::<&mut ScrollPosition, With<CareerScroll>>()
                .single_mut(world)
                .unwrap()
                .y = 175.0;
        }
        app.world_mut().resource_mut::<CareerClient>().view.queue = QueueView::Waiting {
            compatible: 3,
            needed: 10,
            elapsed_secs: 2,
            newcomer: true,
        };
        app.update();
        let scroll = |app: &mut App| {
            let world = app.world_mut();
            world
                .query_filtered::<&ScrollPosition, With<CareerScroll>>()
                .single(world)
                .unwrap()
                .y
        };
        assert_eq!(scroll(&mut app), 175.0);
        app.world_mut().resource_mut::<CareerClient>().modal = CareerModal::History;
        app.update();
        assert_eq!(scroll(&mut app), 0.0);
        {
            let world = app.world_mut();
            world
                .query_filtered::<&mut ScrollPosition, With<CareerScroll>>()
                .single_mut(world)
                .unwrap()
                .y = 90.0;
        }
        app.world_mut()
            .resource_mut::<CareerClient>()
            .history_before = Some(42);
        app.update();
        assert_eq!(scroll(&mut app), 0.0);
    }

    fn action_app() -> App {
        use crate::ui::test_id::harness;
        let mut app = harness::kit_app();
        app.init_resource::<CareerClient>()
            .init_resource::<crate::career_identity::CareerIdentity>()
            .init_resource::<web::Worker>()
            .init_resource::<devices::Worker>()
            .init_resource::<protection::Worker>()
            .init_resource::<crate::social::SocialClient>()
            .add_message::<NetworkCommand>()
            .add_message::<NicknameChanged>()
            .add_ui_action::<Action>()
            .add_systems(Update, actions.after(UiSet::Dispatch));
        app
    }

    #[test]
    fn awaiting_a_reply_does_not_mark_the_page_changed() {
        let mut app = action_app();
        app.world_mut()
            .resource_mut::<CareerClient>()
            .begin_request(PendingKind::Friends);
        app.update();
        let before = app.world().resource_ref::<CareerClient>().last_changed();
        app.update();
        assert_eq!(
            before,
            app.world().resource_ref::<CareerClient>().last_changed()
        );
    }

    #[test]
    fn career_presses_dispatch_once_social_gating_drops_them_and_disabled_do_nothing() {
        use crate::ui::test_id::harness;
        let mut app = action_app();
        harness::spawn_ui(app.world_mut(), |p| {
            button(p, "Close", Action::Close, "CareerClose");
            button(p, "History", Action::History, "CareerHistoryButton");
        });
        app.world_mut()
            .resource_mut::<CareerClient>()
            .open_profile_modal();
        app.update();
        let close = harness::find(app.world_mut(), "CareerClose").unwrap();
        assert_eq!(
            app.world().get::<ButtonStyle>(close).unwrap().kind,
            ButtonKind::Secondary
        );
        // While chat owns input the press is dropped, not replayed later.
        app.world_mut()
            .resource_mut::<crate::social::SocialClient>()
            .chat_open = true;
        harness::press(app.world_mut(), "CareerClose");
        app.update();
        app.world_mut()
            .resource_mut::<crate::social::SocialClient>()
            .chat_open = false;
        app.update();
        assert!(app.world().resource::<CareerClient>().modal_open());
        harness::drain_actions::<Action>(app.world_mut());
        harness::set_disabled(app.world_mut(), "CareerClose", true);
        harness::press(app.world_mut(), "CareerClose");
        app.update();
        assert!(app.world().resource::<CareerClient>().modal_open());
        harness::set_disabled(app.world_mut(), "CareerClose", false);
        harness::press(app.world_mut(), "CareerClose");
        app.update();
        assert_eq!(
            harness::drain_actions::<Action>(app.world_mut()),
            [Action::Close]
        );
        assert!(!app.world().resource::<CareerClient>().modal_open());
        app.update();
        assert!(harness::drain_actions::<Action>(app.world_mut()).is_empty());
    }

    #[test]
    fn unrated_reason_codes_are_localized_and_prose_stays_as_sent() {
        assert_eq!(
            unrated_reason("allocated_bots"),
            "Bots filled open seats, so this match is unrated."
        );
        assert_eq!(unrated_reason("Practice match"), "Practice match");
        assert_eq!(unrated_reason("unknown_code"), "unknown_code");
        assert_eq!(unrated_reason(""), "");
    }

    /// A language change rebuilds every career modal in the new language,
    /// including the web-link and device bodies, without touching TestIds.
    #[test]
    fn career_modals_relabel_live_on_a_language_switch() {
        if crate::i18n::testing::isolated(
            "career::tests::career_modals_relabel_live_on_a_language_switch",
        ) {
            return;
        }
        use crate::i18n::{I18nPlugin, LocaleId};
        let mut app = render_app(UiProfile::Desktop, CareerModal::Profile);
        app.add_plugins(I18nPlugin::default());
        app.update();
        let all = texts(&mut app);
        assert!(all.iter().any(|t| t == "Your profile"), "{all:?}");
        assert!(all.iter().any(|t| t == "Save player tag"), "{all:?}");
        let zh = LocaleId::parse("zh-Hans").unwrap();
        app.world_mut().resource_mut::<Locale>().set(zh);
        app.update();
        let all = texts(&mut app);
        assert!(all.iter().any(|t| t == "你的资料"), "{all:?}");
        assert!(all.iter().any(|t| t == "保存玩家标签"), "{all:?}");
        assert!(all.iter().any(|t| t == "资料"), "tab relabelled: {all:?}");
        assert!(!all.iter().any(|t| t == "Your profile"), "{all:?}");
        assert!(harness_named(&mut app, "CareerSaveNickname"));
        for (modal, title) in [
            (CareerModal::WebLink, "连接玩家门户"),
            (CareerModal::Devices, "使用已有账号"),
            (CareerModal::History, "对局记录"),
            (CareerModal::Friends, "好友"),
        ] {
            app.world_mut().resource_mut::<CareerClient>().modal = modal;
            app.update();
            let all = texts(&mut app);
            assert!(all.iter().any(|t| t == title), "{modal:?}: {all:?}");
        }
        app.world_mut().resource_mut::<CareerClient>().modal = CareerModal::Result;
        app.world_mut()
            .resource_mut::<CareerClient>()
            .apply_view(CareerView {
                last_result: Some(result()),
                ..default()
            });
        app.update();
        let all = texts(&mut app);
        assert!(all.iter().any(|t| t == "对局结束"), "{all:?}");
        assert!(all.iter().any(|t| t.starts_with("对局时长 ")), "{all:?}");
        app.world_mut()
            .resource_mut::<Locale>()
            .set(LocaleId::ENGLISH);
        app.update();
        let all = texts(&mut app);
        assert!(all.iter().any(|t| t == "Match complete"), "{all:?}");
    }
    fn harness_named(app: &mut App, id: &str) -> bool {
        crate::ui::test_id::harness::find(app.world_mut(), id).is_some()
    }
}
