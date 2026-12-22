//! Account HTTP boundary. Match settlement is deliberately not an HTTP operation.
pub mod accounts;
pub mod auth;
pub mod class_builds;
pub mod crypto;
pub mod devices;
pub mod ekza_library;
mod email_sign_in;
pub mod face_submissions;
mod feedback;
pub mod game_directory;
pub mod moderation;
mod oidc;
pub mod read;
pub mod region_discovery;
pub mod social;
pub mod supporter;
mod terms;

use axum::{
    Extension, Json, Router,
    body::Bytes,
    extract::Request,
    extract::{ConnectInfo, DefaultBodyLimit, Path, RawQuery, State, rejection::BytesRejection},
    http::{HeaderMap, Method, StatusCode},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{any, get},
};
use omoba_career_store::career_store::CareerStore;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use sqlx::{PgPool, Row, postgres::PgPoolOptions};
use std::{
    net::SocketAddr,
    sync::Arc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

pub const DEVICES_MIGRATION: &str = include_str!("../migrations/002_devices.sql");
pub const SUPPORTER_MIGRATION: &str = include_str!("../migrations/003_supporter.sql");
pub const SUPPORTER_RECOGNITION_MIGRATION: &str =
    include_str!("../migrations/006_supporter_recognition.sql");
pub const PORTAL_MIGRATION: &str = include_str!("../migrations/001_portal.sql");
pub const EKZA_LIBRARY_MIGRATION: &str = include_str!("../migrations/005_ekza_library.sql");
pub const CLASS_BUILDS_MIGRATION: &str = include_str!("../migrations/004_class_builds.sql");
pub const SOCIAL_MIGRATION: &str = include_str!("../migrations/007_social_sign_in.sql");
pub const SOCIAL_REGISTRATION_MIGRATION: &str =
    include_str!("../migrations/010_social_registration.sql");
/// Portal schema 9 (LR-67): YooKassa supporter donations and Hero tier points.
pub const YOOKASSA_MIGRATION: &str = include_str!("../migrations/009_yookassa_supporter.sql");
/// Portal schema 11 (LR-47): the leaderboard listing opt-out.
pub const LEADERBOARD_MIGRATION: &str = include_str!("../migrations/011_leaderboard.sql");
pub const REGIONAL_SIGN_IN_MIGRATION: &str = include_str!("../migrations/012_regional_sign_in.sql");
/// Every portal schema version this build serves, in order.
pub const PORTAL_SCHEMA: [i32; 16] = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16];
#[derive(Clone)]
pub struct Config {
    pub origin: String,
    pub secret: [u8; 32],
    pub trust_loopback_proxy: bool,
    pub release_file: Option<std::path::PathBuf>,
}
#[derive(Clone)]
pub struct App {
    pub billing: Arc<supporter::BillingConfig>,
    pub ekza: Arc<ekza_library::EkzaConfig>,
    pub social: Arc<social::SocialConfig>,
    pub pool: PgPool,
    pub career: CareerStore,
    pub config: Arc<Config>,
}
#[derive(Debug)]
pub struct Error(pub StatusCode, pub &'static str);
pub type Result<T> = std::result::Result<T, Error>;
impl From<sqlx::Error> for Error {
    fn from(_: sqlx::Error) -> Self {
        Self(StatusCode::SERVICE_UNAVAILABLE, "database_unavailable")
    }
}
impl IntoResponse for Error {
    fn into_response(self) -> Response {
        reply(
            self.0,
            json!({"code":self.1,"request_id":crypto::random::<12>()}),
        )
    }
}
pub fn invalid() -> Error {
    Error(StatusCode::BAD_REQUEST, "invalid_request")
}
pub fn forbidden() -> Error {
    Error(StatusCode::NOT_FOUND, "not_found")
}
pub fn conflict() -> Error {
    Error(StatusCode::CONFLICT, "state_changed")
}
pub fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock after epoch")
        .as_secs() as i64
}
pub fn parse<T: DeserializeOwned>(bytes: &[u8]) -> Result<T> {
    serde_json::from_slice(bytes).map_err(|_| invalid())
}
pub fn reply(status: StatusCode, value: Value) -> Response {
    let id = value
        .get("request_id")
        .and_then(Value::as_str)
        .map(str::to_owned)
        .unwrap_or_else(crypto::random::<12>);
    let mut r = (status, Json(value)).into_response();
    r.headers_mut().insert("x-request-id", id.parse().unwrap());
    r.headers_mut()
        .insert("cache-control", "private, no-store".parse().unwrap());
    r.headers_mut()
        .insert("x-content-type-options", "nosniff".parse().unwrap());
    if status == StatusCode::TOO_MANY_REQUESTS {
        r.headers_mut().insert("retry-after", "60".parse().unwrap());
    }
    r
}
pub fn game_error(message: String) -> Error {
    if message.contains("unavailable") {
        return Error(StatusCode::SERVICE_UNAVAILABLE, "database_unavailable");
    }
    if message.contains("changed") || message.contains("incoming request") {
        return conflict();
    }
    if message.contains("not found") || message.contains("not available") {
        return forbidden();
    }
    invalid()
}

fn validate_portal_schema(versions: &[i32]) -> Result<()> {
    // Recognition reads require migration 6, social sign-in migration 7, the
    // Hero tier reads migration 9 and the settings reads migration 11, including
    // existing endpoints. Reject an old deployment at startup instead of failing
    // later.
    if versions != PORTAL_SCHEMA {
        return Err(Error(
            StatusCode::SERVICE_UNAVAILABLE,
            "unsupported_portal_schema",
        ));
    }
    Ok(())
}

impl App {
    pub async fn connect(url: &str, config: Config) -> Result<Self> {
        let pool = PgPoolOptions::new()
            .max_connections(8)
            .acquire_timeout(Duration::from_secs(3))
            .after_connect(|c, _| {
                Box::pin(async move {
                    for statement in [
                        "SET search_path TO public",
                        "SET timezone TO 'UTC'",
                        "SET statement_timeout='8s'",
                        "SET lock_timeout='3s'",
                    ] {
                        sqlx::query(statement).execute(&mut *c).await?;
                    }
                    Ok(())
                })
            })
            .connect(url)
            .await?;
        let career = CareerStore::runtime_from_pool(pool.clone())
            .await
            .map_err(|error| {
                if error == omoba_career_store::career_store::DATABASE_REGION_MISMATCH {
                    Error(
                        StatusCode::SERVICE_UNAVAILABLE,
                        "account_database_region_mismatch",
                    )
                } else {
                    game_error(error)
                }
            })?;
        let versions: Vec<i32> =
            sqlx::query_scalar("SELECT version FROM portal.schema_version ORDER BY version")
                .fetch_all(&pool)
                .await?;
        validate_portal_schema(&versions)?;
        let billing = supporter::BillingConfig::from_env().map_err(|_| {
            Error(
                StatusCode::SERVICE_UNAVAILABLE,
                "invalid_billing_configuration",
            )
        })?;
        // A free market's build refuses payment configuration instead of ignoring
        // it, and a market refuses another market's providers (LR-67).
        billing
            .check_market(supporter::market_providers())
            .map_err(|code| Error(StatusCode::SERVICE_UNAVAILABLE, code))?;
        Ok(Self {
            ekza: Arc::new(ekza_library::EkzaConfig::from_env(&config.origin)?),
            social: Arc::new(social::SocialConfig::from_env().map_err(|_| {
                Error(
                    StatusCode::SERVICE_UNAVAILABLE,
                    "invalid_social_configuration",
                )
            })?),
            billing: Arc::new(billing),
            pool,
            career,
            config: Arc::new(config),
        })
    }
    pub async fn rate(&self, identity: &str, scope: &str, limit: i32) -> Result<()> {
        let key = crypto::mac(&self.config.secret, scope, identity);
        let hits:i32=sqlx::query_scalar("INSERT INTO portal.rate_limits(identity_hash,bucket,hits) VALUES($1,$2,1) ON CONFLICT(identity_hash,bucket) DO UPDATE SET hits=least(portal.rate_limits.hits+1,$3+1) RETURNING hits")
            .bind(key).bind(now()/60).bind(limit).fetch_one(&self.pool).await?;
        if hits > limit {
            return Err(Error(StatusCode::TOO_MANY_REQUESTS, "rate_limited"));
        }
        Ok(())
    }
    pub async fn audit(&self, profile: Option<&str>, event: &str) -> Result<()> {
        sqlx::query("INSERT INTO portal.audit_events(profile_id,event) VALUES($1,$2)")
            .bind(profile)
            .bind(event)
            .execute(&self.pool)
            .await?;
        Ok(())
    }
    pub async fn cleanup(&self) -> Result<()> {
        sqlx::query("DELETE FROM portal.device_enrollments WHERE enrollment_id IN (SELECT e.enrollment_id FROM portal.device_enrollments e WHERE e.expires_at<$1 AND NOT EXISTS(SELECT 1 FROM portal.recovery_codes r WHERE r.enrollment_id=e.enrollment_id) LIMIT 256)").bind(now()-86400).execute(&self.pool).await?;
        sqlx::query("DELETE FROM portal.supporter_nonces WHERE (public_key,nonce) IN (SELECT public_key,nonce FROM portal.supporter_nonces WHERE expires_at<$1 LIMIT 1000)").bind(now()-60).execute(&self.pool).await?;
        // Bounded expiry cleanup; active credentials and immutable game results remain untouched.
        sqlx::query("DELETE FROM portal.rate_limits WHERE (identity_hash,bucket) IN (SELECT identity_hash,bucket FROM portal.rate_limits WHERE bucket<$1 LIMIT 1000)").bind(now()/60-2).execute(&self.pool).await?;
        sqlx::query("DELETE FROM portal.web_pairings WHERE pair_id IN (SELECT pair_id FROM portal.web_pairings WHERE expires_at<$1 LIMIT 256)").bind(now()-60).execute(&self.pool).await?;
        sqlx::query("UPDATE portal.web_pairings SET delivery=NULL WHERE delivery_until<$1 AND delivery IS NOT NULL").bind(now()).execute(&self.pool).await?;
        sqlx::query("DELETE FROM portal.operation_receipts WHERE (session_id,operation_key) IN (SELECT session_id,operation_key FROM portal.operation_receipts WHERE expires_at<$1 LIMIT 1000)").bind(now()).execute(&self.pool).await?;
        sqlx::query("DELETE FROM portal.web_sessions WHERE session_id IN (SELECT s.session_id FROM portal.web_sessions s WHERE s.expires_at<$1 AND NOT EXISTS(SELECT 1 FROM portal.operation_receipts r WHERE r.session_id=s.session_id) LIMIT 1000)").bind(now()-86400).execute(&self.pool).await?;
        sqlx::query("DELETE FROM portal.audit_events WHERE id IN (SELECT id FROM portal.audit_events WHERE created_at<clock_timestamp()-interval '30 days' LIMIT 1000)").execute(&self.pool).await?;
        feedback::cleanup(self).await?;
        social::cleanup(self).await?;
        Ok(())
    }
}
pub async fn migrate(url: &str) -> std::result::Result<(), String> {
    CareerStore::connect(url).await?;
    let pool = PgPoolOptions::new()
        .max_connections(1)
        .connect(url)
        .await
        .map_err(|_| "Cannot connect migration database")?;
    let mut tx = pool.begin().await.map_err(|_| "Cannot start migration")?;
    sqlx::query("SELECT pg_advisory_xact_lock(721946101)")
        .execute(&mut *tx)
        .await
        .map_err(|_| "Cannot lock migration")?;
    let exists: bool =
        sqlx::query_scalar("SELECT to_regclass('portal.schema_version') IS NOT NULL")
            .fetch_one(&mut *tx)
            .await
            .map_err(|_| "Cannot inspect migration")?;
    if !exists {
        sqlx::raw_sql(PORTAL_MIGRATION)
            .execute(&mut *tx)
            .await
            .map_err(|_| "Cannot apply portal migration")?;
    }
    for (version, migration) in [
        (2, DEVICES_MIGRATION),
        (3, SUPPORTER_MIGRATION),
        (4, CLASS_BUILDS_MIGRATION),
        (5, EKZA_LIBRARY_MIGRATION),
        (6, SUPPORTER_RECOGNITION_MIGRATION),
        (7, SOCIAL_MIGRATION),
        (8, include_str!("../migrations/008_feedback.sql")),
        (9, YOOKASSA_MIGRATION),
        (10, SOCIAL_REGISTRATION_MIGRATION),
        (11, LEADERBOARD_MIGRATION),
        (12, REGIONAL_SIGN_IN_MIGRATION),
        (13, include_str!("../migrations/013_email_passwords.sql")),
        (14, include_str!("../migrations/014_registration_terms.sql")),
        (15, include_str!("../migrations/015_face_submissions.sql")),
        (16, include_str!("../migrations/016_player_safety.sql")),
    ] {
        let applied: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM portal.schema_version WHERE version=$1)",
        )
        .bind(version)
        .fetch_one(&mut *tx)
        .await
        .map_err(|_| "Cannot inspect portal migration")?;
        if !applied {
            sqlx::raw_sql(migration)
                .execute(&mut *tx)
                .await
                .map_err(|_| "Cannot apply portal migration")?;
        }
    }
    let versions: Vec<i32> =
        sqlx::query_scalar("SELECT version FROM portal.schema_version ORDER BY version")
            .fetch_all(&mut *tx)
            .await
            .map_err(|_| "Cannot read portal version")?;
    if versions != PORTAL_SCHEMA {
        return Err("Unsupported portal schema version".into());
    }
    tx.commit().await.map_err(|_| "Cannot commit migration")?;
    Ok(())
}
pub fn router(app: App) -> Router {
    router_with_game_directory(app, game_directory::DirectorySource::default())
}
pub fn router_with_game_directory(app: App, directory: game_directory::DirectorySource) -> Router {
    router_with_discovery(app, directory, Default::default())
}
pub fn router_with_discovery(
    app: App,
    directory: game_directory::DirectorySource,
    discovery: region_discovery::RegionDiscovery,
) -> Router {
    Router::new()
        .merge(game_directory::routes(directory))
        .merge(discovery.clone().routes(app.config.trust_loopback_proxy))
        .route(
            "/health/live",
            get(|| async { Json(json!({"status":"alive"})) }),
        )
        .route("/health/ready", get(ready))
        .route("/v1/{*path}", any(handle))
        .layer(Extension(discovery))
        .layer(DefaultBodyLimit::max(65536))
        .layer(middleware::from_fn_with_state(app.clone(), observe))
        .with_state(app)
}
async fn observe(State(app): State<App>, request: Request, next: Next) -> Response {
    let started = std::time::Instant::now();
    let method = request.method().to_string();
    // Never log paths, query strings, headers or bodies: they may carry identity.
    let mut response = next.run(request).await;
    let id = response
        .headers()
        .get("x-request-id")
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned)
        .unwrap_or_else(crypto::random::<12>);
    response
        .headers_mut()
        .insert("x-request-id", id.parse().unwrap());
    response.headers_mut().insert(
        "x-omoba-account-region",
        shared::market::MARKET.key().parse().unwrap(),
    );
    eprintln!(
        "{}",
        json!({"event":"http_request","request_id":id,"method":method,
        "status":response.status().as_u16(),"elapsed_us":started.elapsed().as_micros(),
        "pool_connections":app.pool.size(),"pool_idle":app.pool.num_idle()})
    );
    response
}
async fn ready(State(app): State<App>) -> Result<Json<Value>> {
    sqlx::query("SELECT 1").execute(&app.pool).await?;
    Ok(Json(json!({"status":"ready"})))
}
async fn handle(
    State(app): State<App>,
    Extension(discovery): Extension<region_discovery::RegionDiscovery>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    Path(path): Path<String>,
    RawQuery(query): RawQuery,
    method: Method,
    headers: HeaderMap,
    body: std::result::Result<Bytes, BytesRejection>,
) -> Response {
    let Ok(body) = body else {
        return Error(StatusCode::PAYLOAD_TOO_LARGE, "body_too_large").into_response();
    };
    if query.as_ref().is_some_and(|q| q.len() > 2048) {
        return invalid().into_response();
    }
    let result = tokio::time::timeout(
        Duration::from_secs(12),
        dispatch(
            &app,
            &path,
            query.as_deref(),
            method,
            &headers,
            &body,
            addr,
            &discovery,
        ),
    )
    .await;
    match result {
        Ok(Ok(value)) => reply(StatusCode::OK, value),
        Ok(Err(e)) => e.into_response(),
        Err(_) => Error(StatusCode::SERVICE_UNAVAILABLE, "request_timeout").into_response(),
    }
}
async fn dispatch(
    app: &App,
    path: &str,
    query: Option<&str>,
    method: Method,
    headers: &HeaderMap,
    body: &[u8],
    addr: SocketAddr,
    discovery: &region_discovery::RegionDiscovery,
) -> Result<Value> {
    if headers
        .get("x-omoba-account-region")
        .is_some_and(|region| region != shared::market::MARKET.key())
    {
        return Err(Error(StatusCode::CONFLICT, "account_region_mismatch"));
    }
    let ip = region_discovery::request_ip(app.config.trust_loopback_proxy, addr, headers)
        .ok_or_else(invalid)?;
    let restricted = region_discovery::restricts_new_sign_in(
        path,
        || discovery.lookup(ip),
        discovery.configured(),
        shared::market::MARKET,
    );
    if method == Method::GET && path == "auth/methods" {
        let mut options = app.social.methods();
        if restricted {
            options.methods.clear();
        }
        let mut reply = json!(options);
        reply["registration_version"] = json!(terms::version());
        return Ok(reply);
    }
    if restricted {
        return Err(forbidden());
    }
    let ip = ip.to_string();
    if path == "feedback" && method == Method::POST {
        return feedback::submit(app, &ip, headers, body).await;
    }
    // The game's own account protection (LR-18), signed by its active key. Its own
    // per-IP bucket: one status read per session must not eat enrollment attempts.
    if method == Method::POST && path == "auth/devices/recovery-codes" {
        app.rate(&ip, "recovery-native-ip", 60).await?;
        return devices::native_recovery(app, body).await;
    }
    if method == Method::POST
        && matches!(
            path,
            "auth/devices/email/send" | "auth/devices/email/verify"
        )
    {
        app.rate(&ip, "device-email", 24).await?;
        return email_sign_in::native(app, &ip, body, path.ends_with("/send")).await;
    }
    if method == Method::POST && path.starts_with("auth/devices/") {
        // Creating requests, checking them and completing a proved enrollment
        // have different costs. Sharing a bucket can strand approved devices
        // when several players start signing in behind the same NAT.
        let (scope, limit) = match path {
            "auth/devices/create" => ("device-enrollment", 10),
            "auth/devices/status" => ("device-enrollment-status", 120),
            "auth/devices/recover" => ("device-enrollment-recover", 10),
            "auth/devices/complete" => ("device-enrollment-complete", 30),
            _ => return Err(forbidden()),
        };
        app.rate(&ip, scope, limit).await?;
        return match path {
            "auth/devices/create" => devices::create(app, body).await,
            "auth/devices/status" => devices::status(app, body).await,
            "auth/devices/complete" => devices::complete(app, body).await,
            "auth/devices/recover" => devices::recover(app, body).await,
            _ => Err(forbidden()),
        };
    }
    // Sign in with VK ID. `social/link` is the game's (public ingress); the
    // others are the portal BFF's (internal only, like pairing creation).
    if method == Method::POST && path.starts_with("auth/social/") {
        // Only the protected portal ingress can reach these provider routes.
        // Device links consume identities already verified there or by native email.
        if !matches!(
            path,
            "auth/social/link" | "auth/social/ticket" | "auth/social/enrollment"
        ) && (app.config.origin.starts_with("https://") || headers.contains_key("x-omoba-terms"))
        {
            terms::check(headers.get("x-omoba-terms").and_then(|v| v.to_str().ok()))?;
        }
        app.rate(&ip, "social-sign-in", 30).await?;
        return match path {
            "auth/social/vk" => social::vk_sign_in(app, body).await,
            "auth/social/google" => oidc::sign_in(app, body).await,
            "auth/social/email/send" => email_sign_in::send(app, &ip, body).await,
            "auth/social/email/verify" => email_sign_in::verify(app, &ip, body).await,
            "auth/social/email/password/send" => {
                email_sign_in::send_password_code(app, &ip, body).await
            }
            "auth/social/email/password/confirm" => {
                email_sign_in::confirm_password(app, &ip, body).await
            }
            "auth/social/email/password/sign-in" => {
                email_sign_in::password_sign_in(app, &ip, body).await
            }
            "auth/social/ticket" => social::ticket(app, body).await,
            "auth/social/enrollment" => social::enrollment(app, body).await,
            "auth/social/register" => social::register_enrollment(app, body).await,
            "auth/social/attach" => social::attach(app, body).await,
            "auth/social/link" => social::link(app, body).await,
            _ => Err(forbidden()),
        };
    }
    // A free market's build serves no payment or Supporter route at all, and a
    // market serves no route of a provider it does not sell through (LR-67).
    if (path.starts_with("supporter") || path.starts_with("me/supporter"))
        && (!shared::market::FEATURES.supporter
            || !supporter::provider_route_allowed(path, supporter::market_providers()))
    {
        return Err(forbidden());
    }
    // Without the Ekza ecosystem there is no library connection to read or start.
    if !shared::market::FEATURES.ekza
        && (path.starts_with("me/ekza-library") || path == "me/face-submissions")
    {
        return Err(forbidden());
    }
    if method == Method::POST && path == "supporter/native" {
        app.rate(&ip, "native-supporter-ip", 60).await?;
        return supporter::native(app, body).await;
    }
    if method == Method::POST && path == "supporter/apple/notifications" {
        app.rate(&ip, "apple-notification-ip", 120).await?;
        return supporter::apple_notification(app, body).await;
    }
    // Public through the RU ingress: the body is only a hint, every object is
    // re-read with the shop credentials (LR-67).
    if method == Method::POST && path == "supporter/yookassa/notifications" {
        app.rate(&ip, "yookassa-notification-ip", 120).await?;
        app.rate("all", "yookassa-notification", 600).await?;
        return supporter::yookassa::notification(app, body).await;
    }
    if method == Method::POST && path.starts_with("auth/pairings") {
        app.rate(
            &ip,
            if path == "auth/pairings" {
                "pair-create"
            } else {
                "pair-requests"
            },
            if path == "auth/pairings" { 5 } else { 120 },
        )
        .await?;
        return match path {
            "auth/pairings" => auth::create(app, body).await,
            "auth/pairings/lookup" => {
                app.rate(&ip, "pair-lookup", 20).await?;
                auth::lookup(app, body).await
            }
            "auth/pairings/approve" => {
                auth::decide(app, body, shared::web_account::WebPairDecision::Approve).await
            }
            "auth/pairings/deny" => {
                auth::decide(app, body, shared::web_account::WebPairDecision::Deny).await
            }
            "auth/pairings/status" => auth::status(app, body).await,
            "auth/pairings/complete" => auth::complete(app, body).await,
            "auth/pairings/cancel" => auth::cancel(app, body).await,
            _ => Err(forbidden()),
        };
    }
    if method == Method::GET && path == "releases" {
        return read::releases(app);
    }
    if method == Method::GET && path == "supporters" {
        app.rate(&ip, "public-supporters", 120).await?;
        return supporter::recognition::directory(app, query).await;
    }
    if method == Method::GET && path.starts_with("players/") {
        let session = if headers.contains_key("authorization") {
            Some(auth::session(app, headers).await?)
        } else {
            None
        };
        app.rate(&ip, "public-profile", 120).await?;
        return accounts::player(app, session.as_ref(), &path[8..]).await;
    }
    let session = auth::session(app, headers).await?;
    app.rate(
        &session.profile_id,
        if method == Method::GET {
            "read"
        } else {
            "write"
        },
        if method == Method::GET { 120 } else { 20 },
    )
    .await?;
    match (method.as_str(), path) {
        ("GET", "me/ekza-library") => ekza_library::handle(app, &session, "get", query, body).await,
        ("POST", "me/ekza-library/connect") => {
            ekza_library::handle(app, &session, "connect", query, body).await
        }
        ("POST", "me/ekza-library/poll") => {
            ekza_library::handle(app, &session, "poll", query, body).await
        }
        ("DELETE", "me/ekza-library") => {
            ekza_library::handle(app, &session, "disconnect", query, body).await
        }
        ("GET", "me/face-submissions") => face_submissions::list(app, &session, query).await,
        ("POST", "me/face-submissions") => {
            face_submissions::submit(app, &session, query, body).await
        }
        ("GET", "me/class-builds") => class_builds::list(app, &session, query).await,
        ("POST", "me/class-builds") => {
            class_builds::mutate(app, &session, "POST", None, query, headers, body).await
        }
        ("GET", p) if p.starts_with("me/class-builds/") => {
            class_builds::get(app, &session, &p[16..], query).await
        }
        ("PATCH" | "DELETE", p) if p.starts_with("me/class-builds/") => {
            class_builds::mutate(
                app,
                &session,
                method.as_str(),
                Some(&p[16..]),
                query,
                headers,
                body,
            )
            .await
        }
        ("GET", "me/devices") => devices::list(app, &session).await,
        ("POST", "me/devices/lookup") => devices::lookup(app, &session, body).await,
        ("POST", "me/devices/approve") => devices::approve(app, &session, body).await,
        ("POST", "me/recovery-codes") => devices::recovery_codes(app, &session, body).await,
        ("DELETE", p) if p.starts_with("me/devices/") => {
            devices::revoke(app, &session, &p[11..]).await
        }
        ("GET", "me/supporter") => supporter::dashboard(app, &session.profile_id).await,
        ("PATCH", "me/supporter/aura") => supporter::equip(app, &session.profile_id, body).await,
        ("PATCH", "me/supporter/recognition") => {
            supporter::recognition::set(app, &session.profile_id, body).await
        }
        ("GET", "me/supporter/solana/orders") => {
            supporter::solana::orders(app, &session.profile_id).await
        }
        ("POST", "me/supporter/solana/checkout") => {
            supporter::solana::checkout(app, &session.profile_id, body).await
        }
        ("POST", "me/supporter/solana/confirm") => {
            supporter::solana::confirm(app, &session.profile_id, body).await
        }
        ("POST", "me/supporter/yookassa/checkout") => {
            supporter::yookassa::checkout(app, &session.profile_id, headers, body).await
        }
        ("GET", "me/supporter/yookassa/payments") => {
            supporter::yookassa::payments(app, &session.profile_id).await
        }
        ("POST", "me/supporter/apple/prepare") => {
            supporter::apple_prepare(app, &session.profile_id).await
        }
        ("POST", "me/supporter/apple/verify") => {
            supporter::apple_verify(app, &session.profile_id, body).await
        }
        ("GET", "me") => accounts::me(app, &session).await,
        ("GET", "me/matches") => read::history(app, &session, query).await,
        ("GET", "me/statistics") => {
            app.rate(&session.profile_id, "stats", 10).await?;
            read::statistics(app, &session, query).await
        }
        ("GET", p) if p.starts_with("matches/") => read::detail(app, &session, &p[8..]).await,
        ("GET", "me/friends") => accounts::friends(app, &session).await,
        ("GET", "players") => {
            app.rate(&session.profile_id, "search", 30).await?;
            accounts::search(app, &session, query).await
        }
        ("GET", "leaderboard") => {
            app.rate(&session.profile_id, "leaderboard", 30).await?;
            accounts::leaderboard(app, &session, query).await
        }
        ("GET", "me/sessions") => auth::sessions(app, &session).await,
        ("DELETE", "me/social/vk") => social::unlink(app, &session).await,
        ("POST", "auth/logout") => auth::logout(app, &session).await,
        ("DELETE", p) if p.starts_with("me/sessions/") => {
            auth::revoke(app, &session, &p[12..]).await
        }
        ("POST", "me/friend-actions") | ("PATCH", "me/profile") | ("PATCH", "me/settings") => {
            accounts::mutate(app, &session, path, headers, body).await
        }
        _ => Err(forbidden()),
    }
}

pub fn profile_dto(profile: &shared::career::ProfileSummary) -> Value {
    let mut value = serde_json::to_value(profile).expect("profile DTO");
    value["progression_xp"] = json!(profile.progression_xp.to_string());
    value["level"] = json!(profile.level().to_string());
    value
}
pub async fn timestamp(pool: &PgPool, seconds: i64) -> Result<String> {
    Ok(sqlx::query_scalar("SELECT to_char(to_timestamp($1::double precision) AT TIME ZONE 'UTC','YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')").bind(seconds as f64).fetch_one(pool).await?)
}
pub fn row_text(row: &sqlx::postgres::PgRow, column: &str) -> Result<String> {
    Ok(row.try_get(column)?)
}

#[cfg(test)]
mod schema_tests {
    use super::*;

    #[test]
    fn runtime_requires_complete_portal_schema_before_serving_existing_routes() {
        assert!(validate_portal_schema(&PORTAL_SCHEMA).is_ok());
        let reject = |versions: &[i32]| {
            let error = validate_portal_schema(versions).unwrap_err();
            assert_eq!(error.0, StatusCode::SERVICE_UNAVAILABLE);
            assert_eq!(error.1, "unsupported_portal_schema");
        };
        for index in 0..PORTAL_SCHEMA.len() {
            reject(&PORTAL_SCHEMA[..index]);
            let mut incomplete = PORTAL_SCHEMA.to_vec();
            incomplete.remove(index);
            reject(&incomplete);
        }
        let mut future = PORTAL_SCHEMA.to_vec();
        future.push(PORTAL_SCHEMA.last().unwrap() + 1);
        reject(&future);
    }
}
