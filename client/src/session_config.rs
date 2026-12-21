//! Named timing thresholds for multiplayer session lifecycle (TASK-14).
//! Values are tuned for local playtest; the lifecycle is summarized in `docs/features.md`
//! (client session lifecycle) and `docs/ARCHITECTURE.md` (protocol rules).
//!
//! **Failure detection** (client): stale qualifying snapshot ([`T_STALE_SNAPSHOT`]), transport
//! send/recv error streaks ([`TRANSPORT_CONSECUTIVE_SEND_ERRORS`],
//! [`TRANSPORT_CONSECUTIVE_RECV_ERRORS`]), UDP thread signals ([`crate::net::transport::NetThreadSignal`]),
//! snapshot channel disconnect ([`crate::net::NetIncomingDisconnected`]), and bounded wait in
//! **WaitingForServer** ([`T_WAIT_MAX`]).
//!
//! **Server address at startup** ([`startup_server_addr`], used by `net`):
//! 1. Desktop only: a non-empty `GAME_SERVER_ADDR` environment variable
//! 2. The running connection profile's lobby (`crate::connection_profile`):
//!    production's public lobby, or a contour build's chosen profile
//!
//! **Contour builds.** A build with `OMOBA_DEFAULT_CONFIG_DIR_SUFFIX` (a dev-contour
//! tester build from `scripts/release.py build … --contour dev`) never offers or
//! accepts the production lobby. Its bound account region chooses the dev
//! endpoints. [`GameService`] also checks the UDP destination after DNS resolution.
//! On the shared RU host each dev service has a dedicated port.
//!
//! **Failure detection** (TASK-14): `net::update_session_lifecycle` tears down on stale snapshot
//! (`is_stale` + [`T_STALE_SNAPSHOT`]), on `NetThreadSignal::TransportFailure` from the UDP thread
//! (send/recv thresholds below), and on implicit loss if the network thread stops servicing the
//! outgoing channel (`Disconnected`). See `RUNBOOK.md` for manual checks.

use std::time::Duration;

/// Safe local fallback even when a developer supplies an invalid build-time endpoint.
pub const FALLBACK_GAME_SERVER_ADDR: &str = "127.0.0.1:4000";

/// Public beta lobby. Match workers are allocated by this endpoint.
pub const BETA_GAME_SERVER_ADDR: &str = "77.246.105.57:4000";

const RU_HOST: std::net::Ipv4Addr = std::net::Ipv4Addr::new(212, 113, 117, 105);
const RU_DEV_LOBBY_PORT: u16 = 4100;
const RU_DEV_WORKER_PORT: u16 = 41100;

/// Host-only checks (including HTTP) never authorize a shared production address.
const PRODUCTION_LOBBY_HOSTS: &[std::net::Ipv4Addr] =
    &[std::net::Ipv4Addr::new(77, 246, 105, 57), RU_HOST];

/// Public production zones (global `omoba.io` and `ekza.io`, the RU market's `omoba.ru`);
/// inside them only `<contour>.<zone>` names belong to a contour build.
const PUBLIC_ZONES: &[&str] = &["omoba.io", "ekza.io", "omoba.ru"];

/// The contour this build was made for: `Some("dev")` for a dev-contour tester build,
/// `None` for production. The same compile-time value names the settings folder
/// (`crate::platform`).
pub(crate) const BUILD_CONTOUR: Option<&str> = match option_env!("OMOBA_DEFAULT_CONFIG_DIR_SUFFIX")
{
    Some(suffix) if !suffix.is_empty() => Some(suffix),
    _ => None,
};

/// The Omoba market a player is pointed to for free items, without the scheme:
/// the running connection profile's (`app.omoba.io/market` in production,
/// `app.<contour>.omoba.io/market` for a contour build's own servers), so a
/// tester is never sent to the production market. The i18n hints show it as
/// `{market}`. Empty in a build without Ekza, which names no market.
pub(crate) fn market_address() -> String {
    use crate::connection_profile::{active, for_market};
    for_market(active().clone(), crate::account_region::features().ekza).market
}

/// The lobby this process connects to unless a desktop `GAME_SERVER_ADDR`
/// overrides it: the running connection profile's.
pub(crate) fn default_server_addr() -> &'static str {
    crate::connection_profile::active().lobby.as_str()
}

/// The lobby at startup: a desktop `GAME_SERVER_ADDR` (developers and
/// self-hosters; phones read none), else the connection profile's lobby. A
/// saved address is no longer an input: production builds have no server
/// selection, and a contour build's profile owns its lobby.
pub(crate) fn startup_server_addr() -> String {
    crate::connection_profile::desktop_override("GAME_SERVER_ADDR")
        .unwrap_or_else(|| default_server_addr().to_owned())
}

/// Whether a build of `contour` may connect to `host` (an IP literal or a DNS
/// name, without the port). Production builds accept every host; a contour build
/// refuses the production lobby and every production `omoba.io` / `ekza.io` / `omoba.ru` name.
/// This build's rule is `endpoint_allowed_for(BUILD_CONTOUR, host)`.
pub(crate) fn endpoint_allowed_for(contour: Option<&str>, host: &str) -> bool {
    endpoint_allowed_in_region(contour, shared::region::active().map(|r| r.id), host)
}

/// The same guard with an explicit authority, for signed directory validation
/// before a process-global account region or network transport is installed.
pub(crate) fn endpoint_allowed_in_region(
    contour: Option<&str>,
    region: Option<shared::region::RegionId>,
    host: &str,
) -> bool {
    if let Some(region) = region
        && !region_endpoint_allowed(region, host)
    {
        return false;
    }
    let Some(contour) = contour else {
        return true;
    };
    let host = host
        .trim()
        .trim_start_matches('[')
        .trim_end_matches(']')
        .trim_end_matches('.')
        .to_ascii_lowercase();
    if let Ok(address) = host.parse::<std::net::IpAddr>() {
        let v4 = match address {
            std::net::IpAddr::V4(v4) => Some(v4),
            std::net::IpAddr::V6(v6) => v6.to_ipv4_mapped(),
        };
        return !v4.is_some_and(|v4| PRODUCTION_LOBBY_HOSTS.contains(&v4));
    }
    let in_zone = |zone: &str| host == zone || host.ends_with(&format!(".{zone}"));
    !PUBLIC_ZONES
        .iter()
        .any(|zone| in_zone(zone) && !in_zone(&format!("{contour}.{zone}")))
}

#[derive(Clone, Copy)]
pub(crate) enum GameService {
    Lobby,
    Worker,
}

impl GameService {
    // Keep in sync with ops/vps/ru/omoba-lobby-ru.service and nftables-omoba.conf.
    // Both user-facing names and the resolved socket destination pass this check.
    fn allows_rustore(
        self,
        contour: Option<&str>,
        region: Option<shared::region::RegionId>,
        host: &str,
        port: u16,
    ) -> bool {
        if contour.is_some() || region != Some(shared::region::RegionId::Ru) {
            return false;
        }
        let production = host.eq_ignore_ascii_case(r"lobby.omoba.ru")
            || host
                .parse::<std::net::IpAddr>()
                .is_ok_and(|ip| ip.to_canonical() == std::net::IpAddr::V4(RU_HOST));
        production
            && match self {
                Self::Lobby => port == 4000,
                Self::Worker => (41000..=41015).contains(&port),
            }
    }

    pub(crate) fn allows(
        self,
        contour: Option<&str>,
        region: Option<shared::region::RegionId>,
        host: &str,
        port: u16,
    ) -> bool {
        let host = host.trim_end_matches('.');
        if shared::region::rustore_build() {
            return self.allows_rustore(contour, region, host, port);
        }
        let shared_ip = host
            .parse::<std::net::IpAddr>()
            .is_ok_and(|ip| ip.to_canonical() == std::net::IpAddr::V4(RU_HOST));
        let dev_name = host.eq_ignore_ascii_case(r"lobby.dev.omoba.ru");
        if dev_name || shared_ip && contour.is_some() {
            let expected = match self {
                Self::Lobby => RU_DEV_LOBBY_PORT,
                Self::Worker => RU_DEV_WORKER_PORT,
            };
            return contour == Some("dev")
                && region == Some(shared::region::RegionId::Ru)
                && port == expected;
        }
        if shared_ip && matches!(port, RU_DEV_LOBBY_PORT | RU_DEV_WORKER_PORT) {
            return false;
        }
        endpoint_allowed_in_region(contour, region, host)
    }
}

/// Known regional authorities cannot be crossed by an old desktop override or
/// worker redirect. Explicit loopback/self-host endpoints remain developer tools.
fn region_endpoint_allowed(region: shared::region::RegionId, host: &str) -> bool {
    let host = host
        .trim()
        .trim_start_matches('[')
        .trim_end_matches(']')
        .trim_end_matches('.')
        .to_ascii_lowercase();
    let ip = host
        .parse::<std::net::IpAddr>()
        .ok()
        .and_then(|ip| match ip {
            std::net::IpAddr::V4(ip) => Some(ip),
            std::net::IpAddr::V6(ip) => ip.to_ipv4_mapped(),
        });
    let ru = host == "omoba.ru" || host.ends_with(".omoba.ru") || ip == Some(RU_HOST);
    let global = host == "omoba.io"
        || host.ends_with(".omoba.io")
        || ip == Some(std::net::Ipv4Addr::new(77, 246, 105, 57));
    match region {
        shared::region::RegionId::Global => !ru,
        shared::region::RegionId::Ru => !global,
    }
}

/// The lobby compiled into this build (`OMOBA_DEFAULT_GAME_SERVER_ADDR`, set by
/// `scripts/release.py --server` or a contour's default), if any. The running
/// lobby is the connection profile's ([`default_server_addr`]): this one, else
/// the public beta in production or the contour's own lobby, never the
/// production beta in a contour build.
pub(crate) const COMPILED_GAME_SERVER_ADDR: Option<&str> =
    option_env!("OMOBA_DEFAULT_GAME_SERVER_ADDR");

/// Outbound keepalive / retry interval while waiting for the first qualifying snapshot (P1).
pub const T_RETRY: Duration = Duration::from_secs(2);

/// Max wall time in **WaitingForServer** before moving to **Disconnected** with Retry (P1).
pub const T_WAIT_MAX: Duration = Duration::from_secs(45);

/// **Connected**: no qualifying snapshot for this continuous wall time ⇒ session loss (P3).
pub const T_STALE_SNAPSHOT: Duration = Duration::from_secs(3);

/// Consecutive UDP recv errors (excluding `WouldBlock`) before transport is treated as failed (P3).
pub const TRANSPORT_CONSECUTIVE_RECV_ERRORS: u32 = 8;

/// Consecutive UDP send failures before transport is treated as failed (P3).
pub const TRANSPORT_CONSECUTIVE_SEND_ERRORS: u32 = 6;

/// Returns true when `last` is missing or older than `limit` relative to `now`.
pub fn is_stale(
    last: Option<std::time::Instant>,
    now: std::time::Instant,
    limit: Duration,
) -> bool {
    last.is_none_or(|t| now.saturating_duration_since(t) >= limit)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rustore_pins_lobby_and_worker_destinations() {
        use shared::region::RegionId::{Global, Ru};
        let lobby = GameService::Lobby;
        let worker = GameService::Worker;
        let ip = RU_HOST.to_string();
        for host in [r"lobby.omoba.ru", &ip, "::ffff:212.113.117.105"] {
            assert!(lobby.allows_rustore(None, Some(Ru), host, 4000));
            assert!(!lobby.allows_rustore(None, Some(Ru), host, 41000));
            for port in [41000, 41015] {
                assert!(worker.allows_rustore(None, Some(Ru), host, port));
            }
            for port in [4000, 4100, 40999, 41016, 41100] {
                assert!(!worker.allows_rustore(None, Some(Ru), host, port));
            }
        }
        for (service, port) in [(lobby, 4000), (worker, 41000)] {
            for host in [
                r"lobby.dev.omoba.ru",
                "other.omoba.ru",
                r"lobby.omoba.ru.example",
                "::ffff:77.246.105.57",
                "203.0.113.1",
                "127.0.0.1",
            ] {
                assert!(!service.allows_rustore(None, Some(Ru), host, port));
            }
            assert!(!service.allows_rustore(Some("dev"), Some(Ru), &ip, port));
            assert!(!service.allows_rustore(None, Some(Global), &ip, port));
            assert!(!service.allows_rustore(None, None, &ip, port));
        }
    }
    #[test]
    fn account_region_refuses_known_foreign_lobbies_and_worker_redirects() {
        use shared::region::RegionId;
        for host in [
            "77.246.105.57",
            "LOBBY.OMOBA.IO",
            "LOBBY.DEV.OMOBA.IO",
            "[::ffff:77.246.105.57]",
        ] {
            assert!(!region_endpoint_allowed(RegionId::Ru, host), "{host}");
            assert!(region_endpoint_allowed(RegionId::Global, host), "{host}");
        }
        for host in [
            "212.113.117.105",
            "LOBBY.OMOBA.RU.",
            "LOBBY.DEV.OMOBA.RU",
            "[::ffff:212.113.117.105]",
        ] {
            assert!(!region_endpoint_allowed(RegionId::Global, host), "{host}");
            assert!(region_endpoint_allowed(RegionId::Ru, host), "{host}");
        }
        assert!(!endpoint_allowed_for(Some("dev"), "212.113.117.105"));
        assert!(!endpoint_allowed_for(
            Some("dev"),
            "[::ffff:212.113.117.105]"
        ));
    }

    #[test]
    fn shared_ru_udp_services_are_scoped_to_the_bound_region_and_contour() {
        use shared::region::RegionId::{Global, Ru};
        for host in [
            "212.113.117.105",
            "::ffff:212.113.117.105",
            r"LOBBY.DEV.OMOBA.RU.",
        ] {
            for (service, permitted) in [(GameService::Lobby, 4100), (GameService::Worker, 41100)] {
                for port in [4000, 4100, 41000, 41001, 41100, 41101] {
                    assert_eq!(
                        service.allows(Some("dev"), Some(Ru), host, port),
                        port == permitted
                    );
                }
                assert!(!service.allows(Some("dev"), Some(Global), host, permitted));
                assert!(!service.allows(Some("dev"), None, host, permitted));
                assert!(!service.allows(None, Some(Ru), host, permitted));
                assert!(!service.allows(Some("qa"), Some(Ru), host, permitted));
                assert!(!service.allows(Some("dev"), Some(Ru), "77.246.105.57", permitted));
            }
        }
        assert!(GameService::Lobby.allows(None, Some(Ru), "212.113.117.105", 4000));
        assert!(GameService::Worker.allows(None, Some(Ru), "212.113.117.105", 41000));
    }

    #[test]
    fn is_stale_none_is_stale() {
        let now = std::time::Instant::now();
        assert!(is_stale(None, now, Duration::from_secs(1)));
    }

    #[test]
    fn is_stale_recent_not_stale() {
        let now = std::time::Instant::now();
        assert!(!is_stale(Some(now), now, Duration::from_secs(10)));
    }

    #[test]
    fn is_stale_old_is_stale() {
        let now = std::time::Instant::now();
        let old = now.checked_sub(Duration::from_secs(10)).unwrap_or(now);
        assert!(is_stale(Some(old), now, Duration::from_secs(3)));
    }

    /// Frozen TASK-14 policy: keep literals in this module only; tests lock expected playtest values.
    #[test]
    fn task_14_timing_constants_match_frozen_spec() {
        assert_eq!(T_RETRY, Duration::from_secs(2));
        assert_eq!(T_WAIT_MAX, Duration::from_secs(45));
        assert_eq!(T_STALE_SNAPSHOT, Duration::from_secs(3));
        assert_eq!(TRANSPORT_CONSECUTIVE_RECV_ERRORS, 8);
        assert_eq!(TRANSPORT_CONSECUTIVE_SEND_ERRORS, 6);
    }

    #[test]
    fn a_dev_build_refuses_every_production_lobby_address() {
        let dev = Some("dev");
        for host in [
            "77.246.105.57",
            " 77.246.105.57 ",
            "::ffff:77.246.105.57",
            "[::ffff:77.246.105.57]",
            "omoba.io",
            "app.omoba.io",
            "play.omoba.io",
            "LOBBY.OMOBA.IO.",
            "ekza.io",
            "registry.ekza.io",
            "avatar.ekza.io",
            "omoba.ru",
            // Capitalised: the i18n scan reads `lobby.omoba.ru` as a `lobby.*` key.
            "Lobby.omoba.ru",
            "Account.Omoba.RU.",
        ] {
            assert!(!endpoint_allowed_for(dev, host), "{host}");
        }
        for host in [
            "play.dev.omoba.io",
            "Lobby.Dev.Omoba.IO.",
            "dev.omoba.io",
            "x.dev.ekza.io",
            "203.0.113.10",
            "127.0.0.1",
            "::1",
            "localhost",
            "192.168.1.20",
            "notomoba.io",
            "notomoba.ru",
            "play.dev.omoba.io.example",
        ] {
            assert!(endpoint_allowed_for(dev, host), "{host}");
        }
    }

    #[test]
    fn this_build_accepts_the_production_lobby_only_outside_a_contour() {
        for address in [
            BETA_GAME_SERVER_ADDR,
            "[::ffff:77.246.105.57]:4000",
            "app.omoba.io:4000",
        ] {
            assert_eq!(
                crate::persistence::validate_game_server_addr(address).is_some(),
                BUILD_CONTOUR.is_none(),
                "{address}"
            );
        }
        assert!(crate::persistence::validate_game_server_addr("127.0.0.1:4000").is_some());
    }

    #[test]
    fn this_builds_market_and_lobby_match_its_contour() {
        let address = market_address();
        assert_eq!(address.is_empty(), !crate::account_region::features().ekza);
        if crate::account_region::features().ekza {
            assert_eq!(address == "app.omoba.io/market", BUILD_CONTOUR.is_none());
            assert!(endpoint_allowed_for(
                BUILD_CONTOUR,
                address.split('/').next().unwrap()
            ));
        }
        let lobby = default_server_addr();
        assert!(crate::persistence::validate_game_server_addr(lobby).is_some());
        if BUILD_CONTOUR.is_none() {
            assert_eq!(
                lobby,
                COMPILED_GAME_SERVER_ADDR.unwrap_or(BETA_GAME_SERVER_ADDR)
            );
        } else {
            assert_ne!(lobby, BETA_GAME_SERVER_ADDR);
        }
    }

    #[test]
    fn the_startup_lobby_is_the_profiles_unless_a_desktop_override_is_set() {
        let expected = std::env::var("GAME_SERVER_ADDR")
            .ok()
            .filter(|value| !value.trim().is_empty())
            .filter(|_| !cfg!(any(target_os = "android", target_os = "ios")))
            .map(|value| value.trim().to_owned())
            .unwrap_or_else(|| default_server_addr().to_owned());
        assert_eq!(startup_server_addr(), expected);
    }
}
