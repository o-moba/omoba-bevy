//! Invalidation for the career UI. Closed screens keep no account data.
//! Only the current page participates in comparisons. Live editor text is
//! updated separately, so typing does not reset a gesture, scroll or IME.
use super::*;
use crate::mobile_controls::MobileSafeInsets;
use crate::ui::viewport::Viewport;
use shared::career::{FriendsView, MatchSummary, PlayerReference};

#[derive(Clone, Copy, PartialEq)]
pub(super) struct Entry {
    pub parent: Option<Entity>,
    pub locale: u32,
    pub safe: MobileSafeInsets,
    pub selection_recovery: bool,
    pub can_leave: bool,
}

#[derive(PartialEq)]
pub(super) struct Frame {
    pub modal: CareerModal,
    pub profile: UiProfile,
    pub viewport: Viewport,
    pub selection_recovery: bool,
    pub mode: PlayerVisualMode,
    pub in_match: bool,
    pub locale: u32,
    pub portrait: Option<AssetId<Image>>,
}

#[derive(PartialEq)]
enum Page {
    Profile {
        profile: Option<ProfileSummary>,
        protection: String,
        methods: Option<Vec<shared::region::SignInMethod>>,
    },
    History {
        rows: Vec<MatchSummary>,
        loaded: bool,
        before: Option<u64>,
        has_previous: bool,
        has_next: bool,
    },
    Result {
        selected: Option<String>,
        receipt: Option<Box<MatchResult>>,
        expanded: Option<u64>,
        storage: bool,
        local_player: Option<u64>,
    },
    Friends {
        tag: Option<String>,
        friends: Option<FriendsView>,
        found: Option<PlayerReference>,
    },
    FriendProfile {
        id: Option<String>,
        profile: Option<ProfileSummary>,
        friends: Option<FriendsView>,
    },
    Website(web::WebState, String),
    Devices(devices::DeviceState, Option<ProfileSummary>),
    Protect(protection::ProtectionState),
}

impl Page {
    fn read(c: &CareerClient) -> Self {
        let view = &c.view;
        match c.modal {
            CareerModal::Profile => Self::Profile {
                profile: view.profile.clone(),
                protection: protection::profile_line(&c.protection),
                methods: c.devices.methods.clone(),
            },
            CareerModal::History => Self::History {
                rows: view.history.clone(),
                loaded: view.history_loaded,
                before: c.history_before,
                has_previous: !c.history_back.is_empty(),
                has_next: view.history_next.is_some(),
            },
            CareerModal::Result => Self::Result {
                selected: c.selected_result.clone(),
                receipt: c.result().cloned().map(Box::new),
                expanded: c.expanded_player,
                storage: view.storage_enabled,
                local_player: c
                    .result()
                    .and_then(|r| local_participant(r, c))
                    .map(|p| p.player_id),
            },
            CareerModal::Friends => Self::Friends {
                tag: view.profile.as_ref().map(|p| p.nickname.clone()),
                friends: view.friends.clone(),
                found: view.found_player.clone(),
            },
            CareerModal::FriendProfile => Self::FriendProfile {
                id: c.visited_profile_id.clone(),
                profile: view.visited_profile.clone(),
                friends: view.friends.clone(),
            },
            CareerModal::WebLink => Self::Website(
                c.web.presentation(),
                view.profile
                    .as_ref()
                    .map_or_else(|| c.nickname.clone(), |p| p.nickname.clone()),
            ),
            CareerModal::Devices | CareerModal::SignIn => {
                Self::Devices(c.devices.presentation(), view.profile.clone())
            }
            CareerModal::Protect => Self::Protect(c.protection.clone()),
            CareerModal::Closed => unreachable!("closed screens have no panel"),
        }
    }

    fn same_location(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::History { before: a, .. }, Self::History { before: b, .. }) => a == b,
            (Self::Result { selected: a, .. }, Self::Result { selected: b, .. }) => a == b,
            (Self::FriendProfile { id: a, .. }, Self::FriendProfile { id: b, .. }) => a == b,
            _ => true,
        }
    }
}

#[derive(PartialEq)]
struct Panel {
    frame: Frame,
    page: Page,
    account: Option<String>,
    queue: QueueView,
    error: Option<String>,
    loading: bool,
    has_result: bool,
}

#[derive(Default)]
pub(super) struct Presentation {
    entry: Option<Entry>,
    panel: Option<Box<Panel>>,
}

pub(super) enum Scroll {
    Preserve,
    Reset,
}

impl Presentation {
    pub fn show_entry(&mut self, entry: Option<Entry>, mounted: bool) -> bool {
        let changed =
            self.panel.take().is_some() || self.entry != entry || entry.is_some() != mounted;
        self.entry = entry;
        changed
    }

    pub fn show_panel(
        &mut self,
        frame: Frame,
        career: &CareerClient,
        changed: bool,
        mounted: bool,
    ) -> Option<Scroll> {
        self.entry = None;
        let old = self.panel.as_deref().filter(|_| mounted);
        if old.is_some_and(|panel| panel.frame == frame) && !changed {
            return None;
        }
        let next = Panel {
            frame,
            page: Page::read(career),
            account: career.public_profile_id.clone(),
            queue: career.view.queue.clone(),
            error: career
                .request_error
                .clone()
                .or_else(|| server_error_text(&career.view)),
            loading: career.view.loading,
            has_result: career.view.last_result.is_some(),
        };
        if old == Some(&next) {
            return None;
        }
        let same_place = old.is_some_and(|p| {
            p.frame.modal == next.frame.modal
                && p.account == next.account
                && p.page.same_location(&next.page)
        });
        self.panel = Some(Box::new(next));
        Some(if same_place {
            Scroll::Preserve
        } else {
            Scroll::Reset
        })
    }
}
