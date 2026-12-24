//! Ephemeral match communication: local debug feedback offline, server authority online.
// i18n-strict
use crate::ui::Button;
use crate::{
    camera::MainCamera,
    combat::{CombatStats, PendingCast},
    i18n::{Locale, Localized, data, tr, trf},
    input_context::InputContextSet,
    mobile_controls::{MobileControls, MobileControlsSet},
    net::{
        ClientSession, GameState, GameStateSnapshot, NetworkBot, NetworkCommand, NetworkPlayerId,
        SessionEvent, SessionReactions,
    },
    player::{MovementRoute, MovementTarget, Player},
    reaction_visuals::{self, ReactionVisuals},
    sprite::PlayerVisualMode,
    targeting::BasicAttackState,
    ui::{
        Activated, TestId, UiAction, UiActionAppExt, UiSet, theme as ui, theme::ButtonKind,
        widgets::ButtonStyle,
    },
};
use bevy::{
    input::{
        keyboard::{Key, KeyboardInput},
        touch::{TouchInput, TouchPhase},
    },
    prelude::*,
    ui::FocusPolicy,
    window::PrimaryWindow,
};
use shared::social::{
    SocialChannel, SocialCommand, SocialEvent, SocialEventKind, SocialTeam, SocialView,
    normalize_chat_text,
};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    time::{Duration, Instant},
};

const HOLD_SECONDS: f32 = 0.45;
const MOVE_SLOP: f32 = 12.0;
const REACTION_SECONDS: f32 = 2.8;
const LOG_LIMIT: usize = 40;
const CHAT_BUBBLE_SECONDS: f32 = 5.0;
const STATUS_SECONDS: u64 = 4;
fn chat_allowed(joined: bool, state: &GameState) -> bool {
    joined && matches!(state, GameState::Running | GameState::Victory { .. })
}

#[derive(Clone, Debug, PartialEq)]
struct Hold {
    id: u64,
    origin: Vec2,
    elapsed: f32,
}
#[derive(Clone, Debug, Default, PartialEq)]
struct Wheel {
    pending: Option<Hold>,
    owner: Option<u64>,
    center: Option<Vec2>,
    selected: Option<usize>,
}
impl Wheel {
    fn cancel(&mut self) {
        *self = Self::default();
    }
    fn open(&mut self, origin: Vec2, viewport: Vec2, scale: f32) {
        let margin = 112.0 * scale;
        self.center = Some(origin.clamp(
            Vec2::splat(margin),
            (viewport - Vec2::splat(margin)).max(Vec2::splat(margin)),
        ));
        self.selected = None;
    }
    fn event(
        &mut self,
        id: u64,
        phase: TouchPhase,
        position: Vec2,
        start_allowed: bool,
        scale: f32,
    ) -> Option<usize> {
        if !position.is_finite() {
            if self.owner == Some(id) || self.pending.as_ref().is_some_and(|h| h.id == id) {
                self.cancel();
            }
            return None;
        }
        match phase {
            TouchPhase::Started
                if self.owner.is_none()
                    && self.pending.is_none()
                    && self.center.is_none()
                    && start_allowed =>
            {
                self.pending = Some(Hold {
                    id,
                    origin: position,
                    elapsed: 0.0,
                });
            }
            TouchPhase::Moved => {
                if self
                    .pending
                    .as_ref()
                    .is_some_and(|h| h.id == id && h.origin.distance(position) > MOVE_SLOP * scale)
                {
                    self.pending = None;
                }
                if self.owner == Some(id) {
                    self.selected = self
                        .center
                        .and_then(|center| wheel_choice(center, position, scale));
                }
            }
            TouchPhase::Ended | TouchPhase::Canceled => {
                if self.owner == Some(id) {
                    let selected = if phase == TouchPhase::Ended {
                        self.center
                            .and_then(|center| wheel_choice(center, position, scale))
                    } else {
                        None
                    };
                    self.cancel();
                    return selected;
                }
                if self.pending.as_ref().is_some_and(|h| h.id == id) {
                    self.pending = None;
                }
            }
            _ => {}
        }
        None
    }
    fn released_tap(&self, id: u64, phase: TouchPhase, position: Vec2, scale: f32) -> Option<Vec2> {
        self.pending
            .as_ref()
            .filter(|hold| {
                phase == TouchPhase::Ended
                    && hold.id == id
                    && hold.elapsed < HOLD_SECONDS
                    && hold.origin.distance(position) <= MOVE_SLOP * scale
            })
            .map(|hold| hold.origin)
    }
    fn advance(&mut self, delta: f32, viewport: Vec2, scale: f32) {
        if let Some(hold) = self.pending.as_mut() {
            hold.elapsed += delta.max(0.0);
            if hold.elapsed >= HOLD_SECONDS {
                let (id, origin) = (hold.id, hold.origin);
                self.pending = None;
                self.owner = Some(id);
                self.open(origin, viewport, scale);
            }
        }
    }
}
pub(crate) fn choice_offset(index: usize, scale: f32) -> Vec2 {
    [Vec2::NEG_Y, Vec2::X, Vec2::Y, Vec2::NEG_X][index] * 74.0 * scale
}
fn wheel_choice(center: Vec2, pointer: Vec2, scale: f32) -> Option<usize> {
    (0..4).find(|&i| (center + choice_offset(i, scale)).distance(pointer) <= 30.0 * scale)
}
/// The chat status line: client copy by key (shown in the active language, so
/// a language change relabels it) or server prose, shown as sent.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) enum SocialStatus {
    #[default]
    None,
    Key(&'static str),
    Text(String),
}
impl SocialStatus {
    /// Server or shared-validation text; the shared crate's fixed messages
    /// (the server sends the same ones) are shown through their keys.
    pub(crate) fn from_text(text: impl Into<String>) -> Self {
        let text = text.into();
        match shared_message_key(&text) {
            Some(key) => Self::Key(key),
            None => Self::Text(text),
        }
    }
    fn is_empty(&self) -> bool {
        match self {
            Self::None => true,
            Self::Key(_) => false,
            Self::Text(text) => text.is_empty(),
        }
    }
    fn text(&self) -> &str {
        match self {
            Self::None => "",
            Self::Key(key) => tr(key),
            Self::Text(text) => text,
        }
    }
}
/// `shared::social`'s fixed validation messages (the server sends the same
/// text) and their keys.
const SHARED_MESSAGES: [(&str, &str); 6] = [
    (shared::social::CHAT_CONTENT_REJECTED, "social.filter"),
    (
        "Chat must be one line without control characters, up to 160 characters.", // i18n-allow
        "social.status.one_line",
    ),
    (
        "Chat must contain between 1 and 160 characters.", // i18n-allow
        "social.status.length",
    ),
    (
        "This social request has an invalid match or request ID.", // i18n-allow
        "social.status.invalid_request",
    ),
    (
        "This social request has an invalid session.", // i18n-allow
        "social.status.invalid_session",
    ),
    (
        "This reaction is not in the server catalog.", // i18n-allow
        "social.status.reaction_unknown",
    ),
];
fn shared_message_key(text: &str) -> Option<&'static str> {
    SHARED_MESSAGES
        .iter()
        .find(|(message, _)| *message == text)
        .map(|(_, key)| *key)
}
#[derive(Clone)]
struct PendingSend {
    id: u64,
    command: SocialCommand,
    started: Instant,
    next: Instant,
}
#[derive(Clone, Debug)]
struct LocalSender {
    player_id: u64,
    nickname: String,
    team: SocialTeam,
}
#[derive(Resource)]
pub(crate) struct SocialClient {
    pub(crate) chat_open: bool,
    wheel: Wheel,
    blocked_frame: bool,
    opened_frame: bool,
    draft: String,
    preedit: String,
    ime_owned: bool,
    keyboard_requested: bool,
    channel: SocialChannel,
    namespace: Option<(u64, u64)>,
    server_sequence: u64,
    subscribed: bool,
    subscription: Option<(u64, Instant)>,
    event_sequence: u64,
    request_sequence: u64,
    pending: Option<PendingSend>,
    pub(crate) events: VecDeque<SocialEvent>,
    pub(crate) reactions: Vec<(SocialEvent, Instant)>,
    allowed: Vec<String>,
    status: SocialStatus,
    status_until: Option<Instant>,
    event_started: HashMap<u64, Instant>,
    local_sender: Option<LocalSender>,
    wheel_ids: [String; 4],
    last_viewport: Option<Vec2>,
    mute_all: bool,
    muted: HashSet<u64>,
    blocked_profiles: std::collections::BTreeMap<String, String>,
    sender_profiles: HashMap<u64, String>,
    own_online_id: Option<u64>,
    reporting: Option<std::sync::Mutex<std::sync::mpsc::Receiver<bool>>>,
    /// Text chat is off on this server (LR-15); reactions still work.
    chat_disabled: bool,
    /// This player's chat mute, with its end (LR-15).
    mute: Option<shared::moderation::Sanction>,
    /// What this frame's button presses may act on; `None` while social input
    /// is gated (another modal, no admitted match, window not usable).
    buttons: Option<ButtonFrame>,
}
/// Filled by `input` for `social_actions`, which runs after the kit's
/// dispatch in the same frame.
#[derive(Clone, Copy, Debug)]
struct ButtonFrame {
    hero: bool,
    hero_point: Option<Vec2>,
    viewport: Vec2,
    scale: f32,
}
impl Default for SocialClient {
    fn default() -> Self {
        Self {
            chat_open: false,
            wheel: Wheel::default(),
            blocked_frame: false,
            opened_frame: false,
            draft: String::new(),
            preedit: String::new(),
            ime_owned: false,
            keyboard_requested: true,
            channel: SocialChannel::Team,
            namespace: None,
            server_sequence: 0,
            subscribed: false,
            subscription: None,
            event_sequence: 0,
            request_sequence: 0,
            pending: None,
            events: VecDeque::new(),
            reactions: Vec::new(),
            allowed: Vec::new(),
            status: SocialStatus::None,
            status_until: None,
            event_started: HashMap::new(),
            local_sender: None,
            wheel_ids: reaction_visuals::FREE_IDS.map(str::to_owned),
            last_viewport: None,
            mute_all: false,
            muted: HashSet::new(),
            blocked_profiles: default(),
            sender_profiles: default(),
            own_online_id: None,
            reporting: None,
            chat_disabled: false,
            mute: None,
            buttons: None,
        }
    }
}
impl SocialClient {
    pub(crate) fn blocks_gameplay(&self) -> bool {
        self.chat_open || self.wheel.center.is_some() || self.blocked_frame
    }
    pub(crate) fn clear(&mut self) {
        let sequence = self.request_sequence;
        let ime_owned = self.ime_owned;
        *self = Self::default();
        self.request_sequence = sequence;
        self.ime_owned = ime_owned;
        self.blocked_frame = true;
    }
    pub(crate) fn bind(&mut self, epoch: u64, match_id: u64) {
        if epoch == 0 || match_id == 0 {
            return;
        }
        if self.namespace != Some((epoch, match_id)) {
            self.clear();
            self.namespace = Some((epoch, match_id));
            if let Some(path) = block_file()
                && let Ok(bytes) = std::fs::read(path)
                && bytes.len() <= 256 * 1024
                && let Ok(entries) =
                    serde_json::from_slice::<std::collections::BTreeMap<String, String>>(&bytes)
            {
                self.blocked_profiles = entries
                    .into_iter()
                    .filter(|(id, name)| shared::career::valid_profile_id(id) && name.len() <= 256)
                    .take(512)
                    .collect();
            }
        }
    }
    pub(crate) fn apply_view(
        &mut self,
        epoch: u64,
        match_id: u64,
        sequence: u64,
        mut view: SocialView,
    ) {
        if self.namespace != Some((epoch, match_id)) || sequence <= self.server_sequence {
            return;
        }
        self.server_sequence = sequence;
        self.subscribed = true;
        self.subscription = None;
        self.allowed = view.allowed_reactions.into_iter().take(256).collect();
        self.chat_disabled = view.chat_disabled;
        self.mute = view.mute;
        if let Some(pending) = &self.pending
            && view.request_id == Some(pending.id)
        {
            if let Some(error) = view.error {
                // A moderation refusal (LR-15) reads in the player's language.
                let moderated = view
                    .error_code
                    .as_deref()
                    .and_then(|code| crate::moderation::refusal_text(code, self.mute.as_slice()));
                self.set_status(match moderated {
                    Some(text) => SocialStatus::Text(text),
                    None => SocialStatus::from_text(error),
                });
            } else {
                if let SocialCommand::Chat { text, .. } = &pending.command
                    && self.draft.trim() == text
                {
                    self.draft.clear();
                    self.keyboard_requested = false;
                    self.close();
                }
                self.set_status(SocialStatus::None);
            }
            self.pending = None;
        }
        view.events.sort_by_key(|event| event.id);
        for event in view.events {
            if event.id <= self.event_sequence {
                continue;
            }
            self.event_sequence = event.id;
            self.receive_event(event, Instant::now());
        }
    }
    fn set_status(&mut self, status: SocialStatus) {
        self.status_until =
            (!status.is_empty()).then(|| Instant::now() + Duration::from_secs(STATUS_SECONDS));
        self.status = status;
    }
    fn expire(&mut self, now: Instant) {
        if self.status_until.is_some_and(|until| now >= until) {
            self.status = SocialStatus::None;
            self.status_until = None;
        }
        self.reactions.retain(|(_, start)| {
            now.saturating_duration_since(*start).as_secs_f32() < REACTION_SECONDS
        });
        self.events.retain(|event| {
            self.event_started.get(&event.id).is_some_and(|start| {
                now.saturating_duration_since(*start)
                    < Duration::from_millis(shared::social::SOCIAL_EVENT_TTL_MS as u64)
            })
        });
        self.event_started
            .retain(|id, _| self.events.iter().any(|event| event.id == *id));
    }
    fn receive_event(&mut self, event: SocialEvent, now: Instant) {
        if let SocialEventKind::Chat { text, .. } = &event.kind
            && !shared::social::chat_content_allowed(text)
        {
            return;
        }
        if let Some(profile) = event
            .sender_profile
            .as_ref()
            .filter(|id| shared::career::valid_profile_id(id))
        {
            self.sender_profiles
                .insert(event.player_id, profile.clone());
        }
        let age = Duration::from_millis(event.age_ms as u64);
        let started = now.checked_sub(age).unwrap_or(now);
        match &event.kind {
            SocialEventKind::Chat { .. } if event.age_ms < shared::social::SOCIAL_EVENT_TTL_MS => {
                self.event_started.insert(event.id, started);
                self.events.push_back(event);
                while self.events.len() > LOG_LIMIT {
                    if let Some(old) = self.events.pop_front() {
                        self.event_started.remove(&old.id);
                    }
                }
            }
            SocialEventKind::Reaction { .. }
                if event.age_ms < (REACTION_SECONDS * 1000.0) as u32 =>
            {
                self.reactions
                    .retain(|(old, _)| old.player_id != event.player_id);
                self.reactions.push((event, started));
                if self.reactions.len() > shared::social::MAX_SOCIAL_EVENTS {
                    self.reactions.remove(0);
                }
            }
            _ => {}
        }
    }
    pub(crate) fn request_failed(&mut self, request_id: u64, error: SocialStatus) {
        if self
            .pending
            .as_ref()
            .is_some_and(|pending| pending.id == request_id)
        {
            self.pending = None;
            self.set_status(error);
        }
    }
    fn send(&mut self, command: SocialCommand, out: &mut MessageWriter<NetworkCommand>) {
        // Offline debug feedback never enters the network acknowledgement loop.
        // This sender exists only for an admitted socket-free practice session.
        if let Some(sender) = self.local_sender.clone() {
            let kind = match command {
                SocialCommand::Chat { channel, text } => {
                    self.draft.clear();
                    self.keyboard_requested = false;
                    self.close();
                    SocialEventKind::Chat { channel, text }
                }
                SocialCommand::Reaction { reaction_id } => {
                    SocialEventKind::Reaction { reaction_id }
                }
                SocialCommand::Subscribe => return,
            };
            self.event_sequence = self.event_sequence.saturating_add(1);
            self.receive_event(
                SocialEvent {
                    id: self.event_sequence,
                    player_id: sender.player_id,
                    nickname: sender.nickname,
                    team: sender.team,
                    age_ms: 0,
                    kind,
                    sender_profile: None,
                    bot_chat: None,
                },
                Instant::now(),
            );
            self.set_status(SocialStatus::None);
            return;
        }
        if self.pending.is_some() {
            self.set_status(SocialStatus::Key("social.status.busy"));
            return;
        }
        let Some(id) = self.request_sequence.checked_add(1) else {
            return;
        };
        self.request_sequence = id;
        let now = Instant::now();
        self.pending = Some(PendingSend {
            id,
            command: command.clone(),
            started: now,
            next: now + Duration::from_secs(1),
        });
        self.set_status(SocialStatus::Key("social.status.sending"));
        out.write(NetworkCommand::Social {
            request_id: id,
            command,
        });
    }
    /// Why this player cannot chat now (LR-15): chat is off on the server,
    /// or a mute; reactions still work.
    fn moderation_notice(&self) -> Option<String> {
        crate::moderation::chat_notice(self.chat_disabled, self.mute)
    }
    fn send_chat(&mut self, out: &mut MessageWriter<NetworkCommand>) {
        if let Some(notice) = self.moderation_notice() {
            self.set_status(SocialStatus::Text(notice));
            return;
        }
        match normalize_chat_text(&self.draft) {
            Ok(text) => self.send(
                SocialCommand::Chat {
                    channel: self.channel,
                    text,
                },
                out,
            ),
            Err(error) => self.set_status(SocialStatus::from_text(error)),
        }
    }
    fn send_reaction(&mut self, index: usize, out: &mut MessageWriter<NetworkCommand>) {
        let id = self.wheel_ids[index].clone();
        if !self.allowed.iter().any(|allowed| allowed == &id) {
            self.set_status(SocialStatus::Key("social.status.reaction_unavailable"));
            return;
        }
        self.send(SocialCommand::Reaction { reaction_id: id }, out);
    }
    fn open_chat(&mut self) {
        self.chat_open = true;
        // Nothing to type while chat is off or muted: the notice shows instead.
        self.keyboard_requested = self.moderation_notice().is_none();
        self.wheel.cancel();
        self.opened_frame = true;
        self.blocked_frame = true;
    }
    fn close(&mut self) {
        self.chat_open = false;
        self.wheel.cancel();
        self.preedit.clear();
        self.blocked_frame = true;
    }
    #[cfg(feature = "qa")]
    pub(crate) fn wheel_center(&self) -> Option<Vec2> {
        self.wheel.center
    }
    #[cfg(feature = "qa")]
    pub(crate) fn qa_send_chat(&mut self, out: &mut MessageWriter<NetworkCommand>) {
        self.chat_open = true;
        self.opened_frame = true;
        self.draft = "QA: Привет 小明 — ready for practice!".into(); // i18n-allow: QA harness draft
        self.send_chat(out);
    }
    #[cfg(feature = "qa")]
    pub(crate) fn qa_open_transcript(&mut self) {
        self.open_chat();
        self.keyboard_requested = false;
    }
    #[cfg(feature = "qa")]
    pub(crate) fn qa_send_reaction(&mut self, out: &mut MessageWriter<NetworkCommand>) {
        self.send_reaction(0, out);
    }
    #[cfg(feature = "qa")]
    pub(crate) fn qa_close(&mut self) {
        self.close();
    }
    #[cfg(feature = "qa")]
    pub(crate) fn qa_diagnostics(&self) -> serde_json::Value {
        serde_json::json!({
            "namespace": self.namespace,
            "subscribed": self.subscribed,
            "subscription_request_id": self.subscription.map(|(id, _)| id),
            "server_sequence": self.server_sequence,
            "pending": self.pending.as_ref().map(|pending| serde_json::json!({
                "request_id": pending.id,
                "kind": match pending.command {
                    SocialCommand::Subscribe => "subscribe",
                    SocialCommand::Chat { .. } => "chat",
                    SocialCommand::Reaction { .. } => "reaction",
                },
                "elapsed_secs": pending.started.elapsed().as_secs_f64(),
            })),
            "chat_open": self.chat_open,
            "wheel_open": self.wheel.center.is_some(),
            "events": self.events.len(),
            "reactions": self.reactions.len(),
            "allowed_reactions": self.allowed,
            "status": self.status.text(),
        })
    }
    fn visible_sender(&self, id: u64) -> bool {
        !self.mute_all
            && !self.muted.contains(&id)
            && !self
                .sender_profiles
                .get(&id)
                .is_some_and(|profile| self.blocked_profiles.contains_key(profile))
    }
    fn overhead_event(&self, player_id: u64, now: Instant) -> Option<&SocialEvent> {
        self.events
            .iter()
            .filter(|event| {
                self.event_started.get(&event.id).is_some_and(|start| {
                    now.saturating_duration_since(*start).as_secs_f32() < CHAT_BUBBLE_SECONDS
                })
            })
            .chain(self.reactions.iter().filter_map(|(event, start)| {
                (now.saturating_duration_since(*start).as_secs_f32() < REACTION_SECONDS)
                    .then_some(event)
            }))
            .filter(|event| event.player_id == player_id)
            .max_by_key(|event| event.id)
    }
}

pub(crate) struct SocialPlugin;
impl Plugin for SocialPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SocialClient>()
            .add_ui_action::<SocialAction>()
            .add_systems(
                Update,
                social_actions
                    .in_set(InputContextSet::Modal)
                    .after(UiSet::Dispatch)
                    .before(crate::career::CareerUiSet),
            )
            .add_systems(
                Update,
                input
                    .in_set(InputContextSet::Social)
                    .after(MobileControlsSet::Layout)
                    .after(crate::net::ClientNetPipeline::ApplySnapshot),
            )
            .add_systems(
                Update,
                chat_keyboard
                    .in_set(InputContextSet::Modal)
                    .after(crate::career::CareerUiSet)
                    .after(crate::mobile_ui::address_keyboard),
            )
            .add_systems(
                Update,
                cancel_orders
                    .after(InputContextSet::Modal)
                    .before(InputContextSet::Resolve),
            )
            .add_systems(Update, render.after(InputContextSet::Actions))
            .add_systems(Update, clear_on_scope_reset.in_set(SessionReactions));
        configure_social_bubbles(app);
    }
}
fn configure_social_bubbles(app: &mut App) {
    app.add_systems(
        PostUpdate,
        render_bubbles
            .after(crate::net::NetworkGroundingSet)
            .after(bevy::camera::CameraUpdateSystems)
            .before(bevy::ui::UiSystems::Prepare)
            .before(bevy::ui::UiSystems::Layout)
            .before(bevy::transform::TransformSystems::Propagate),
    );
}
/// Chat, reactions and the namespace belong to the previous server once the
/// session announces [`SessionEvent::ServerScopeReset`]. Runs in
/// `SessionReactions`, in the frame of the reset, so the next frame's ingest
/// binds and fills the new server's view on a cleared client.
pub(crate) fn clear_on_scope_reset(
    mut session_events: MessageReader<SessionEvent>,
    mut social: ResMut<SocialClient>,
) {
    let mut scope_reset = false;
    for event in session_events.read() {
        scope_reset |= *event == SessionEvent::ServerScopeReset;
    }
    if scope_reset {
        social.clear();
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
enum SocialAction {
    Chat,
    Wheel,
    Close,
    Send,
    Keyboard,
    FocusComposer,
    Channel,
    MuteAll,
    Mute(u64),
    Block(u64),
    Unblock(String),
    Report(u64),
    Reaction(usize),
}
#[derive(Component)]
struct SocialRoot;
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SocialBubble {
    pub(crate) event_id: u64,
    player_id: u64,
}
#[derive(bevy::ecs::system::SystemParam)]
struct SocialWorld<'w, 's> {
    session: Res<'w, ClientSession>,
    snapshot: Res<'w, GameStateSnapshot>,
    mobile: Res<'w, MobileControls>,
    career: Option<Res<'w, crate::career::CareerClient>>,
    pause: Option<Res<'w, crate::pause_menu::PauseMenuState>>,
    shop: Option<Res<'w, crate::shop::ShopState>>,
    scoreboard: Option<Res<'w, crate::edge_hud::ScoreboardState>>,
    help: Option<Res<'w, crate::help_overlay::HelpOverlayVisible>>,
    server: Option<Res<'w, crate::mobile_ui::ServerEntry>>,
    visuals: Option<Res<'w, ReactionVisuals>>,
    mode: Res<'w, PlayerVisualMode>,
    local: Query<'w, 's, (&'static Transform, &'static CombatStats), With<Player>>,
    camera: Query<'w, 's, (&'static Camera, &'static GlobalTransform), With<MainCamera>>,
    window: Query<'w, 's, (Entity, &'static Window), With<PrimaryWindow>>,
}
impl SocialWorld<'_, '_> {
    fn other_modal(&self) -> bool {
        self.career.as_ref().is_some_and(|v| v.modal_open())
            || self.pause.as_ref().is_some_and(|v| v.open)
            || self.shop.as_ref().is_some_and(|v| v.open)
            || self.scoreboard.as_ref().is_some_and(|v| v.open)
            || self.help.as_ref().is_some_and(|v| v.0)
            || self.server.as_ref().is_some_and(|v| v.open)
    }
}
pub(crate) fn hero_screen(
    camera: &Camera,
    transform: &GlobalTransform,
    mode: PlayerVisualMode,
    position: Vec3,
    height: f32,
) -> Option<Vec2> {
    let position = if mode == PlayerVisualMode::Sprite2d {
        crate::world2d::simulation_xz_to_render_xy(position).extend(crate::world2d::layer::ACTOR)
    } else {
        position + Vec3::Y * height
    };
    camera
        .world_to_viewport(transform, position)
        .ok()
        .filter(|p| p.is_finite())
}
fn input(
    mut social: ResMut<SocialClient>,
    world: SocialWorld,
    time: Res<Time>,
    mut back: crate::ui::BackInput,
    mut touches: MessageReader<TouchInput>,
    ui_hits: Query<
        (
            &ComputedNode,
            &UiGlobalTransform,
            &Node,
            Option<&InheritedVisibility>,
        ),
        With<Button>,
    >,
    mut out: MessageWriter<NetworkCommand>,
    gamepad: Option<Res<crate::gamepad::GamepadControls>>,
) {
    // A controller's D-pad left opens the reaction wheel like T.
    let pad_reactions = gamepad
        .as_ref()
        .is_some_and(|pad| pad.active && pad.reaction_pressed);
    if let Some(visuals) = world.visuals.as_ref() {
        social.wheel_ids.clone_from(&visuals.wheel);
    }
    social.blocked_frame = false;
    social.opened_frame = false;
    social.buttons = None;
    social.expire(Instant::now());
    let Ok((window_id, window)) = world.window.single() else {
        social.close();
        touches.clear();
        return;
    };
    let admitted = chat_allowed(world.session.join_confirmed(), &world.snapshot.state);
    if !admitted || !window.focused || (world.mobile.enabled && !world.mobile.landscape) {
        if social.namespace.is_some() && !world.session.is_connected() {
            social.clear();
        }
        if social.chat_open || social.wheel.center.is_some() {
            social.close();
        } else {
            social.wheel.cancel();
        }
        touches.clear();
        return;
    }
    social.own_online_id = (!world.session.is_offline()).then_some(world.snapshot.your_id);
    social.local_sender = if world.session.is_offline() {
        world
            .snapshot
            .scoreboard
            .as_ref()
            .and_then(|board| {
                board
                    .players
                    .iter()
                    .find(|player| player.player_id == world.snapshot.your_id)
            })
            .map(|player| LocalSender {
                player_id: player.player_id,
                nickname: player.nickname.clone(),
                team: match player.team {
                    shared::map::Team::Green => SocialTeam::Green,
                    shared::map::Team::Blue => SocialTeam::Blue,
                },
            })
    } else {
        None
    };
    if social.local_sender.is_some() {
        social.wheel_ids = reaction_visuals::FREE_IDS.map(str::to_owned);
        social.subscribed = true;
        social.subscription = None;
        social.allowed = reaction_visuals::FREE_IDS.map(str::to_owned).to_vec();
    }
    // Subscription is transport capability negotiation, independent of an open chat draft.
    if !world.session.is_offline() && !social.subscribed && social.namespace.is_some() {
        let now = Instant::now();
        if social.subscription.is_none()
            && let Some(id) = social.request_sequence.checked_add(1)
        {
            social.request_sequence = id;
            social.subscription = Some((id, now));
        }
        if let Some((id, next)) = social.subscription.as_mut()
            && now >= *next
        {
            *next = now + Duration::from_secs(2);
            out.write(NetworkCommand::Social {
                request_id: *id,
                command: SocialCommand::Subscribe,
            });
        }
    }
    if world.other_modal() {
        if social.chat_open || social.wheel.center.is_some() {
            social.close();
        } else {
            social.wheel.cancel();
        }
        touches.clear();
        return;
    }
    let had_modal = social.blocks_gameplay();
    let viewport = Vec2::new(window.width(), window.height());
    let scale = world.mobile.scale();
    if social
        .last_viewport
        .is_some_and(|previous| previous != viewport)
    {
        social.wheel.cancel();
        social.blocked_frame = true;
    }
    social.last_viewport = Some(viewport);
    let hero = world.local.single().ok().filter(|(_, stats)| {
        stats.is_alive() && matches!(world.snapshot.state, GameState::Running)
    });
    let hero_point = hero.and_then(|(position, _)| {
        world.camera.single().ok().and_then(|(camera, transform)| {
            hero_screen(camera, transform, *world.mode, position.translation, 1.1)
        })
    });
    if hero.is_none() {
        social.wheel.cancel();
    }
    if back.just_pressed() && social.blocks_gameplay() {
        social.close();
        back.consume();
    } else if back.keys().just_pressed(KeyCode::Enter)
        && !social.chat_open
        && social.wheel.center.is_none()
    {
        social.open_chat();
    } else if (back.keys().just_pressed(KeyCode::KeyT) || pad_reactions)
        && !social.chat_open
        && hero.is_some()
    {
        social.wheel.cancel();
        social
            .wheel
            .open(hero_point.unwrap_or(viewport * 0.5), viewport, scale);
        social.blocked_frame = true;
    }
    social.buttons = Some(ButtonFrame {
        hero: hero.is_some(),
        hero_point,
        viewport,
        scale,
    });
    if social.wheel.center.is_some() && social.wheel.owner.is_none() {
        for (index, key) in [
            KeyCode::Digit1,
            KeyCode::Digit2,
            KeyCode::Digit3,
            KeyCode::Digit4,
        ]
        .into_iter()
        .enumerate()
        {
            if back.keys().just_pressed(key) {
                social.send_reaction(index, &mut out);
                social.close();
                break;
            }
        }
    }
    if world.mobile.has_active_gesture() {
        social.wheel.pending = None;
    }
    let touch_events: Vec<_> = touches
        .read()
        .filter(|event| event.window == window_id)
        .copied()
        .collect();
    let hud_started = touch_events.iter().any(|event| {
        event.phase == TouchPhase::Started && world.mobile.owns_control_point(event.position)
    });
    if hud_started {
        social.wheel.pending = None;
    }
    for event in &touch_events {
        let blocked = ui_hits.iter().any(|(computed, transform, node, visible)| {
            node.display != Display::None
                && visible.is_none_or(|v| v.get())
                && Rect::from_center_size(
                    transform.translation * computed.inverse_scale_factor(),
                    computed.size() * computed.inverse_scale_factor(),
                )
                .contains(event.position)
        });
        let start = !hud_started
            && world.mobile.enabled
            && !social.chat_open
            && !world.mobile.has_active_gesture()
            && !world.mobile.owns_control_point(event.position)
            && !blocked
            && hero_point.is_some_and(|point| point.distance(event.position) <= 32.0 * scale);
        // Another finger's HUD gesture wins over a pending hold, including its first frame.
        if event.phase == TouchPhase::Started
            && world.mobile.owns_control_point(event.position)
            && social.wheel.center.is_none()
        {
            social.wheel.pending = None;
        }
        let was_open = social.wheel.center.is_some();
        let tap_origin = social
            .wheel
            .released_tap(event.id, event.phase, event.position, scale);
        if let Some(index) = social
            .wheel
            .event(event.id, event.phase, event.position, start, scale)
        {
            social.send_reaction(index, &mut out);
        }
        if let Some(origin) = tap_origin {
            social.wheel.open(origin, viewport, scale);
            social.blocked_frame = true;
        }
        if was_open && social.wheel.center.is_none() {
            social.blocked_frame = true;
        }
    }
    if !social.chat_open && hero.is_some() {
        social.wheel.advance(time.delta_secs(), viewport, scale);
    }
    if !had_modal && social.blocks_gameplay() {
        social.blocked_frame = true;
    }
    if let Some(pending) = social.pending.as_mut() {
        let now = Instant::now();
        if now.duration_since(pending.started) >= Duration::from_secs(5) {
            social.pending = None;
            social.set_status(SocialStatus::Key("social.status.no_confirmation"));
        } else if now >= pending.next {
            pending.next = now + Duration::from_secs(1);
            out.write(NetworkCommand::Social {
                request_id: pending.id,
                command: pending.command.clone(),
            });
        }
    }
}
fn block_file() -> Option<std::path::PathBuf> {
    if cfg!(test) || !crate::account_region::bound() {
        return None;
    }
    Some(crate::platform::settings_directory()?.join("blocked_players.json"))
}

fn save_blocks(social: &mut SocialClient) {
    if !block_file().is_some_and(|p| {
        serde_json::to_vec(&social.blocked_profiles)
            .ok()
            .is_some_and(|bytes| crate::persistence::write_atomically(&p, &bytes).is_ok())
    }) {
        social.set_status(SocialStatus::Key("social.block.unsaved"));
    }
}

fn send_report(
    social: &SocialClient,
    id: u64,
    identity: Option<&crate::career_identity::CareerIdentity>,
) -> Option<std::sync::mpsc::Receiver<bool>> {
    use shared::device_account::{ChatReport, RecoveryAction};
    let (server_epoch, match_id) = social.namespace?;
    let me = social.own_online_id?;
    let event = social
        .events
        .iter()
        .find(|e| e.id == id && e.player_id != me && e.bot_chat.is_none())?;
    let SocialEventKind::Chat { text, .. } = &event.kind else {
        return None;
    };
    let report = ChatReport {
        server_epoch,
        match_id,
        event_id: id,
        player_id: event.player_id,
        sender: event.sender_profile.clone(),
        nickname: event.nickname.clone(),
        text: text.clone(),
    };
    let api = omoba_passport::device_account::DeviceAccountApi::from_env().ok()?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_secs();
    let proof = identity?
        .sign_recovery_request(
            RecoveryAction::ReportChat(Box::new(report)),
            api.origin(),
            now,
        )
        .ok()?;
    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    std::thread::spawn(move || {
        let _ = tx.send(api.recovery(&proof).is_ok());
    });
    Some(rx)
}

/// Applies this frame's social button presses (`UiSet::Dispatch` ran after
/// `input` filled [`SocialClient::buttons`]). Gated frames drop the presses.
fn social_actions(
    mut social: ResMut<SocialClient>,
    mut activated: MessageReader<Activated<SocialAction>>,
    identity: Option<Res<crate::career_identity::CareerIdentity>>,
    mut out: MessageWriter<NetworkCommand>,
) {
    if let Some(result) =
        social
            .reporting
            .as_ref()
            .and_then(|rx| match rx.lock().ok()?.try_recv() {
                Ok(ok) => Some(ok),
                Err(std::sync::mpsc::TryRecvError::Empty) => None,
                Err(_) => Some(false),
            })
    {
        social.reporting = None;
        social.set_status(SocialStatus::Key(if result {
            "social.report.sent"
        } else {
            "social.report.failed"
        }));
    }
    let Some(frame) = social.buttons else {
        activated.clear();
        return;
    };
    for Activated { action, .. } in activated.read() {
        match action {
            SocialAction::Chat => {
                social.open_chat();
            }
            SocialAction::Wheel => {
                if frame.hero {
                    social.wheel.cancel();
                    social.wheel.open(
                        frame.hero_point.unwrap_or(frame.viewport * 0.5),
                        frame.viewport,
                        frame.scale,
                    );
                    social.blocked_frame = true;
                }
            }
            SocialAction::Close => {
                if social.wheel.owner.is_none() {
                    social.close();
                }
            }
            SocialAction::Send => social.send_chat(&mut out),
            SocialAction::Keyboard => {
                social.keyboard_requested = !social.keyboard_requested;
            }
            SocialAction::FocusComposer => social.keyboard_requested = true,
            SocialAction::Channel => {
                social.channel = if social.channel == SocialChannel::Team {
                    SocialChannel::Match
                } else {
                    SocialChannel::Team
                }
            }
            SocialAction::MuteAll => social.mute_all = !social.mute_all,
            SocialAction::Block(id) => {
                if let Some(event) = social
                    .events
                    .iter()
                    .find(|e| {
                        e.id == *id
                            && e.bot_chat.is_none()
                            && social.own_online_id.is_some_and(|me| me != e.player_id)
                    })
                    .cloned()
                {
                    if let Some(profile) = social.sender_profiles.get(&event.player_id).cloned() {
                        if social.blocked_profiles.len() >= 512 {
                            social.set_status(SocialStatus::Key("social.block.limit"));
                            continue;
                        }
                        social.blocked_profiles.insert(profile, event.nickname);
                        save_blocks(&mut social);
                    } else {
                        social.muted.insert(event.player_id);
                        social.set_status(SocialStatus::Key("social.block.match"));
                    }
                }
            }
            SocialAction::Unblock(profile) => {
                social.blocked_profiles.remove(profile);
                save_blocks(&mut social);
            }
            SocialAction::Report(id) if social.reporting.is_none() => {
                if let Some(receiver) = send_report(&social, *id, identity.as_deref()) {
                    social.reporting = Some(std::sync::Mutex::new(receiver));
                    social.set_status(SocialStatus::Key("social.status.sending"));
                } else {
                    social.set_status(SocialStatus::Key("social.report.failed"));
                }
            }
            SocialAction::Report(_) => {}
            SocialAction::Mute(id) => {
                if !social.muted.remove(id) {
                    social.muted.insert(*id);
                }
            }
            SocialAction::Reaction(index) => {
                if social.wheel.owner.is_none() {
                    social.send_reaction(*index, &mut out);
                    social.close();
                }
            }
        }
    }
}
/// Appends `text` to the draft, or the `social.status.*` key of why not.
fn append_chat(draft: &mut String, text: &str) -> Result<(), &'static str> {
    let next = format!("{draft}{text}");
    if next.chars().count() > shared::social::MAX_CHAT_CHARS
        || next.len() > shared::social::MAX_CHAT_BYTES
    {
        return Err("social.status.too_long");
    }
    if text.chars().any(char::is_control) {
        return Err("social.status.control_characters");
    }
    *draft = next;
    Ok(())
}
fn is_chat_submit_text(value: &str) -> bool {
    matches!(value, "\n" | "\r" | "\r\n")
}
fn chat_keyboard(
    mut social: ResMut<SocialClient>,
    mut keys: MessageReader<KeyboardInput>,
    mut ime: MessageReader<Ime>,
    mut window: Query<&mut Window, With<PrimaryWindow>>,
    mut out: MessageWriter<NetworkCommand>,
    keyboard: Res<ButtonInput<KeyCode>>,
    mobile: Option<Res<MobileControls>>,
) {
    let phone = mobile.as_ref().is_some_and(|mobile| mobile.enabled);
    if let Ok(mut window) = window.single_mut() {
        if social.chat_open && (!phone || social.keyboard_requested) {
            if !window.ime_enabled {
                window.ime_enabled = true;
            }
            social.ime_owned = true;
        } else if social.ime_owned {
            if window.ime_enabled {
                window.ime_enabled = false;
            }
            social.ime_owned = false;
        }
    }
    let mut committed = false;
    for event in ime.read() {
        if !social.chat_open || social.opened_frame {
            continue;
        }
        match event {
            Ime::Preedit { value, .. } => social.preedit = value.clone(),
            Ime::Commit { value, .. } => {
                if is_chat_submit_text(value) {
                    social.send_chat(&mut out);
                } else if let Err(error) = append_chat(&mut social.draft, value) {
                    social.set_status(SocialStatus::Key(error));
                }
                social.preedit.clear();
                committed = true;
            }
            _ => {}
        }
    }
    for event in keys.read() {
        if !social.chat_open
            || social.opened_frame
            || !event.state.is_pressed()
            || committed
            || !social.preedit.is_empty()
        {
            continue;
        }
        match &event.logical_key {
            // UIKit's UIKeyInput emits Return as Character("\n"), not Key::Enter.
            Key::Character(value) if is_chat_submit_text(value) => social.send_chat(&mut out),
            Key::Character(value)
                if value.eq_ignore_ascii_case("v")
                    && keyboard.any_pressed([
                        KeyCode::ControlLeft,
                        KeyCode::ControlRight,
                        KeyCode::SuperLeft,
                        KeyCode::SuperRight,
                    ]) =>
            {
                match crate::career::clipboard_text()
                    .and_then(|text| append_chat(&mut social.draft, text.trim()))
                {
                    Ok(()) => {}
                    Err(error) => social.set_status(SocialStatus::Key(error)),
                }
            }
            Key::Enter => social.send_chat(&mut out),
            Key::Backspace => {
                social.draft.pop();
            }
            Key::Escape => social.close(),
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
                    if let Err(error) = append_chat(&mut social.draft, text) {
                        social.set_status(SocialStatus::Key(error));
                    }
                }
            }
        }
    }
}
fn cancel_orders(
    mut commands: Commands,
    social: Res<SocialClient>,
    local: Query<Entity, With<Player>>,
    mut pending: ResMut<PendingCast>,
    mut basic: ResMut<BasicAttackState>,
) {
    if social.blocks_gameplay() {
        for entity in &local {
            commands
                .entity(entity)
                .remove::<(MovementTarget, MovementRoute)>();
        }
        pending.cancel();
        basic.cancel();
    }
}
fn text(
    parent: &mut ChildSpawnerCommands,
    value: impl Into<String>,
    size: f32,
    color: Color,
    name: &str,
) {
    parent.spawn((
        Text::new(value),
        ui::text(size),
        TextColor(color),
        Name::new(name.to_owned()),
    ));
}
fn button(parent: &mut ChildSpawnerCommands, title: &str, action: SocialAction, name: &str) {
    let kind = if matches!(action, SocialAction::Send) {
        ButtonKind::Primary
    } else {
        ButtonKind::Secondary
    };
    let compact = matches!(name, "SocialOpenChat" | "SocialOpenWheel");
    parent
        .spawn((
            Button,
            Node {
                min_height: Val::Px(44.0),
                min_width: Val::Px(44.0),
                width: if compact { Val::Px(44.0) } else { Val::Auto },
                padding: if compact {
                    UiRect::ZERO
                } else {
                    UiRect::axes(Val::Px(12.0), Val::Px(7.0))
                },
                border: UiRect::all(Val::Px(1.0)),
                border_radius: BorderRadius::all(Val::Px(6.0)),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(ui::TILE),
            BorderColor::all(ui::EDGE),
            ButtonStyle::new(kind),
            UiAction(action),
            TestId::new(name.to_owned()),
        ))
        .with_children(|p| {
            if !compact {
                text(
                    p,
                    title,
                    14.,
                    ui::button_label_color(kind, false, ui::ButtonState::Idle),
                    "SocialButtonText",
                );
                return;
            }
            p.spawn((
                Node {
                    width: Val::Px(24.0),
                    height: Val::Px(if name == "SocialOpenChat" { 18.0 } else { 24.0 }),
                    border: UiRect::all(Val::Px(2.0)),
                    border_radius: BorderRadius::all(if name == "SocialOpenChat" {
                        Val::Px(4.0)
                    } else {
                        Val::Percent(50.0)
                    }),
                    column_gap: Val::Px(3.0),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
                BorderColor::all(ui::GOLD),
            ))
            .with_children(|face| {
                for _ in 0..if name == "SocialOpenChat" { 3 } else { 2 } {
                    face.spawn((
                        Node {
                            width: Val::Px(3.0),
                            height: Val::Px(3.0),
                            border_radius: BorderRadius::all(Val::Percent(50.0)),
                            ..default()
                        },
                        BackgroundColor(ui::GOLD),
                    ));
                }
                if name == "SocialOpenWheel" {
                    face.spawn((
                        Node {
                            position_type: PositionType::Absolute,
                            bottom: Val::Px(4.0),
                            width: Val::Px(9.0),
                            height: Val::Px(2.0),
                            ..default()
                        },
                        BackgroundColor(ui::GOLD),
                    ));
                }
            });
        });
}
fn row() -> Node {
    Node {
        column_gap: Val::Px(6.0),
        row_gap: Val::Px(6.0),
        flex_wrap: FlexWrap::Wrap,
        align_items: AlignItems::Center,
        ..default()
    }
}
fn column() -> Node {
    Node {
        flex_direction: FlexDirection::Column,
        row_gap: Val::Px(6.0),
        ..default()
    }
}
fn wheel_render_key(ids: &[String; 4], images: &[Option<ImageNode>; 4]) -> String {
    let resolved: Vec<_> = images
        .iter()
        .map(|image| image.as_ref().map(|image| (image.image.id(), image.rect)))
        .collect();
    format!("{ids:?}{resolved:?}")
}

/// Native UIKit IME overlays the viewport and winit does not expose its frame.
/// Keep all essential composer controls in the first safe-area row, independent
/// of the keyboard's size. Hiding it expands history without closing chat.
#[derive(Clone, Copy, Debug)]
struct PhoneChatLayout {
    left: f32,
    top: f32,
    width: f32,
    height: f32,
}
impl PhoneChatLayout {
    fn new(viewport: Vec2, safe: crate::mobile_controls::MobileSafeInsets, keyboard: bool) -> Self {
        let width = (viewport.x - safe.left - safe.right - 12.0).max(0.0);
        let available = (viewport.y - safe.top - safe.bottom - 12.0).max(0.0);
        Self {
            left: safe.left + 6.0,
            top: safe.top + 6.0,
            width,
            height: if keyboard {
                // Two fixed touch rows plus their gap and panel padding.
                // History is hidden while typing instead of clipped to a sliver.
                110.0_f32.min(available)
            } else {
                available
            },
        }
    }
}
fn composer_preview(draft: &str, preedit: &str, width: f32) -> String {
    let capacity = ((width / 16.0) as usize).max(1);
    let value = format!("{draft}{preedit}");
    if value.is_empty() {
        return tr("social.composer.placeholder").into();
    }
    let skip = value.chars().count().saturating_sub(capacity);
    format!(
        "{}{} |",
        if skip > 0 { "…" } else { "" },
        value.chars().skip(skip).collect::<String>()
    )
}
fn render_phone_chat(
    commands: &mut Commands,
    social: &SocialClient,
    mobile: &MobileControls,
    viewport: Vec2,
    old_scroll: ScrollPosition,
) {
    let layout = PhoneChatLayout::new(viewport, mobile.safe, social.keyboard_requested);
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                right: Val::Px(0.0),
                top: Val::Px(0.0),
                bottom: Val::Px(0.0),
                ..default()
            },
            BackgroundColor(ui::SCRIM),
            ZIndex(150),
            SocialRoot,
            Name::new("SocialChatRoot"),
        ))
        .with_children(|p| {
            p.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(layout.left),
                    top: Val::Px(layout.top),
                    width: Val::Px(layout.width),
                    height: Val::Px(layout.height),
                    padding: UiRect::all(Val::Px(5.0)),
                    border: UiRect::all(Val::Px(1.)),
                    border_radius: BorderRadius::all(Val::Px(9.)),
                    overflow: Overflow::clip(),
                    ..column()
                },
                crate::ui::terrace::window_wash(),
                BorderColor::all(crate::ui::tokens::color::BORDER_HAIRLINE),
                Name::new("SocialChatPanel"),
            ))
            .with_children(|p| {
                // Send and Close never move below history or a wrapping draft.
                p.spawn(Node {
                    width: Val::Percent(100.0),
                    height: Val::Px(48.0),
                    flex_shrink: 0.0,
                    flex_wrap: FlexWrap::NoWrap,
                    ..row()
                })
                .with_children(|p| {
                    p.spawn((
                        Button,
                        Node {
                            height: Val::Px(48.0),
                            min_width: Val::Px(0.0),
                            flex_grow: 1.0,
                            flex_basis: Val::Px(0.0),
                            padding: UiRect::horizontal(Val::Px(10.0)),
                            align_items: AlignItems::Center,
                            overflow: Overflow::clip(),
                            ..default()
                        },
                        BackgroundColor(ui::BACKDROP),
                        UiAction(SocialAction::FocusComposer),
                        TestId::new("SocialPhoneComposer"),
                    ))
                    .with_children(|p| {
                        p.spawn((
                            Text::new(composer_preview(
                                &social.draft,
                                &social.preedit,
                                layout.width - 180.0,
                            )),
                            TextLayout::no_wrap(),
                            ui::text(16.0),
                            TextColor(ui::IVORY),
                            Name::new("SocialChatInput"),
                        ));
                    });
                    button(p, tr("social.send"), SocialAction::Send, "SocialSend");
                    button(p, tr("social.close"), SocialAction::Close, "SocialClose");
                });
                p.spawn(Node {
                    width: Val::Percent(100.0),
                    height: Val::Px(44.0),
                    flex_shrink: 0.0,
                    flex_wrap: FlexWrap::NoWrap,
                    overflow: Overflow::clip(),
                    ..row()
                })
                .with_children(|p| {
                    button(
                        p,
                        channel_label(social.channel),
                        SocialAction::Channel,
                        "SocialChannel",
                    );
                    button(
                        p,
                        tr(if social.keyboard_requested {
                            "social.keyboard.hide"
                        } else {
                            "social.keyboard.show"
                        }),
                        SocialAction::Keyboard,
                        "SocialKeyboard",
                    );
                    button(
                        p,
                        tr(if social.mute_all {
                            "social.mute.unmute_short"
                        } else {
                            "social.mute.all"
                        }),
                        SocialAction::MuteAll,
                        "SocialMuteAll",
                    );
                    p.spawn((
                        Text::new(format!(
                            "{}/160 {}",
                            social.draft.chars().count(),
                            social.status.text()
                        )),
                        TextLayout::no_wrap(),
                        ui::text(12.0),
                        TextColor(ui::MUTED),
                        Node {
                            min_width: Val::Px(0.0),
                            overflow: Overflow::clip(),
                            ..default()
                        },
                        Name::new("SocialSendStatus"),
                    ));
                });
                if !social.keyboard_requested {
                    if social.local_sender.is_some() {
                        text(
                            p,
                            tr("social.mode.offline"),
                            11.0,
                            ui::MUTED,
                            "SocialLocalNotice",
                        );
                    }
                    if let Some(notice) = social.moderation_notice() {
                        text(p, notice, 12.0, ui::GOLD, "SocialModeration");
                    }
                    render_chat_log(p, social, old_scroll);
                }
            });
        });
}

fn render_chat_log(
    p: &mut ChildSpawnerCommands,
    social: &SocialClient,
    old_scroll: ScrollPosition,
) {
    p.spawn((
        Node {
            flex_grow: 1.0,
            flex_basis: Val::Px(0.0),
            min_height: Val::Px(0.0),
            overflow: Overflow::scroll_y(),
            ..column()
        },
        old_scroll,
        crate::ui::ScrollArea::menu(28.0).keyed(0x534F_4349_414C),
        Name::new("SocialChatLog"),
    ))
    .with_children(|p| {
        if social.events.is_empty() {
            text(p, tr("social.empty"), 14.0, ui::MUTED, "SocialEmpty");
        }
        for event in social
            .events
            .iter()
            .filter(|e| social.visible_sender(e.player_id))
        {
            if let SocialEventKind::Chat { channel, .. } = &event.kind
                && let Some(message) = event.chat_text(crate::i18n::active().code())
            {
                let bot_nickname = event
                    .bot_chat
                    .as_ref()
                    .map(|_| trf("career.player.bot", &[("name", &event.nickname)]));
                let nickname = bot_nickname.as_deref().unwrap_or(&event.nickname);
                p.spawn(row()).with_children(|p| {
                    text(
                        p,
                        trf(
                            "social.message",
                            &[
                                ("channel", &channel_label(*channel)),
                                ("nickname", &nickname),
                                ("message", &message),
                            ],
                        ),
                        14.0,
                        ui::IVORY,
                        "SocialChatMessage",
                    );
                });
                if event.bot_chat.is_none()
                    && social.own_online_id.is_some_and(|me| me != event.player_id)
                {
                    p.spawn(row()).with_children(|p| {
                        button(
                            p,
                            tr("social.report"),
                            SocialAction::Report(event.id),
                            "SocialReport",
                        );
                        button(
                            p,
                            tr(if event.sender_profile.is_some() {
                                "social.block"
                            } else {
                                "social.block.round"
                            }),
                            SocialAction::Block(event.id),
                            "SocialBlock",
                        );
                    });
                } else if social.own_online_id != Some(event.player_id) {
                    button(
                        p,
                        tr("social.mute.sender"),
                        SocialAction::Mute(event.player_id),
                        "SocialMuteSender",
                    );
                }
            }
        }
        for (id, nickname) in &social.blocked_profiles {
            button(
                p,
                &trf("social.unblock", &[("name", nickname)]),
                SocialAction::Unblock(id.clone()),
                "SocialUnblock",
            );
        }
        if !social.muted.is_empty() {
            text(p, tr("social.muted.title"), 12.0, ui::MUTED, "SocialMuted");
            for id in &social.muted {
                button(
                    p,
                    &trf("social.muted.unmute", &[("id", id)]),
                    SocialAction::Mute(*id),
                    "SocialUnmuteSender",
                );
            }
        }
    });
}

fn render(
    mut commands: Commands,
    social: Res<SocialClient>,
    world: SocialWorld,
    assets: Option<Res<ReactionVisuals>>,
    images: Res<Assets<Image>>,
    roots: Query<Entity, With<SocialRoot>>,
    mut previous: Local<String>,
    scrolls: Query<(&Name, &ScrollPosition)>,
    locale: Option<Res<Locale>>,
    ui_scale: Option<Res<UiScale>>,
) {
    let Ok((_, window)) = world.window.single() else {
        return;
    };
    let ui_scale_value = ui_scale.as_ref().map_or(1.0, |scale| scale.0);
    let key = format!(
        "{ui_scale_value}{:?}{:?}{:?}{:?}{:?}{}{}{:?}{}{}{}{}{:?}{}{:?}{:?}",
        social.moderation_notice(),
        social.chat_open,
        social.wheel,
        social.events,
        (
            &social.muted,
            &social.blocked_profiles,
            social.own_online_id
        ),
        social.draft,
        social.preedit,
        social.status,
        social.mute_all,
        window.width(),
        window.height(),
        world.session.join_confirmed(),
        world.snapshot.state,
        world.snapshot.match_mode,
        social.allowed,
        world.other_modal()
    );
    let wheel_images: [Option<ImageNode>; 4] = std::array::from_fn(|index| {
        assets
            .as_ref()
            .and_then(|assets| assets.image(&social.wheel_ids[index], &images))
    });
    let key = format!(
        "{key}{}{:?}{}{}{:?}|{}",
        wheel_render_key(&social.wheel_ids, &wheel_images),
        world.mobile.safe,
        world.mobile.enabled,
        social.keyboard_requested,
        social.channel,
        locale.as_ref().map_or(0, |locale| locale.generation()),
    );
    let old_scroll = scrolls
        .iter()
        .find(|(name, _)| name.as_str() == "SocialChatLog")
        .map(|(_, scroll)| scroll.clone())
        .unwrap_or_default();
    if *previous == key {
        return;
    }
    *previous = key;
    for root in &roots {
        commands.entity(root).despawn();
    }
    if !chat_allowed(world.session.join_confirmed(), &world.snapshot.state) || world.other_modal() {
        return;
    }
    let phone = world.mobile.enabled;
    let viewport = Vec2::new(window.width(), window.height());
    let scale = world.mobile.scale();
    if !social.chat_open && social.wheel.center.is_none() {
        // hud.md `icon-buttons`: chat and reactions are the first two round
        // icon buttons of the top-right row (the menu `≡` is the third);
        // their names are tooltips; status feedback stays inside the composer.
        let form = crate::ui::theme::Form::of(phone);
        commands
            .spawn((
                Node {
                    position_type: PositionType::Absolute,
                    column_gap: Val::Px(crate::ui::tokens::space::S8),
                    align_items: AlignItems::Center,
                    ..default()
                },
                crate::hud_layout::HudRegion::SocialEntry,
                ZIndex(85),
                SocialRoot,
                Name::new("SocialEntry"),
            ))
            .with_children(|p| {
                let chat = if phone {
                    crate::ui::widgets::controls::compact_hud_icon_button(
                        p,
                        crate::ui::kit_assets::Icon::NavMessageCircle,
                        SocialAction::Chat,
                        "SocialOpenChat",
                    )
                } else {
                    crate::ui::widgets::controls::sized_icon_button(
                        p,
                        crate::ui::kit_assets::Icon::NavMessageCircle,
                        crate::ui::theme::Form::Desktop,
                        ButtonKind::Secondary,
                        SocialAction::Chat,
                        "SocialOpenChat",
                    )
                };
                p.commands()
                    .entity(chat)
                    .insert(crate::ui::widgets::surfaces::Tooltip {
                        title: None,
                        body: "social.entry.chat",
                    });
                if !phone && matches!(world.snapshot.state, GameState::Running) {
                    let wheel = crate::ui::widgets::controls::sized_icon_button(
                        p,
                        crate::ui::kit_assets::Icon::NavSmile,
                        form,
                        ButtonKind::Secondary,
                        SocialAction::Wheel,
                        "SocialOpenWheel",
                    );
                    p.commands()
                        .entity(wheel)
                        .insert(crate::ui::widgets::surfaces::Tooltip {
                            title: None,
                            body: "social.entry.reactions",
                        });
                }
            });
        // Errors are transient composer feedback. Do not duplicate them in
        // the match HUD, where they can cover enemy portraits and controls.
        return;
    }
    if social.chat_open && phone {
        render_phone_chat(&mut commands, &social, &world.mobile, viewport, old_scroll);
    } else if social.chat_open {
        let width = (viewport.x - 48.0).min(700.0);
        let height = (viewport.y - 48.0).min(560.0);
        commands
            .spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(0.0),
                    right: Val::Px(0.0),
                    top: Val::Px(0.0),
                    bottom: Val::Px(0.0),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    ..default()
                },
                crate::ui::terrace::window_wash(),
                ZIndex(150),
                SocialRoot,
                Name::new("SocialChatRoot"),
            ))
            .with_children(|p| {
                p.spawn((
                    Node {
                        width: Val::Px(width),
                        height: Val::Px(height),
                        padding: UiRect::all(Val::Px(10.0)),
                        ..column()
                    },
                    BackgroundColor(ui::PANEL),
                    Name::new("SocialChatPanel"),
                ))
                .with_children(|p| {
                    p.spawn(row()).with_children(|p| {
                        text(p, tr("social.title"), 22.0, ui::GOLD, "SocialChatTitle");
                        button(
                            p,
                            channel_label(social.channel),
                            SocialAction::Channel,
                            "SocialChannel",
                        );
                        button(
                            p,
                            tr(if social.mute_all {
                                "social.mute.unmute_all"
                            } else {
                                "social.mute.all"
                            }),
                            SocialAction::MuteAll,
                            "SocialMuteAll",
                        );
                        button(p, tr("social.close"), SocialAction::Close, "SocialClose");
                    });
                    text(
                        p,
                        tr(if world.session.is_offline() {
                            "social.mode.offline"
                        } else if world.snapshot.match_mode == "practice" {
                            // The practice rules also power public matches with career XP.
                            "queue.unrated"
                        } else {
                            "social.mode.match"
                        }),
                        12.0,
                        ui::MUTED,
                        "SocialMode",
                    );
                    if let Some(notice) = social.moderation_notice() {
                        text(p, notice, 12.0, ui::GOLD, "SocialModeration");
                    }
                    render_chat_log(p, &social, old_scroll);
                    text(
                        p,
                        format!("{}{} |", social.draft, social.preedit),
                        16.0,
                        ui::IVORY,
                        "SocialChatInput",
                    );
                    p.spawn(row()).with_children(|p| {
                        button(p, tr("social.send"), SocialAction::Send, "SocialSend");
                        text(
                            p,
                            format!(
                                "{}/160  {}",
                                social.draft.chars().count(),
                                social.status.text()
                            ),
                            12.0,
                            ui::MUTED,
                            "SocialSendStatus",
                        );
                    });
                });
            });
    } else if let Some(center) = social.wheel.center {
        // The wheel opens at a viewport point; its nodes are in UI pixels.
        let center = crate::hud_layout::world_to_ui(center, ui_scale.as_deref());
        commands
            .spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(0.0),
                    right: Val::Px(0.0),
                    top: Val::Px(0.0),
                    bottom: Val::Px(0.0),
                    ..default()
                },
                ZIndex(150),
                SocialRoot,
                Name::new("SocialWheelRoot"),
            ))
            .with_children(|p| {
                for index in 0..4 {
                    let id = &social.wheel_ids[index];
                    let point = center + choice_offset(index, scale);
                    p.spawn((
                        Button,
                        Node {
                            position_type: PositionType::Absolute,
                            left: Val::Px(point.x - 29.0 * scale),
                            top: Val::Px(point.y - 29.0 * scale),
                            width: Val::Px(58.0 * scale),
                            height: Val::Px(58.0 * scale),
                            border: UiRect::all(Val::Px(2.0)),
                            ..default()
                        },
                        BackgroundColor(ui::PANEL),
                        BorderColor::all(if social.wheel.selected == Some(index) {
                            ui::GOLD
                        } else {
                            ui::EDGE
                        }),
                        UiAction(SocialAction::Reaction(index)),
                        TestId::new(format!("SocialWheelChoice{index}")),
                    ))
                    .with_children(|p| {
                        if let Some(image) = assets.as_ref().and_then(|a| a.image(id, &images)) {
                            p.spawn((
                                image,
                                Node {
                                    width: Val::Percent(100.0),
                                    height: Val::Percent(100.0),
                                    ..default()
                                },
                                Name::new("SocialReactionImage"),
                            ));
                        } else {
                            text(
                                p,
                                data::reaction(id),
                                12.0,
                                ui::IVORY,
                                "SocialReactionFallback",
                            );
                        }
                    });
                }
                p.spawn(Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(center.x - 29.0),
                    top: Val::Px(center.y - 22.0),
                    ..default()
                })
                .with_children(|p| {
                    button(
                        p,
                        tr("social.cancel"),
                        SocialAction::Close,
                        "SocialWheelCancel",
                    )
                });
            });
    }
}
fn render_bubbles(
    mut commands: Commands,
    social: Res<SocialClient>,
    mode: Res<PlayerVisualMode>,
    camera: Query<(Entity, &Camera), With<MainCamera>>,
    transforms: bevy::transform::helper::TransformHelper,
    assets: Option<Res<ReactionVisuals>>,
    images: Res<Assets<Image>>,
    players: Query<(
        Entity,
        &NetworkPlayerId,
        Option<&NetworkBot>,
        &CombatStats,
        Option<&crate::model_scale::NormalizeModelScale>,
        Option<&crate::net::NetworkSpriteCharacter>,
    )>,
    bubbles: Query<(Entity, &SocialBubble, Option<&Text>)>,
    ui_scale: Option<Res<UiScale>>,
    mobile: Option<Res<MobileControls>>,
    bars: Query<(&crate::combat::CombatBarAnchor, &Transform)>,
) {
    let current: Vec<_> = bubbles
        .iter()
        .map(|(entity, key, text)| (entity, *key, text.map(|text| text.0.as_str())))
        .collect();
    let mut desired = Vec::new();
    let Ok((camera_entity, camera)) = camera.single() else {
        reconcile_bubbles(&mut commands, &current, desired);
        return;
    };
    // These are sampled before UI layout, while propagated globals may still
    // contain last frame's camera or hero poses. Match the target UI pipeline.
    let Ok(camera_transform) = transforms.compute_global_transform(camera_entity) else {
        reconcile_bubbles(&mut commands, &current, desired);
        return;
    };
    let viewport = camera.logical_viewport_size().unwrap_or(Vec2::ZERO);
    for (entity, id, bot, stats, normalization, sprite) in &players {
        if !stats.is_alive() {
            continue;
        }
        let Ok(pose) = transforms.compute_global_transform(entity) else {
            continue;
        };
        let anchor = social_head_anchor(pose.translation(), *mode, normalization, sprite);
        let Ok(point) = camera.world_to_viewport(&camera_transform, anchor) else {
            continue;
        };
        if !point.is_finite() {
            continue;
        }
        if point.x < 32.0
            || point.y < 36.0
            || point.x > viewport.x - 32.0
            || point.y > viewport.y - 32.0
        {
            continue;
        }
        // Logical window pixels → logical UI pixels (F8.1).
        let point = crate::hud_layout::world_to_ui(point, ui_scale.as_deref());
        if bot.is_some_and(|bot| bot.0) {
            desired.push(BubbleDraw {
                node: Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(point.x - 24.0),
                    top: Val::Px(point.y - 16.0),
                    width: Val::Px(48.0),
                    height: Val::Px(16.0),
                    ..default()
                },
                image: None,
                text: None,
                key: SocialBubble {
                    event_id: 0,
                    player_id: id.0,
                },
            });
        }
        if !social.visible_sender(id.0) {
            continue;
        }
        // Use the same projected bar anchor as the vitals plate. Pixel clearance
        // remains stable as the camera zooms or the hero model changes height.
        let vitals = bars
            .iter()
            .find(|(bar, _)| bar.target == entity)
            .and_then(|(_, pose)| {
                camera
                    .world_to_viewport(&camera_transform, pose.translation)
                    .ok()
            })
            .map(|p| crate::hud_layout::world_to_ui(p, ui_scale.as_deref()))
            .unwrap_or(point);
        let plate_height = if mobile.as_ref().is_some_and(|m| m.enabled) {
            36.0
        } else {
            12.0
        };
        let bottom = vitals.y - plate_height - 6.0;
        // One current communication per hero avoids climbing into the HUD.
        // Older chat remains in the transcript for its normal lifetime.
        let Some(event) = social.overhead_event(id.0, Instant::now()) else {
            continue;
        };
        if let SocialEventKind::Reaction { reaction_id } = &event.kind {
            let image = assets.as_ref().and_then(|a| a.image(reaction_id, &images));
            desired.push(BubbleDraw {
                node: social_bubble_node(Vec2::new(vitals.x, bottom), Vec2::splat(56.0)),
                image,
                text: None,
                key: SocialBubble {
                    event_id: event.id,
                    player_id: id.0,
                },
            });
        }
        if let Some(text) = event.chat_text(crate::i18n::active().code()) {
            desired.push(BubbleDraw {
                node: Node {
                    padding: UiRect::all(Val::Px(5.0)),
                    overflow: Overflow::clip(),
                    border_radius: BorderRadius::all(Val::Px(6.0)),
                    ..social_bubble_node(Vec2::new(vitals.x, bottom), Vec2::new(180.0, 42.0))
                },
                image: None,
                text: Some(chat_bubble_preview(&event.nickname, text)),
                key: SocialBubble {
                    event_id: event.id,
                    player_id: id.0,
                },
            });
        }
    }
    reconcile_bubbles(&mut commands, &current, desired);
}

fn social_bubble_node(bottom_center: Vec2, size: Vec2) -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: Val::Px(bottom_center.x - size.x * 0.5),
        top: Val::Px(bottom_center.y - size.y),
        width: Val::Px(size.x),
        height: Val::Px(size.y),
        ..default()
    }
}

fn chat_bubble_preview(nickname: &str, message: &str) -> String {
    // Bound this brief two-line preview; the scrollable log retains full text.
    // Wide characters consume two cells and truncation stays on UTF-8 boundaries.
    fn truncate(value: &str, cells: usize) -> String {
        let mut used = 0;
        let mut output = String::new();
        for character in value.chars() {
            let width = if character.is_ascii() { 1 } else { 2 };
            if used + width > cells.saturating_sub(2) {
                output.push('…');
                return output;
            }
            output.push(character);
            used += width;
        }
        output
    }
    format!("{}: {}", truncate(nickname, 16), truncate(message, 28))
}

fn social_head_anchor(
    position: Vec3,
    mode: PlayerVisualMode,
    normalization: Option<&crate::model_scale::NormalizeModelScale>,
    sprite: Option<&crate::net::NetworkSpriteCharacter>,
) -> Vec3 {
    if mode == PlayerVisualMode::Sprite2d {
        let height = crate::sprite_roster::sprite_character_render_definition(
            sprite.and_then(|sprite| sprite.0.as_deref()),
        )
        .map(|definition| (1.0 - definition.pivot[1]) * definition.world_height)
        .unwrap_or(2.6);
        let xy = crate::world2d::simulation_xz_to_render_xy(position);
        (xy + Vec2::Y * (height + 0.2)).extend(crate::world2d::layer::OVERHEAD)
    } else {
        // head_local_y already includes normalization. Do not rotate the offset
        // with animated limbs or multiply it by the model's root scale again.
        position + Vec3::Y * (normalization.and_then(|n| n.head_local_y).unwrap_or(2.6) + 0.2)
    }
}

struct BubbleDraw {
    key: SocialBubble,
    node: Node,
    image: Option<ImageNode>,
    text: Option<String>,
}

fn reconcile_bubbles(
    commands: &mut Commands,
    current: &[(Entity, SocialBubble, Option<&str>)],
    desired: Vec<BubbleDraw>,
) {
    let mut retained = HashSet::new();
    for draw in desired {
        let existing = current.iter().find(|(_, key, _)| *key == draw.key);
        let entity = if let Some((entity, _, old_text)) = existing {
            if let Some(text) = draw.text.as_ref()
                && Some(text.as_str()) != *old_text
            {
                commands.entity(*entity).insert(Text::new(text.clone()));
            }
            *entity
        } else if let Some(text) = draw.text.clone() {
            commands
                .spawn((
                    Text::new(text),
                    TextLayout {
                        justify: Justify::Center,
                        linebreak: bevy::text::LineBreak::AnyCharacter,
                    },
                    ui::text(12.0),
                    TextColor(ui::IVORY),
                    BackgroundColor(ui::PANEL),
                    FocusPolicy::Pass,
                    ZIndex(80),
                    draw.key,
                    Name::new("SocialChatBubble"),
                ))
                .id()
        } else if let Some(image) = draw.image.clone() {
            commands
                .spawn((
                    image,
                    BackgroundColor(ui::PANEL),
                    FocusPolicy::Pass,
                    ZIndex(80),
                    draw.key,
                    Name::new("SocialReactionBubble"),
                ))
                .id()
        } else if draw.key.event_id != 0 {
            // A server-confirmed reaction must remain visible while its image
            // loads. Never treat a missing texture as an absent network event.
            commands
                .spawn((
                    crate::ui::kit_assets::KitImage::icon(
                        crate::ui::kit_assets::Icon::NavMessageCircle,
                        ui::GOLD,
                    ),
                    FocusPolicy::Pass,
                    ZIndex(80),
                    draw.key,
                    Name::new("SocialReactionBubble"),
                ))
                .id()
        } else {
            commands
                .spawn((
                    Localized::new("social.bot").into_text(),
                    TextLayout::justify(Justify::Center),
                    ui::text(11.0),
                    TextColor(ui::GOLD),
                    FocusPolicy::Pass,
                    // World labels must stay below the opaque HUD cards.
                    ZIndex(-1),
                    draw.key,
                    Name::new("SocialBotLabel"),
                ))
                .id()
        };
        retained.insert(entity);
        commands.entity(entity).insert(draw.node);
        if let Some(image) = draw.image {
            commands
                .entity(entity)
                .remove::<crate::ui::kit_assets::KitImage>()
                .insert(image);
        }
    }
    for (entity, _, _) in current {
        if !retained.contains(entity) {
            commands.entity(*entity).despawn();
        }
    }
}

fn channel_label(channel: SocialChannel) -> &'static str {
    tr(if channel == SocialChannel::Team {
        "social.channel.team"
    } else {
        "social.channel.match"
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn offline_chat_and_reactions_are_ephemeral_without_network_acknowledgements() {
        let mut app = App::new();
        app.insert_resource(SocialClient {
            local_sender: Some(LocalSender {
                player_id: 7,
                nickname: "Practice 7".into(),
                team: SocialTeam::Green,
            }),
            draft: "  Hello 世界  ".into(),
            allowed: reaction_visuals::FREE_IDS.map(str::to_owned).to_vec(),
            ..default()
        })
        .add_message::<NetworkCommand>()
        .add_systems(
            Update,
            |mut social: ResMut<SocialClient>, mut out: MessageWriter<NetworkCommand>| {
                social.send_chat(&mut out);
                social.send_reaction(0, &mut out);
            },
        );
        app.update();
        assert!(
            app.world()
                .resource::<Messages<NetworkCommand>>()
                .is_empty()
        );
        let mut social = app.world_mut().resource_mut::<SocialClient>();
        assert!(social.pending.is_none());
        assert!(social.draft.is_empty());
        assert!(!social.keyboard_requested);
        assert!(social.status.is_empty());
        assert_eq!(social.events.len(), 1);
        assert_eq!(social.reactions.len(), 1);
        assert!(
            matches!(&social.events[0].kind, SocialEventKind::Chat { text, .. } if text == "Hello 世界")
        );
        social.expire(Instant::now() + Duration::from_secs(31));
        assert!(social.events.is_empty());
        assert!(social.reactions.is_empty());
    }

    #[test]
    fn successful_chat_releases_composer_but_failed_delivery_keeps_draft() {
        let mut social = SocialClient::default();
        social.bind(7, 2);
        social.open_chat();
        social.draft = "hello".into();
        let now = Instant::now();
        social.pending = Some(PendingSend {
            id: 1,
            command: SocialCommand::Chat {
                channel: SocialChannel::Team,
                text: "hello".into(),
            },
            started: now,
            next: now,
        });
        social.request_failed(1, SocialStatus::Key("social.status.no_confirmation"));
        assert!(social.chat_open);
        assert_eq!(social.draft, "hello");
        social.pending = Some(PendingSend {
            id: 2,
            command: SocialCommand::Chat {
                channel: SocialChannel::Team,
                text: "hello".into(),
            },
            started: now,
            next: now,
        });
        social.apply_view(
            7,
            2,
            1,
            SocialView {
                request_id: Some(2),
                ..default()
            },
        );
        assert!(!social.chat_open && !social.keyboard_requested);
        assert!(
            social.blocked_frame,
            "submission consumes its own input frame"
        );
        social.blocked_frame = false;
        assert!(
            !social.blocks_gameplay(),
            "the next frame accepts movement again"
        );
    }

    /// LR-15: with chat off on the server or a mute, the panel says why and
    /// offers no keyboard; a refused message reads in the player's language.
    #[test]
    fn switched_off_or_muted_chat_says_why_instead_of_typing() {
        use shared::moderation::{Sanction, SanctionKind, code};
        let mut social = SocialClient::default();
        social.bind(7, 2);
        social.apply_view(
            7,
            2,
            1,
            SocialView {
                chat_disabled: true,
                ..default()
            },
        );
        social.open_chat();
        assert!(!social.keyboard_requested);
        assert_eq!(
            social.moderation_notice().as_deref(),
            Some(tr("moderation.chat_disabled"))
        );
        let mute = Sanction {
            kind: SanctionKind::ChatMute,
            until: Some(1_893_456_000), // 2030-01-01 00:00 UTC
        };
        let now = Instant::now();
        social.pending = Some(PendingSend {
            id: 3,
            command: SocialCommand::Chat {
                channel: SocialChannel::Team,
                text: "hello".into(),
            },
            started: now,
            next: now,
        });
        social.apply_view(
            7,
            2,
            2,
            SocialView {
                request_id: Some(3),
                error: Some(shared::moderation::CHAT_MUTED_TEXT.into()),
                error_code: Some(code::CHAT_MUTED.into()),
                mute: Some(mute),
                ..default()
            },
        );
        let status = social.status.text().to_owned();
        assert!(status.contains("2030-01-01 00:00"), "{status}");
        assert_eq!(social.moderation_notice(), Some(status));
        // Lifted: the next view clears the notice and chat opens with keys.
        social.apply_view(7, 2, 3, SocialView::default());
        assert_eq!(social.moderation_notice(), None);
        social.close();
        social.open_chat();
        assert!(social.keyboard_requested);
    }

    #[test]
    fn unchanged_chat_keyboard_does_not_dirty_the_native_window_every_frame() {
        let mut app = App::new();
        app.insert_resource(SocialClient {
            chat_open: true,
            ..default()
        })
        .init_resource::<ButtonInput<KeyCode>>()
        .add_message::<KeyboardInput>()
        .add_message::<Ime>()
        .add_message::<NetworkCommand>()
        .add_systems(Update, chat_keyboard);
        let entity = app
            .world_mut()
            .spawn((Window::default(), PrimaryWindow))
            .id();
        app.update();
        app.world_mut().clear_trackers();
        app.update();
        assert!(app.world().get::<Window>(entity).unwrap().ime_enabled);
        assert!(
            !app.world()
                .entity(entity)
                .get_ref::<Window>()
                .unwrap()
                .is_changed()
        );
    }

    #[test]
    fn server_delivery_clears_status_and_errors_and_received_lines_expire() {
        let mut social = SocialClient::default();
        social.bind(7, 2);
        let now = Instant::now();
        social.pending = Some(PendingSend {
            id: 1,
            command: SocialCommand::Chat {
                channel: SocialChannel::Team,
                text: "hello".into(),
            },
            started: now,
            next: now,
        });
        social.draft = "hello".into();
        social.apply_view(
            7,
            2,
            1,
            SocialView {
                request_id: Some(1),
                ..default()
            },
        );
        assert!(social.status.is_empty());
        assert!(social.pending.is_none());
        assert!(!social.keyboard_requested);
        social.set_status(SocialStatus::Key("social.status.no_confirmation"));
        social.receive_event(
            SocialEvent {
                id: 2,
                player_id: 8,
                nickname: "Teammate".into(),
                team: SocialTeam::Green,
                age_ms: shared::social::SOCIAL_EVENT_TTL_MS - 1000,
                kind: SocialEventKind::Chat {
                    channel: SocialChannel::Team,
                    text: "confirmed".into(),
                },
                sender_profile: None,
                bot_chat: None,
            },
            now,
        );
        social.expire(now + Duration::from_secs(5));
        assert!(social.status.is_empty());
        assert!(social.events.is_empty());
        assert!(
            social.local_sender.is_none(),
            "online sends keep authoritative delivery"
        );
    }

    #[test]
    fn social_errors_render_only_inside_chat_never_over_the_gameplay_hud() {
        for phone in [false, true] {
            let mut app = App::new();
            let mut mobile = MobileControls::default();
            mobile.enabled = phone;
            app.init_resource::<SocialClient>()
                .init_resource::<Assets<Image>>()
                .insert_resource(ClientSession::admitted_for_test())
                .insert_resource(GameStateSnapshot {
                    state: GameState::Running,
                    ..default()
                })
                .insert_resource(mobile)
                .insert_resource(PlayerVisualMode::Models3d)
                .add_systems(Update, render);
            app.world_mut().spawn((Window::default(), PrimaryWindow));
            app.world_mut()
                .resource_mut::<SocialClient>()
                .set_status(SocialStatus::Key("social.status.no_confirmation"));
            app.update();
            assert!(
                !app.world_mut()
                    .query::<&Name>()
                    .iter(app.world())
                    .any(|name| name.as_str() == "SocialStatus")
            );
            app.world_mut().resource_mut::<SocialClient>().open_chat();
            app.update();
            assert!(
                app.world_mut()
                    .query::<(&Name, &Text)>()
                    .iter(app.world())
                    .any(|(name, text)| name.as_str() == "SocialSendStatus"
                        && text.0.contains(tr("social.status.no_confirmation")))
            );
        }
    }

    #[test]
    fn reaction_and_chat_bubbles_clear_the_entire_mobile_vitals_plate() {
        let bar_y = 200.0;
        let bottom = bar_y - 36.0 - 6.0;
        for size in [Vec2::splat(56.0), Vec2::new(180.0, 42.0)] {
            let node = social_bubble_node(Vec2::new(300.0, bottom), size);
            let Val::Px(top) = node.top else {
                panic!("pixel anchor");
            };
            assert_eq!(top + size.y, 158.0);
            assert!(top + size.y < bar_y - 36.0);
        }
    }

    #[test]
    fn avatar_tap_opens_reaction_picker_but_drag_and_cancel_do_not() {
        let mut wheel = Wheel::default();
        wheel.event(1, TouchPhase::Started, Vec2::new(200.0, 180.0), true, 1.0);
        assert_eq!(
            wheel.released_tap(1, TouchPhase::Ended, Vec2::new(204.0, 182.0), 1.0),
            Some(Vec2::new(200.0, 180.0))
        );
        assert_eq!(
            wheel.released_tap(1, TouchPhase::Canceled, Vec2::new(200.0, 180.0), 1.0),
            None
        );
        wheel.event(1, TouchPhase::Moved, Vec2::new(245.0, 180.0), true, 1.0);
        assert_eq!(
            wheel.released_tap(1, TouchPhase::Ended, Vec2::new(200.0, 180.0), 1.0),
            None
        );
    }

    /// The shared crate's fixed chat/request messages (also sent by the
    /// server) are shown through their keys; unknown server prose as sent.
    #[test]
    fn shared_social_messages_are_shown_by_key_and_server_prose_as_sent() {
        let errors = [
            normalize_chat_text("line\nbreak").unwrap_err(),
            normalize_chat_text("   ").unwrap_err(),
            shared::social::validate_request(&shared::social::SocialRequest {
                request_id: 0,
                server_epoch: 0,
                match_id: 0,
                session_id: String::new(),
                command: SocialCommand::Subscribe,
            })
            .unwrap_err(),
        ];
        for error in errors {
            let status = SocialStatus::from_text(error);
            assert!(matches!(status, SocialStatus::Key(_)), "{error}");
            assert_eq!(status.text(), error, "English is unchanged");
        }
        for (message, key) in SHARED_MESSAGES {
            assert_eq!(crate::i18n::tr(key), message);
        }
        let server = SocialStatus::from_text("Slow down.");
        assert_eq!(server, SocialStatus::Text("Slow down.".into()));
        assert_eq!(server.text(), "Slow down.");
        assert!(SocialStatus::None.is_empty() && !server.is_empty());
    }

    /// A status shown in the chat follows a language change.
    #[test]
    fn chat_status_follows_the_language() {
        if crate::i18n::testing::isolated("social::tests::chat_status_follows_the_language") {
            return;
        }
        use crate::i18n::{I18nPlugin, Locale, LocaleId};
        let mut app = App::new();
        app.add_plugins(I18nPlugin::default());
        let status = SocialStatus::Key("social.status.delivered");
        assert_eq!(status.text(), "Delivered");
        assert_eq!(composer_preview("", "", 200.0), "Message your team…");
        app.world_mut()
            .resource_mut::<Locale>()
            .set(LocaleId::parse("zh-Hans").unwrap());
        assert_eq!(status.text(), "已送达");
        assert_eq!(channel_label(SocialChannel::Team), "队伍");
        assert_eq!(composer_preview("", "", 200.0), "给队友发消息…");
    }
    #[test]
    fn chat_log_scrolls_by_desktop_wheel_or_phone_touch() {
        use crate::platform::UiProfile;
        use crate::ui::scroll::harness;
        for (profile, expected) in [(UiProfile::Desktop, 28.0), (UiProfile::Mobile, 60.0)] {
            let mut app = App::new();
            let window = harness::install(&mut app, profile);
            app.add_systems(Startup, |mut commands: Commands| {
                commands.spawn(Node::default()).with_children(|p| {
                    render_chat_log(p, &SocialClient::default(), ScrollPosition::default())
                });
            });
            app.update();
            let log = app
                .world_mut()
                .query::<(Entity, &Name)>()
                .iter(app.world())
                .find(|(_, name)| name.as_str() == "SocialChatLog")
                .unwrap()
                .0;
            let center = Vec2::new(400.0, 300.0);
            harness::measure(&mut app, log, center);
            harness::wheel_lines(&mut app, window, -1.0);
            harness::drag(&mut app, window, 1, center, 60.0);
            assert_eq!(harness::offset(&app, log), expected, "{profile:?}");
        }
    }
    #[test]
    fn phone_composer_stays_in_top_safe_row_and_history_expands_when_keyboard_hides() {
        let safe = crate::mobile_controls::MobileSafeInsets {
            left: 44.0,
            right: 44.0,
            top: 8.0,
            bottom: 21.0,
        };
        for viewport in [
            Vec2::new(568.0, 320.0),
            Vec2::new(844.0, 390.0),
            Vec2::new(932.0, 430.0),
        ] {
            let typing = PhoneChatLayout::new(viewport, safe, true);
            let reading = PhoneChatLayout::new(viewport, safe, false);
            assert!(typing.left >= safe.left);
            assert!(typing.left + typing.width <= viewport.x - safe.right);
            // Input, Send and Close are in the first 48px row + 6px padding.
            // Even an overlay covering the lower 75% leaves this row accessible.
            assert!(typing.top + 6.0 + 48.0 <= viewport.y * 0.25);
            assert!(typing.top + typing.height <= viewport.y - safe.bottom);
            assert!(reading.height > typing.height);
            assert_eq!(typing.top, reading.top);
            assert_eq!(typing.width, reading.width);
        }
        let preview = composer_preview("Привет 小明, this is a long draft", "中文", 128.0);
        assert!(preview.starts_with('…'));
        assert!(preview.ends_with("中文 |"));
    }

    #[test]
    fn phone_sent_chat_has_unclipped_history_and_touch_scrolls_real_layout() {
        use bevy::camera::{ComputedCameraValues, RenderTargetInfo};
        use bevy::ecs::system::RunSystemOnce;
        for (size, dpi) in [
            (Vec2::new(568.0, 320.0), 1.0),
            (Vec2::new(852.0, 393.0), 2.0),
        ] {
            let mut app = App::new();
            app.add_plugins((
                MinimalPlugins,
                bevy::asset::AssetPlugin::default(),
                bevy::image::ImagePlugin::default(),
                bevy::text::TextPlugin,
                bevy::transform::TransformPlugin,
                bevy::input::InputPlugin,
                bevy::ui::UiPlugin,
                bevy::camera::visibility::VisibilityPlugin,
                bevy::picking::PickingPlugin,
                bevy::picking::InteractionPlugin,
            ));
            let mut mobile = MobileControls::default();
            mobile.enabled = true;
            mobile.focused = true;
            mobile.landscape = true;
            mobile.viewport = size;
            mobile.safe = crate::mobile_controls::MobileSafeInsets {
                left: 32.0,
                right: 32.0,
                top: 12.0,
                bottom: 20.0,
            };
            app.init_resource::<Assets<bevy::mesh::Mesh>>()
                .init_resource::<Assets<bevy::mesh::skinning::SkinnedMeshInverseBindposes>>()
                .init_resource::<Assets<TextureAtlasLayout>>()
                .insert_resource(ClientSession::admitted_for_test())
                .insert_resource(GameStateSnapshot {
                    state: GameState::Running,
                    ..default()
                })
                .insert_resource(mobile)
                .insert_resource(PlayerVisualMode::Models3d)
                .insert_resource(SocialClient {
                    chat_open: true,
                    keyboard_requested: true,
                    draft: "Hello team".into(),
                    local_sender: Some(LocalSender {
                        player_id: 7,
                        nickname: "Practice 7".into(),
                        team: SocialTeam::Green,
                    }),
                    ..default()
                })
                .add_message::<NetworkCommand>()
                .add_systems(Update, (crate::ui::scroll::scroll_areas, render).chain());
            let mut window = Window::default();
            window.resolution.set_scale_factor_override(Some(dpi));
            window.resolution.set(size.x, size.y);
            let window = app.world_mut().spawn((window, PrimaryWindow)).id();
            app.world_mut().spawn((
                Camera2d,
                Camera {
                    computed: ComputedCameraValues {
                        target_info: Some(RenderTargetInfo {
                            physical_size: (size * dpi).as_uvec2(),
                            scale_factor: dpi,
                        }),
                        ..default()
                    },
                    ..default()
                },
            ));
            app.finish();
            app.cleanup();
            for _ in 0..5 {
                app.update();
            }
            assert!(
                !app.world_mut()
                    .query::<&Name>()
                    .iter(app.world())
                    .any(|name| name.as_str() == "SocialChatLog")
            );
            app.world_mut()
                .run_system_once(
                    |mut social: ResMut<SocialClient>, mut out: MessageWriter<NetworkCommand>| {
                        social.send_chat(&mut out);
                        assert!(!social.chat_open, "successful send closes the composer");
                        social.open_chat();
                        social.keyboard_requested = false;
                    },
                )
                .unwrap();
            for _ in 0..4 {
                app.update();
            }
            let named = |app: &mut App, name: &str| {
                app.world_mut()
                    .query::<(Entity, crate::ui::test_id::NodeKey)>()
                    .iter(app.world())
                    .find(|(_, key)| key.as_str() == name)
                    .unwrap()
                    .0
            };
            let rect = |app: &App, entity: Entity, clipped: bool| {
                crate::ui::gesture::logical_ui_rect(
                    app.world().get::<ComputedNode>(entity).unwrap(),
                    app.world().get::<UiGlobalTransform>(entity).unwrap(),
                    if clipped {
                        app.world().get::<bevy::ui::CalculatedClip>(entity)
                    } else {
                        None
                    },
                    dpi,
                )
            };
            let log = named(&mut app, "SocialChatLog");
            let message = named(&mut app, "SocialChatMessage");
            let log_rect = rect(&app, log, true);
            let message_rect = rect(&app, message, false);
            assert!(log_rect.height() >= 72.0, "{size:?}: {log_rect:?}");
            assert!(message_rect.height() >= 14.0);
            assert_eq!(
                message_rect,
                rect(&app, message, true),
                "sent message must not be clipped"
            );
            assert!(log_rect.contains(message_rect.min) && log_rect.contains(message_rect.max));
            for control in [
                "SocialSend",
                "SocialClose",
                "SocialChannel",
                "SocialKeyboard",
            ] {
                let entity = named(&mut app, control);
                assert!(rect(&app, entity, true).height() >= 44.0, "{control}");
            }
            // Overflow with real measured message rows, then drag the phone log.
            for id in 2..14 {
                app.world_mut()
                    .resource_mut::<SocialClient>()
                    .receive_event(
                        event(
                            id,
                            SocialEventKind::Chat {
                                channel: SocialChannel::Team,
                                text: format!("Message {id}"),
                            },
                        ),
                        Instant::now(),
                    );
            }
            for _ in 0..3 {
                app.update();
            }
            let log = named(&mut app, "SocialChatLog");
            let log_rect = rect(&app, log, true);
            crate::ui::scroll::harness::drag(&mut app, window, 7, log_rect.center(), 60.0);
            assert!(app.world().get::<ScrollPosition>(log).unwrap().y > 40.0);
        }
    }

    #[test]
    fn chat_bubble_preview_includes_nickname_and_bounds_wide_text() {
        assert_eq!(chat_bubble_preview("小明", "hello"), "小明: hello");
        let preview = chat_bubble_preview("很长的昵称名字测试", "世界你好".repeat(40).as_str());
        assert!(preview.contains(": ") && preview.ends_with('…'));
        assert!(
            preview
                .chars()
                .map(|c| if c.is_ascii() { 1 } else { 2 })
                .sum::<usize>()
                <= 46
        );
    }

    #[test]
    fn newest_chat_or_reaction_is_the_only_overhead_event_per_player() {
        let mut social = SocialClient::default();
        let now = Instant::now();
        social.receive_event(
            event(
                1,
                SocialEventKind::Chat {
                    channel: SocialChannel::Team,
                    text: "hello".into(),
                },
            ),
            now,
        );
        assert_eq!(social.overhead_event(7, now).unwrap().id, 1);
        social.receive_event(
            event(
                2,
                SocialEventKind::Reaction {
                    reaction_id: "heart".into(),
                },
            ),
            now,
        );
        assert_eq!(social.overhead_event(7, now).unwrap().id, 2);
        assert_eq!(social.events.len(), 1, "reaction preserves chat transcript");
        social.receive_event(
            event(
                3,
                SocialEventKind::Chat {
                    channel: SocialChannel::Team,
                    text: "newer".into(),
                },
            ),
            now,
        );
        assert_eq!(social.overhead_event(7, now).unwrap().id, 3);
        assert!(social.overhead_event(8, now).is_none());
        assert!(
            social
                .overhead_event(7, now + Duration::from_secs(6))
                .is_none()
        );
        assert_eq!(
            social.events.len(),
            2,
            "overhead lifetime does not delete transcript"
        );
    }
    #[test]
    fn phone_keyboard_can_hide_without_losing_draft_or_releasing_gameplay() {
        let mut app = App::new();
        let mut mobile = MobileControls::default();
        mobile.enabled = true;
        app.insert_resource(mobile)
            .insert_resource(SocialClient {
                chat_open: true,
                draft: "Keep me".into(),
                ..default()
            })
            .init_resource::<ButtonInput<KeyCode>>()
            .add_message::<KeyboardInput>()
            .add_message::<Ime>()
            .add_message::<NetworkCommand>()
            .add_systems(Update, chat_keyboard);
        let window = app
            .world_mut()
            .spawn((Window::default(), PrimaryWindow))
            .id();
        app.update();
        assert!(app.world().get::<Window>(window).unwrap().ime_enabled);
        app.world_mut()
            .resource_mut::<SocialClient>()
            .keyboard_requested = false;
        app.update();
        assert!(!app.world().get::<Window>(window).unwrap().ime_enabled);
        assert!(app.world().resource::<SocialClient>().blocks_gameplay());
        assert_eq!(app.world().resource::<SocialClient>().draft, "Keep me");
        app.world_mut()
            .resource_mut::<SocialClient>()
            .keyboard_requested = true;
        app.update();
        assert!(app.world().get::<Window>(window).unwrap().ime_enabled);
        app.world_mut().resource_mut::<SocialClient>().close();
        app.update();
        assert!(!app.world().get::<Window>(window).unwrap().ime_enabled);
        assert!(app.world().resource::<SocialClient>().blocks_gameplay());
        app.world_mut().resource_mut::<SocialClient>().open_chat();
        assert!(app.world().resource::<SocialClient>().keyboard_requested);
        assert_eq!(app.world().resource::<SocialClient>().draft, "Keep me");
    }
    #[test]
    fn ios_character_return_submits_once_and_does_not_insert_control_text() {
        use bevy::input::ButtonState;
        for ime_commit in [false, true] {
            let mut app = App::new();
            app.insert_resource(SocialClient {
                chat_open: true,
                draft: "Hello team".into(),
                ..default()
            })
            .init_resource::<ButtonInput<KeyCode>>()
            .add_message::<KeyboardInput>()
            .add_message::<Ime>()
            .add_message::<NetworkCommand>()
            .add_systems(Update, chat_keyboard);
            let window = app
                .world_mut()
                .spawn((Window::default(), PrimaryWindow))
                .id();
            if ime_commit {
                app.world_mut().write_message(Ime::Commit {
                    window,
                    value: "\n".into(),
                });
            }
            for state in [ButtonState::Pressed, ButtonState::Released] {
                app.world_mut().write_message(KeyboardInput {
                    window,
                    key_code: KeyCode::Enter,
                    logical_key: Key::Character("\n".into()),
                    text: Some("\n".into()),
                    state,
                    repeat: false,
                });
            }
            app.update();
            let social = app.world().resource::<SocialClient>();
            assert_eq!(social.request_sequence, 1);
            assert_eq!(social.draft, "Hello team");
            assert!(
                matches!(&social.pending.as_ref().unwrap().command, SocialCommand::Chat { text, .. } if text == "Hello team")
            );
            assert_eq!(app.world().resource::<Messages<NetworkCommand>>().len(), 1);
        }
    }
    #[test]
    fn bot_labels_track_current_camera_and_grounded_head_without_yaw_jitter() {
        use bevy::camera::{ComputedCameraValues, RenderTargetInfo};
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::transform::TransformPlugin))
            .init_resource::<SocialClient>()
            .init_resource::<Assets<Image>>()
            .insert_resource(PlayerVisualMode::Models3d);
        configure_social_bubbles(&mut app);
        let mut normalization = crate::model_scale::NormalizeModelScale::for_player_model();
        normalization.head_local_y = Some(1.8);
        let bot = app
            .world_mut()
            .spawn((
                NetworkPlayerId(7),
                NetworkBot(true),
                CombatStats::default(),
                normalization,
                Transform::from_xyz(0.1, 0.0, 0.0).with_scale(Vec3::splat(3.0)),
            ))
            .id();
        let camera = app
            .world_mut()
            .spawn((
                MainCamera,
                Transform::IDENTITY,
                Camera {
                    computed: ComputedCameraValues {
                        clip_from_view: Mat4::from_scale(Vec3::new(1.0, 0.1, 0.01)),
                        target_info: Some(RenderTargetInfo {
                            physical_size: UVec2::new(800, 400),
                            scale_factor: 1.0,
                        }),
                        ..default()
                    },
                    ..default()
                },
            ))
            .id();
        app.update();
        let label = app
            .world_mut()
            .query_filtered::<Entity, With<SocialBubble>>()
            .single(app.world())
            .unwrap();
        app.add_systems(
            PostUpdate,
            (move |mut poses: Query<&mut Transform>| {
                poses.get_mut(bot).unwrap().translation.x = 0.4;
                poses.get_mut(camera).unwrap().translation.x = 0.15;
            })
            .in_set(crate::net::NetworkGroundingSet),
        );
        app.add_systems(
            PostUpdate,
            (move |nodes: Query<&Node>| {
                let node = nodes.get(label).unwrap();
                // Both root poses changed after Update. Old globals would miss x=500.
                assert_eq!(node.left, Val::Px(500.0 - 24.0));
                // Head offset is already normalized, independent of root scale=3.
                assert_eq!(node.top, Val::Px(144.0));
            })
            .in_set(bevy::ui::UiSystems::Layout),
        );
        for frame in 0..12 {
            app.world_mut().get_mut::<Transform>(bot).unwrap().rotation =
                Quat::from_rotation_y(frame as f32);
            app.update();
            assert!(app.world().get::<SocialBubble>(label).is_some());
        }
    }
    #[test]
    fn bubble_nodes_survive_motion_and_only_expire_or_replace_with_authoritative_event() {
        let mut world = World::new();
        let reaction = SocialBubble {
            player_id: 7,
            event_id: 41,
        };
        let bot = SocialBubble {
            player_id: 8,
            event_id: 0,
        };
        let draw = |key: SocialBubble, x: f32| BubbleDraw {
            key,
            node: Node {
                left: Val::Px(x),
                ..default()
            },
            image: (key.event_id != 0).then(ImageNode::default),
            text: None,
        };
        let apply = |world: &mut World, desired| {
            let current: Vec<_> = world
                .query::<(Entity, &SocialBubble)>()
                .iter(world)
                .map(|(entity, key)| (entity, *key, None))
                .collect();
            reconcile_bubbles(&mut world.commands(), &current, desired);
            world.flush();
        };
        apply(&mut world, vec![draw(reaction, 10.0), draw(bot, 20.0)]);
        let first: Vec<_> = world
            .query::<(Entity, &SocialBubble)>()
            .iter(&world)
            .map(|(entity, key)| (entity, *key))
            .collect();
        let reaction_entity = first.iter().find(|(_, key)| *key == reaction).unwrap().0;
        let bot_entity = first.iter().find(|(_, key)| *key == bot).unwrap().0;
        apply(&mut world, vec![draw(reaction, 30.0), draw(bot, 40.0)]);
        assert_eq!(
            world.get::<Node>(reaction_entity).unwrap().left,
            Val::Px(30.0)
        );
        assert_eq!(world.get::<Node>(bot_entity).unwrap().left, Val::Px(40.0));
        let replacement = SocialBubble {
            event_id: 42,
            ..reaction
        };
        apply(&mut world, vec![draw(replacement, 50.0), draw(bot, 60.0)]);
        assert!(world.get::<SocialBubble>(reaction_entity).is_none());
        assert_eq!(world.get::<SocialBubble>(bot_entity), Some(&bot));
        assert_eq!(world.query::<&SocialBubble>().iter(&world).count(), 2);
        apply(&mut world, Vec::new());
        assert_eq!(world.query::<&SocialBubble>().iter(&world).count(), 0);
    }
    #[test]
    fn wheel_cache_tracks_order_and_every_late_image_handle_and_crop() {
        let ids = reaction_visuals::FREE_IDS.map(str::to_owned);
        let mut images: [Option<ImageNode>; 4] = std::array::from_fn(|_| None);
        let before = wheel_render_key(&ids, &images);
        let mut swapped = ids.clone();
        swapped.swap(0, 1);
        assert_ne!(before, wheel_render_key(&swapped, &images));
        let mut assets = Assets::<Image>::default();
        let first = assets.add(Image::default());
        let second = assets.add(Image::default());
        images[2] = Some(ImageNode::new(first));
        let ready = wheel_render_key(&ids, &images);
        assert_ne!(before, ready);
        images[2].as_mut().unwrap().image = second;
        let changed = wheel_render_key(&ids, &images);
        assert_ne!(ready, changed);
        images[2].as_mut().unwrap().rect = Some(Rect::from_corners(Vec2::ZERO, Vec2::splat(627.0)));
        assert_ne!(changed, wheel_render_key(&ids, &images));
    }
    #[test]
    fn chat_is_available_after_match_but_not_before_admission() {
        let victory = GameState::Victory {
            winner: shared::map::Team::Green,
        };
        assert!(chat_allowed(true, &GameState::Running));
        assert!(chat_allowed(true, &victory));
        assert!(!chat_allowed(false, &victory));
        assert!(!chat_allowed(true, &GameState::Lobby));
    }
    fn event(id: u64, kind: SocialEventKind) -> SocialEvent {
        SocialEvent {
            id,
            player_id: 7,
            nickname: "小明".into(),
            team: shared::social::SocialTeam::Green,
            age_ms: 0,
            kind,
            sender_profile: None,
            bot_chat: None,
        }
    }
    fn view(events: Vec<SocialEvent>) -> SocialView {
        SocialView {
            events,
            allowed_reactions: reaction_visuals::FREE_IDS.map(str::to_owned).to_vec(),
            ..default()
        }
    }
    #[test]
    fn touch_hold_releases_only_exact_choice_once_and_other_touch_cannot_send() {
        let mut wheel = Wheel::default();
        let p = Vec2::new(420.0, 190.0);
        let size = Vec2::new(844.0, 390.0);
        let press = TouchInput {
            window: Entity::PLACEHOLDER,
            id: 5,
            phase: TouchPhase::Started,
            position: p,
            force: None,
        };
        wheel.event(press.id, press.phase, press.position, true, 1.0);
        wheel.advance(0.44, size, 1.0);
        assert!(wheel.center.is_none());
        wheel.advance(0.02, size, 1.0);
        let center = wheel.center.unwrap();
        let choice = center + choice_offset(2, 1.0);
        assert_eq!(wheel.event(9, TouchPhase::Ended, choice, true, 1.0), None);
        assert!(wheel.center.is_some());
        assert_eq!(wheel.event(5, TouchPhase::Moved, choice, false, 1.0), None);
        assert_eq!(wheel.selected, Some(2));
        assert_eq!(
            wheel.event(5, TouchPhase::Ended, choice, false, 1.0),
            Some(2)
        );
        assert_eq!(wheel.event(5, TouchPhase::Ended, choice, false, 1.0), None);
        assert!(wheel.center.is_none());
    }
    #[test]
    fn movement_cancel_invalid_release_and_os_cancel_never_select() {
        let size = Vec2::new(844.0, 390.0);
        let p = size * 0.5;
        let mut wheel = Wheel::default();
        wheel.event(1, TouchPhase::Started, p, false, 1.0);
        wheel.advance(1.0, size, 1.0);
        assert!(wheel.center.is_none());
        wheel.event(1, TouchPhase::Started, p, true, 1.0);
        wheel.event(1, TouchPhase::Moved, p + Vec2::X * 13.0, false, 1.0);
        wheel.advance(1.0, size, 1.0);
        assert!(wheel.center.is_none());
        for (phase, delta) in [
            (TouchPhase::Canceled, Vec2::NEG_Y * 74.0),
            (TouchPhase::Ended, Vec2::ZERO),
            (TouchPhase::Ended, Vec2::X * 300.0),
            (TouchPhase::Ended, Vec2::splat(f32::NAN)),
        ] {
            wheel.event(1, TouchPhase::Started, p, true, 1.0);
            wheel.advance(1.0, size, 1.0);
            assert_eq!(wheel.event(1, phase, p + delta, false, 1.0), None);
            assert!(wheel.center.is_none());
        }
    }
    #[test]
    fn authoritative_stream_rejects_stale_namespace_sequence_and_never_renews_reactions() {
        let mut social = SocialClient::default();
        social.bind(10, 20);
        let reaction = event(
            1,
            SocialEventKind::Reaction {
                reaction_id: "heart".into(),
            },
        );
        social.apply_view(9, 20, 1, view(vec![reaction.clone()]));
        assert!(social.reactions.is_empty());
        social.apply_view(10, 20, 1, view(vec![reaction.clone()]));
        let start = social.reactions[0].1;
        social.apply_view(10, 20, 2, view(vec![reaction]));
        assert_eq!(social.reactions.len(), 1);
        assert_eq!(social.reactions[0].1, start);
        social.apply_view(
            10,
            20,
            1,
            view(vec![event(
                2,
                SocialEventKind::Chat {
                    channel: SocialChannel::Team,
                    text: "old".into(),
                },
            )]),
        );
        assert!(social.events.is_empty());
        let mut old = event(
            3,
            SocialEventKind::Reaction {
                reaction_id: "heart".into(),
            },
        );
        old.age_ms = 4000;
        social.apply_view(10, 20, 3, view(vec![old]));
        assert_eq!(social.reactions.len(), 1);
        social.request_sequence = 8;
        social.bind(10, 21);
        assert!(social.events.is_empty() && social.reactions.is_empty());
        assert_eq!(social.request_sequence, 8);
        assert!(!social.subscribed);
    }
    #[test]
    fn profile_blocks_follow_authenticated_senders_and_filter_legacy_messages() {
        let mut social = SocialClient::default();
        let profile = "b".repeat(64);
        social
            .blocked_profiles
            .insert(profile.clone(), "Player".to_owned()); // i18n-allow
        let mut message = event(
            2,
            SocialEventKind::Chat {
                channel: SocialChannel::Team,
                text: "Mid".into(),
            },
        ); // i18n-allow
        message.sender_profile = Some(profile);
        for actor in [7, 41] {
            message.player_id = actor;
            social.receive_event(message.clone(), Instant::now());
            assert!(!social.visible_sender(actor));
        }
        assert!(social.visible_sender(8));
        social.blocked_profiles.clear();
        assert!(social.visible_sender(41));
        let count = social.events.len();
        message.kind = SocialEventKind::Chat {
            channel: SocialChannel::Match,
            text: "https://example.org".into(),
        }; // i18n-allow
        social.receive_event(message, Instant::now());
        assert_eq!(social.events.len(), count);
    }

    #[test]
    fn log_is_bounded_mute_hides_chat_and_reactions_and_wrong_ack_keeps_draft() {
        let mut social = SocialClient::default();
        social.bind(1, 1);
        let events = (1..=80)
            .map(|id| {
                event(
                    id,
                    SocialEventKind::Chat {
                        channel: SocialChannel::Match,
                        text: format!("{id}"),
                    },
                )
            })
            .collect();
        social.apply_view(1, 1, 1, view(events));
        assert_eq!(social.events.len(), LOG_LIMIT);
        social.muted.insert(7);
        assert!(!social.visible_sender(7));
        social.muted.clear();
        social.mute_all = true;
        assert!(!social.visible_sender(7));
        social.draft = "keep me".into();
        let now = Instant::now();
        social.pending = Some(PendingSend {
            id: 9,
            command: SocialCommand::Chat {
                channel: SocialChannel::Team,
                text: "keep me".into(),
            },
            started: now,
            next: now,
        });
        social.apply_view(
            1,
            1,
            2,
            SocialView {
                request_id: Some(8),
                ..default()
            },
        );
        assert!(social.pending.is_some());
        assert_eq!(social.draft, "keep me");
        social.apply_view(
            1,
            1,
            3,
            SocialView {
                request_id: Some(9),
                ..default()
            },
        );
        assert!(social.pending.is_none());
        assert!(social.draft.is_empty());
    }
    #[test]
    fn chat_ime_commits_once_and_closed_frame_blocks_gameplay_orders() {
        use bevy::input::ButtonState;
        let mut app = App::new();
        app.insert_resource(SocialClient {
            chat_open: true,
            ..default()
        })
        .init_resource::<ButtonInput<KeyCode>>()
        .add_message::<KeyboardInput>()
        .add_message::<Ime>()
        .add_message::<NetworkCommand>()
        .add_systems(Update, chat_keyboard);
        let window = app
            .world_mut()
            .spawn((Window::default(), PrimaryWindow))
            .id();
        app.world_mut().write_message(Ime::Commit {
            window,
            value: "Привет 小明".into(),
        });
        app.world_mut().write_message(KeyboardInput {
            window,
            key_code: KeyCode::KeyA,
            logical_key: Key::Character("Привет 小明".into()),
            text: Some("Привет 小明".into()),
            state: ButtonState::Pressed,
            repeat: false,
        });
        app.update();
        assert_eq!(app.world().resource::<SocialClient>().draft, "Привет 小明");
        assert!(app.world().get::<Window>(window).unwrap().ime_enabled);
        app.world_mut().resource_mut::<SocialClient>().close();
        app.update();
        assert!(app.world().resource::<SocialClient>().blocks_gameplay());
        assert!(!app.world().get::<Window>(window).unwrap().ime_enabled);
        let mut value = "a".repeat(160);
        let before = value.clone();
        assert!(append_chat(&mut value, "小").is_err());
        assert_eq!(value, before);
    }
    #[test]
    fn opening_or_closing_social_cancels_existing_routes_and_basic_order() {
        let mut app = App::new();
        app.insert_resource(SocialClient {
            blocked_frame: true,
            ..default()
        })
        .init_resource::<PendingCast>()
        .init_resource::<BasicAttackState>()
        .add_systems(Update, cancel_orders);
        let hero = app
            .world_mut()
            .spawn((
                Player,
                MovementTarget { target: Vec3::X },
                MovementRoute {
                    requested_target: Vec3::X,
                    destination: Vec3::X,
                    structure_revision: 0,
                    waypoints: vec![Vec3::X],
                },
            ))
            .id();
        app.update();
        assert!(app.world().get::<MovementTarget>(hero).is_none());
        assert!(app.world().get::<MovementRoute>(hero).is_none());
        assert!(!app.world().resource::<PendingCast>().is_pending());
    }

    #[test]
    fn social_presses_apply_once_gated_frames_drop_them_and_disabled_do_nothing() {
        use crate::ui::test_id::harness;
        let mut app = harness::kit_app();
        app.init_resource::<SocialClient>()
            .add_message::<NetworkCommand>()
            .add_ui_action::<SocialAction>()
            .add_systems(Update, social_actions.after(UiSet::Dispatch));
        harness::spawn_ui(app.world_mut(), |p| {
            button(p, "Close", SocialAction::Close, "SocialClose");
            button(p, "Mute all", SocialAction::MuteAll, "SocialMuteAll");
        });
        let frame = ButtonFrame {
            hero: false,
            hero_point: None,
            viewport: Vec2::new(1280.0, 720.0),
            scale: 1.0,
        };
        app.world_mut().resource_mut::<SocialClient>().chat_open = true;
        app.update();
        // Gated (input left no button frame): the press is dropped for good.
        harness::press(app.world_mut(), "SocialClose");
        app.update();
        app.world_mut().resource_mut::<SocialClient>().buttons = Some(frame);
        app.update();
        assert!(app.world().resource::<SocialClient>().chat_open);
        harness::press(app.world_mut(), "SocialClose");
        app.update();
        assert!(!app.world().resource::<SocialClient>().chat_open);
        harness::press(app.world_mut(), "SocialMuteAll");
        app.update();
        assert!(app.world().resource::<SocialClient>().mute_all);
        app.update();
        assert!(app.world().resource::<SocialClient>().mute_all, "no repeat");
        harness::set_disabled(app.world_mut(), "SocialMuteAll", true);
        harness::press(app.world_mut(), "SocialMuteAll");
        app.update();
        assert!(app.world().resource::<SocialClient>().mute_all);
    }
}
