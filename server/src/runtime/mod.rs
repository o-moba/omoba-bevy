//! The authoritative UDP game server runtime: its ports (transport, clock,
//! career store), the sub-runtimes and the process entry point.

use std::collections::{HashMap, HashSet};
use std::io;
use std::net::UdpSocket;
use std::time::{Duration, Instant};

use crate::career_port::CareerPort;
use crate::combat_feedback::CombatLog;
use crate::game_world::GameWorld;
use crate::match_rules::{MatchConfig, MatchMode, MatchRules};
use crate::runtime::dispatch::CLIENT_DATAGRAM_RECEIVE_CAPACITY;
use crate::runtime::ports::{Clock, SystemClock, Transport, UdpTransport};
use crate::world::load_map_config;
use crate::{
    bots, career_backend, career_runtime, match_service, party, passport_admission, prematch,
    public_transport, sandbox, social, targeting_qa,
};

#[cfg(test)]
use crate::runtime::ports::{ManualClock, MemoryTransport};

pub(crate) mod dispatch;
mod handlers;
pub(crate) mod ports;
pub(crate) mod prejoin;
pub(crate) mod tick;

pub(crate) const DEFAULT_BIND_ADDR: &str = "0.0.0.0:4000";

pub(crate) const PLAYER_TIMEOUT: Duration = Duration::from_secs(5);

pub(crate) const SIMULATION_STEP_SLEEP: Duration = Duration::from_millis(10);

pub(crate) const NETWORK_DIAGNOSTIC_INTERVAL: Duration = Duration::from_secs(1);

#[derive(Default)]
pub(crate) struct RateLimitedDiagnostic {
    pub(crate) last_emitted_at: Option<Instant>,
    pub(crate) suppressed: u64,
}

impl RateLimitedDiagnostic {
    /// Returns the number of suppressed events when this occurrence should be
    /// logged. Calls inside the interval are counted without producing output.
    pub(crate) fn record(&mut self, now: Instant) -> Option<u64> {
        if self
            .last_emitted_at
            .is_none_or(|last| now.duration_since(last) >= NETWORK_DIAGNOSTIC_INTERVAL)
        {
            self.last_emitted_at = Some(now);
            return Some(std::mem::take(&mut self.suppressed));
        }
        self.suppressed = self.suppressed.saturating_add(1);
        None
    }
}

/// Whether datagrams for `player` can go to `addr` at all: a human seat on a
/// real network endpoint. Bots and detached human seats (bot- or
/// idle-controlled after a Leave or timeout) live at internal `[::]:N` actor
/// addresses that the IPv4 socket cannot address, so every per-tick stream
/// skips them instead of failing once per datagram.
pub(crate) fn network_endpoint(
    addr: std::net::SocketAddr,
    player: &crate::entities::ConnectedPlayer,
) -> bool {
    !bots::is_bot_address(addr) && !player.hero.identity.is_bot
}

impl ServerRuntime {
    /// A recipient of the match streams (world snapshots, chat and
    /// reactions): a human network endpoint that passed this role's endpoint
    /// admission. A seat whose human left or timed out moves to an internal
    /// address (worker) or out of the roster (standalone), so it never
    /// matches; its identity-keyed subscriptions resume on reclaim.
    pub(crate) fn live_match_endpoint(&self, addr: std::net::SocketAddr, now: Instant) -> bool {
        self.world
            .players
            .get(&addr)
            .is_some_and(|player| network_endpoint(addr, player))
            && if self.match_service.is_public() {
                self.public_transport.validated(addr, now)
            } else {
                self.endpoint_verified(addr)
            }
    }
}

pub(crate) struct ServerRuntime {
    pub(crate) fair_play: crate::fair_play::FairPlay,
    pub(crate) match_votes: crate::match_votes::MatchVotes,
    pub(crate) session_recovery: crate::session_recovery::SessionRecovery,
    pub(crate) sandbox: Option<sandbox::SandboxRuntime>,
    pub(crate) match_service: match_service::MatchService,
    pub(crate) public_transport: public_transport::PublicTransport,
    pub(crate) load_metrics: crate::load_metrics::LoadMetrics,
    pub(crate) prematch: prematch::PrematchRuntime,
    pub(crate) social: social::SocialRuntime,
    pub(crate) party: party::PartyState,
    pub(crate) bots: bots::BotControllers,
    pub(crate) career: career_runtime::CareerRuntime,
    pub(crate) combat_log: CombatLog,
    pub(crate) passport_admissions: passport_admission::PassportAdmissions,
    /// Datagram I/O; `UdpTransport` in the process, `MemoryTransport` in tests.
    pub(crate) transport: Box<dyn Transport>,
    /// The tick path's time source; `SystemClock` in the process,
    /// `ManualClock` in tests. Leaf helpers take `now` as a parameter.
    pub(crate) clock: Box<dyn Clock>,
    pub(crate) world: GameWorld,
    pub(crate) victory_at: Option<Instant>,
    pub(crate) recv_buf: Vec<u8>,
    pub(crate) invalid_request_diagnostic: RateLimitedDiagnostic,
    pub(crate) snapshot_send_diagnostic: RateLimitedDiagnostic,
    /// Standalone only: status-reply bookkeeping per unverified endpoint.
    pub(crate) prejoin_replies: HashMap<std::net::SocketAddr, prejoin::PrejoinReply>,
    pub(crate) prejoin_limit_diagnostic: RateLimitedDiagnostic,
    pub(crate) last_snapshot_at: Instant,
    pub(crate) last_bootstrap_at: Instant,
    pub(crate) last_simulation_at: Instant,
    pub(crate) rules: MatchRules,
    pub(crate) targeting_qa: bool,
    pub(crate) server_epoch: u64,
    pub(crate) match_id: u64,
    pub(crate) snapshot_tick: u64,
    pub(crate) match_started_at: Option<Instant>,
    pub(crate) empty_since: Option<Instant>,
    /// Worker only: since when a running match has had no human on a
    /// network endpoint (`match_lifecycle.rs`).
    pub(crate) unattended_since: Option<Instant>,
    /// Optional operator limit on a running match (`OMOBA_MATCH_MAX_DURATION_SECS`).
    pub(crate) max_match_duration: Option<Duration>,
    pub(crate) metrics_players: HashMap<u64, (u32, bool)>,
    pub(crate) metrics_objectives: HashSet<u64>,
}

/// The process start time as the epoch: odd, so a zero epoch never occurs.
fn fresh_server_epoch() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos() as u64
        | 1
}

impl ServerRuntime {
    /// A runtime over a bound non-blocking socket, the system clock and the
    /// career store configured by the environment (the process shape).
    #[cfg(test)]
    pub(crate) fn new(socket: UdpSocket, match_config: MatchConfig) -> Self {
        Self::new_with_map(
            socket,
            match_config,
            shared::map::ResolvedMap::default(),
            crate::admission::Limits::default(),
        )
    }

    pub(crate) fn new_with_map(
        socket: UdpSocket,
        match_config: MatchConfig,
        map_config: shared::map::ResolvedMap,
        limits: crate::admission::Limits,
    ) -> Self {
        let server_epoch = fresh_server_epoch();
        let mut runtime = Self::with_ports(
            Box::new(UdpTransport(socket)),
            Box::new(SystemClock),
            server_epoch,
            Box::new(career_backend::CareerBackend::new(server_epoch, limits)),
            match_config,
            map_config,
        );
        runtime.public_transport = public_transport::PublicTransport::new(limits);
        runtime
    }

    /// A socket-free runtime on a manual clock and an in-memory career
    /// store; the runtime's epoch is the store's.
    #[cfg(test)]
    pub(crate) fn for_test(
        transport: MemoryTransport,
        clock: ManualClock,
        career: career_backend::MemoryCareer,
        match_config: MatchConfig,
    ) -> Self {
        let server_epoch = career.epoch();
        Self::with_ports(
            Box::new(transport),
            Box::new(clock),
            server_epoch,
            Box::new(career),
            match_config,
            shared::map::ResolvedMap::default(),
        )
    }

    /// The one constructor: every other shape is a choice of ports. `career`
    /// must have been built for `server_epoch` (challenges carry it).
    pub(crate) fn with_ports(
        transport: Box<dyn Transport>,
        clock: Box<dyn Clock>,
        server_epoch: u64,
        career: Box<dyn CareerPort>,
        match_config: MatchConfig,
        map_config: shared::map::ResolvedMap,
    ) -> Self {
        let now = clock.now();
        Self {
            fair_play: Default::default(),
            match_votes: Default::default(),
            session_recovery: Default::default(),
            sandbox: None,
            match_service: match_service::MatchService::default(),
            public_transport: public_transport::PublicTransport::default(),
            load_metrics: crate::load_metrics::LoadMetrics::from_env(now),
            prematch: prematch::PrematchRuntime::default(),
            bots: bots::BotControllers::with_persona_seed(server_epoch),
            social: social::SocialRuntime::default(),
            party: party::PartyState::default(),
            career: career_runtime::CareerRuntime::new(career),
            combat_log: CombatLog::default(),
            passport_admissions: passport_admission::PassportAdmissions::default(),
            transport,
            clock,
            world: GameWorld::new(map_config, now),
            victory_at: None,
            recv_buf: vec![0_u8; CLIENT_DATAGRAM_RECEIVE_CAPACITY],
            invalid_request_diagnostic: RateLimitedDiagnostic::default(),
            snapshot_send_diagnostic: RateLimitedDiagnostic::default(),
            prejoin_replies: HashMap::new(),
            prejoin_limit_diagnostic: RateLimitedDiagnostic::default(),
            last_snapshot_at: now,
            last_bootstrap_at: now,
            last_simulation_at: now,
            rules: MatchRules::from(match_config),
            targeting_qa: targeting_qa::enabled(match_config.mode),
            server_epoch,
            match_id: 1,
            snapshot_tick: 0,
            match_started_at: None,
            empty_since: None,
            unattended_since: None,
            max_match_duration: None,
            metrics_players: HashMap::new(),
            metrics_objectives: HashSet::new(),
        }
    }
}

impl ServerRuntime {
    fn validate_standalone_ranked_roster_size(&self) -> io::Result<()> {
        let class_count = shared::HeroClass::ALL.len();
        if self.career_queue_enabled() && self.rules.roster_size() as usize > class_count {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!(
                    "Standalone Ranked requires a unique class per player. Set OMOBA_TEAM_SIZE to {} or less ({class_count} available classes).",
                    class_count / 2
                ),
            ));
        }
        Ok(())
    }

    fn shutdown_gracefully(&mut self) -> io::Result<()> {
        let now = self.clock.now();
        let outcome = if self.match_started_at.is_some() {
            shared::career::MatchOutcome::Interrupted
        } else {
            shared::career::MatchOutcome::Abandoned
        };
        self.finish_career_round(outcome, None, now);
        if let match_service::MatchService::Worker(worker) = &mut self.match_service {
            worker.aborted = !matches!(
                self.world.game_state,
                shared::wire::GameState::Victory { .. }
            );
            worker.last_status = None;
        }
        let deadline = Instant::now() + Duration::from_secs(15);
        loop {
            let now = self.clock.now();
            let flushed = self.flush_career_for_shutdown(now);
            if flushed && let match_service::MatchService::Worker(worker) = &mut self.match_service
            {
                // The final terminal receipt must not wait for the normal 1 s
                // heartbeat: exiting with a stale Settling receipt would spawn
                // an unnecessary recovery worker despite successful settlement.
                worker.last_status = None;
            }
            if self.match_service.worker().is_some() {
                self.tick_match_service(now);
            }
            self.send_career_views(now);
            if flushed {
                println!("SHUTDOWN_METRIC terminal_outbox=durable");
                return Ok(());
            }
            if Instant::now() >= deadline {
                return Err(io::Error::other(
                    "Graceful shutdown could not confirm the durable outbox within 15 seconds; preserve outboxes and inspect storage errors",
                ));
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

pub(crate) fn run() -> io::Result<()> {
    let shutdown = crate::shutdown::ShutdownSignal::install()?;
    shared::catalog::ensure_loaded();
    // The one environment read of the avatar roster source; admission and
    // slug normalization use this roster for the process lifetime.
    let roster = omoba_passport::avatars::init_avatar_roster(
        &omoba_passport::avatars::RosterSource::from_env(),
    );
    println!("{}", roster.summary());
    let map_path = std::env::var_os("OMOBA_MAP_CONFIG").map(std::path::PathBuf::from);
    let map_config = load_map_config(map_path.as_deref())?;
    println!(
        "Map profile: {} geometry: {} structures: {}",
        map_config.map_profile,
        map_config.geometry_id,
        map_config.structures.len()
    );
    let bind_addr = std::env::var("SERVER_ADDR").unwrap_or_else(|_| DEFAULT_BIND_ADDR.to_owned());
    let socket = UdpSocket::bind(&bind_addr)?;
    socket.set_nonblocking(true)?;
    println!("UDP game server is listening on {bind_addr}");

    let limits = crate::admission::Limits::from_env().map_err(io::Error::other)?;
    println!("{}", limits.summary());
    let match_service = match_service::MatchService::from_env(socket.local_addr()?, limits)
        .map_err(io::Error::other)?;
    if match_service.is_public()
        && std::env::var("OMOBA_DATABASE_URL")
            .ok()
            .is_none_or(|v| v.trim().is_empty())
    {
        return Err(io::Error::other("Public roles require OMOBA_DATABASE_URL"));
    }
    let mut match_config = crate::match_rules::from_env();
    if let Some(worker) = match_service.worker() {
        if worker.manifest.bind != bind_addr {
            return Err(io::Error::other("Worker bind differs from allocation"));
        }
        match_config = MatchConfig {
            mode: worker.manifest.match_mode(),
            team_size: 5,
        };
    }
    match match_config.mode {
        MatchMode::Release => println!(
            "Match mode: release - matches form to {}v{} before starting (OMOBA_MATCH_MODE=dev for instant start)",
            match_config.team_size, match_config.team_size
        ),
        MatchMode::Dev => {
            println!("Match mode: dev - first join starts the match immediately (NOT for release)")
        }
        MatchMode::Practice => println!(
            "Match mode: practice - solo start, {}v{} with server bots; local results, no career credit",
            match_config.team_size, match_config.team_size
        ),
    }

    let max_match_duration = crate::match_lifecycle::max_match_duration(
        std::env::var(crate::match_lifecycle::MATCH_MAX_DURATION_ENV)
            .ok()
            .as_deref(),
    )
    .map_err(io::Error::other)?;
    if let Some(limit) = max_match_duration {
        println!(
            "Match duration cap: {} s ({})",
            limit.as_secs(),
            crate::match_lifecycle::MATCH_MAX_DURATION_ENV
        );
    } else {
        println!("Match duration cap: disabled");
    }

    let chat = shared::moderation::chat_from_env(
        std::env::var(shared::moderation::CHAT_ENV).ok().as_deref(),
    )
    .map_err(io::Error::other)?;
    println!(
        "Chat: {} ({}; `omoba-account-api chat off` also turns it off at runtime); reactions always on",
        if chat { "on" } else { "off" },
        shared::moderation::CHAT_ENV
    );

    let mut runtime = ServerRuntime::new_with_map(socket, match_config, map_config, limits);
    runtime.match_service = match_service;
    runtime.validate_standalone_ranked_roster_size()?;
    runtime.max_match_duration = max_match_duration;
    runtime.social.set_env_chat(chat);
    let bot_difficulty = bots::boot_bot_difficulty(
        runtime.match_service.is_public(),
        runtime.rules.fills_with_bots,
        || std::env::var(shared::bot_profile::BotDifficulty::ENV).ok(),
    )
    .map_err(io::Error::other)?;
    if let Some(level) = bot_difficulty {
        runtime.set_bot_difficulty(level);
        println!("Practice bot level: {} for both teams", level.name());
    }
    if std::env::var("OMOBA_COMBAT_SANDBOX").as_deref() == Ok("1") {
        if !runtime.rules.combat_sandbox_allowed
            || runtime.match_service.is_public()
            || runtime.match_service.worker().is_some()
            || !runtime.transport.local_addr()?.ip().is_loopback()
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Combat Sandbox requires MATCH_MODE=dev and a loopback SERVER_ADDR",
            ));
        }
        runtime.sandbox = Some(sandbox::SandboxRuntime::new(runtime.clock.now()));
        println!("Combat Sandbox enabled (local, unrated)");
    }
    loop {
        if shutdown.requested() {
            return runtime.shutdown_gracefully();
        }
        let step_started = Instant::now();
        let (now, dt) = runtime.prepare_tick();
        runtime.tick(now, dt);
        let step_elapsed = step_started.elapsed();
        if step_elapsed < SIMULATION_STEP_SLEEP {
            std::thread::sleep(SIMULATION_STEP_SLEEP - step_elapsed);
        }
    }
}

#[test]
fn standalone_ranked_roster_must_fit_the_available_classes() {
    use career_backend::MemoryCareer;

    let largest_ranked_size = shared::HeroClass::ALL.len() as u32 / 2;
    let validate = |mode, team_size, career| {
        ServerRuntime::for_test(
            MemoryTransport::new("127.0.0.1:0".parse().unwrap()),
            ManualClock::new(Instant::now()),
            career,
            MatchConfig { mode, team_size },
        )
        .validate_standalone_ranked_roster_size()
    };
    validate(
        MatchMode::Release,
        largest_ranked_size,
        MemoryCareer::test_backend(1),
    )
    .unwrap();
    let error = validate(
        MatchMode::Release,
        largest_ranked_size + 1,
        MemoryCareer::test_backend(1),
    )
    .unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
    assert!(error.to_string().contains(&format!(
        "Set OMOBA_TEAM_SIZE to {largest_ranked_size} or less"
    )));
    validate(
        MatchMode::Release,
        largest_ranked_size + 1,
        MemoryCareer::disabled(1),
    )
    .unwrap();
    validate(
        MatchMode::Practice,
        largest_ranked_size + 1,
        MemoryCareer::test_backend(1),
    )
    .unwrap();
}
