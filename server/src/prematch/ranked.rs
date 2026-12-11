//! Server-owned turn order and final appearance window for allocated Ranked.
use super::*;
use shared::map::Team;
use shared::prematch::{RANKED_LOADOUT_MS, RANKED_PICK_MS};

impl ServerRuntime {
    pub(super) fn ranked_draft(&self) -> bool {
        self.match_service
            .worker()
            .is_some_and(|worker| worker.manifest.preference.rated())
    }

    pub(crate) fn ranked_draft_started(&self) -> bool {
        self.prematch.ranked_started
    }

    pub(super) fn tick_ranked_draft(&mut self, now: Instant, ready: u32, needed: u32) {
        self.world.game_state = GameState::Forming { ready, needed };
        if ready < needed || !self.allocated_humans_ready() {
            return;
        }

        let deadline_reached = self
            .prematch
            .deadline
            .is_some_and(|deadline| now >= deadline);
        match self
            .prematch
            .ranked_stage
            .unwrap_or(RankedDraftStage::Gathering)
        {
            RankedDraftStage::Gathering => {
                self.prematch.ranked_started = true;
                self.advance_ranked_pick(now);
            }
            RankedDraftStage::Picking { player_id } => {
                let Some((&addr, player)) = self
                    .world
                    .players
                    .iter()
                    .find(|(_, p)| p.joined && p.hero.identity.id == player_id)
                else {
                    self.advance_ranked_pick(now);
                    return;
                };
                let locked = player.draft.locked;
                if locked || deadline_reached && self.lock_ranked_expired_pick(addr, now) {
                    self.advance_ranked_pick(now);
                }
            }
            RankedDraftStage::Loadout if deadline_reached => {
                // Admission may finish after this deadline. Acknowledge those
                // requests without applying them or holding up asset loading.
                for (addr, (identity, request_id)) in self.prematch.pending.drain() {
                    if let Some(player) = self.world.players.get_mut(&addr)
                        && player.hero.identity.id == identity
                        && player.draft.request_id == request_id
                    {
                        player.draft.acknowledged_request_id = request_id;
                        player.draft.error = Some("ranked_loadout_closed".into());
                    }
                }
                self.prematch.ranked_stage = None;
                self.enter_prematch_loading(now, ready, needed);
            }
            RankedDraftStage::Loadout => {}
        }
    }

    fn advance_ranked_pick(&mut self, now: Instant) {
        let mut teams = [Vec::new(), Vec::new()];
        for player in self.world.players.values().filter(|p| p.joined) {
            let team = usize::from(player.hero.identity.team == Team::Blue);
            teams[team].push((player.hero.identity.id, player.draft.locked));
        }
        for team in &mut teams {
            team.sort_unstable_by_key(|&(id, _)| id);
        }
        let next = teams[0]
            .iter()
            .zip(&teams[1])
            .flat_map(|(green, blue)| [green, blue])
            .find(|&&(_, locked)| !locked);
        let (stage, duration) = match next {
            Some(&(player_id, _)) => (RankedDraftStage::Picking { player_id }, RANKED_PICK_MS),
            None => (RankedDraftStage::Loadout, RANKED_LOADOUT_MS),
        };
        self.prematch.ranked_stage = Some(stage);
        self.prematch.deadline = Some(now + Duration::from_millis(duration.into()));
    }

    pub(super) fn ranked_action_error(
        &self,
        addr: SocketAddr,
        action: &PrematchAction,
        now: Instant,
    ) -> Option<&'static str> {
        let player = &self.world.players[&addr];
        if matches!(action, PrematchAction::Lock { locked: false }) {
            return Some("ranked_pick_locked");
        }
        if !self.allocated_humans_ready() {
            return Some("ranked_turn_unavailable");
        }
        let time_left = self
            .prematch
            .deadline
            .is_some_and(|deadline| now < deadline);
        match (self.prematch.ranked_stage, action) {
            (Some(RankedDraftStage::Picking { player_id }), _)
                if time_left && player_id == player.hero.identity.id && !player.draft.locked =>
            {
                None
            }
            (Some(RankedDraftStage::Loadout), PrematchAction::Select { hero_class, .. })
                if time_left && player.draft.locked =>
            {
                (*hero_class != player.hero.identity.hero_class).then_some("ranked_hero_frozen")
            }
            (Some(RankedDraftStage::Loadout), PrematchAction::Lock { .. }) => {
                Some("ranked_pick_locked")
            }
            (Some(RankedDraftStage::Loadout) | None, PrematchAction::Select { .. })
                if self.prematch.ranked_started =>
            {
                Some("ranked_loadout_closed")
            }
            _ => Some("ranked_turn_unavailable"),
        }
    }

    pub(super) fn normalize_ranked_selection(&self, addr: SocketAddr, action: &mut PrematchAction) {
        let PrematchAction::Select {
            hero_class,
            avatar,
            handheld,
            role,
            passport_ticket,
            ..
        } = action
        else {
            return;
        };
        match self.prematch.ranked_stage {
            Some(RankedDraftStage::Picking { .. }) => {
                // Picking a hero is synchronous. Hosted cosmetics and
                // equipment use the separate loadout window.
                *avatar = Some(hero_class.default_avatar_slug().to_owned());
                *handheld = HandheldSelection::ClassDefault;
                *passport_ticket = None;
            }
            Some(RankedDraftStage::Loadout) => {
                *role = self.world.players[&addr].draft.role;
            }
            _ => {}
        }
    }
}
