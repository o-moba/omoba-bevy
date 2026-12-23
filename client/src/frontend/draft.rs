//! Shared pre-match choices. The server owns accepted selections and lock state.
//!
//! Text comes from the `draft` dictionary (hero, role and avatar names through
//! `i18n::data`); the render key includes the locale generation. A server
//! prematch error that is a stable code (`roster_changed`) shows its
//! `draft.error.<code>` text; server-authored sentences stay English.
// i18n-strict
use crate::ui::Button;
use bevy::{prelude::*, window::PrimaryWindow};
use omoba_passport::weapon_store;
use shared::{
    HeroClass,
    prematch::{
        DraftPlayer, PrematchAction, PrematchPhase, PrematchRequest, PrematchSnapshot,
        RankedDraftStage, Role, hero_pick_conflicts,
    },
};

use super::{AppScreen, widgets};

mod ranked;
pub(super) mod stage;
use crate::{
    i18n::{Locale, data, tr, trf},
    net::{ClientSession, GameStateSnapshot, NetworkCommand, SessionUiCommand},
    passport::TicketPoll,
    persistence::ClientSessionId,
    team::{AvatarThumbnails, CharacterChoice},
    ui::{
        Activated, Pressable, TestId, UiAction, UiActionAppExt, UiSet,
        action::UiActionT,
        theme::{self, ButtonKind},
        widgets::ButtonStyle,
    },
};

#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum DraftSet {
    Sync,
    Input,
    Send,
    Draw,
}

pub struct DraftScreenPlugin;
impl Plugin for DraftScreenPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<DraftClient>()
            .init_resource::<DraftScrollMemory>()
            .add_ui_action::<DraftAction>()
            .configure_sets(
                Update,
                (
                    DraftSet::Sync,
                    DraftSet::Input,
                    DraftSet::Send,
                    DraftSet::Draw,
                )
                    .chain()
                    .after(crate::net::ClientNetPipeline::ApplySnapshot),
            )
            // Draft and loading handle their typed presses in `Input`.
            .configure_sets(Update, DraftSet::Input.after(UiSet::Dispatch))
            .add_systems(Update, sync_draft.in_set(DraftSet::Sync))
            .add_systems(
                Update,
                draft_actions
                    .in_set(DraftSet::Input)
                    .run_if(in_state(AppScreen::Draft)),
            )
            .add_systems(Update, send_requests.in_set(DraftSet::Send))
            .add_systems(
                Update,
                (render_draft, update_selection_clock, refresh_face_tiles)
                    .chain()
                    .in_set(DraftSet::Draw)
                    .run_if(in_state(AppScreen::Draft)),
            )
            .add_systems(
                Update,
                remember_scroll
                    .after(DraftSet::Draw)
                    .after(crate::ui::UiSet::Scroll),
            );
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Choice {
    handheld: shared::handheld::HandheldSelection,
    character: CharacterChoice,
    hero_class: HeroClass,
    avatar: Option<String>,
    sprite_character: Option<String>,
    role: Role,
}
impl Choice {
    /// Proposes the kit's duty unless the player already chose a different
    /// role on purpose.
    fn pick_class(&mut self, class: HeroClass, handheld: shared::handheld::HandheldSelection) {
        if self.role == self.hero_class.primary_role() {
            self.role = class.primary_role();
        }
        if self.hero_class != class {
            self.avatar = Some(class.default_avatar_slug().to_owned());
            self.handheld = handheld;
        }
        self.hero_class = class;
    }

    fn matches_select(&self, action: &PrematchAction) -> bool {
        let PrematchAction::Select {
            handheld,
            character,
            hero_class,
            avatar,
            sprite_character,
            role,
            ..
        } = action
        else {
            return false;
        };
        self.handheld == *handheld
            && self.character == *character
            && self.hero_class == *hero_class
            && self.avatar == *avatar
            && self.sprite_character == *sprite_character
            && self.role == *role
    }
}
impl From<&DraftPlayer> for Choice {
    fn from(player: &DraftPlayer) -> Self {
        Self {
            handheld: crate::team::handheld_for_class(&player.handheld, player.hero_class),
            character: player.character,
            hero_class: player.hero_class,
            avatar: Some(
                omoba_passport::avatars::match_avatar_slug(
                    player.hero_class,
                    player.avatar.as_deref(),
                )
                .to_owned(),
            ),
            sprite_character: player.sprite_character.clone(),
            role: player.role,
        }
    }
}

#[derive(Clone)]
struct PendingRequest {
    request: PrematchRequest,
    last_sent: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum PickerTab {
    Avatars,
    #[default]
    Classes,
    Weapons,
}

#[derive(Resource, Default)]
pub(super) struct DraftClient {
    namespace: Option<(u64, u64, u64)>,
    next_request_id: u64,
    choice: Option<Choice>,
    picker_tab: PickerTab,
    role_filter: Option<Role>,
    face_slot: Option<u8>,
    ranked_stage: Option<RankedDraftStage>,
    pending: Option<PendingRequest>,
    desired_lock: Option<bool>,
    wants_loaded: bool,
    loaded_sent: bool,
    pub(super) notice: Option<String>,
    pub(super) local_assets: String,
}
impl DraftClient {
    pub(super) fn request_loaded(&mut self) {
        if !self.loaded_sent {
            self.wants_loaded = true;
        }
    }
    pub(super) fn reset(&mut self) {
        *self = Self::default();
    }
    fn begin(&mut self, action: PrematchAction, now: f64) -> Option<PrematchRequest> {
        let (server_epoch, match_id, generation) = self.namespace?;
        self.next_request_id = self.next_request_id.saturating_add(1).max(1);
        let request = PrematchRequest {
            server_epoch,
            match_id,
            generation,
            request_id: self.next_request_id,
            action,
        };
        self.pending = Some(PendingRequest {
            request: request.clone(),
            last_sent: now,
        });
        Some(request)
    }
}

fn sync_draft(
    mut face: Option<ResMut<crate::face_picture::FacePicture>>,
    game: Res<GameStateSnapshot>,
    mut state: ResMut<DraftClient>,
    mut selection: Option<ResMut<crate::team::TeamSelection>>,
) {
    let Some(draft) = &game.prematch else {
        state.reset();
        return;
    };
    let namespace = (game.meta.server_epoch, game.meta.match_id, draft.generation);
    let local = draft.players.iter().find(|p| p.player_id == game.your_id);
    let fresh = state.namespace != Some(namespace);
    if fresh {
        state.reset();
        state.namespace = Some(namespace);
        state.next_request_id = draft.last_request_id;
        state.choice = local.map(Choice::from);
        state.notice = draft.error.as_deref().map(error_text);
    }
    let previous_ranked_stage = state.ranked_stage;
    if let Some(pending) = state
        .pending
        .take_if(|pending| draft.last_request_id >= pending.request.request_id)
    {
        let submitted = &pending.request.action;
        let matches_choice = state
            .choice
            .as_ref()
            .is_some_and(|choice| choice.matches_select(submitted));
        if let Some(error) = &draft.error {
            if matches_choice || !matches!(submitted, PrematchAction::Select { .. }) {
                state.choice = local.map(Choice::from);
            }
            state.desired_lock = None;
            state.notice = Some(error_text(error));
        } else {
            // Save the player's confirmed weapon, even if the draft advanced to
            // countdown. Automatic match loadouts do not change the preference.
            if let PrematchAction::Select {
                hero_class,
                handheld,
                ..
            } = submitted
                && local.is_some_and(|p| p.hero_class == *hero_class && p.handheld == *handheld)
                && let Some(selection) = &mut selection
                && selection.hero_class == *hero_class
                && selection.effective_handheld() != *handheld
            {
                selection.set_match_handheld(handheld.clone());
            }
            if matches_choice {
                state.choice = local.map(Choice::from);
            }
        }
    }
    state.next_request_id = state.next_request_id.max(draft.last_request_id);
    if previous_ranked_stage != draft.ranked_stage {
        state.ranked_stage = draft.ranked_stage;
        state.choice = local.map(Choice::from);
        state.desired_lock = None;
    }
    if draft.phase != PrematchPhase::Draft {
        // The accepted server roster wins over any outstanding wardrobe request.
        state
            .pending
            .take_if(|pending| !matches!(pending.request.action, PrematchAction::Loaded));
        state.desired_lock = None;
    }
    if state.choice.is_none()
        || draft.phase != PrematchPhase::Draft
        || (draft.ranked_stage != Some(RankedDraftStage::Loadout)
            && local.is_some_and(|player| player.locked)
            && state.pending.is_none())
    {
        state.choice = local.map(Choice::from);
    }
    if (fresh || previous_ranked_stage != draft.ranked_stage)
        && let Some(player) = local
        && may_edit_loadout(draft, player)
        && let Some(face) = face.as_mut()
        && let Some(choice) = state.choice.as_mut()
        && (draft.last_request_id == 0
            || (!fresh
                && draft.ranked_stage == Some(RankedDraftStage::Loadout)
                && previous_ranked_stage.is_some()))
        && draft.error.is_none()
        && choice.avatar.as_deref() == Some(player.hero_class.default_avatar_slug())
        && let Some(slug) = face.preferred_skin(player.hero_class)
    {
        choice.avatar = Some(slug.into());
    }
    if local.is_some_and(|local| Some(local.locked) == state.desired_lock) {
        state.desired_lock = None;
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum DraftAction {
    NextFace,
    Face(u8),
    InspectSeat(u64),
    Remember,
    Picker(PickerTab),
    Filter(Option<Role>),
    Class(HeroClass),
    Role(Role),
    Avatar(String),
    Handheld(shared::handheld::HandheldSelection),
    Lock,
    Leave,
}

fn may_pick(draft: &PrematchSnapshot, local: &DraftPlayer) -> bool {
    draft.phase == PrematchPhase::Draft
        && !local.locked
        && draft.ranked_stage.is_none_or(|stage| {
            matches!(stage, RankedDraftStage::Picking { player_id } if player_id == local.player_id)
        })
}

fn may_edit_loadout(draft: &PrematchSnapshot, local: &DraftPlayer) -> bool {
    draft.phase == PrematchPhase::Draft
        && match draft.ranked_stage {
            None => !local.locked,
            Some(RankedDraftStage::Loadout) => local.locked,
            _ => false,
        }
}

fn may_change_lock(draft: &PrematchSnapshot, local: &DraftPlayer) -> bool {
    if draft.ranked_stage.is_some() {
        may_pick(draft, local)
    } else {
        draft.phase == PrematchPhase::Draft
    }
}

fn draft_actions(
    mut face: Option<ResMut<crate::face_picture::FacePicture>>,
    mut activated: MessageReader<Activated<DraftAction>>,
    game: Res<GameStateSnapshot>,
    selection: Option<Res<crate::team::TeamSelection>>,
    mut state: ResMut<DraftClient>,
    mut session: MessageWriter<SessionUiCommand>,
) {
    let pressed: Vec<DraftAction> = activated.read().map(|a| a.action.clone()).collect();
    // Leaving remains available when transport teardown removed the roster.
    if pressed.contains(&DraftAction::Leave) {
        state.reset();
        session.write(SessionUiCommand::LeaveMatch);
        return;
    }
    let Some(draft) = &game.prematch else {
        return;
    };
    let Some(local) = draft.players.iter().find(|p| p.player_id == game.your_id) else {
        return;
    };
    for action in &pressed {
        match action {
            DraftAction::Leave => {
                state.reset();
                session.write(SessionUiCommand::LeaveMatch);
            }
            DraftAction::InspectSeat(id) => {
                if let Some(player) = stage::own_team(draft, game.your_id)
                    .into_iter()
                    .find(|p| p.player_id == *id)
                {
                    state.notice = Some(if player.locked || *id == game.your_id {
                        format!(
                            "{} · {} · {}",
                            player.nickname,
                            data::hero_name(player.hero_class),
                            data::role(player.role)
                        )
                    } else {
                        format!("{} · {}", player.nickname, tr("draft.roster.picking"))
                    });
                }
            }
            DraftAction::NextFace | DraftAction::Face(_) if may_edit_loadout(draft, local) => {
                if let Some(face) = face.as_mut()
                    && let Some(choice) = &state.choice
                {
                    let count = crate::face_picture::bundled().len() as u8;
                    let slot = state.face_slot.map_or_else(
                        || match face.choice() {
                            crate::face_picture::FaceChoice::Loop(i) if i < count => {
                                (i + 1) % count
                            }
                            _ => 0,
                        },
                        |i| (i + 1) % count,
                    );
                    let slot = match action {
                        DraftAction::Face(i) if *i < count => *i,
                        DraftAction::Face(_) => continue,
                        _ => slot,
                    };
                    face.preview_loop(choice.hero_class, slot);
                    state.notice = None;
                    state.face_slot = Some(slot);
                }
            }
            DraftAction::Remember
                if may_edit_loadout(draft, local)
                    && state.pending.is_none()
                    && state.choice == Some(Choice::from(local)) =>
            {
                if let Some(face) = face.as_mut() {
                    let skin = local
                        .avatar
                        .as_deref()
                        .unwrap_or(local.hero_class.default_avatar_slug());
                    let ok = face.remember_look(local.hero_class, skin);
                    state.notice = Some(
                        tr(if ok {
                            "team.gallery.saved"
                        } else {
                            "team.gallery.failure"
                        })
                        .into(),
                    );
                }
            }
            DraftAction::Picker(tab) => state.picker_tab = *tab,
            DraftAction::Filter(role) => {
                state.role_filter = *role;
                state.picker_tab = PickerTab::Classes;
            }
            DraftAction::Lock if may_change_lock(draft, local) => {
                let class = state
                    .choice
                    .as_ref()
                    .map_or(local.hero_class, |c| c.hero_class);
                if !local.locked && class_pick_taken(draft, game.your_id, class) {
                    state.notice = Some(class_taken_notice(draft).into());
                    state.desired_lock = None;
                    continue;
                }
                state.notice = None;
                state.desired_lock = Some(!local.locked);
            }
            DraftAction::Avatar(slug) if may_edit_loadout(draft, local) => {
                let class = state
                    .choice
                    .as_ref()
                    .map_or(local.hero_class, |choice| choice.hero_class);
                if !crate::team::combat_avatar_available(class, slug) {
                    state.notice = Some(tr("draft.notice.avatar_incompatible").into());
                    continue;
                }
                if let Some(choice) = &mut state.choice {
                    choice.avatar = Some(slug.clone());
                }
                state.notice = None;
            }
            DraftAction::Class(class) if may_pick(draft, local) => {
                if class_pick_taken(draft, game.your_id, *class) {
                    state.notice = Some(class_taken_notice(draft).into());
                    continue;
                }
                if let Some(choice) = &mut state.choice {
                    if choice.hero_class == *class {
                        continue;
                    }
                    let handheld = if draft.ranked_stage.is_some() {
                        shared::handheld::HandheldSelection::ClassDefault
                    } else {
                        selection
                            .as_ref()
                            .map(|selection| selection.match_handheld_for(*class))
                            .unwrap_or_default()
                    };
                    choice.pick_class(*class, handheld);
                    if draft.ranked_stage.is_none()
                        && let Some(slug) =
                            face.as_ref().and_then(|face| face.preferred_skin(*class))
                    {
                        choice.avatar = Some(slug.to_owned());
                    }
                    state.face_slot = None;
                    if let Some(face) = face.as_mut() {
                        face.clear_preview();
                    }
                }
                state.notice = None;
            }
            DraftAction::Handheld(value) if may_edit_loadout(draft, local) => {
                let choice = state.choice.get_or_insert_with(|| Choice::from(local));
                if !value.allowed_in_match() || !value.compatible(choice.hero_class) {
                    state.notice = Some(tr("draft.notice.weapon_incompatible").into());
                    continue;
                }
                if let shared::handheld::HandheldSelection::Item(id) = value {
                    if !weapon_store::eligible(id) {
                        state.notice = Some(tr("collection.weapon_not_available").into());
                        continue;
                    }
                    weapon_store::model_state(id);
                }
                choice.handheld = value.clone();
                state.notice = None;
            }
            DraftAction::Role(role) if may_pick(draft, local) => {
                if let Some(choice) = &mut state.choice {
                    choice.role = *role;
                }
                state.notice = None;
            }
            _ if draft.ranked_stage.is_none() => {
                state.notice = Some(tr("draft.notice.unlock_first").into());
            }
            _ => {}
        }
    }
}

fn send_requests(
    game: Res<GameStateSnapshot>,
    session: Res<ClientSession>,
    identity: Res<ClientSessionId>,
    time: Res<Time<Real>>,
    mut state: ResMut<DraftClient>,
    mut writer: MessageWriter<NetworkCommand>,
) {
    let Some(draft) = &game.prematch else {
        return;
    };
    if !session.is_connected() || !session.join_confirmed() {
        return;
    }
    let Some(local) = draft.players.iter().find(|p| p.player_id == game.your_id) else {
        return;
    };
    let now = time.elapsed_secs_f64();
    if let Some(pending) = &mut state.pending {
        // Packet loss repeats the exact request identity, never a new purchase/select.
        if now - pending.last_sent >= 0.6 {
            pending.last_sent = now;
            writer.write(NetworkCommand::Prematch(pending.request.clone()));
        }
        return;
    }
    let action = if draft.phase == PrematchPhase::Loading && state.wants_loaded && !local.loaded {
        state.wants_loaded = false;
        state.loaded_sent = true;
        Some(PrematchAction::Loaded)
    } else if draft.phase == PrematchPhase::Draft {
        let desired = state.choice.clone();
        let picking = may_pick(draft, local);
        if picking
            && desired
                .as_ref()
                .is_some_and(|c| class_pick_taken(draft, game.your_id, c.hero_class))
        {
            state.desired_lock = None;
            return;
        }
        if (picking || may_edit_loadout(draft, local))
            && desired
                .as_ref()
                .is_some_and(|choice| *choice != Choice::from(local))
        {
            let choice = desired.unwrap();
            let ticket = match if choice.avatar == local.avatar {
                TicketPoll::Free
            } else {
                crate::passport::ticket_for_slug(choice.avatar.as_deref(), &identity.0)
            } {
                TicketPoll::Free => None,
                TicketPoll::Ready(ticket) => Some(ticket),
                TicketPoll::Pending => {
                    state.notice = Some(tr("draft.notice.verifying").into());
                    return;
                }
                TicketPoll::Denied(_) => {
                    state.choice = Some(Choice::from(local));
                    state.desired_lock = None;
                    state.notice = Some(tr("draft.notice.verification_failed").into());
                    return;
                }
            };
            state.notice = None;
            Some(PrematchAction::Select {
                handheld: choice.handheld.clone(),
                character: choice.character,
                hero_class: choice.hero_class,
                avatar: choice.avatar,
                sprite_character: choice.sprite_character,
                role: choice.role,
                passport_ticket: ticket,
            })
        } else {
            state
                .desired_lock
                .filter(|locked| may_change_lock(draft, local) && *locked != local.locked)
                .map(|locked| PrematchAction::Lock { locked })
        }
    } else {
        None
    };
    if let Some(action) = action
        && let Some(request) = state.begin(action, now)
    {
        writer.write(NetworkCommand::Prematch(request));
    }
}

/// A server prematch error as the footer shows it: a stable code
/// (`roster_changed`, `loading_timeout`, `start_timeout`) in the player's
/// language when the `draft` dictionary has it, otherwise the text as sent.
pub(super) fn error_text(error: &str) -> String {
    let code = !error.is_empty()
        && error
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte == b'_');
    code.then(|| crate::i18n::lookup(&format!("draft.error.{error}")))
        .flatten()
        .map_or_else(|| error.to_owned(), str::to_owned)
}

fn class_pick_taken(draft: &PrematchSnapshot, local_id: u64, class: HeroClass) -> bool {
    let Some(local) = draft.players.iter().find(|p| p.player_id == local_id) else {
        return false;
    };
    draft.players.iter().any(|p| {
        p.player_id != local_id
            && (!p.is_bot || draft.ranked_stage.is_some())
            && p.locked
            && hero_pick_conflicts(
                draft.unique_classes_across_teams,
                local.team,
                class,
                p.team,
                p.hero_class,
            )
    })
}

fn class_taken_notice(draft: &PrematchSnapshot) -> &'static str {
    tr(if draft.unique_classes_across_teams {
        "draft.error.hero_taken_ranked"
    } else {
        "draft.error.hero_taken"
    })
}

pub(super) fn composition_warning(players: &[DraftPlayer], local_id: u64) -> String {
    let Some(local) = players.iter().find(|p| p.player_id == local_id) else {
        return String::new();
    };
    let team: Vec<_> = players.iter().filter(|p| p.team == local.team).collect();
    let duplicate = local.avatar.as_ref().is_some_and(|avatar| {
        team.iter()
            .any(|p| !p.is_bot && p.player_id != local_id && p.avatar.as_ref() == Some(avatar))
    });
    if duplicate {
        return tr("draft.warning.same_avatar").into();
    }
    let same_role = team
        .iter()
        .filter(|p| !p.is_bot && p.role == local.role)
        .count();
    if same_role > 1 {
        return trf(
            "draft.warning.same_role",
            &[("count", &same_role), ("role", &data::role(local.role))],
        );
    }
    if team.len() >= 3 && team.iter().all(|p| p.hero_class == local.hero_class) {
        return tr("draft.warning.one_class").into();
    }
    tr("draft.warning.default").into()
}

#[derive(Component)]
struct DraftRoot;
#[derive(Component, Clone, Copy)]
pub(super) struct DraftScroll(pub u8);

/// A draft or loading roster pane: wheel (24 px per notch, any unit) while
/// the cursor is over it, touch drag from the first pixel. The pane ID keys
/// the drag so it survives the pane being rebuilt under the finger.
pub(super) fn draft_pane(pane: u8) -> (DraftScroll, crate::ui::ScrollArea) {
    (
        DraftScroll(pane),
        crate::ui::ScrollArea::wheel(24.0)
            .pixel_step(24.0)
            .hover_only()
            .touch_drag(0.0)
            .keyed(u64::from(pane)),
    )
}
#[derive(Resource, Default)]
pub(super) struct DraftScrollMemory(pub std::collections::HashMap<u8, f32>);

/// A fixed-width 44 px draft/loading button: a selected tile, the primary
/// lock-in or a secondary command, with a gold edge on the first two.
pub(super) fn action_button<T: UiActionT>(
    parent: &mut ChildSpawnerCommands,
    label: &str,
    action: T,
    name: &str,
    width: f32,
    primary: bool,
    selected: bool,
) -> Entity {
    let style = if selected {
        ButtonStyle {
            kind: ButtonKind::Tile,
            selected: true,
        }
    } else {
        ButtonStyle::new(if primary {
            ButtonKind::Primary
        } else {
            ButtonKind::Secondary
        })
    };
    parent
        .spawn((
            Button,
            Node {
                width: Val::Px(width),
                min_width: Val::Px(width),
                height: Val::Px(44.0),
                min_height: Val::Px(44.0),
                flex_shrink: 0.0,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                padding: UiRect::axes(Val::Px(5.0), Val::Px(4.0)),
                border: UiRect::all(Val::Px(1.0)),
                border_radius: BorderRadius::all(Val::Px(6.0)),
                ..default()
            },
            BackgroundColor(style.idle_color()),
            BorderColor::all(if primary || selected {
                theme::GOLD
            } else {
                theme::PANEL_EDGE
            }),
            style,
            UiAction(action),
            TestId::new(name.to_owned()),
        ))
        .with_children(|button| {
            let ink = theme::button_label_color(style.kind, selected, theme::ButtonState::Idle);
            button.spawn(widgets::label(label, 13.0, ink));
        })
        .id()
}

pub(super) fn avatar_name(slug: Option<&str>) -> String {
    crate::passport::avatar_display_name(slug)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum LoadingRow {
    Desktop,
    Phone,
    Short,
}

pub(super) fn roster_row(
    parent: &mut ChildSpawnerCommands,
    player: &DraftPlayer,
    your_id: u64,
    thumbnails: &AvatarThumbnails,
    assets: &AssetServer,
    size: LoadingRow,
) {
    let mine = player.player_id == your_id;
    let compact = size != LoadingRow::Desktop;
    let (minimum, portrait_size, name_size, class_size) = match size {
        LoadingRow::Desktop => (72., 40., 13., 12.),
        LoadingRow::Phone => (34., 30., 13., 12.),
        LoadingRow::Short => (28., 24., 11., 10.),
    };
    parent
        .spawn((
            Node {
                width: Val::Percent(100.0),
                // The two phone columns share their measured vertical space.
                // Only a genuinely shorter screen falls back to scrolling.
                min_height: Val::Px(minimum),
                flex_basis: if compact { Val::Px(40.) } else { Val::Auto },
                flex_shrink: if compact { 1. } else { 0. },
                align_items: AlignItems::Center,
                column_gap: Val::Px(8.0),
                padding: if compact {
                    UiRect::horizontal(Val::Px(4.))
                } else {
                    UiRect::all(Val::Px(6.))
                },
                border: UiRect::all(Val::Px(1.0)),
                border_radius: BorderRadius::all(Val::Px(6.0)),
                ..default()
            },
            BackgroundColor(if mine {
                theme::TILE_SELECTED
            } else {
                theme::PANEL_OPAQUE
            }),
            BorderColor::all(if mine { theme::GOLD } else { theme::PANEL_EDGE }),
            Name::new(format!("DraftPlayer-{}", player.player_id)),
        ))
        .with_children(|row| {
            let portrait = (compact
                .then(|| {
                    thumbnails
                        .0
                        .get(player.hero_class.default_avatar_slug())
                        .cloned()
                })
                .flatten())
            .or_else(|| {
                shared::bot_personas::portrait_asset_path(
                    player.is_bot,
                    player.bot_persona.as_deref(),
                )
                .map(|path| assets.load(path))
            })
            .or_else(|| {
                player
                    .avatar
                    .as_ref()
                    .and_then(|slug| thumbnails.0.get(slug))
                    .cloned()
            });
            if let Some(image) = portrait {
                row.spawn((
                    ImageNode::new(image),
                    Node {
                        width: Val::Px(portrait_size),
                        height: Val::Px(portrait_size),
                        flex_shrink: 0.0,
                        ..default()
                    },
                ));
            }
            row.spawn(Node {
                flex_direction: FlexDirection::Column,
                flex_grow: 1.0,
                min_width: Val::Px(0.0),
                overflow: Overflow::clip(),
                row_gap: Val::Px(if compact { 0. } else { 2. }),
                ..default()
            })
            .with_children(|text| {
                let identity = format!(
                    "{}{}{}",
                    player.nickname,
                    if mine { tr("draft.roster.you") } else { "" },
                    if player.is_bot {
                        tr("draft.roster.bot")
                    } else {
                        ""
                    }
                );
                text.spawn((
                    widgets::label(&identity, name_size, theme::IVORY),
                    widgets::FittedLabel,
                    TextLayout::justify(Justify::Left).with_linebreak(LineBreak::NoWrap),
                ));
                text.spawn((
                    widgets::label(
                        &trf(
                            "draft.roster.class_role",
                            &[
                                ("hero", &data::hero_name(player.hero_class)),
                                ("role", &data::role(player.role)),
                            ],
                        ),
                        class_size,
                        theme::GOLD,
                    ),
                    TextLayout::justify(Justify::Left).with_linebreak(LineBreak::NoWrap),
                    widgets::FittedLabel,
                ));
                if compact {
                    return;
                }
                text.spawn((
                    widgets::label(&avatar_name(player.avatar.as_deref()), 11.0, theme::MUTED),
                    TextLayout::justify(Justify::Left).with_linebreak(LineBreak::NoWrap),
                ));
            });
            row.spawn(widgets::label(
                if player.loaded {
                    tr("draft.roster.ready")
                } else {
                    tr("draft.roster.loading")
                },
                10.0,
                if player.loaded {
                    crate::ui::theme::JADE
                } else {
                    theme::MUTED
                },
            ));
        });
}

#[derive(Component)]
struct FaceTile(u8);

fn refresh_face_tiles(
    face: Option<Res<crate::face_picture::FacePicture>>,
    time: Res<Time<Real>>,
    mut tiles: Query<(&FaceTile, &mut ImageNode)>,
) {
    let Some(face) = face else { return };
    for (tile, mut image) in &mut tiles {
        if let Some(frame) = face.loop_frame(tile.0, time.elapsed().as_millis() as u64)
            && image.image != *frame
        {
            *image = ImageNode::new(frame.clone());
        }
    }
}

fn face_controls(parent: &mut ChildSpawnerCommands, state: &DraftClient) {
    if state.ranked_stage == Some(RankedDraftStage::Loadout) {
        for (index, expression) in crate::face_picture::bundled().iter().enumerate() {
            let slot = index as u8;
            let button = action_button(
                parent,
                "",
                DraftAction::Face(slot),
                &format!("DraftFace-{index}"),
                44.,
                false,
                state.face_slot == Some(slot),
            );
            parent
                .commands()
                .entity(button)
                .insert(AccessibleLabel(expression.name().to_owned()))
                .with_children(|tile| {
                    tile.spawn((
                        FaceTile(slot),
                        ImageNode::solid_color(Color::NONE),
                        Node {
                            width: Val::Px(32.),
                            height: Val::Px(32.),
                            ..default()
                        },
                        Pickable::IGNORE,
                    ));
                });
        }
    } else {
        let name = state
            .face_slot
            .and_then(|slot| crate::face_picture::bundled().get(usize::from(slot)))
            .map(|a| a.name())
            .unwrap_or(tr("team.gallery.face"));
        action_button(
            parent,
            name,
            DraftAction::NextFace,
            "DraftNextFace",
            112.,
            false,
            state.face_slot.is_some(),
        );
    }
    let remember = action_button(
        parent,
        tr("team.gallery.remember"),
        DraftAction::Remember,
        "DraftRemember",
        140.,
        false,
        false,
    );
    if state.pending.is_some() {
        parent.commands().entity(remember).insert(Pressable {
            disabled: true,
            ..default()
        });
    }
}

/// Lane intent stays beside the team while the catalogue scrolls.
fn role_choices(
    parent: &mut ChildSpawnerCommands,
    width: f32,
    selected: Option<Role>,
    locked: bool,
) {
    parent
        .spawn((
            Node {
                width: Val::Percent(100.),
                column_gap: Val::Px(4.),
                flex_shrink: 0.,
                ..default()
            },
            Name::new("DraftRoles"),
        ))
        .with_children(|roles| {
            for role in Role::ALL {
                let id = action_button(
                    roles,
                    if role == Role::Carry {
                        tr("team.practice.adc")
                    } else {
                        data::role(role)
                    },
                    DraftAction::Role(role),
                    &format!("DraftRole-{}", role.label()),
                    (width - 16.) / 5.,
                    false,
                    selected == Some(role),
                );
                if locked {
                    roles.commands().entity(id).insert(Pressable {
                        disabled: true,
                        ..default()
                    });
                }
            }
        });
}

fn render_draft(
    mut commands: Commands,
    game: Res<GameStateSnapshot>,
    state: Res<DraftClient>,
    windows: Query<&Window, With<PrimaryWindow>>,
    roots: Query<Entity, With<DraftRoot>>,
    mut thumbnails: ResMut<AvatarThumbnails>,
    assets: Res<AssetServer>,
    scroll: Res<DraftScrollMemory>,
    locale: Option<Res<Locale>>,
    mut party_stage: Option<ResMut<super::party_stage::PartyStage>>,
    flow: Option<Res<crate::match_service::MatchServiceClient>>,
    mut last: Local<String>,
) {
    let Ok(window) = windows.single() else {
        return;
    };
    let Some(draft) = &game.prematch else {
        return;
    };
    // The public lobby's queue and Rated/Unrated badge (LR-08).
    let badge = flow
        .as_deref()
        .and_then(crate::match_service::MatchServiceClient::match_badge);
    // Account and catalogue updates flow into the picker after sign-in.
    crate::passport::poll_account();
    crate::passport::poll_wallet();
    if let Some(stage) = party_stage.as_mut() {
        if matches!(
            draft.ranked_stage,
            Some(RankedDraftStage::Gathering | RankedDraftStage::Picking { .. })
        ) {
            stage.members.clear();
        } else {
            let mut preview_roster = draft.clone();
            if let (Some(choice), Some(local)) = (
                state.choice.as_ref(),
                preview_roster.players.iter_mut().find(|p| {
                    p.player_id == game.your_id
                        && (!p.locked || draft.ranked_stage == Some(RankedDraftStage::Loadout))
                }),
            ) {
                local.avatar = choice.avatar.clone();
                local.hero_class = choice.hero_class;
                local.handheld = choice.handheld.clone();
            }
            stage::sync_members(stage, &preview_roster, game.your_id);
        }
    }
    let catalogue = crate::passport::avatar_catalogue();
    let studio_available =
        crate::account_region::features().ekza && crate::passport::avatar_library_signed_in();
    // A ticking server clock must not tear down an active picker/drag.
    let mut render_snapshot = draft.clone();
    render_snapshot.remaining_ms = 0;
    render_snapshot.join_remaining_ms = None;
    let key = format!(
        "{}:{:?}:{:?}:{:?}:{}:{}:{}",
        serde_json::to_string(&render_snapshot).unwrap_or_default(),
        state.choice,
        state.desired_lock,
        state.notice,
        state.pending.is_some(),
        catalogue.revision,
        window.width()
    );
    let key = format!(
        "{key}:{:?}:{:?}:{}:{}:{}:{}:{badge:?}",
        state.picker_tab,
        state.role_filter,
        omoba_passport::weapon_store::snapshot().0,
        studio_available,
        window.height(),
        locale.as_ref().map_or(0, |locale| locale.generation())
    );
    let key = format!("{key}:{:?}", state.face_slot);
    if *last == key && !roots.is_empty() {
        return;
    }
    *last = key;
    for root in &roots {
        commands.entity(root).despawn();
    }
    for entry in &catalogue.entries {
        if let Some(path) = crate::passport::thumbnail_asset_path(&entry.avatar) {
            thumbnails
                .0
                .insert(entry.avatar.slug.clone(), assets.load(path));
        }
    }
    if draft.ranked_stage.is_some() {
        ranked::spawn(
            &mut commands,
            draft,
            game.your_id,
            &state,
            &thumbnails,
            &scroll,
            &catalogue.entries,
            studio_available,
            window,
            party_stage.as_deref(),
            &assets,
        );
        return;
    }
    let compact = window.height() < 500.0;
    let side = if compact { 32.0 } else { 28.0 };
    let available = window.width() - side * 2.0;
    let roster_width = (available * if compact { 0.51 } else { 0.56 }).min(740.0);
    let picker_width = available - roster_width - 12.0;
    let local = draft.players.iter().find(|p| p.player_id == game.your_id);
    let choice = state.choice.as_ref();
    let class = choice
        .map(|choice| choice.hero_class)
        .or_else(|| local.map(|local| local.hero_class))
        .unwrap_or_default();
    let locked = local.is_some_and(|p| p.locked);
    let lock_unavailable = !locked && class_pick_taken(draft, game.your_id, class);
    let message = state.notice.clone().unwrap_or_else(|| {
        if lock_unavailable {
            class_taken_notice(draft).into()
        } else {
            composition_warning(&draft.players, game.your_id)
        }
    });
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                right: Val::Px(0.0),
                top: Val::Px(0.0),
                bottom: Val::Px(0.0),
                flex_direction: FlexDirection::Column,
                padding: UiRect {
                    left: Val::Px(side),
                    right: Val::Px(side),
                    top: Val::Px(if compact { 12.0 } else { 24.0 }),
                    bottom: Val::Px(if compact { 20.0 } else { 24.0 }),
                },
                row_gap: Val::Px(8.0),
                ..default()
            },
            BackgroundColor(theme::BACKDROP),
            ZIndex(theme::SCREEN_Z),
            DespawnOnExit(AppScreen::Draft),
            DraftRoot,
            Name::new("DraftScreen"),
        ))
        .with_children(|root| {
            crate::ui::terrace::layer(root, "terrace.webp");
            crate::ui::terrace::layer(root, "sky-haze.png");
            root.spawn(Node {
                height: Val::Px(44.0),
                min_height: Val::Px(44.0),
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|header| {
                header
                    .spawn(Node {
                        flex_direction: FlexDirection::Column,
                        min_width: Val::Px(0.0),
                        max_width: Val::Px(((available - 180.0) * 0.5).max(120.0)),
                        overflow: Overflow::clip(),
                        ..default()
                    })
                    .with_children(|title| {
                        title.spawn(widgets::heading(
                            tr("draft.title"),
                            if compact { 20.0 } else { 28.0 },
                        ));
                        title.spawn((
                            widgets::label(
                                tr(if draft.unique_classes_across_teams {
                                    "draft.subtitle.ranked"
                                } else {
                                    "draft.subtitle"
                                }),
                                12.0,
                                theme::MUTED,
                            ),
                            TextLayout::justify(Justify::Left).with_linebreak(LineBreak::NoWrap),
                        ));
                    });
                header.spawn((
                    widgets::label("", if compact { 17.0 } else { 23.0 }, theme::GOLD),
                    SelectionClock,
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Percent(50.0),
                        width: Val::Px(160.0),
                        margin: UiRect::left(Val::Px(-80.0)),
                        ..default()
                    },
                    TextLayout::justify(Justify::Center).with_linebreak(LineBreak::NoWrap),
                    Name::new("DraftSelectionClock"),
                ));
                header
                    .spawn(Node {
                        column_gap: Val::Px(12.0),
                        align_items: AlignItems::Center,
                        ..default()
                    })
                    .with_children(|end| {
                        if let Some(badge) = &badge {
                            end.spawn((
                                widgets::label(badge, 13.0, theme::GOLD),
                                TextLayout::justify(Justify::Right)
                                    .with_linebreak(LineBreak::NoWrap),
                                Name::new("DraftQueueBadge"),
                            ));
                        }
                        action_button(
                            end,
                            tr("common.cancel"),
                            DraftAction::Leave,
                            "DraftCancel",
                            86.0,
                            false,
                            false,
                        );
                    });
            });
            root.spawn(Node {
                flex_grow: 1.0,
                min_height: Val::Px(0.0),
                column_gap: Val::Px(12.0),
                ..default()
            })
            .with_children(|body| {
                body.spawn(Node {
                    width: Val::Px(roster_width),
                    min_width: Val::Px(roster_width),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(4.),
                    height: Val::Percent(100.0),
                    ..default()
                })
                .with_children(|roster| {
                    stage::spawn_team_stage(
                        roster,
                        draft,
                        game.your_id,
                        party_stage.as_deref(),
                        &assets,
                        roster_width,
                        (window.height() - if compact { 184.0 } else { 152.0 }).max(114.0),
                        false,
                        compact,
                    );
                    if compact {
                        role_choices(
                            roster,
                            roster_width,
                            choice.map(|c| c.role).or_else(|| local.map(|p| p.role)),
                            locked,
                        );
                    }
                });
                body.spawn((
                    Node {
                        flex_grow: 1.0,
                        min_width: Val::Px(0.0),
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(5.0),
                        min_height: Val::Px(0.0),
                        overflow: Overflow::scroll_y(),
                        ..default()
                    },
                    ScrollPosition(Vec2::new(0.0, *scroll.0.get(&3).unwrap_or(&0.0))),
                    draft_pane(3),
                    Name::new("DraftPicker"),
                ))
                .with_children(|picker| {
                    if compact {
                        picker
                            .spawn(Node {
                                column_gap: Val::Px(4.0),
                                flex_shrink: 0.0,
                                ..default()
                            })
                            .with_children(|tabs| {
                                for (tab, key, id) in [
                                    (PickerTab::Classes, "team.gallery.heroes", "DraftTabClasses"),
                                    (PickerTab::Avatars, "draft.tab.avatars", "DraftTabAvatars"),
                                    (PickerTab::Weapons, "collection.weapons", "DraftTabWeapons"),
                                ] {
                                    action_button(
                                        tabs,
                                        tr(key),
                                        DraftAction::Picker(tab),
                                        id,
                                        (picker_width - 12.0) / 4.0,
                                        false,
                                        state.picker_tab == tab,
                                    );
                                }
                                let next = match state.role_filter {
                                    None => Some(Role::ALL[0]),
                                    Some(r) => Role::ALL
                                        .iter()
                                        .position(|v| *v == r)
                                        .and_then(|i| Role::ALL.get(i + 1).copied()),
                                };
                                let title = match state.role_filter {
                                    None => tr("team.practice.all"),
                                    Some(Role::Carry) => tr("team.practice.adc"),
                                    Some(role) => data::role(role),
                                };
                                action_button(
                                    tabs,
                                    title,
                                    DraftAction::Filter(next),
                                    "DraftCycleFilter",
                                    (picker_width - 12.) / 4.,
                                    false,
                                    state.role_filter.is_some(),
                                );
                            });
                    }
                    if let Some(class) = choice
                        .map(|choice| choice.hero_class)
                        .or_else(|| local.map(|player| player.hero_class))
                        && (!compact || state.picker_tab == PickerTab::Weapons)
                    {
                        use super::collection::HandheldGroup;
                        let choices = super::collection::handheld_choices(class);
                        let hero_name = data::hero_name(class);
                        picker.spawn(widgets::label(
                            &trf("draft.weapons_for", &[("hero", &hero_name)]),
                            12.0,
                            theme::MUTED,
                        ));
                        if let Some(status) = choice
                            .and_then(|choice| super::collection::handheld_status(&choice.handheld))
                        {
                            picker.spawn((
                                widgets::label(status, 12.0, theme::GOLD),
                                Name::new("DraftWeaponStatus"),
                            ));
                        }
                        // Author, licence and attribution of the chosen Ekza
                        // item. The attribution keeps at most two lines so the
                        // weapon rows stay in view; Collection shows it whole.
                        let chosen = choice
                            .and_then(|c| choices.iter().find(|item| item.value == c.handheld));
                        if let Some(credit) = chosen.and_then(|item| item.credit.as_deref()) {
                            picker.spawn((
                                widgets::label(credit, 11.0, theme::MUTED),
                                Name::new("DraftWeaponCredit"),
                            ));
                        }
                        if let Some(attribution) =
                            chosen.and_then(|item| item.attribution.as_deref())
                        {
                            picker.spawn((
                                widgets::label(attribution, 10.5, theme::MUTED),
                                Node {
                                    max_height: Val::Px(28.0),
                                    overflow: Overflow::clip(),
                                    flex_shrink: 0.0,
                                    ..default()
                                },
                                Name::new("DraftWeaponAttribution"),
                            ));
                        }
                        let owned = studio_available
                            && choices.iter().any(|c| c.group == HandheldGroup::Library);
                        if owned {
                            picker.spawn((
                                widgets::label(tr("collection.weapons_library"), 12.0, theme::GOLD),
                                Name::new("DraftWeaponLibraryHeading"),
                            ));
                        }
                        // "My Ekza library" on its own row, then everything else.
                        for library in [true, false] {
                            if library && !owned {
                                continue;
                            }
                            picker
                                .spawn(Node {
                                    flex_wrap: FlexWrap::Wrap,
                                    column_gap: Val::Px(4.0),
                                    row_gap: Val::Px(4.0),
                                    max_height: Val::Px(84.0),
                                    overflow: Overflow::scroll_y(),
                                    // A scroll container has no content
                                    // minimum: in the overflowing desktop
                                    // picker it would shrink to nothing.
                                    flex_shrink: 0.0,
                                    ..default()
                                })
                                .with_children(|row| {
                                    for item in choices
                                        .iter()
                                        .filter(|c| (c.group == HandheldGroup::Library) == library)
                                    {
                                        let selected =
                                            choice.is_some_and(|c| c.handheld == item.value);
                                        action_button(
                                            row,
                                            &item.name,
                                            DraftAction::Handheld(item.value.clone()),
                                            &format!("Draft-{}", item.id), // i18n-allow: stable ECS/test identity, never displayed
                                            (picker_width - 8.0) / 3.0,
                                            false,
                                            selected,
                                        );
                                    }
                                });
                        }
                    }
                    if !compact || state.picker_tab == PickerTab::Classes {
                        let classes: Vec<_> = HeroClass::ALL
                            .into_iter()
                            .filter(|h| state.role_filter.is_none_or(|r| r == h.primary_role()))
                            .collect();
                        let grid = crate::ui::portrait_grid::PortraitGrid::new(
                            picker_width,
                            4.,
                            78.,
                            classes.len(),
                            if compact { 4 } else { 5 },
                        );
                        picker
                            .spawn(Node {
                                flex_shrink: 0.0,
                                column_gap: Val::Px(4.),
                                row_gap: Val::Px(4.),
                                flex_wrap: FlexWrap::Wrap,
                                ..default()
                            })
                            .with_children(|tiles| {
                                for (index, class) in classes.into_iter().enumerate() {
                                    let taken = class_pick_taken(draft, game.your_id, class);
                                    ranked::hero_portrait(
                                        tiles,
                                        class,
                                        &thumbnails,
                                        grid.basis(index),
                                        if compact { 78. } else { 94. },
                                        choice.is_some_and(|c| c.hero_class == class),
                                        locked || taken,
                                        taken,
                                    );
                                }
                            });
                        if !compact {
                            role_choices(picker, picker_width, choice.map(|c| c.role), locked);
                        }
                    }
                    if !compact || state.picker_tab == PickerTab::Avatars {
                        picker
                            .spawn((
                                Node {
                                    flex_grow: 1.0,
                                    min_height: Val::Px(if compact { 192.0 } else { 100.0 }),
                                    flex_shrink: 0.0,
                                    flex_direction: FlexDirection::Column,
                                    overflow: Overflow::scroll_y(),
                                    row_gap: Val::Px(6.0),
                                    ..default()
                                },
                                ScrollPosition(Vec2::new(0.0, *scroll.0.get(&1).unwrap_or(&0.0))),
                                draft_pane(1),
                                Name::new("DraftAvatarCatalogue"),
                            ))
                            .with_children(|avatars| {
                                let eligible = crate::team::eligible_skins(
                                    class,
                                    studio_available,
                                    catalogue
                                        .entries
                                        .iter()
                                        .map(|entry| entry.avatar.slug.as_str()),
                                    |slug| crate::team::combat_avatar_available(class, slug),
                                );
                                for &defaults in
                                    super::collection::avatar_sections(studio_available)
                                {
                                    let entries = catalogue
                                        .entries
                                        .iter()
                                        .filter(|entry| {
                                            (entry.avatar.slug == class.default_avatar_slug())
                                                == defaults
                                                && eligible.contains(&entry.avatar.slug.as_str())
                                        })
                                        .collect::<Vec<_>>();
                                    if entries.is_empty() {
                                        continue;
                                    }
                                    avatars.spawn((
                                        widgets::label(
                                            if defaults {
                                                tr("draft.avatars.included")
                                            } else {
                                                tr("draft.avatars.studio")
                                            },
                                            12.0,
                                            theme::GOLD,
                                        ),
                                        Name::new(if defaults {
                                            "DraftIncludedHeading"
                                        } else {
                                            "DraftStudioHeading"
                                        }),
                                    ));
                                    avatars
                                        .spawn(Node {
                                            flex_wrap: FlexWrap::Wrap,
                                            column_gap: Val::Px(6.0),
                                            row_gap: Val::Px(6.0),
                                            ..default()
                                        })
                                        .with_children(|tiles| {
                                            let grid = crate::ui::portrait_grid::PortraitGrid::new(
                                                picker_width,
                                                6.,
                                                78.,
                                                entries.len(),
                                                6,
                                            );
                                            for (index, entry) in entries.into_iter().enumerate() {
                                                let selected = choice.is_some_and(|c| {
                                                    c.avatar.as_deref() == Some(&entry.avatar.slug)
                                                });
                                                let style = ButtonStyle {
                                                    kind: ButtonKind::Tile,
                                                    selected,
                                                };
                                                tiles
                                                    .spawn((
                                                        Button,
                                                        Node {
                                                            width: Val::Px(grid.basis(index)),
                                                            min_width: Val::ZERO,
                                                            flex_grow: 1.,
                                                            height: Val::Px(78.0),
                                                            min_height: Val::Px(78.0),
                                                            flex_shrink: 0.0,
                                                            flex_direction: FlexDirection::Column,
                                                            align_items: AlignItems::Center,
                                                            justify_content: JustifyContent::Center,
                                                            border: UiRect::all(Val::Px(1.0)),
                                                            border_radius: BorderRadius::all(
                                                                Val::Px(6.0),
                                                            ),
                                                            padding: UiRect::all(Val::Px(4.0)),
                                                            overflow: Overflow::clip(),
                                                            ..default()
                                                        },
                                                        BackgroundColor(style.idle_color()),
                                                        BorderColor::all(if selected {
                                                            theme::GOLD
                                                        } else {
                                                            theme::PANEL_EDGE
                                                        }),
                                                        style,
                                                        UiAction(DraftAction::Avatar(
                                                            entry.avatar.slug.clone(),
                                                        )),
                                                        TestId::new(format!(
                                                            "DraftAvatar-{}",
                                                            entry.avatar.slug
                                                        )),
                                                    ))
                                                    .with_children(|tile| {
                                                        if let Some(image) =
                                                            thumbnails.0.get(&entry.avatar.slug)
                                                        {
                                                            tile.spawn((
                                                                ImageNode::new(image.clone()),
                                                                Node {
                                                                    width: Val::Px(44.0),
                                                                    height: Val::Px(44.0),
                                                                    flex_shrink: 0.0,
                                                                    ..default()
                                                                },
                                                            ));
                                                        }
                                                        tile.spawn((
                                                            widgets::label(
                                                                &entry.avatar.display_name,
                                                                11.0,
                                                                theme::IVORY,
                                                            ),
                                                            TextLayout::justify(Justify::Center)
                                                                .with_linebreak(LineBreak::NoWrap),
                                                        ));
                                                    });
                                            }
                                        });
                                }
                            });
                    }
                });
            });
            root.spawn(Node {
                min_height: Val::Px(44.0),
                height: Val::Px(44.0),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceBetween,
                column_gap: Val::Px(12.0),
                ..default()
            })
            .with_children(|footer| {
                footer.spawn((
                    widgets::label(
                        &message,
                        12.0,
                        if state.notice.is_some() {
                            theme::GOLD
                        } else {
                            theme::MUTED
                        },
                    ),
                    Node {
                        flex_grow: 1.0,
                        min_width: Val::Px(0.0),
                        max_height: Val::Px(44.0),
                        overflow: Overflow::clip(),
                        ..default()
                    },
                    Name::new("DraftNotice"),
                ));
                if !locked {
                    face_controls(footer, &state);
                }
                let button = action_button(
                    footer,
                    if state.pending.is_some() {
                        tr("draft.button.syncing")
                    } else if locked {
                        tr("draft.button.unlock")
                    } else {
                        tr("draft.button.lock_in")
                    },
                    DraftAction::Lock,
                    "DraftLock",
                    132.0,
                    !locked,
                    false,
                );
                if lock_unavailable {
                    footer.commands().entity(button).insert(Pressable {
                        disabled: true,
                        ..default()
                    });
                }
            });
        });
}

#[derive(Component)]
struct SelectionClock;

fn update_selection_clock(
    game: Res<GameStateSnapshot>,
    mut clocks: Query<&mut Text, With<SelectionClock>>,
) {
    let Some(draft) = &game.prematch else {
        return;
    };
    let value = if draft.remaining_ms == 0
        && matches!(draft.ranked_stage, None | Some(RankedDraftStage::Gathering))
    {
        draft.join_remaining_ms.map_or_else(
            || tr("draft.timer.gathering").to_owned(),
            |ms| {
                trf(
                    "draft.timer.join_remaining",
                    &[("seconds", &ms.div_ceil(1000))],
                )
            },
        )
    } else {
        let key = match draft.ranked_stage {
            Some(RankedDraftStage::Picking { .. }) => "draft.ranked.turn_clock",
            Some(RankedDraftStage::Loadout) => "draft.ranked.loadout_clock",
            _ => "draft.timer.remaining",
        };
        trf(key, &[("seconds", &draft.remaining_ms.div_ceil(1000))])
    };
    for mut text in &mut clocks {
        if text.0 != value {
            text.0.clone_from(&value);
        }
    }
}

/// Rebuilt panes reopen at the offset they had (`render_draft` and the
/// loading screen read the memory); `ui::scroll` moves them.
fn remember_scroll(
    screen: Res<State<AppScreen>>,
    panels: Query<(&DraftScroll, &ComputedNode, &ScrollPosition)>,
    mut memory: ResMut<DraftScrollMemory>,
) {
    if !matches!(screen.get(), AppScreen::Draft | AppScreen::Loading) {
        return;
    }
    for (pane, node, position) in &panels {
        // Rebuilt panels keep their stable pane ID but have no measured size
        // until layout runs; keep the saved offset until then.
        if node.size().min_element() <= 0.0 {
            continue;
        }
        let offset = position.y.clamp(0.0, crate::ui::scroll::max_offset(node));
        if memory.0.get(&pane.0) != Some(&offset) {
            memory.0.insert(pane.0, offset);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::input::touch::{TouchInput, TouchPhase};

    #[test]
    fn scroll_gesture_survives_panel_replacement_and_unmeasured_rebuild_frame() {
        let mut app = App::new();
        app.insert_resource(State::new(AppScreen::Loading))
            .init_resource::<DraftScrollMemory>()
            .add_message::<TouchInput>()
            .add_systems(
                Update,
                (crate::ui::scroll::scroll_areas, remember_scroll).chain(),
            );
        let window = app
            .world_mut()
            .spawn((Window::default(), PrimaryWindow))
            .id();
        let measured = || ComputedNode {
            size: Vec2::new(200.0, 100.0),
            content_size: Vec2::new(200.0, 600.0),
            inverse_scale_factor: 1.0,
            ..default()
        };
        let old_panel = app
            .world_mut()
            .spawn((
                draft_pane(2),
                measured(),
                UiGlobalTransform::default(),
                ScrollPosition::default(),
            ))
            .id();
        for (phase, y) in [(TouchPhase::Started, 20.0), (TouchPhase::Moved, -10.0)] {
            app.world_mut().write_message(TouchInput {
                id: 5,
                phase,
                position: Vec2::new(0.0, y),
                window,
                force: None,
            });
        }
        app.update();
        assert_eq!(
            app.world().get::<ScrollPosition>(old_panel).unwrap().0.y,
            30.0
        );
        app.world_mut().despawn(old_panel);
        let new_panel = app
            .world_mut()
            .spawn((
                draft_pane(2),
                ComputedNode::default(),
                UiGlobalTransform::default(),
                ScrollPosition(Vec2::new(0.0, 30.0)),
            ))
            .id();
        app.world_mut().write_message(TouchInput {
            id: 5,
            phase: TouchPhase::Moved,
            position: Vec2::new(0.0, -30.0),
            window,
            force: None,
        });
        app.update();
        assert_eq!(app.world().resource::<DraftScrollMemory>().0[&2], 30.0);
        app.world_mut().entity_mut(new_panel).insert(measured());
        app.world_mut().write_message(TouchInput {
            id: 5,
            phase: TouchPhase::Moved,
            position: Vec2::new(0.0, -60.0),
            window,
            force: None,
        });
        app.update();
        assert_eq!(
            app.world().get::<ScrollPosition>(new_panel).unwrap().0.y,
            80.0
        );
        assert_eq!(app.world().resource::<DraftScrollMemory>().0[&2], 80.0);
        app.world_mut().write_message(TouchInput {
            id: 5,
            phase: TouchPhase::Ended,
            position: Vec2::new(0.0, -60.0),
            window,
            force: None,
        });
        app.update();
        app.world_mut().write_message(TouchInput {
            id: 6,
            phase: TouchPhase::Started,
            position: Vec2::new(0.0, 20.0),
            window,
            force: None,
        });
        app.world_mut().write_message(TouchInput {
            id: 6,
            phase: TouchPhase::Moved,
            position: Vec2::new(0.0, 10.0),
            window,
            force: None,
        });
        app.update();
        assert_eq!(
            app.world().get::<ScrollPosition>(new_panel).unwrap().0.y,
            90.0
        );
    }

    fn request_app() -> App {
        let mut app = App::new();
        let mut game = GameStateSnapshot {
            your_id: 7,
            ..default()
        };
        game.meta.server_epoch = 10;
        game.meta.match_id = 3;
        game.prematch = Some(shared::prematch::PrematchSnapshot {
            unique_classes_across_teams: false,
            ranked_stage: None,
            join_remaining_ms: None,
            generation: 4,
            phase: PrematchPhase::Draft,
            remaining_ms: 0,
            needed: 1,
            last_request_id: 0,
            error: None,
            players: vec![DraftPlayer {
                handheld: Default::default(),
                player_id: 7,
                nickname: "Local".into(),
                team: shared::map::Team::Green,
                character: CharacterChoice::default(),
                hero_class: HeroClass::Warrior,
                avatar: None,
                sprite_character: None,
                role: Role::Mid,
                is_bot: false,
                bot_persona: None,
                locked: false,
                loaded: false,
            }],
        });
        app.insert_resource(game)
            .insert_resource(ClientSession::admitted_for_test())
            .init_resource::<DraftClient>()
            .init_resource::<ClientSessionId>()
            .init_resource::<Time<Real>>()
            .add_message::<NetworkCommand>()
            .add_systems(Update, (sync_draft, send_requests).chain());
        app.update();
        app
    }

    fn drain_requests(app: &mut App) -> Vec<PrematchRequest> {
        app.world_mut()
            .resource_mut::<Messages<NetworkCommand>>()
            .drain()
            .filter_map(|command| {
                if let NetworkCommand::Prematch(request) = command {
                    Some(request)
                } else {
                    None
                }
            })
            .collect()
    }

    #[test]
    fn ranked_client_only_confirms_on_its_own_turn() {
        let mut app = request_app();
        let set_picker = |app: &mut App, player_id| {
            app.world_mut()
                .resource_mut::<GameStateSnapshot>()
                .prematch
                .as_mut()
                .unwrap()
                .ranked_stage = Some(RankedDraftStage::Picking { player_id });
            app.update();
        };
        set_picker(&mut app, 8);
        app.world_mut().resource_mut::<DraftClient>().desired_lock = Some(true);
        app.update();
        assert!(drain_requests(&mut app).is_empty());
        set_picker(&mut app, 7);
        app.world_mut().resource_mut::<DraftClient>().desired_lock = Some(true);
        app.update();
        assert!(matches!(
            drain_requests(&mut app).as_slice(),
            [PrematchRequest {
                action: PrematchAction::Lock { locked: true },
                ..
            }]
        ));
    }

    #[test]
    fn ranked_loading_discards_unacknowledged_cosmetics_and_can_signal_ready() {
        let mut app = request_app();
        {
            let mut game = app.world_mut().resource_mut::<GameStateSnapshot>();
            let draft = game.prematch.as_mut().unwrap();
            draft.ranked_stage = Some(RankedDraftStage::Loadout);
            draft.players[0].locked = true;
            draft.players[0].avatar = Some(HeroClass::Warrior.default_avatar_slug().into());
        }
        app.update();
        {
            let mut state = app.world_mut().resource_mut::<DraftClient>();
            state.choice.as_mut().unwrap().handheld =
                shared::handheld::HandheldSelection::Item("forge-sword".into());
        }
        app.update();
        assert!(matches!(
            drain_requests(&mut app).as_slice(),
            [PrematchRequest {
                action: PrematchAction::Select {
                    hero_class: HeroClass::Warrior,
                    ..
                },
                ..
            }]
        ));
        assert!(app.world().resource::<DraftClient>().pending.is_some());
        {
            let mut game = app.world_mut().resource_mut::<GameStateSnapshot>();
            let draft = game.prematch.as_mut().unwrap();
            draft.ranked_stage = None;
            draft.phase = PrematchPhase::Loading;
        }
        app.world_mut()
            .resource_mut::<DraftClient>()
            .request_loaded();
        app.update();
        assert!(matches!(
            drain_requests(&mut app).as_slice(),
            [PrematchRequest {
                action: PrematchAction::Loaded,
                ..
            }]
        ));
    }

    /// Every prematch request the app has sent, in the order it sent them.
    ///
    /// A test that drives several updates must not look for a request in
    /// `Messages<NetworkCommand>` afterwards. With `TimePlugin` in the app Bevy
    /// swaps the message buffers after a fixed-timestep tick, so how many updates
    /// a message survives depends on how long those updates took, and a loaded
    /// machine drops it before the test looks. The game reads the messages every
    /// frame; so does this recorder.
    #[derive(Resource, Default)]
    struct SentRequests(Vec<PrematchRequest>);

    fn record_requests(
        mut commands: MessageReader<NetworkCommand>,
        mut sent: ResMut<SentRequests>,
    ) {
        for command in commands.read() {
            if let NetworkCommand::Prematch(request) = command {
                sent.0.push(request.clone());
            }
        }
    }

    /// The draft screen laid out by Bevy's UI in a `width`x`height` window.
    fn draft_ui_app(profile: crate::platform::UiProfile, width: f32, height: f32) -> (App, Entity) {
        use bevy::camera::{ComputedCameraValues, RenderTargetInfo};
        let mut app = request_app();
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
        ))
        .init_resource::<Assets<bevy::mesh::Mesh>>()
        .init_resource::<Assets<bevy::mesh::skinning::SkinnedMeshInverseBindposes>>()
        .init_resource::<Assets<TextureAtlasLayout>>()
        .init_resource::<DraftScrollMemory>()
        .init_resource::<AvatarThumbnails>()
        .insert_resource(crate::ui::UiPlatform(profile))
        .init_resource::<crate::ui::GestureEpoch>()
        .init_resource::<SentRequests>()
        .add_message::<SessionUiCommand>()
        .add_ui_action::<DraftAction>()
        .add_systems(Update, record_requests.after(send_requests))
        .add_systems(
            Update,
            crate::ui::gesture::recognize_presses.before(UiSet::Dispatch),
        )
        .add_systems(
            Update,
            draft_actions
                .after(UiSet::Dispatch)
                .after(sync_draft)
                .before(send_requests),
        )
        .add_systems(
            Update,
            (render_draft, update_selection_clock)
                .chain()
                .after(draft_actions),
        );
        let mut window = Window {
            focused: true,
            ..default()
        };
        window.resolution.set_scale_factor_override(Some(1.0));
        window.resolution.set(width, height);
        let window = app.world_mut().spawn((window, PrimaryWindow)).id();
        app.world_mut().spawn((
            Camera2d,
            Camera {
                computed: ComputedCameraValues {
                    target_info: Some(RenderTargetInfo {
                        physical_size: UVec2::new(width as u32, height as u32),
                        scale_factor: 1.0,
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
        (app, window)
    }

    #[test]
    fn phone_avatar_picker_has_visible_tiles_and_raw_taps_switch_tabs_and_select() {
        use bevy::input::touch::{TouchInput, TouchPhase};
        let (mut app, window) = draft_ui_app(crate::platform::UiProfile::Mobile, 852.0, 393.0);
        {
            let mut game = app.world_mut().resource_mut::<GameStateSnapshot>();
            let draft = game.prematch.as_mut().unwrap();
            draft.generation += 1;
            draft.players[0].hero_class = HeroClass::Warden;
        }
        app.update();
        let tap = |app: &mut App, id: &str| {
            let button = crate::ui::test_id::harness::find(app.world_mut(), id).unwrap();
            let node = app.world().get::<ComputedNode>(button).unwrap();
            let transform = app.world().get::<UiGlobalTransform>(button).unwrap();
            let rect = crate::ui::gesture::logical_ui_rect(
                node,
                transform,
                app.world().get::<bevy::ui::CalculatedClip>(button),
                1.0,
            );
            assert!(
                rect.width() >= 40.0 && rect.height() >= 40.0,
                "clipped {id}: {rect:?}"
            );
            assert!(rect.min.y >= 0.0 && rect.max.y <= 393.0);
            let position = rect.center();
            for phase in [TouchPhase::Started, TouchPhase::Ended] {
                app.world_mut().write_message(TouchInput {
                    window,
                    id: 77,
                    phase,
                    position,
                    force: None,
                });
                app.update();
            }
            for _ in 0..3 {
                app.update();
            }
        };
        let clock = app
            .world_mut()
            .query::<(Entity, &Name)>()
            .iter(app.world())
            .find(|(_, name)| name.as_str() == "DraftSelectionClock")
            .unwrap()
            .0;
        let center = app
            .world()
            .get::<UiGlobalTransform>(clock)
            .unwrap()
            .translation
            .x;
        assert!((center - 426.0).abs() <= 0.5, "draft clock at {center}");
        assert!(!app.world().get::<Text>(clock).unwrap().0.is_empty());
        tap(&mut app, "DraftTabClasses");
        assert_eq!(
            app.world().resource::<DraftClient>().picker_tab,
            PickerTab::Classes
        );
        assert!(crate::ui::test_id::harness::find(app.world_mut(), "DraftClass-mage").is_some());
        tap(&mut app, "DraftTabAvatars");
        let slug = crate::passport::default_avatars()
            .into_iter()
            .find(|avatar| crate::team::combat_avatar_available(HeroClass::Warden, &avatar.slug))
            .unwrap()
            .slug
            .clone();
        tap(&mut app, &format!("DraftAvatar-{slug}"));
        assert_eq!(
            app.world()
                .resource::<DraftClient>()
                .choice
                .as_ref()
                .unwrap()
                .avatar
                .as_deref(),
            Some(slug.as_str())
        );
        assert!(app.world().resource::<SentRequests>().0.is_empty());
    }

    /// At 1280x720 the picker overflows and scrolls. The weapon rows are
    /// scroll containers themselves, so without `flex_shrink: 0` they were
    /// squeezed to no height and no weapon could be picked in the draft.
    #[test]
    fn desktop_weapon_rows_keep_their_height_at_1280x720() {
        let (mut app, _) = draft_ui_app(crate::platform::UiProfile::Desktop, 1280.0, 720.0);
        assert!(
            crate::ui::test_id::harness::find(app.world_mut(), "Draft-Handheld-empty").is_none()
        );
        for id in ["Draft-Handheld-default", "Draft-Handheld-forge-sword"] {
            let button = crate::ui::test_id::harness::find(app.world_mut(), id)
                .unwrap_or_else(|| panic!("{id} missing"));
            let node = app.world().get::<ComputedNode>(button).unwrap();
            let transform = app.world().get::<UiGlobalTransform>(button).unwrap();
            let rect = crate::ui::gesture::logical_ui_rect(
                node,
                transform,
                app.world().get::<bevy::ui::CalculatedClip>(button),
                1.0,
            );
            assert!(
                rect.width() >= 40.0 && rect.height() >= 24.0,
                "{id} squeezed to {rect:?}"
            );
            assert!(rect.min.y >= 0.0 && rect.max.y <= 720.0, "{id} at {rect:?}");
        }
    }

    #[test]
    fn avatar_picker_keeps_the_class_default_and_is_guarded_after_lock() {
        let mut app = request_app();
        app.add_message::<Activated<DraftAction>>()
            .add_message::<SessionUiCommand>()
            .add_systems(
                Update,
                draft_actions.after(sync_draft).before(send_requests),
            );
        {
            let mut game = app.world_mut().resource_mut::<GameStateSnapshot>();
            let draft = game.prematch.as_mut().unwrap();
            draft.generation += 1;
            draft.players[0].hero_class = HeroClass::Warden;
        }
        app.update();
        let slug = crate::passport::default_avatars()
            .into_iter()
            .find(|avatar| crate::team::combat_avatar_available(HeroClass::Warden, &avatar.slug))
            .unwrap()
            .slug
            .clone();
        app.world_mut().write_message(Activated {
            action: DraftAction::Avatar(slug.clone()),
            source: Entity::PLACEHOLDER,
        });
        app.update();
        assert!(drain_requests(&mut app).is_empty());
        assert_eq!(
            app.world()
                .resource::<DraftClient>()
                .choice
                .as_ref()
                .unwrap()
                .avatar
                .as_ref(),
            Some(&slug)
        );
        {
            let mut game = app.world_mut().resource_mut::<GameStateSnapshot>();
            let draft = game.prematch.as_mut().unwrap();
            draft.players[0].avatar = Some(slug.clone());
            draft.players[0].locked = true;
        }
        app.update();
        app.world_mut().write_message(Activated {
            action: DraftAction::Avatar("missing-avatar".into()),
            source: Entity::PLACEHOLDER,
        });
        app.update();
        assert!(drain_requests(&mut app).is_empty());
        assert_eq!(
            app.world()
                .resource::<DraftClient>()
                .choice
                .as_ref()
                .unwrap()
                .avatar
                .as_ref(),
            Some(&slug)
        );
        assert_eq!(
            app.world().resource::<DraftClient>().notice.as_deref(),
            Some(tr("draft.notice.unlock_first"))
        );
    }

    #[test]
    fn picking_a_class_proposes_its_role_but_keeps_a_deliberate_one() {
        let mut choice = Choice {
            handheld: Default::default(),
            character: CharacterChoice::default(),
            hero_class: HeroClass::Mage,
            avatar: None,
            sprite_character: None,
            role: Role::Mid,
        };
        choice.pick_class(HeroClass::Warden, Default::default());
        assert_eq!(choice.role, Role::Jungle);
        choice.role = Role::Support;
        choice.pick_class(HeroClass::Warrior, Default::default());
        assert_eq!(
            (choice.hero_class, choice.role),
            (HeroClass::Warrior, Role::Support)
        );
    }

    #[test]
    fn draft_switches_class_appearance_before_ack_and_keeps_newer_input() {
        let mut app = request_app();
        app.add_message::<Activated<DraftAction>>()
            .add_message::<SessionUiCommand>()
            .add_systems(
                Update,
                draft_actions.after(sync_draft).before(send_requests),
            );

        let submit = |app: &mut App, class| {
            app.world_mut().write_message(Activated {
                action: DraftAction::Class(class),
                source: Entity::PLACEHOLDER,
            });
            app.update();
            let state = app.world().resource::<DraftClient>();
            let choice = state.choice.as_ref().unwrap();
            assert_eq!(choice.hero_class, class);
            assert_eq!(choice.avatar.as_deref(), Some(class.default_avatar_slug()));
            drain_requests(app)
        };
        let accept = |app: &mut App, request: &PrematchRequest, expected| {
            let PrematchAction::Select {
                hero_class,
                avatar,
                role,
                ..
            } = &request.action
            else {
                panic!("expected class selection")
            };
            assert_eq!(*hero_class, expected);
            assert_eq!(avatar.as_deref(), Some(hero_class.default_avatar_slug()));
            {
                let mut game = app.world_mut().resource_mut::<GameStateSnapshot>();
                let draft = game.prematch.as_mut().unwrap();
                draft.last_request_id = request.request_id;
                draft.players[0].hero_class = *hero_class;
                draft.players[0].avatar = avatar.clone();
                draft.players[0].role = *role;
            }
            app.update();
            drain_requests(app)
        };

        let mage = submit(&mut app, HeroClass::Mage);
        assert_eq!(mage.len(), 1);
        assert!(submit(&mut app, HeroClass::Ranger).is_empty());
        let ranger = accept(&mut app, &mage[0], HeroClass::Mage);
        assert_eq!(ranger.len(), 1);
        assert!(accept(&mut app, &ranger[0], HeroClass::Ranger).is_empty());
        let state = app.world().resource::<DraftClient>();
        assert!(state.pending.is_none());
        assert_eq!(
            state.choice.as_ref().unwrap().avatar.as_deref(),
            Some(HeroClass::Ranger.default_avatar_slug())
        );
    }

    #[test]
    fn ranked_rejection_of_an_older_pick_keeps_the_newer_free_pick() {
        let mut app = request_app();
        app.add_message::<Activated<DraftAction>>()
            .add_message::<SessionUiCommand>()
            .add_systems(
                Update,
                draft_actions.after(sync_draft).before(send_requests),
            );
        {
            let mut game = app.world_mut().resource_mut::<GameStateSnapshot>();
            let draft = game.prematch.as_mut().unwrap();
            draft.unique_classes_across_teams = true;
            draft.players.push(DraftPlayer {
                player_id: 8,
                hero_class: HeroClass::Mage,
                team: shared::map::Team::Blue,
                ..draft.players[0].clone()
            });
        }
        let pick = |app: &mut App, class| {
            app.world_mut().write_message(Activated {
                action: DraftAction::Class(class),
                source: Entity::PLACEHOLDER,
            });
            app.update();
            drain_requests(app)
        };
        let mage = pick(&mut app, HeroClass::Mage);
        assert_eq!(mage.len(), 1);
        assert!(pick(&mut app, HeroClass::Ranger).is_empty());
        {
            let mut game = app.world_mut().resource_mut::<GameStateSnapshot>();
            let draft = game.prematch.as_mut().unwrap();
            draft.last_request_id = mage[0].request_id;
            draft.error = Some("hero_taken_ranked".into());
            draft.players[1].locked = true;
        }
        app.update();
        assert!(matches!(
            drain_requests(&mut app).as_slice(),
            [PrematchRequest {
                action: PrematchAction::Select {
                    hero_class: HeroClass::Ranger,
                    ..
                },
                ..
            }]
        ));
    }

    #[test]
    fn countdown_ack_saves_only_a_weapon_confirmed_by_the_server() {
        use shared::handheld::HandheldSelection;
        let sword = HandheldSelection::Item("forge-sword".into());
        for confirmed in [HandheldSelection::ClassDefault, sword.clone()] {
            let mut app = request_app();
            app.insert_resource(crate::team::TeamSelection {
                hero_class: HeroClass::Warrior,
                ..default()
            });
            app.world_mut()
                .resource_mut::<DraftClient>()
                .choice
                .as_mut()
                .unwrap()
                .handheld = sword.clone();
            app.update();
            let requests = drain_requests(&mut app);
            assert_eq!(requests.len(), 1);
            {
                let mut game = app.world_mut().resource_mut::<GameStateSnapshot>();
                let draft = game.prematch.as_mut().unwrap();
                draft.last_request_id = requests[0].request_id;
                draft.players[0].handheld = confirmed.clone();
                draft.phase = PrematchPhase::Countdown;
            }
            app.update();
            assert_eq!(
                app.world()
                    .resource::<crate::team::TeamSelection>()
                    .effective_handheld(),
                confirmed
            );
        }
    }

    /// A prematch reset code shows its text in the player's language; a
    /// server-authored sentence stays as sent.
    #[test]
    fn server_error_codes_are_localized_and_sentences_stay() {
        if crate::i18n::testing::isolated(
            "frontend::draft::tests::server_error_codes_are_localized_and_sentences_stay",
        ) {
            return;
        }
        use crate::i18n::{I18nPlugin, LocaleId};
        let mut app = App::new();
        app.add_plugins(I18nPlugin::default());
        assert_eq!(
            error_text("roster_changed"),
            "The roster changed. Check your team and lock in again."
        );
        assert_eq!(error_text("Selection unavailable"), "Selection unavailable");
        assert_eq!(error_text("unknown_code"), "unknown_code");
        app.world_mut()
            .resource_mut::<Locale>()
            .set(LocaleId::parse("ru").unwrap());
        assert_eq!(
            error_text("loading_timeout"),
            "Не все игроки загрузились вовремя. Подтвердите выбор снова или выйдите."
        );
        assert_eq!(
            error_text("start_timeout"),
            "Старт матча занял слишком долго. Подтвердите выбор снова или выйдите."
        );
        // The footer shows the code's text once the server answers with it.
        let mut app = request_app();
        app.world_mut()
            .resource_mut::<DraftClient>()
            .choice
            .as_mut()
            .unwrap()
            .hero_class = HeroClass::Mage;
        app.update();
        let sent = drain_requests(&mut app);
        {
            let mut game = app.world_mut().resource_mut::<GameStateSnapshot>();
            let draft = game.prematch.as_mut().unwrap();
            draft.last_request_id = sent[0].request_id;
            draft.error = Some("roster_changed".into());
        }
        app.update();
        assert_eq!(
            app.world().resource::<DraftClient>().notice.as_deref(),
            Some("Состав изменился. Проверьте команду и подтвердите выбор снова.")
        );
    }

    #[test]
    fn draft_class_change_clears_an_incompatible_weapon_and_ignores_stale_presses() {
        use shared::handheld::HandheldSelection;
        let mut app = request_app();
        app.add_message::<Activated<DraftAction>>()
            .add_message::<SessionUiCommand>()
            .add_systems(
                Update,
                draft_actions.after(sync_draft).before(send_requests),
            );
        let sword = HandheldSelection::Item("forge-sword".into());
        for action in [
            DraftAction::Handheld(sword.clone()),
            DraftAction::Class(HeroClass::Wildspark),
            DraftAction::Handheld(HandheldSelection::Unequipped),
        ] {
            app.world_mut().write_message(Activated {
                action,
                source: Entity::PLACEHOLDER,
            });
        }
        app.update();
        let requests = drain_requests(&mut app);
        assert!(matches!(
            requests.as_slice(),
            [PrematchRequest {
                action: PrematchAction::Select {
                    hero_class: HeroClass::Wildspark,
                    handheld: HandheldSelection::ClassDefault,
                    ..
                },
                ..
            }]
        ));
        app.world_mut().write_message(Activated {
            action: DraftAction::Handheld(sword),
            source: Entity::PLACEHOLDER,
        });
        app.update();
        assert!(drain_requests(&mut app).is_empty());
        let state = app.world().resource::<DraftClient>();
        assert_eq!(
            state.choice.as_ref().unwrap().handheld,
            HandheldSelection::ClassDefault
        );
        assert_eq!(
            state.notice.as_deref(),
            Some(tr("draft.notice.weapon_incompatible"))
        );

        app.init_resource::<crate::team::TeamSelection>();
        {
            let mut game = app.world_mut().resource_mut::<GameStateSnapshot>();
            let draft = game.prematch.as_mut().unwrap();
            draft.generation += 1;
            draft.players[0].hero_class = HeroClass::Wildspark;
            draft.players[0].handheld = HandheldSelection::Item("wild-repeater".into());
        }
        app.update();
        assert!(drain_requests(&mut app).is_empty());
        let state = app.world().resource::<DraftClient>();
        assert_eq!(
            state.choice.as_ref().unwrap().handheld,
            HandheldSelection::ClassDefault
        );
        assert_eq!(
            app.world()
                .resource::<crate::team::TeamSelection>()
                .handheld,
            HandheldSelection::ClassDefault
        );
    }

    #[test]
    fn choice_retries_keep_the_same_id_and_rejection_restores_accepted_selection() {
        let mut app = request_app();
        app.world_mut()
            .resource_mut::<DraftClient>()
            .choice
            .as_mut()
            .unwrap()
            .hero_class = HeroClass::Mage;
        app.update();
        let sent = drain_requests(&mut app);
        assert_eq!(sent.len(), 1);
        assert_eq!(
            (sent[0].server_epoch, sent[0].match_id, sent[0].generation),
            (10, 3, 4)
        );
        app.world_mut()
            .resource_mut::<Time<Real>>()
            .advance_by(std::time::Duration::from_millis(650));
        app.update();
        let retried = drain_requests(&mut app);
        assert_eq!(retried.len(), 1);
        assert_eq!(
            serde_json::to_string(&sent[0]).unwrap(),
            serde_json::to_string(&retried[0]).unwrap()
        );
        {
            let mut game = app.world_mut().resource_mut::<GameStateSnapshot>();
            let draft = game.prematch.as_mut().unwrap();
            draft.last_request_id = sent[0].request_id;
            draft.error = Some("Selection unavailable".into());
        }
        app.update();
        let state = app.world().resource::<DraftClient>();
        assert_eq!(
            state.choice.as_ref().unwrap().hero_class,
            HeroClass::Warrior
        );
        assert_eq!(state.notice.as_deref(), Some("Selection unavailable"));
        assert!(state.pending.is_none());
        assert!(drain_requests(&mut app).is_empty());
    }

    #[test]
    fn namespace_change_cancels_inflight_choice_and_loading_ack_waits_for_loading_phase() {
        let mut app = request_app();
        app.world_mut()
            .resource_mut::<DraftClient>()
            .choice
            .as_mut()
            .unwrap()
            .role = Role::Jungle;
        app.update();
        assert_eq!(drain_requests(&mut app).len(), 1);
        app.world_mut()
            .resource_mut::<GameStateSnapshot>()
            .prematch
            .as_mut()
            .unwrap()
            .generation += 1;
        app.update();
        assert!(app.world().resource::<DraftClient>().pending.is_none());
        assert_eq!(
            app.world()
                .resource::<DraftClient>()
                .choice
                .as_ref()
                .unwrap()
                .role,
            Role::Mid
        );
        assert!(drain_requests(&mut app).is_empty());
        app.world_mut()
            .resource_mut::<GameStateSnapshot>()
            .prematch
            .as_mut()
            .unwrap()
            .phase = PrematchPhase::Countdown;
        app.world_mut()
            .resource_mut::<DraftClient>()
            .request_loaded();
        app.update();
        assert!(drain_requests(&mut app).is_empty());
        app.world_mut()
            .resource_mut::<GameStateSnapshot>()
            .prematch
            .as_mut()
            .unwrap()
            .phase = PrematchPhase::Loading;
        app.update();
        let requests = drain_requests(&mut app);
        assert_eq!(requests.len(), 1);
        assert!(matches!(requests[0].action, PrematchAction::Loaded));
        app.world_mut()
            .resource_mut::<Time<Real>>()
            .advance_by(std::time::Duration::from_millis(650));
        app.update();
        let retry = drain_requests(&mut app);
        assert_eq!(retry.len(), 1);
        assert_eq!(retry[0].request_id, requests[0].request_id);
        assert!(matches!(retry[0].action, PrematchAction::Loaded));
    }

    #[test]
    fn repeated_request_keeps_identity_and_new_generation_discards_old_work() {
        let mut state = DraftClient {
            namespace: Some((7, 3, 2)),
            next_request_id: 9,
            ..default()
        };
        let request = state
            .begin(PrematchAction::Lock { locked: true }, 1.0)
            .unwrap();
        assert_eq!(
            (
                request.server_epoch,
                request.match_id,
                request.generation,
                request.request_id
            ),
            (7, 3, 2, 10)
        );
        let retry = state.pending.as_ref().unwrap().request.clone();
        assert_eq!(
            serde_json::to_string(&request).unwrap(),
            serde_json::to_string(&retry).unwrap()
        );
        state.reset();
        assert!(state.pending.is_none() && state.namespace.is_none() && !state.wants_loaded);
    }
    #[test]
    fn avatar_and_role_warnings_remain_advisory_for_unlocked_picks() {
        let player = |id| DraftPlayer {
            handheld: Default::default(),
            player_id: id,
            nickname: format!("P{id}"),
            team: shared::map::Team::Green,
            character: CharacterChoice::default(),
            hero_class: HeroClass::Warrior,
            avatar: Some("agnes".into()),
            sprite_character: None,
            role: Role::Jungle,
            is_bot: false,
            bot_persona: None,
            locked: false,
            loaded: false,
        };
        let mut players = vec![player(1), player(2)];
        players[1].is_bot = true;
        assert!(composition_warning(&players, 1).contains("class determines"));
        players[1].is_bot = false;
        assert!(composition_warning(&players, 1).contains("same avatar"));
        players[1].avatar = Some("another".into());
        assert!(composition_warning(&players, 1).contains("Jungle"));
        players[1].role = Role::Support;
        assert!(composition_warning(&players, 1).contains("class determines"));
    }

    /// The draft is a render-key screen: a language change redraws it in the
    /// new language, while its TestIds keep their English ids.
    #[test]
    fn signed_out_draft_shows_the_class_avatar_without_account_controls() {
        let (mut app, _) = draft_ui_app(crate::platform::UiProfile::Desktop, 1280.0, 720.0);
        let avatar = format!("DraftAvatar-{}", HeroClass::Warrior.default_avatar_slug());
        assert!(crate::ui::test_id::harness::find(app.world_mut(), &avatar).is_some());
        let world = app.world_mut();
        let mut keys = world.query::<crate::ui::test_id::NodeKey>();
        for hidden in [
            "DraftStudioHeading",
            "DraftStudioStatus",
            "DraftStudioRefresh",
            "DraftStudioConnect",
            "DraftWeaponLibraryHeading",
            "DraftWeaponsConnect",
        ] {
            assert!(
                !keys.iter(world).any(|key| key.as_str() == hidden),
                "{hidden}"
            );
        }
    }

    #[test]
    fn a_language_change_redraws_the_draft_and_keeps_its_ids() {
        if crate::i18n::testing::isolated(
            "frontend::draft::tests::a_language_change_redraws_the_draft_and_keeps_its_ids",
        ) {
            return;
        }
        use crate::i18n::{I18nPlugin, LocaleId};
        let mut game = GameStateSnapshot {
            your_id: 7,
            ..default()
        };
        game.prematch = Some(shared::prematch::PrematchSnapshot {
            unique_classes_across_teams: false,
            ranked_stage: None,
            join_remaining_ms: None,
            generation: 1,
            phase: PrematchPhase::Draft,
            remaining_ms: 0,
            needed: 10,
            last_request_id: 0,
            error: None,
            players: vec![DraftPlayer {
                handheld: Default::default(),
                player_id: 7,
                nickname: "Local".into(),
                team: shared::map::Team::Green,
                character: CharacterChoice::default(),
                hero_class: HeroClass::Warrior,
                avatar: None,
                sprite_character: None,
                role: Role::Mid,
                is_bot: false,
                bot_persona: None,
                locked: false,
                loaded: false,
            }],
        });
        let mut app = App::new();
        app.add_plugins((
            bevy::app::TaskPoolPlugin::default(),
            bevy::asset::AssetPlugin::default(),
            I18nPlugin::default(),
        ))
        .init_asset::<Image>()
        .insert_resource(game)
        .init_resource::<DraftClient>()
        .init_resource::<DraftScrollMemory>()
        .init_resource::<AvatarThumbnails>()
        .add_systems(Update, render_draft);
        // A Ranked allocation from the public lobby: the header names it
        // with its rating badge (LR-08).
        let mut flow = crate::match_service::MatchServiceClient::default();
        flow.allocation = Some(shared::match_service::MatchAllocation {
            allocation_id: "a".repeat(32),
            endpoint: "127.0.0.1:41000".into(),
            preference: shared::match_service::MatchPreference::Ranked,
            team: shared::map::Team::Green,
            human_count: 10,
            bot_count: 0,
            rated: true,
            join_deadline_ms: 0,
        });
        app.insert_resource(flow);
        app.world_mut().spawn((Window::default(), PrimaryWindow));
        app.update();
        let label = |app: &mut App, id: &str| {
            let button = crate::ui::test_id::harness::find(app.world_mut(), id)
                .unwrap_or_else(|| panic!("no {id}"));
            let world = app.world();
            world
                .get::<Children>(button)
                .unwrap()
                .iter()
                .find_map(|child| {
                    world.get::<Text>(child).or_else(|| {
                        world
                            .get::<Children>(child)?
                            .iter()
                            .find_map(|e| world.get::<Text>(e))
                    })
                })
                .unwrap()
                .0
                .clone()
        };
        let texts = |app: &mut App| -> Vec<String> {
            app.world_mut()
                .query::<&Text>()
                .iter(app.world())
                .map(|text| text.0.clone())
                .collect()
        };
        assert_eq!(label(&mut app, "DraftLock"), "Lock in");
        assert_eq!(label(&mut app, "DraftRole-Mid"), "Mid");
        assert!(
            texts(&mut app)
                .iter()
                .any(|text| text == "Assemble your team")
        );
        assert!(texts(&mut app).iter().any(|text| text == "Ranked · Rated"));
        let plate_texts = |app: &mut App| -> Vec<String> {
            let plate = app
                .world_mut()
                .query::<(Entity, &Name)>()
                .iter(app.world())
                .find(|(_, name)| name.as_str() == "PrematchStagePlayer-7")
                .map(|(entity, _)| entity)
                .expect("local identity plate");
            app.world()
                .get::<Children>(plate)
                .unwrap()
                .iter()
                .filter_map(|entity| app.world().get::<Text>(entity).map(|text| text.0.clone()))
                .collect()
        };
        assert_eq!(
            plate_texts(&mut app),
            ["Local · YOU", "Warrior", "Mid", "PICKING"]
        );
        app.world_mut()
            .resource_mut::<crate::i18n::Locale>()
            .set(LocaleId::parse("zh-Hans").unwrap());
        app.update();
        assert_eq!(label(&mut app, "DraftLock"), "锁定");
        assert_eq!(label(&mut app, "DraftCancel"), "取消");
        assert_eq!(label(&mut app, "DraftRole-Mid"), "中路");
        assert_eq!(
            label(&mut app, &format!("DraftClass-{}", HeroClass::Warrior.id())),
            "战士"
        );
        let shown = texts(&mut app);
        assert!(shown.iter().any(|text| text == "组建你的队伍"), "{shown:?}");
        assert!(
            shown.iter().any(|text| text == "排位赛 · 计入排位"),
            "{shown:?}"
        );
        let plate = plate_texts(&mut app);
        assert!(plate[0].starts_with("Local"), "{plate:?}");
        assert_eq!(plate[1], "战士");
        assert_eq!(plate[2], "中路");
        assert!(!plate.iter().any(|text| text == "Warrior" || text == "Mid"));
        assert!(!shown.iter().any(|text| text == "Assemble your team"));
    }

    #[test]
    fn teammate_lock_disables_tiles_and_lock_and_rechecks_a_stale_press() {
        use crate::ui::test_id::harness;
        let (mut app, _) = draft_ui_app(crate::platform::UiProfile::Mobile, 852.0, 393.0);
        {
            let mut game = app.world_mut().resource_mut::<GameStateSnapshot>();
            let players = &mut game.prematch.as_mut().unwrap().players;
            let mut teammate = players[0].clone();
            teammate.player_id = 8;
            teammate.nickname = "Teammate".into();
            teammate.locked = true;
            players.push(teammate);
        }
        app.world_mut().resource_mut::<DraftClient>().picker_tab = PickerTab::Classes;
        app.update();
        for id in ["DraftClass-warrior", "DraftLock"] {
            let button = harness::find(app.world_mut(), id).unwrap();
            assert!(
                app.world().get::<Pressable>(button).unwrap().disabled,
                "{id}"
            );
        }
        // An action queued before the latest roster arrived must be checked again.
        for action in [DraftAction::Class(HeroClass::Warrior), DraftAction::Lock] {
            app.world_mut().write_message(Activated {
                action,
                source: Entity::PLACEHOLDER,
            });
        }
        app.update();
        let state = app.world().resource::<DraftClient>();
        assert_eq!(state.desired_lock, None);
        assert_eq!(
            state.choice.as_ref().unwrap().hero_class,
            HeroClass::Warrior
        );
        assert_eq!(state.notice.as_deref(), Some(tr("draft.error.hero_taken")));
        assert!(app.world().resource::<SentRequests>().0.is_empty());
        // A bot or opposing mirror does not reserve a human's class.
        {
            let mut game = app.world_mut().resource_mut::<GameStateSnapshot>();
            game.prematch.as_mut().unwrap().players[1].is_bot = true;
        }
        app.update();
        for id in ["DraftClass-warrior", "DraftLock"] {
            let button = harness::find(app.world_mut(), id).unwrap();
            assert!(
                !app.world().get::<Pressable>(button).unwrap().disabled,
                "{id}"
            );
        }
        {
            let mut game = app.world_mut().resource_mut::<GameStateSnapshot>();
            let player = &mut game.prematch.as_mut().unwrap().players[1];
            player.is_bot = false;
            player.team = shared::map::Team::Blue;
        }
        app.update();
        assert!(!class_pick_taken(
            app.world()
                .resource::<GameStateSnapshot>()
                .prematch
                .as_ref()
                .unwrap(),
            7,
            HeroClass::Warrior
        ));
    }

    #[test]
    fn ranked_opponent_lock_disables_class_and_rechecks_stale_input() {
        use crate::ui::test_id::harness;
        let (mut app, _) = draft_ui_app(crate::platform::UiProfile::Desktop, 1280.0, 720.0);
        {
            let mut game = app.world_mut().resource_mut::<GameStateSnapshot>();
            let players = &mut game.prematch.as_mut().unwrap().players;
            let mut opponent = players[0].clone();
            opponent.player_id = 8;
            opponent.team = shared::map::Team::Blue;
            opponent.locked = true;
            players.push(opponent);
        }
        app.update();
        let disabled = |app: &mut App, id| {
            let button = harness::find(app.world_mut(), id).unwrap();
            app.world()
                .get::<Pressable>(button)
                .is_some_and(|press| press.disabled)
        };
        assert!(!disabled(&mut app, "DraftClass-warrior"));
        assert!(!disabled(&mut app, "DraftLock"));

        // The same roster becomes globally unique when the policy arrives.
        app.world_mut()
            .resource_mut::<GameStateSnapshot>()
            .prematch
            .as_mut()
            .unwrap()
            .unique_classes_across_teams = true;
        app.world_mut().resource_mut::<DraftClient>().desired_lock = Some(true);
        app.update();
        assert!(disabled(&mut app, "DraftClass-warrior"));
        assert!(disabled(&mut app, "DraftLock"));
        assert!(!disabled(&mut app, "DraftClass-mage"));
        assert_eq!(app.world().resource::<DraftClient>().desired_lock, None);
        {
            let world = app.world_mut();
            let mut texts = world.query::<&Text>();
            for label in ["draft.subtitle.ranked", "draft.error.hero_taken_ranked"] {
                assert!(texts.iter(world).any(|text| text.0 == tr(label)));
            }
        }

        for action in [DraftAction::Class(HeroClass::Warrior), DraftAction::Lock] {
            app.world_mut().write_message(Activated {
                action,
                source: Entity::PLACEHOLDER,
            });
        }
        app.update();
        assert_eq!(
            app.world().resource::<DraftClient>().notice.as_deref(),
            Some(tr("draft.error.hero_taken_ranked"))
        );
        assert!(app.world().resource::<SentRequests>().0.is_empty());

        app.world_mut()
            .resource_mut::<GameStateSnapshot>()
            .prematch
            .as_mut()
            .unwrap()
            .players[1]
            .locked = false;
        app.update();
        assert!(!disabled(&mut app, "DraftClass-warrior"));
        assert!(!disabled(&mut app, "DraftLock"));
    }

    #[test]
    fn draft_presses_dispatch_once_and_disabled_buttons_do_nothing() {
        use crate::ui::test_id::harness;
        let mut app = harness::kit_app();
        app.init_resource::<DraftClient>()
            .init_resource::<GameStateSnapshot>()
            .add_message::<SessionUiCommand>()
            .add_ui_action::<DraftAction>()
            .add_systems(Update, draft_actions.after(UiSet::Dispatch));
        harness::spawn_ui(app.world_mut(), |root| {
            action_button(
                root,
                "Cancel",
                DraftAction::Leave,
                "DraftCancel",
                86.0,
                false,
                false,
            );
            action_button(
                root,
                "Lock in",
                DraftAction::Lock,
                "DraftLock",
                132.0,
                true,
                false,
            );
        });
        app.update();
        let lock = harness::find(app.world_mut(), "DraftLock").unwrap();
        assert_eq!(
            app.world().get::<ButtonStyle>(lock).unwrap().kind,
            ButtonKind::Primary
        );
        let leaves = |app: &mut App| {
            app.world_mut()
                .resource_mut::<Messages<SessionUiCommand>>()
                .drain()
                .filter(|command| matches!(command, SessionUiCommand::LeaveMatch))
                .count()
        };
        // Leaving works even without a roster (transport teardown).
        harness::press(app.world_mut(), "DraftCancel");
        app.update();
        assert_eq!(leaves(&mut app), 1);
        app.update();
        assert_eq!(leaves(&mut app), 0);
        harness::set_disabled(app.world_mut(), "DraftCancel", true);
        harness::press(app.world_mut(), "DraftCancel");
        app.update();
        assert_eq!(leaves(&mut app), 0);
        assert!(harness::drain_actions::<DraftAction>(app.world_mut()).is_empty());
        // Without a prematch roster the lock-in has nothing to toggle.
        harness::press(app.world_mut(), "DraftLock");
        app.update();
        assert_eq!(
            harness::drain_actions::<DraftAction>(app.world_mut()),
            [DraftAction::Lock]
        );
        assert_eq!(app.world().resource::<DraftClient>().desired_lock, None);
    }
}
