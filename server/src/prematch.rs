//! Opt-in server-owned draft. Legacy callers remain immediately ready and never
//! silently acquire a requirement to implement this protocol.
use std::collections::HashMap;
use std::net::SocketAddr;
use std::time::{Duration, Instant};

use shared::handheld::HandheldSelection;
#[cfg(test)]
use shared::prematch::Role;
use shared::prematch::{
    COUNTDOWN_MS, DRAFT_SELECTION_MS, DraftPlayer, LOADING_TIMEOUT_MS, PrematchAction,
    PrematchPhase, PrematchRequest, PrematchSnapshot, RankedDraftStage,
};
use shared::wire::{ClientPacket, GameState};

use crate::entities::ConnectedPlayer;
use crate::formation::{joined_count, start_match_running};
use crate::match_rules::RosterPolicy;
use crate::passport_admission;
use crate::runtime::ServerRuntime;
use crate::session::reset_player_round;

pub(crate) use common::prematch::DraftState;
mod ranked;
mod unique;

#[derive(Default)]
pub(super) struct PrematchRuntime {
    generation: u64,
    roster: Vec<u64>,
    phase: Option<PrematchPhase>,
    deadline: Option<Instant>,
    ranked_stage: Option<RankedDraftStage>,
    ranked_started: bool,
    casual_loadout_started: bool,
    join_deadline_ms: Option<u64>,
    // Bind asynchronous ownership checks to the original admitted identity.
    pending: HashMap<SocketAddr, (u64, u64)>,
}

impl ServerRuntime {
    #[cfg(test)]
    pub(crate) fn prematch_generation_for_test(&self) -> u64 {
        self.prematch.generation
    }

    fn all_drafters(&self, test: fn(&DraftState) -> bool) -> bool {
        self.world
            .players
            .values()
            .filter(|p| p.joined && !p.hero.identity.is_bot && p.draft.capable)
            .all(|p| test(&p.draft))
    }

    pub(crate) fn casual_loadout_started(&self) -> bool {
        self.prematch.casual_loadout_started
    }

    fn offer_casual_loadout(&self) -> bool {
        // Rollback switch for newly formed matches. A running clock is immutable.
        if std::env::var("OMOBA_DISABLE_CASUAL_LOADOUT").as_deref() == Ok("1") {
            return false;
        }
        self.match_service.worker().is_some_and(|worker| {
            worker.manifest.preference == shared::match_service::MatchPreference::Casual
        }) && self.allocated_humans_ready()
            && !self.prematch.casual_loadout_started
            && {
                let mut humans = self
                    .world
                    .players
                    .values()
                    .filter(|p| p.joined && !p.hero.identity.is_bot);
                humans.clone().count() >= 2
                    && humans
                        .all(|p| p.draft.capable && p.framed_snapshots && p.protocol_compatible)
            }
    }

    pub(crate) fn prematch_required(&self) -> bool {
        self.match_started_at.is_none()
            && !matches!(self.world.game_state, GameState::Victory { .. })
            && self
                .world
                .players
                .values()
                .any(|p| p.joined && p.draft.capable)
    }

    pub(crate) fn invalidate_prematch_roster(&mut self, now: Instant) {
        if self.match_started_at.is_none() && self.prematch.phase.is_some() {
            self.prematch.roster.clear();
            self.reset_draft_generation(Some("roster_changed"), now);
        }
    }

    fn reset_draft_generation(&mut self, message: Option<&str>, now: Instant) {
        let preserve = self.prematch.phase.is_some()
            && self
                .match_service
                .worker()
                .is_some_and(|w| !w.manifest.preference.rated());
        let preserve_ranked = self.ranked_draft() && self.prematch.ranked_started;
        let loading = preserve && self.prematch.phase == Some(PrematchPhase::Loading);
        self.invalidate_prematch_allocation(now);
        self.prematch.generation = self.prematch.generation.saturating_add(1);
        // A seat change invalidates pending admissions, never the group clock.
        let frozen_casual = preserve
            && self.casual_loadout_started()
            && (self.prematch.ranked_stage == Some(RankedDraftStage::Loadout)
                || self.prematch.phase == Some(PrematchPhase::Countdown));
        if !preserve_ranked && !frozen_casual {
            self.prematch.ranked_stage = self.ranked_draft().then_some(RankedDraftStage::Gathering);
            self.prematch.phase = Some(if loading {
                PrematchPhase::Loading
            } else {
                PrematchPhase::Draft
            });
            self.prematch.deadline =
                loading.then_some(now + Duration::from_millis(LOADING_TIMEOUT_MS.into()));
        }
        self.prematch.pending.clear();
        for player in self.world.players.values_mut().filter(|p| p.joined) {
            if !preserve {
                player.draft.loaded = false;
            }
            if !preserve && !preserve_ranked {
                player.draft.locked = false;
            }
            player.draft.acknowledged_request_id = player.draft.request_id;
            player.draft.error = message.map(str::to_owned);
        }
    }

    /// Returns true while this module owns the formation boundary.
    pub(crate) fn tick_prematch(&mut self, now: Instant) -> bool {
        if !self.prematch_required() {
            if !(self.prematch.ranked_started || self.casual_loadout_started())
                || self.match_started_at.is_some()
            {
                self.prematch.casual_loadout_started = false;
                self.prematch.phase = None;
                self.prematch.deadline = None;
                self.prematch.ranked_stage = None;
            }
            self.prematch.roster.clear();
            self.prematch.pending.clear();
            return false;
        }
        self.prematch.join_deadline_ms = self.allocated_prestart_deadline_ms();
        if self.match_service.worker().is_some_and(|w| w.aborted) {
            for player in self.world.players.values_mut().filter(|p| p.joined) {
                player.draft.error = Some("allocation_cancelled_or_expired".into());
            }
            return true;
        }
        let mut roster: Vec<_> = self
            .world
            .players
            .values()
            .filter(|p| p.joined)
            .map(|p| p.hero.identity.id)
            .collect();
        roster.sort_unstable();
        if roster != self.prematch.roster {
            let first = self.prematch.roster.is_empty();
            self.prematch.roster = roster;
            self.reset_draft_generation((!first).then_some("roster_changed"), now);
        }
        let ready = joined_count(&self.world.players);
        let needed = match self.rules.prematch_roster {
            RosterPolicy::Present => ready.max(1),
            RosterPolicy::Full => self.rules.roster_size(),
        };
        match self.prematch.phase.unwrap_or(PrematchPhase::Draft) {
            PrematchPhase::Draft if self.ranked_draft() => {
                self.tick_ranked_draft(now, ready, needed);
            }
            PrematchPhase::Draft
                if self.prematch.ranked_stage == Some(RankedDraftStage::Loadout) =>
            {
                self.world.game_state = GameState::Forming { ready, needed };
                if !self.all_drafters(|d| d.locked) && !self.finalize_unique_draft(now) {
                    return true;
                }
                if remaining_ms(self.prematch.deadline, now) == 0 {
                    self.close_loadout();
                    self.start_countdown(now);
                }
            }
            PrematchPhase::Draft => {
                self.world.game_state = GameState::Forming { ready, needed };
                // Give the complete roster its own selection window. A
                // launched party also holds that window while it gathers.
                let gathering = self.match_service.worker().is_none() && self.party_gathering(now);
                if ready < needed || gathering {
                    self.prematch.deadline = None;
                    return true;
                }
                let deadline = *self
                    .prematch
                    .deadline
                    .get_or_insert(now + Duration::from_millis(DRAFT_SELECTION_MS.into()));
                let expired = now >= deadline;
                // Expiry may freeze only server-admitted choices. Even an
                // ownership check invalidated by a roster reset must finish
                // before we freeze the next generation's roster.
                let pending_admission = !self.prematch.pending.is_empty()
                    || self.world.players.iter().any(|(addr, p)| {
                        p.joined && p.draft.capable && self.passport_admissions.is_pending(*addr)
                    });
                if !pending_admission && (self.all_drafters(|d| d.locked) || expired) {
                    if !self.finalize_unique_draft(now) {
                        return true;
                    }
                    if self.offer_casual_loadout() {
                        self.prematch.casual_loadout_started = true;
                        self.prematch.ranked_stage = Some(RankedDraftStage::Loadout);
                        self.prematch.deadline =
                            Some(now + Duration::from_millis(shared::prematch::LOADOUT_MS.into()));
                        self.prematch.join_deadline_ms = self.allocated_prestart_deadline_ms();
                    } else {
                        self.start_countdown(now);
                    }
                }
            }
            PrematchPhase::Countdown => {
                let remaining = remaining_ms(self.prematch.deadline, now);
                self.world.game_state = GameState::Starting {
                    countdown_ms: remaining,
                };
                if remaining == 0 {
                    self.enter_prematch_loading(now, ready, needed);
                }
            }
            PrematchPhase::Loading => {
                if self.ranked_draft() && !self.allocated_humans_ready() {
                    // The allocation deadline handles the missing seat.
                    // Present players' generation was reset on disconnect.
                    self.world.game_state = GameState::Forming { ready, needed };
                    return true;
                }
                // A Casual replacement receives its unique canonical pick
                // before the client can acknowledge the changed assets.
                if !self.career_roster_is_frozen() && !self.finalize_unique_draft(now) {
                    return true;
                }
                self.world.game_state = GameState::Forming { ready, needed };
                let all_loaded = self.all_drafters(|d| d.loaded);
                if remaining_ms(self.prematch.deadline, now) == 0 {
                    if self.match_service.worker().is_some() {
                        if all_loaded {
                            // Keep the locks while PostgreSQL acknowledges Start;
                            // the allocation's join deadline still bounds the wait.
                            self.prematch.deadline = Some(now + Duration::from_secs(5));
                            for p in self.world.players.values_mut().filter(|p| p.joined) {
                                p.draft.error = Some("durable_start_pending".into());
                            }
                        } else {
                            self.expire_unloaded_players(now);
                        }
                    } else {
                        self.reset_draft_generation(
                            Some(if all_loaded {
                                "start_timeout"
                            } else {
                                "loading_timeout"
                            }),
                            now,
                        );
                    }
                } else if all_loaded {
                    // No gameplay, income or spawns run until durable start ACK.
                    if self.begin_career_round(now) {
                        start_match_running(&mut self.world, now);
                        self.track_round_start(now);
                        self.prematch.phase = None;
                    }
                }
            }
        }
        true
    }

    fn start_countdown(&mut self, now: Instant) {
        self.prematch.phase = Some(PrematchPhase::Countdown);
        self.prematch.deadline = Some(now + Duration::from_millis(COUNTDOWN_MS.into()));
        self.world.game_state = GameState::Starting {
            countdown_ms: COUNTDOWN_MS,
        };
    }

    fn enter_prematch_loading(&mut self, now: Instant, ready: u32, needed: u32) {
        self.prematch.phase = Some(PrematchPhase::Loading);
        self.prematch.deadline = Some(now + Duration::from_millis(LOADING_TIMEOUT_MS.into()));
        self.world.game_state = GameState::Forming { ready, needed };
    }

    fn expire_unloaded_players(&mut self, now: Instant) {
        let missing: Vec<_> = self
            .world
            .players
            .iter()
            .filter(|(_, p)| {
                p.joined && !p.hero.identity.is_bot && p.draft.capable && !p.draft.loaded
            })
            .map(|(addr, _)| *addr)
            .collect();
        if self
            .match_service
            .worker()
            .is_some_and(|w| w.manifest.preference.rated())
        {
            let sessions: Vec<_> = missing
                .iter()
                .filter_map(|addr| self.career.backend.authenticated_session(*addr))
                .collect();
            if let crate::match_service::MatchService::Worker(worker) = &mut self.match_service {
                let _ = crate::match_allocation::atomic_json(
                    &worker.directory.join("cancel.json"),
                    &sessions,
                );
                worker.aborted = true;
            }
            self.finish_career_round(shared::career::MatchOutcome::Abandoned, None, now);
            for p in self.world.players.values_mut().filter(|p| p.joined) {
                p.draft.error = Some("allocation_cancelled_or_expired".into());
            }
        } else {
            for addr in missing {
                self.leave_match(addr, now);
                if let Some(p) = self.world.players.get_mut(&addr) {
                    p.join_error = Some(shared::protocol::JoinRejection::MatchFull);
                }
            }
            self.fill_practice_bots(now);
        }
    }

    fn draft_request_valid(&self, addr: SocketAddr, request: &PrematchRequest) -> bool {
        self.prematch_required()
            && !self
                .match_service
                .worker()
                .is_some_and(|w| w.manifest.preference.rated() && w.aborted)
            && request.server_epoch == self.server_epoch
            && request.match_id == self.match_id
            && request.generation == self.prematch.generation
            && self.world.players.get(&addr).is_some_and(|p| {
                p.joined && p.draft.capable && p.protocol_compatible && !p.hero.identity.is_bot
            })
            && self.world.players.get(&addr).is_some_and(|p| {
                p.career_profile.is_none()
                    || self.career.backend.authenticated_session(addr).is_some()
            })
    }

    pub(crate) fn handle_prematch(
        &mut self,
        addr: SocketAddr,
        mut request: PrematchRequest,
        now: Instant,
    ) {
        self.maintain_roster(now);
        self.fill_practice_bots(now);
        self.tick_prematch(now);
        if !self.draft_request_valid(addr, &request) {
            return;
        }
        let error = self
            .prematch_action_error(addr, &request.action, now)
            .or_else(|| self.prematch_class_conflict(addr, &request.action));
        self.normalize_ranked_selection(addr, &mut request.action);
        let player = self.world.players.get_mut(&addr).unwrap();
        player.last_seen = now;
        if request.request_id == 0 || request.request_id <= player.draft.request_id {
            return;
        }
        let previous_acknowledgment = player.draft.acknowledged_request_id;
        player.draft.request_id = request.request_id;
        player.draft.acknowledged_request_id = request.request_id;
        player.draft.error = None;
        if let Some(error) = error {
            player.draft.error = Some(error.into());
            return;
        }
        if let PrematchAction::Select {
            avatar,
            hero_class,
            handheld,
            ..
        } = &mut request.action
        {
            if !handheld.compatible(*hero_class) {
                player.draft.error = Some("Choose a weapon compatible with this class.".into());
                return;
            }
            let effective =
                omoba_passport::avatars::match_avatar_slug(*hero_class, avatar.as_deref());
            if Some(effective) != avatar.as_deref() {
                *avatar = Some(effective.to_owned());
            }
            // Re-selecting the already admitted exact avatar (e.g. changing an
            // intended role) needs no second single-use ownership ticket.
            let same_avatar =
                avatar.as_deref().map(str::trim) == player.hero.identity.avatar.as_deref();
            if self.passport_admissions.is_pending(addr) {
                player.draft.error = Some(
                    "Wait for avatar ownership verification, then retry your selection.".into(),
                );
                return;
            }
            let identity = player.hero.identity.id;
            let session = player.session_id.clone();
            let packet = ClientPacket::Prematch {
                request: request.clone(),
            };
            let admission = self.passport_admissions.begin_loadout(
                addr,
                &packet,
                session.as_deref(),
                same_avatar,
            );
            if !matches!(admission, passport_admission::Admission::Pending) {
                passport_admission::log_ekza_decision(
                    Some(identity),
                    &packet,
                    matches!(admission, passport_admission::Admission::Free),
                );
            }
            match admission {
                passport_admission::Admission::Denied => {
                    player.draft.error = Some(
                        "This avatar or weapon is unavailable. Choose different equipment.".into(),
                    );
                    return;
                }
                passport_admission::Admission::Pending => {
                    // An in-flight ownership check is not a final decision. A
                    // client retries the same ID until the accepted roster or
                    // rejection arrives; never tell it to issue another ticket.
                    player.draft.acknowledged_request_id = previous_acknowledgment;
                    self.prematch
                        .pending
                        .insert(addr, (identity, request.request_id));
                    return;
                }
                passport_admission::Admission::Free => {}
            }
        }
        self.apply_prematch(addr, request, now);
    }

    fn prematch_action_error(
        &self,
        addr: SocketAddr,
        action: &PrematchAction,
        now: Instant,
    ) -> Option<&'static str> {
        if (self.ranked_draft() || self.prematch.ranked_stage == Some(RankedDraftStage::Loadout))
            && !matches!(action, PrematchAction::Loaded)
        {
            return self.ranked_action_error(addr, action, now);
        }
        let allowed = match action {
            PrematchAction::Select { .. } => {
                self.prematch.phase == Some(PrematchPhase::Draft)
                    && !self.world.players[&addr].draft.locked
            }
            PrematchAction::Lock { .. } => self.prematch.phase == Some(PrematchPhase::Draft),
            PrematchAction::Loaded => self.prematch.phase == Some(PrematchPhase::Loading),
        };
        (!allowed).then_some("This selection is frozen. Wait for the match or the next draft.")
    }

    pub(crate) fn complete_prematch_admission(
        &mut self,
        addr: SocketAddr,
        request: PrematchRequest,
        allowed: bool,
        now: Instant,
    ) {
        let Some(identity) = self.world.players.get(&addr).map(|p| p.hero.identity.id) else {
            return;
        };
        if self.prematch.pending.get(&addr) != Some(&(identity, request.request_id)) {
            return;
        }
        self.prematch.pending.remove(&addr);
        if !self.draft_request_valid(addr, &request)
            || self.world.players[&addr].draft.request_id != request.request_id
        {
            return;
        }
        self.world
            .players
            .get_mut(&addr)
            .unwrap()
            .draft
            .acknowledged_request_id = request.request_id;
        if allowed {
            self.apply_prematch(addr, request, now);
        } else {
            self.world.players.get_mut(&addr).unwrap().draft.error =
                Some("This avatar or weapon is unavailable. Refresh Studio and choose approved equipment.".into());
        }
    }

    fn apply_prematch(&mut self, addr: SocketAddr, request: PrematchRequest, now: Instant) {
        // A verified asynchronous reply is still subject to the current stage.
        if !self.draft_request_valid(addr, &request) {
            return;
        }
        let error = self
            .prematch_action_error(addr, &request.action, now)
            .or_else(|| self.prematch_class_conflict(addr, &request.action));
        let combat_sandbox = self.sandbox_allowed();
        let player = self.world.players.get_mut(&addr).unwrap();
        if let Some(error) = error {
            player.draft.error = Some(error.into());
            return;
        }
        match request.action {
            PrematchAction::Select {
                character,
                hero_class,
                avatar,
                sprite_character,
                handheld,
                role,
                ..
            } => {
                if hero_class.is_standard()
                    && (!player.framed_snapshots || !player.protocol_compatible)
                {
                    player.draft.error = Some(
                        shared::protocol::JoinRejection::ProtocolMismatch
                            .message()
                            .into(),
                    );
                    return;
                }
                let effective =
                    omoba_passport::avatars::match_avatar_slug(hero_class, avatar.as_deref());
                let Some(normalized) =
                    omoba_passport::avatars::normalize_avatar_slug(Some(effective))
                else {
                    player.draft.error = Some(
                        "This avatar is no longer available. Choose another character.".into(),
                    );
                    return;
                };
                player.hero.identity.handheld = if combat_sandbox || handheld.allowed_in_match() {
                    handheld
                } else {
                    HandheldSelection::ClassDefault
                };
                player.hero.identity.character = character;
                player.hero.identity.hero_class = hero_class;
                player.hero.identity.avatar = Some(normalized.to_owned());
                player.hero.identity.sprite_character = Some(
                    shared::normalize_sprite_character_id(sprite_character.as_deref()).to_owned(),
                );
                player.draft.role = role;
                player.draft.loaded = false;
                reset_player_round(player, &self.world.map_layout, now);
                self.combat_host().refresh_practice_bot_duties(now);
            }
            PrematchAction::Lock { locked } => {
                // Never freeze a roster while a changed avatar is being checked.
                if locked && self.prematch.pending.contains_key(&addr) {
                    player.draft.error =
                        Some("Wait for avatar ownership verification before locking in.".into());
                    return;
                }
                player.draft.locked = locked;
            }
            PrematchAction::Loaded => player.draft.loaded = true,
        }
        self.tick_prematch(now);
    }
    pub(crate) fn prematch_snapshot(
        &self,
        recipient: &ConnectedPlayer,
        now: Instant,
    ) -> Option<PrematchSnapshot> {
        if !recipient.draft.capable || !recipient.joined {
            return None;
        }
        let phase = self.prematch.phase?;
        let unique_classes_across_teams = self.unique_classes_across_teams();
        let ranked_gathering =
            self.prematch.ranked_stage.is_some() && !self.allocated_humans_ready();
        let players = &self.world.players;
        let mut roster: Vec<_> = players
            .values()
            .filter(|p| p.joined)
            .map(|p| DraftPlayer {
                handheld: p.hero.identity.handheld.clone(),
                player_id: p.hero.identity.id,
                nickname: p.display_nickname(),
                team: p.hero.identity.team,
                character: p.hero.identity.character,
                hero_class: p.hero.identity.hero_class,
                avatar: p.hero.identity.avatar.clone(),
                sprite_character: p.hero.identity.sprite_character.clone(),
                role: p.draft.role,
                is_bot: p.hero.identity.is_bot,
                bot_persona: p.bot_persona.map(|persona| persona.slug().to_owned()),
                locked: p.hero.identity.is_bot
                    || p.draft.locked
                    || (!unique_classes_across_teams && !p.draft.capable),
                loaded: p.hero.identity.is_bot || !p.draft.capable || p.draft.loaded,
            })
            .collect();
        roster.sort_by_key(|p| p.player_id);
        Some(PrematchSnapshot {
            join_remaining_ms: self.prematch.join_deadline_ms.map(|ms| {
                ms.saturating_sub(crate::match_allocation::unix_ms())
                    .min(u64::from(u32::MAX)) as u32
            }),
            unique_classes_across_teams,
            ranked_stage: if ranked_gathering {
                Some(RankedDraftStage::Gathering)
            } else {
                self.prematch.ranked_stage
            },
            generation: self.prematch.generation,
            phase,
            remaining_ms: if ranked_gathering {
                0
            } else {
                remaining_ms(self.prematch.deadline, now)
            },
            needed: match self.rules.prematch_roster {
                RosterPolicy::Present => {
                    players.values().filter(|p| p.joined).count().max(1) as u32
                }
                RosterPolicy::Full => self.rules.roster_size(),
            },
            players: roster,
            last_request_id: recipient.draft.acknowledged_request_id,
            error: recipient.draft.error.clone(),
        })
    }
}

fn remaining_ms(deadline: Option<Instant>, now: Instant) -> u32 {
    deadline.map_or(0, |d| {
        d.saturating_duration_since(now)
            .as_millis()
            .min(u128::from(u32::MAX)) as u32
    })
}

#[cfg(test)]
mod tests;
