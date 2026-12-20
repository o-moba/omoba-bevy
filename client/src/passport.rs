//! First native wallet integration: explicit terminal pairing before startup.
//! Tokens remain process-local; only scoped tickets enter the UDP protocol.
// i18n-strict
use crate::i18n::{tr, trf};
use omoba_passport::{
    NativeSession, PairingFlow, PairingState, PassportApi, pair_interactively, store, verify_local,
};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex, OnceLock},
};

static SESSION: OnceLock<NativeSession> = OnceLock::new();
type TicketResult = Arc<Mutex<Option<Result<String, String>>>>;
static TICKETS: OnceLock<Mutex<HashMap<(String, String), TicketResult>>> = OnceLock::new();

/// In-game wallet pairing, if one was started from the menu.
static PAIRING: Mutex<Option<PairingFlow>> = Mutex::new(None);
static WALLET_ERROR: Mutex<Option<Notice>> = Mutex::new(None);
static BROWSER_OPENED: Mutex<Option<String>> = Mutex::new(None);

/// A menu status line: client copy by key (shown in the language active when
/// the menu reads it), or prose from the SDK / the platform, shown as is.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Notice {
    Key(&'static str),
    Text(String),
    /// `account.wallet.unavailable` with the SDK's reason.
    WalletUnavailable(String),
}
impl Notice {
    fn text(&self) -> String {
        match self {
            Self::Key(key) => tr(key).to_owned(),
            Self::Text(text) => text.clone(),
            Self::WalletUnavailable(error) => {
                trf("account.wallet.unavailable", &[("error", error)])
            }
        }
    }
}

/// The browser-approval line shared by the wallet and account status.
fn approval_line(user_code: &str, verification_url: &str) -> String {
    trf(
        "account.status.approval",
        &[
            ("hint", &crate::platform::browser_approval_hint()),
            ("code", &user_code),
            ("url", &verification_url),
        ],
    )
}

/// What the menu shows about the wallet connection.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WalletView {
    Disconnected,
    Starting,
    AwaitingApproval {
        user_code: String,
        verification_url: String,
    },
    Connected,
    Failed(String),
}

pub fn is_connected() -> bool {
    SESSION.get().is_some()
}

pub(crate) fn avatar_library_signed_in() -> bool {
    account_connected() || is_connected()
}

/// Start pairing from the menu. A running attempt is left alone; a build
/// without Ekza never starts one.
pub fn connect() {
    if is_connected() || !crate::account_region::features().ekza {
        return;
    }
    let mut pairing = PAIRING.lock().unwrap();
    if let Some(flow) = pairing.as_ref().filter(|flow| flow.in_progress()) {
        if let PairingState::AwaitingApproval {
            verification_url, ..
        } = flow.state()
        {
            *WALLET_ERROR.lock().unwrap() = crate::platform::open_external_url(&verification_url)
                .err()
                .map(Notice::Text);
        }
        return;
    }
    *WALLET_ERROR.lock().unwrap() = None;
    *BROWSER_OPENED.lock().unwrap() = None;
    *pairing = match PassportApi::from_env() {
        Ok(api) => Some(PairingFlow::start(api.client().clone())),
        Err(error) => {
            *WALLET_ERROR.lock().unwrap() = Some(Notice::WalletUnavailable(error.to_string()));
            None
        }
    };
}

/// Advance pairing once per frame. Returns true on the frame the wallet
/// becomes connected, so the menu can list the purchased avatars.
pub fn poll_wallet() -> bool {
    let mut pairing = PAIRING.lock().unwrap();
    let Some(flow) = pairing.as_ref() else {
        return false;
    };
    match flow.state() {
        PairingState::AwaitingApproval {
            verification_url, ..
        } => {
            // Open the approval page once; the link stays on screen either way.
            let mut opened = BROWSER_OPENED.lock().unwrap();
            if opened.as_deref() != Some(verification_url.as_str()) {
                if let Err(error) = crate::platform::open_external_url(&verification_url) {
                    *WALLET_ERROR.lock().unwrap() = Some(Notice::Text(error));
                }
                *opened = Some(verification_url);
            }
            false
        }
        PairingState::Connected => {
            let connected = flow
                .take_session()
                .ok_or_else(|| "Wallet session was already collected".to_owned()) // i18n-allow: never shown
                .and_then(omoba_passport::accept_session)
                .is_ok_and(|session| SESSION.set(session).is_ok());
            *pairing = None;
            if connected {
                // A purchase made minutes ago may be newer than our catalogue.
                store::request_refresh();
            }
            connected
        }
        _ => false,
    }
}

pub fn wallet_view() -> WalletView {
    if is_connected() {
        return WalletView::Connected;
    }
    match PAIRING.lock().unwrap().as_ref().map(PairingFlow::state) {
        None | Some(PairingState::Cancelled | PairingState::Connected) => WalletView::Disconnected,
        Some(PairingState::Starting) => WalletView::Starting,
        Some(PairingState::AwaitingApproval {
            user_code,
            verification_url,
            ..
        }) => WalletView::AwaitingApproval {
            user_code,
            verification_url,
        },
        Some(PairingState::Failed(error)) => WalletView::Failed(error),
    }
}

/// One line for the menu, under "Choose Avatar".
pub fn wallet_button_label() -> &'static str {
    tr(match wallet_view() {
        WalletView::Starting => "account.wallet.button.connecting",
        WalletView::AwaitingApproval { .. } => "account.wallet.button.approve",
        WalletView::Connected => "account.wallet.button.connected",
        _ => "account.wallet.button.connect",
    })
}

pub fn wallet_status_line() -> String {
    if let Some(error) = WALLET_ERROR.lock().unwrap().as_ref() {
        return error.text();
    }
    match wallet_view() {
        WalletView::Disconnected => tr("account.wallet.status.idle").into(),
        WalletView::Starting => tr("account.status.contacting").into(),
        WalletView::AwaitingApproval {
            user_code,
            verification_url,
        } => approval_line(&user_code, &verification_url),
        WalletView::Connected => tr("account.wallet.status.connected").into(),
        // The SDK's own text.
        WalletView::Failed(error) => error,
    }
}

#[path = "ekza_account.rs"]
mod ekza_account;
pub use ekza_account::{
    account_button_label, account_connected, connect_account, library_avatars, poll_account,
};

pub enum TicketPoll {
    Free,
    Pending,
    Ready(String),
    Denied(String),
}

pub fn clear_tickets() {
    if let Some(tickets) = TICKETS.get() {
        tickets.lock().unwrap().clear();
    }
}

pub fn initialize() {
    if !crate::account_region::bound()
        || !crate::account_region::features().ekza
        || !std::env::var("OMOBA_PASSPORT_CONNECT").is_ok_and(|value| value == "1")
    {
        return;
    }
    match PassportApi::from_env().and_then(pair_interactively) {
        Ok(session) => {
            let _ = SESSION.set(session);
        }
        Err(error) => {
            eprintln!("Wallet connection unavailable: {error} Continuing with free avatars.")
        }
    }
}

/// Start the Ekza avatar store in the running connection profile's own folder
/// of the private settings directory (`ekza-store`; per profile in a contour
/// build, so a registry's link and caches never reach another). With a paired
/// wallet the first catalogue read is awaited so purchases are on the first
/// menu; otherwise it happens in the background. A build without Ekza starts
/// none of them (no store, account link, weapon library or placements) and
/// mounts no `ekza://` source.
pub fn initialize_store() -> Option<std::path::PathBuf> {
    if !crate::account_region::bound() || !crate::account_region::features().ekza {
        return None;
    }
    let root = crate::connection_profile::profile_file(crate::connection_profile::STORE_DIR)?;
    std::fs::create_dir_all(root.join("avatars")).ok()?;
    ekza_account::initialize(root.join("account/session.json"));
    store::initialize(root.clone(), SESSION.get().is_some());
    omoba_passport::weapon_store::initialize(root.clone());
    omoba_passport::sponsorship::initialize(root.clone());
    Some(root)
}

/// Avatars that ship with the game (plus roster entries staged by an
/// operator), as far as this player may pick them.
pub fn default_avatars() -> Vec<&'static omoba_passport::avatars::AvatarDefinition> {
    omoba_passport::avatars::avatar_roster()
        .iter()
        .filter(|avatar| can_select(avatar))
        .collect()
}

/// Free avatars creators prepared for Omoba and an Omoba owner approved. Anyone
/// may wear them; the server admits them from its own read of the registry.
pub fn community_avatars() -> Vec<&'static omoba_passport::avatars::AvatarDefinition> {
    let mine: Vec<_> = library_avatars()
        .iter()
        .map(|avatar| avatar.slug.clone())
        .collect();
    omoba_passport::avatars::store_avatars()
        .into_iter()
        .filter(|avatar| {
            store::free_access(&avatar.slug).unwrap_or(avatar.free) && !mine.contains(&avatar.slug)
        })
        .collect()
}

/// Asset path of an avatar thumbnail, wherever its file lives.
pub fn thumbnail_asset_path(avatar: &omoba_passport::avatars::AvatarDefinition) -> Option<String> {
    thumbnail_asset_path_in(avatar, store::knows(&avatar.slug))
}

/// Store assets keep their own thumbnails. Bundled heroes use fixed portrait
/// art so the roster stays recognizable regardless of local face settings.
pub fn thumbnail_asset_path_in(
    avatar: &omoba_passport::avatars::AvatarDefinition,
    in_store: bool,
) -> Option<String> {
    let file = avatar.thumbnail.as_deref()?;
    Some(if in_store {
        store::thumbnail_asset_path(file)
    } else if let Some(hero) = shared::HeroClass::ALL
        .into_iter()
        .find(|hero| hero.default_avatar_slug() == avatar.slug)
    {
        format!("ui/hero-portraits/{}.webp", hero.id())
    } else {
        format!("avatars/{file}")
    })
}

pub fn can_select(avatar: &omoba_passport::avatars::AvatarDefinition) -> bool {
    store::free_access(&avatar.slug).unwrap_or(avatar.free)
        || avatar.passport.as_ref().is_none_or(|protected| {
            SESSION
                .get()
                .is_some_and(|session| session.owns(protected).is_some())
        })
}

pub fn ticket_for_slug(slug: Option<&str>, session_id: &str) -> TicketPoll {
    let Some(avatar) = slug.and_then(omoba_passport::avatars::avatar_definition) else {
        return TicketPoll::Free;
    };
    let Some(protected) = &avatar.passport else {
        return TicketPoll::Free;
    };
    if store::free_access(&avatar.slug).unwrap_or(avatar.free) {
        // No ownership to prove. The model installs on first use like any store
        // avatar another player wears.
        return TicketPoll::Free;
    }
    let Some(session) = SESSION.get() else {
        // Logged only; the join screen shows `JoinRejection::AvatarNotAuthorized`.
        return TicketPoll::Denied("Connect your wallet before choosing a purchased avatar".into()); // i18n-allow
    };
    let key = (avatar.slug.clone(), session_id.to_owned());
    let mut tickets = TICKETS.get_or_init(Default::default).lock().unwrap();
    let state = tickets.entry(key).or_insert_with(|| {
        let result = Arc::new(Mutex::new(None));
        let output = result.clone();
        let session = session.clone();
        let protected = protected.clone();
        let session_id = session_id.to_owned();
        let path = omoba_passport::assets::client_asset_root()
            .join("avatars")
            .join(format!("{}.glb", avatar.slug));
        let slug = avatar.slug.clone();
        std::thread::spawn(move || {
            // Store avatars install on first use; roster entries staged by
            // passport-import are verified where they were placed.
            let installed = if store::knows(&slug) {
                store::install_blocking(&slug)
            } else {
                verify_local(&protected, &path)
            };
            let verified = installed
                .and_then(|()| omoba_passport::ticket(&session, &protected, &session_id))
                .map(|ticket| ticket.ticket);
            *output.lock().unwrap() = Some(verified);
        });
        result
    });
    match state.lock().unwrap().as_ref() {
        None => TicketPoll::Pending,
        Some(Ok(ticket)) => TicketPoll::Ready(ticket.clone()),
        Some(Err(error)) => TicketPoll::Denied(error.clone()),
    }
}

/// Shared order and source labels for Collection and the pre-match picker.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AvatarCatalogueSource {
    Default,
    Library,
    Purchased,
    Community,
}

impl AvatarCatalogueSource {
    pub fn label(self) -> &'static str {
        tr(match self {
            Self::Default => "account.source.default",
            Self::Library => "account.source.library",
            Self::Purchased => "account.source.purchased",
            Self::Community => "account.source.community",
        })
    }
}

pub struct AvatarCatalogueEntry {
    pub avatar: omoba_passport::avatars::AvatarDefinition,
    pub source: AvatarCatalogueSource,
}

pub struct AvatarCatalogue {
    pub entries: Vec<AvatarCatalogueEntry>,
    /// Identity/metadata/entitlement based; equal-count replacements change it.
    pub revision: u64,
    pub status: store::CatalogueStatus,
}

pub fn avatar_catalogue() -> AvatarCatalogue {
    let status = store::catalogue_status();
    let mut entries: Vec<_> = default_avatars()
        .into_iter()
        .map(|avatar| AvatarCatalogueEntry {
            avatar: avatar.clone(),
            source: AvatarCatalogueSource::Default,
        })
        .collect();
    let library: Vec<_> = library_avatars()
        .iter()
        .map(|avatar| avatar.slug.clone())
        .collect();
    let community: Vec<_> = community_avatars()
        .iter()
        .map(|avatar| avatar.slug.clone())
        .collect();
    let mut studio = Vec::new();
    for avatar in store::catalogue_definitions() {
        let source = if library.contains(&avatar.slug) {
            AvatarCatalogueSource::Library
        } else if community.contains(&avatar.slug) {
            AvatarCatalogueSource::Community
        } else if !avatar.free && can_select(&avatar) {
            AvatarCatalogueSource::Purchased
        } else {
            continue;
        };
        studio.push(AvatarCatalogueEntry { avatar, source });
    }
    let order = |source| match source {
        AvatarCatalogueSource::Default => 0,
        AvatarCatalogueSource::Library => 1,
        AvatarCatalogueSource::Purchased => 2,
        AvatarCatalogueSource::Community => 3,
    };
    studio.sort_by(|a, b| {
        order(a.source)
            .cmp(&order(b.source))
            .then(a.avatar.display_name.cmp(&b.avatar.display_name))
            .then(a.avatar.slug.cmp(&b.avatar.slug))
    });
    for entry in studio {
        if !entries
            .iter()
            .any(|existing| existing.avatar.slug == entry.avatar.slug)
        {
            entries.push(entry);
        }
    }
    let revision = catalogue_revision(&entries, &status);
    AvatarCatalogue {
        entries,
        revision,
        status,
    }
}

fn catalogue_revision(entries: &[AvatarCatalogueEntry], _status: &store::CatalogueStatus) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hash = std::collections::hash_map::DefaultHasher::new();
    for entry in entries {
        entry.avatar.slug.hash(&mut hash);
        entry.avatar.display_name.hash(&mut hash);
        entry.avatar.thumbnail.hash(&mut hash);
        entry.source.hash(&mut hash);
        entry.avatar.free.hash(&mut hash);
        entry.avatar.license.hash(&mut hash);
        entry.avatar.author.hash(&mut hash);
        entry.avatar.attribution.hash(&mut hash);
        can_select(&entry.avatar).hash(&mut hash);
    }
    hash.finish()
}

pub fn refresh_avatar_catalogue() {
    store::request_user_refresh();
}

/// Collection-facing connection status: no transport diagnostics or credentials.
pub fn avatar_account_status_line() -> String {
    ekza_account::account_status_line()
}

/// Current menu copy without rewriting the immutable model/approval identity.
pub fn avatar_display_name(slug: Option<&str>) -> String {
    let Some(slug) = slug else {
        return tr("account.avatar.default").into();
    };
    store::catalogue_definitions()
        .into_iter()
        .find(|avatar| avatar.slug == slug)
        .map(|avatar| avatar.display_name)
        .or_else(|| {
            omoba_passport::avatars::avatar_definition(slug)
                .map(|avatar| avatar.display_name.clone())
        })
        .unwrap_or_else(|| tr("account.avatar.default").into())
}

#[cfg(test)]
mod catalogue_tests {
    use super::*;

    #[test]
    fn every_default_hero_has_distinct_bundled_portrait_art() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
        let mut portraits = std::collections::HashSet::new();
        for hero in shared::HeroClass::ALL {
            let avatar = omoba_passport::avatars::avatar_roster()
                .iter()
                .find(|avatar| avatar.slug == hero.default_avatar_slug())
                .unwrap();
            let path = thumbnail_asset_path_in(avatar, false).unwrap();
            assert_eq!(path, format!("ui/hero-portraits/{}.webp", hero.id()));
            let bytes = std::fs::read(root.join(path)).unwrap();
            assert_eq!(&bytes[8..12], b"WEBP");
            assert!(portraits.insert(bytes), "duplicate portrait for {hero:?}");
        }
    }

    #[test]
    fn loading_and_empty_status_do_not_invalidate_avatar_controls() {
        let entries = vec![AvatarCatalogueEntry {
            avatar: omoba_passport::avatars::avatar_roster()[0].clone(),
            source: AvatarCatalogueSource::Default,
        }];
        assert_eq!(
            catalogue_revision(&entries, &store::CatalogueStatus::Loading { cached: 0 }),
            catalogue_revision(&entries, &store::CatalogueStatus::Empty)
        );
    }

    #[test]
    fn same_slug_metadata_changes_invalidate_the_catalogue_snapshot() {
        let avatar = omoba_passport::avatars::avatar_roster()[0].clone();
        let status = store::CatalogueStatus::Ready { count: 1 };
        let mut entries = vec![AvatarCatalogueEntry {
            avatar,
            source: AvatarCatalogueSource::Community,
        }];
        let before = catalogue_revision(&entries, &status);
        entries[0].avatar.display_name.push_str(" revised"); // i18n-allow: test data
        assert_ne!(before, catalogue_revision(&entries, &status));
        let named = catalogue_revision(&entries, &status);
        entries[0].avatar.thumbnail = Some("changed.png".into());
        assert_ne!(named, catalogue_revision(&entries, &status));
        let pictured = catalogue_revision(&entries, &status);
        entries[0].avatar.free = !entries[0].avatar.free;
        assert_ne!(pictured, catalogue_revision(&entries, &status));
    }

    #[test]
    fn same_count_identity_and_source_changes_invalidate_catalogue() {
        let roster = omoba_passport::avatars::avatar_roster();
        assert!(roster.len() > 1);
        let make = |index: usize, source| {
            vec![AvatarCatalogueEntry {
                avatar: roster[index].clone(),
                source,
            }]
        };
        let status = store::CatalogueStatus::Ready { count: 1 };
        let first = catalogue_revision(&make(0, AvatarCatalogueSource::Default), &status);
        assert_ne!(
            first,
            catalogue_revision(&make(1, AvatarCatalogueSource::Default), &status)
        );
        assert_ne!(
            first,
            catalogue_revision(&make(0, AvatarCatalogueSource::Library), &status)
        );
    }
}
