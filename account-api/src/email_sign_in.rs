//! Email sign-in and confirmed password registration. Raw addresses are used only for delivery.
use crate::*;
use lettre::{
    AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor, message::Mailbox,
    transport::smtp::authentication::Credentials,
};
use ring::pbkdf2;
use serde::Deserialize;
use std::{num::NonZeroU32, sync::LazyLock};
use tokio::sync::Semaphore;

const LIFETIME: i64 = 300;

#[derive(Clone)]
pub(crate) struct Config {
    mailer: AsyncSmtpTransport<Tokio1Executor>,
    from: Mailbox,
    identity_secret: [u8; 32],
}

const PASSWORD_ITERATIONS: NonZeroU32 = NonZeroU32::new(600_000).unwrap();
static PASSWORD_WORK: LazyLock<Arc<Semaphore>> = LazyLock::new(|| Arc::new(Semaphore::new(4)));

impl Config {
    pub(crate) fn from_env() -> std::result::Result<Option<Self>, &'static str> {
        let vars = [
            "OMOBA_SMTP_HOST",
            "OMOBA_SMTP_USER",
            "OMOBA_SMTP_PASSWORD",
            "OMOBA_SMTP_FROM",
        ]
        .map(|key| std::env::var(key).ok().filter(|value| !value.is_empty()));
        let [Some(host), Some(user), Some(password), Some(from)] = vars else {
            return if vars.iter().all(Option::is_none) {
                Ok(None)
            } else {
                Err("Set all OMOBA_SMTP connection parameters")
            };
        };
        if shared::region::RegionId::from_market(shared::market::MARKET).is_none() {
            return Err("Email sign-in is available for RU and global Account API builds");
        }
        let port = std::env::var("OMOBA_SMTP_PORT")
            .as_deref()
            .unwrap_or("587")
            .parse()
            .map_err(|_| "Invalid OMOBA_SMTP_PORT")?;
        let mailer = AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(&host)
            .map_err(|_| "Invalid OMOBA_SMTP_HOST")?
            .port(port)
            .credentials(Credentials::new(user, password))
            .timeout(Some(Duration::from_secs(8)))
            .build();
        Ok(Some(Self {
            mailer,
            from: from.parse().map_err(|_| "Invalid OMOBA_SMTP_FROM")?,
            identity_secret: [0; 32],
        }))
    }

    pub(crate) fn with_identity_secret(mut self, secret: [u8; 32]) -> Self {
        self.identity_secret = secret;
        self
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Start {
    email: String,
    challenge: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Verify {
    challenge: String,
    code: String,
    #[serde(default)]
    register: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ConfirmPassword {
    challenge: String,
    code: String,
    password: String,
    #[serde(default)]
    register: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PasswordSignIn {
    email: String,
    password: String,
    #[serde(default)]
    register: bool,
}

fn ru_email(app: &App) -> Result<&Config> {
    if shared::market::MARKET != shared::market::Market::Ru {
        return Err(forbidden());
    }
    app.social.email().ok_or_else(forbidden)
}

fn password_length_valid(password: &str) -> bool {
    password.len() <= 256 && password.chars().count() >= 15
}

async fn password_work<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Result<T> {
    let permit = PASSWORD_WORK
        .clone()
        .try_acquire_owned()
        .map_err(|_| Error(StatusCode::SERVICE_UNAVAILABLE, "sign_in_busy"))?;
    tokio::task::spawn_blocking(move || {
        let _permit = permit;
        work()
    })
    .await
    .map_err(|_| Error(StatusCode::SERVICE_UNAVAILABLE, "sign_in_busy"))
}

fn address(email: &str) -> Option<String> {
    let email = email.trim();
    let (local, domain) = email.rsplit_once('@')?;
    if email.len() > 254
        || !email.bytes().all(|c| c.is_ascii_graphic())
        || local.len() > 64
        || domain.is_empty()
        || domain.starts_with('[')
        || email.parse::<lettre::Address>().is_err()
    {
        return None;
    }
    Some(format!("{local}@{}", domain.to_ascii_lowercase()))
}

fn challenge_hash(config: &Config, challenge: &str) -> Result<String> {
    crypto::decode::<32>(challenge).ok_or_else(invalid)?;
    Ok(crypto::mac(
        &config.identity_secret,
        "email-challenge",
        challenge,
    ))
}

fn code_hash(config: &Config, challenge: &str, code: &str) -> String {
    crypto::mac(
        &config.identity_secret,
        "email-code",
        &format!("{challenge}:{code}"),
    )
}

pub(crate) async fn send(app: &App, ip: &str, body: &[u8]) -> Result<Value> {
    send_code(
        app,
        ip,
        app.social.email().ok_or_else(forbidden)?,
        parse(body)?,
        false,
    )
    .await
}

pub(crate) async fn send_password_code(app: &App, ip: &str, body: &[u8]) -> Result<Value> {
    send_code(app, ip, ru_email(app)?, parse(body)?, true).await
}

async fn send_code(
    app: &App,
    ip: &str,
    config: &Config,
    request: Start,
    password_registration: bool,
) -> Result<Value> {
    let address = address(&request.email).ok_or_else(invalid)?;
    let challenge = challenge_hash(config, &request.challenge)?;
    let subject = crypto::mac(&config.identity_secret, "email-identity", &address);
    app.rate(ip, "email-code-send-ip", 5).await?;
    let delivery_target = crypto::mac(
        &config.identity_secret,
        "email-delivery-rate",
        &address.to_ascii_lowercase(),
    );
    app.rate(&delivery_target, "email-code-send-address", 3)
        .await?;
    app.rate("all", "email-code-send", 100).await?;
    let mut random = [0; 8];
    getrandom::fill(&mut random)
        .map_err(|_| Error(StatusCode::SERVICE_UNAVAILABLE, "random_unavailable"))?;
    let code = format!("{:08}", u64::from_ne_bytes(random) % 100_000_000);
    let hash = code_hash(config, &request.challenge, &code);
    let expires_at = now() + LIFETIME;
    sqlx::query("INSERT INTO portal.email_sign_in(challenge_hash,subject_hash,code_hash,expires_at,password_registration) VALUES($1,$2,$3,$4,$5)")
        .bind(&challenge).bind(&subject).bind(&hash).bind(expires_at).bind(password_registration).execute(&app.pool).await?;
    let subject_line = if password_registration {
        "Код подтверждения почты OMOBA"
    } else if shared::market::MARKET == shared::market::Market::Ru {
        "Код входа в OMOBA"
    } else {
        "Your OMOBA sign-in code"
    };
    let message = Message::builder()
        .from(config.from.clone())
        .to(Mailbox::new(None, address.parse().map_err(|_| invalid())?))
        .subject(subject_line)
        .body(format!("{code}\n\n{subject_line}. 5 min.\n"))
        .map_err(|_| invalid())?;
    if config.mailer.send(message).await.is_err() {
        sqlx::query("DELETE FROM portal.email_sign_in WHERE challenge_hash=$1")
            .bind(&challenge)
            .execute(&app.pool)
            .await?;
        return Err(Error(StatusCode::SERVICE_UNAVAILABLE, "mail_unavailable"));
    }
    Ok(json!({"state":"sent"}))
}

pub(crate) async fn verify(app: &App, ip: &str, body: &[u8]) -> Result<Value> {
    let config = app.social.email().ok_or_else(forbidden)?;
    verify_code(app, ip, config, parse(body)?, None).await
}

pub(crate) async fn confirm_password(app: &App, ip: &str, body: &[u8]) -> Result<Value> {
    let config = ru_email(app)?;
    let request: ConfirmPassword = parse(body)?;
    if !password_length_valid(&request.password) {
        return Err(Error(StatusCode::BAD_REQUEST, "password_length"));
    }
    let proof = Verify {
        challenge: request.challenge,
        code: request.code,
        register: request.register,
    };
    verify_code(app, ip, config, proof, Some(request.password)).await
}

async fn verify_code(
    app: &App,
    ip: &str,
    config: &Config,
    request: Verify,
    password: Option<String>,
) -> Result<Value> {
    let register = request.register;
    let subject = consume_code(app, ip, config, request, password).await?;
    email_session(app, &subject, register).await
}

async fn consume_code(
    app: &App,
    ip: &str,
    config: &Config,
    request: Verify,
    password: Option<String>,
) -> Result<String> {
    if request.code.len() != 8 || !request.code.bytes().all(|c| c.is_ascii_digit()) {
        return Err(invalid());
    }
    app.rate(ip, "email-code-verify-ip", 12).await?;
    let challenge = challenge_hash(config, &request.challenge)?;
    let hash = code_hash(config, &request.challenge, &request.code);
    let registration = password.is_some();
    let mut tx = app.pool.begin().await?;
    let subject: Option<String> = sqlx::query_scalar(
        "DELETE FROM portal.email_sign_in WHERE challenge_hash=$1 AND code_hash=$2 AND expires_at>$3 AND attempts<5 AND password_registration=$4 RETURNING subject_hash",
    ).bind(&challenge).bind(&hash).bind(now()).bind(registration).fetch_optional(&mut *tx).await?;
    let Some(subject) = subject else {
        sqlx::query("UPDATE portal.email_sign_in SET attempts=attempts+1 WHERE challenge_hash=$1 AND expires_at>$2 AND attempts<5 AND password_registration=$3")
            .bind(&challenge).bind(now()).bind(registration).execute(&mut *tx).await?;
        tx.commit().await?;
        return Err(Error(StatusCode::UNAUTHORIZED, "invalid_or_expired_code"));
    };
    if let Some(password) = password {
        let (salt, verifier) = password_work(move || {
            let salt = crypto::random::<16>();
            let mut verifier = [0; 32];
            pbkdf2::derive(
                pbkdf2::PBKDF2_HMAC_SHA256,
                PASSWORD_ITERATIONS,
                salt.as_bytes(),
                password.as_bytes(),
                &mut verifier,
            );
            (salt, crypto::hex(&verifier))
        })
        .await?;
        sqlx::query("INSERT INTO portal.social_identities(provider,subject_hash,method,created_at,last_login_at)
                     VALUES('email',$1,'email',$2,$2) ON CONFLICT (provider,subject_hash) DO NOTHING")
            .bind(&subject).bind(now()).execute(&mut *tx).await?;
        let inserted = sqlx::query(
            "INSERT INTO portal.email_passwords(subject_hash,salt,verifier) VALUES($1,$2,$3)
                                    ON CONFLICT (subject_hash) DO NOTHING",
        )
        .bind(&subject)
        .bind(salt)
        .bind(verifier)
        .execute(&mut *tx)
        .await?
        .rows_affected();
        if inserted == 0 {
            tx.commit().await?;
            return Err(Error(StatusCode::CONFLICT, "password_already_set"));
        }
    }
    tx.commit().await?;
    Ok(subject)
}

pub(crate) async fn password_sign_in(app: &App, ip: &str, body: &[u8]) -> Result<Value> {
    let config = ru_email(app)?;
    let request: PasswordSignIn = parse(body)?;
    let address = address(&request.email).ok_or_else(invalid)?;
    if request.password.is_empty() || request.password.len() > 256 {
        return Err(invalid());
    }
    app.rate(ip, "email-password-ip", 12).await?;
    let target = crypto::mac(
        &config.identity_secret,
        "email-password-rate",
        &address.to_ascii_lowercase(),
    );
    app.rate(&target, "email-password-address", 8).await?;
    app.rate("all", "email-password", 120).await?;
    let subject = crypto::mac(&config.identity_secret, "email-identity", &address);
    let saved: Option<(String, String)> =
        sqlx::query_as("SELECT salt,verifier FROM portal.email_passwords WHERE subject_hash=$1")
            .bind(&subject)
            .fetch_optional(&app.pool)
            .await?;
    let present = saved.is_some();
    let (salt, verifier) = saved.unwrap_or_else(|| ("0".repeat(32), "0".repeat(64)));
    let verifier = crypto::decode::<32>(&verifier).ok_or_else(invalid)?;
    let valid = password_work(move || {
        pbkdf2::verify(
            pbkdf2::PBKDF2_HMAC_SHA256,
            PASSWORD_ITERATIONS,
            salt.as_bytes(),
            request.password.as_bytes(),
            &verifier,
        )
        .is_ok()
    })
    .await?;
    if !present || !valid {
        return Err(Error(StatusCode::UNAUTHORIZED, "invalid_email_or_password"));
    }
    email_session(app, &subject, request.register).await
}

async fn email_session(app: &App, subject: &str, register: bool) -> Result<Value> {
    social::sign_in_verified(app, "email", subject, "email", "Email", "Email", register).await
}

pub(crate) async fn cleanup(app: &App) -> Result<()> {
    sqlx::query("DELETE FROM portal.email_sign_in WHERE challenge_hash IN (SELECT challenge_hash FROM portal.email_sign_in WHERE expires_at<$1 LIMIT 1000)")
        .bind(now()).execute(&app.pool).await?;
    Ok(())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NativeEmail {
    proof: shared::device_account::SignedDeviceEnrollment,
    nonce: String,
    intent: Intent,
    terms: String,
    email: Option<String>,
    code: Option<String>,
}

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "snake_case")]
enum Intent {
    Login,
    Register,
    Link,
}

impl NativeEmail {
    // Separate from portal challenges. A code cannot be redeemed against
    // another key, operation, region or edition of the agreement.
    fn challenge(&self, secret: &[u8; 32]) -> Result<String> {
        crypto::decode::<32>(&self.nonce).ok_or_else(invalid)?;
        let e = &self.proof.enrollment;
        let intent = match self.intent {
            Intent::Login => "login",
            Intent::Register => "register",
            Intent::Link => "link",
        };
        Ok(crypto::mac(
            secret,
            "native-email",
            &format!(
                "{}:{}:{}:{}:{}:{}",
                shared::market::MARKET.key(),
                e.enrollment_id,
                e.public_key,
                self.nonce,
                intent,
                self.terms
            ),
        ))
    }
}

pub(crate) async fn native(app: &App, ip: &str, body: &[u8], send: bool) -> Result<Value> {
    let request: NativeEmail = parse(body)?;
    let config = app.social.email().ok_or_else(forbidden)?;
    let version = crate::terms::check(Some(&request.terms))?;
    let proof = serde_json::to_vec(&request.proof).map_err(|_| invalid())?;
    let status = crate::devices::status(app, &proof).await?;
    if status["state"] != "pending" {
        return Err(conflict());
    }
    let challenge = request.challenge(&config.identity_secret)?;
    if send {
        if request.code.is_some() {
            return Err(invalid());
        }
        send_code(
            app,
            ip,
            config,
            Start {
                email: request.email.ok_or_else(invalid)?,
                challenge,
            },
            false,
        )
        .await?;
        return Ok(json!({"state":"sent","account_region":shared::market::MARKET.key()}));
    }
    if request.email.is_some() {
        return Err(invalid());
    }
    let subject = consume_code(
        app,
        ip,
        config,
        Verify {
            challenge,
            code: request.code.ok_or_else(invalid)?,
            register: false,
        },
        None,
    )
    .await?;
    authorize_device(
        app,
        &request.proof.enrollment,
        &subject,
        request.intent,
        &version,
    )
    .await?;
    crate::devices::status(app, &proof).await
}

async fn authorize_device(
    app: &App,
    e: &shared::device_account::DeviceEnrollment,
    subject: &str,
    intent: Intent,
    version: &str,
) -> Result<()> {
    let mut tx = app.pool.begin().await?;
    let current = now();
    if !matches!(intent, Intent::Login) {
        sqlx::query("INSERT INTO portal.social_identities(provider,subject_hash,method,created_at,last_login_at)
            VALUES('email',$1,'email',$2,$2) ON CONFLICT DO NOTHING").bind(subject).bind(current).execute(&mut *tx).await?;
    }
    let existing:Option<String>=sqlx::query_scalar("SELECT profile_id FROM portal.social_identities WHERE provider='email' AND subject_hash=$1 FOR UPDATE")
        .bind(subject).fetch_optional(&mut *tx).await?.flatten();
    let profile = match (intent, existing) {
        (Intent::Login, Some(id)) => Some(id),
        (Intent::Register, None) => Some(
            sqlx::query_scalar("SELECT portal.register_social_profile('email',$1)")
                .bind(subject)
                .fetch_one(&mut *tx)
                .await?,
        ),
        (Intent::Link, None) => None,
        _ => return Err(conflict()),
    };
    if let Some(id) = &profile {
        crate::moderation::refuse_banned(&mut *tx, id).await?;
    }
    sqlx::query("SELECT enrollment_id FROM portal.device_enrollments WHERE enrollment_id=$1 AND public_key=$2 AND state='pending' AND expires_at>$3 FOR UPDATE")
        .bind(&e.enrollment_id).bind(&e.public_key).bind(now()).fetch_optional(&mut *tx).await?.ok_or_else(conflict)?;
    let linked: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM portal.social_links WHERE enrollment_id=$1)",
    )
    .bind(&e.enrollment_id)
    .fetch_one(&mut *tx)
    .await?;
    if linked {
        return Err(conflict());
    }
    crate::terms::record(&mut tx, "email", subject, version, "game").await?;
    if let Some(id) = profile {
        sqlx::query("UPDATE portal.device_enrollments SET state='approved',profile_id=$2,approved_at=$3 WHERE enrollment_id=$1")
            .bind(&e.enrollment_id).bind(&id).bind(current).execute(&mut *tx).await?;
        sqlx::query(
            "INSERT INTO portal.audit_events(profile_id,event) VALUES($1,'device_approved')",
        )
        .bind(id)
        .execute(&mut *tx)
        .await?;
    } else {
        // Only the original active game key can complete this link.
        sqlx::query("INSERT INTO portal.social_links(enrollment_id,provider,subject_hash,display_name,created_at) VALUES($1,'email',$2,'Email',$3)")
            .bind(&e.enrollment_id).bind(subject).bind(current).execute(&mut *tx).await?;
    }
    tx.commit().await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trims_email_and_normalizes_only_its_domain() {
        assert_eq!(
            address(" User@EXAMPLE.Com ").as_deref(),
            Some("User@example.com")
        );
        for invalid in [
            "user",
            "user@example.com\r\nBcc:spam@example.com",
            "User <a@b.c>",
        ] {
            assert!(address(invalid).is_none());
        }
    }

    #[tokio::test]
    #[ignore = "requires isolated OMOBA_PORTAL_TEST_DATABASE_URL"]
    async fn verified_password_keeps_existing_email_profile_and_cannot_be_overwritten() {
        let url = std::env::var("OMOBA_PORTAL_TEST_DATABASE_URL")
            .expect("isolated test database required");
        crate::migrate(&url).await.unwrap();
        let mut app = App::connect(
            &url,
            crate::Config {
                origin: "https://players.test".into(),
                secret: [33; 32],
                trust_loopback_proxy: false,
                release_file: None,
            },
        )
        .await
        .unwrap();
        let config = Config {
            mailer: AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous("127.0.0.1").build(),
            from: "test@example.com".parse().unwrap(),
            identity_secret: [34; 32],
        };
        app.social = Arc::new(social::SocialConfig::email_fixture(config.clone()));
        let ip = crypto::random::<16>();
        let address = format!("{}@example.test", crypto::random::<16>());
        let subject = crypto::mac(&config.identity_secret, "email-identity", &address);
        let code = "12345678";
        let password = "long fixture password";
        let login = |password| {
            serde_json::to_vec(&json!({"email": address, "password":password, "register":true}))
                .unwrap()
        };
        if shared::market::MARKET != shared::market::Market::Ru {
            assert_eq!(
                password_sign_in(&app, &ip, &login(password))
                    .await
                    .unwrap_err()
                    .0,
                StatusCode::NOT_FOUND
            );
            return;
        }
        let state = |challenge: &str, password: &str, code: &str| {
            serde_json::to_vec(
                &json!({"challenge":challenge, "code":code, "password":password, "register":true}),
            )
            .unwrap()
        };
        let pool = &app.pool;
        let config = &config;
        let subject = &subject;
        let seed_code = |registration| async move {
            let challenge = crypto::random::<32>();
            sqlx::query("INSERT INTO portal.email_sign_in(challenge_hash,subject_hash,code_hash,expires_at,password_registration) VALUES($1,$2,$3,$4,$5)")
                .bind(challenge_hash(config, &challenge).unwrap()).bind(subject)
                .bind(code_hash(config, &challenge, code)).bind(now() + LIFETIME)
                .bind(registration).execute(pool).await.unwrap();
            challenge
        };
        let otp = |challenge: &str| {
            serde_json::to_vec(&json!({"challenge":challenge, "code":code, "register":true}))
                .unwrap()
        };
        let old_challenge = seed_code(false).await;
        let before = verify(&app, &ip, &otp(&old_challenge)).await.unwrap();
        assert_eq!(
            password_sign_in(&app, &ip, &login(password))
                .await
                .unwrap_err()
                .1,
            "invalid_email_or_password"
        );
        let challenge = seed_code(true).await;
        assert_eq!(
            verify(&app, &ip, &otp(&challenge)).await.unwrap_err().1,
            "invalid_or_expired_code"
        );
        assert_eq!(
            confirm_password(&app, &ip, &state(&challenge, password, "12345679"))
                .await
                .unwrap_err()
                .1,
            "invalid_or_expired_code"
        );
        let confirmed = confirm_password(&app, &ip, &state(&challenge, password, code))
            .await
            .unwrap();
        assert_eq!(before["profile"], confirmed["profile"]);
        assert_eq!(
            confirm_password(&app, &ip, &state(&challenge, password, code))
                .await
                .unwrap_err()
                .1,
            "invalid_or_expired_code"
        );
        let overwrite = seed_code(true).await;
        let other_password = "different fixture password";
        assert_eq!(
            confirm_password(&app, &ip, &state(&overwrite, other_password, code))
                .await
                .unwrap_err()
                .1,
            "password_already_set"
        );
        assert_eq!(
            password_sign_in(&app, &ip, &login(other_password))
                .await
                .unwrap_err()
                .1,
            "invalid_email_or_password"
        );
        let signed_in = password_sign_in(&app, &ip, &login(password)).await.unwrap();
        assert_eq!(signed_in["profile"], before["profile"]);

        let fresh_address = format!("{}@example.test", crypto::random::<16>());
        let fresh_subject = crypto::mac(&config.identity_secret, "email-identity", &fresh_address);
        let fresh_challenge = crypto::random::<32>();
        sqlx::query("INSERT INTO portal.email_sign_in(challenge_hash,subject_hash,code_hash,expires_at,password_registration) VALUES($1,$2,$3,$4,true)")
            .bind(challenge_hash(config, &fresh_challenge).unwrap()).bind(&fresh_subject)
            .bind(code_hash(config, &fresh_challenge, code)).bind(now() + LIFETIME)
            .execute(pool).await.unwrap();
        let body = serde_json::to_vec(
            &json!({"challenge":fresh_challenge,"code":code,"password":password}),
        )
        .unwrap();
        let pending = confirm_password(&app, &ip, &body).await.unwrap();
        assert_eq!(pending["state"], "unlinked");
        sqlx::query("UPDATE portal.social_identities SET last_login_at=0 WHERE provider='email' AND subject_hash=$1")
            .bind(fresh_subject).execute(pool).await.unwrap();
        social::cleanup(&app).await.unwrap();
        let body = serde_json::to_vec(&json!({"email":fresh_address,"password":password})).unwrap();
        assert_eq!(
            password_sign_in(&app, &ip, &body).await.unwrap()["state"],
            "unlinked"
        );
    }

    #[tokio::test]
    #[ignore = "requires isolated OMOBA_PORTAL_TEST_DATABASE_URL"]
    async fn a_confirmed_email_registers_once_and_rejects_replayed_codes() {
        let url = std::env::var("OMOBA_PORTAL_TEST_DATABASE_URL")
            .expect("isolated test database required");
        crate::migrate(&url).await.unwrap();
        let mut app = App::connect(
            &url,
            crate::Config {
                origin: "https://players.test".into(),
                secret: [21; 32],
                trust_loopback_proxy: false,
                release_file: None,
            },
        )
        .await
        .unwrap();
        let email = Config {
            mailer: AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous("127.0.0.1").build(),
            from: "test@example.com".parse().unwrap(),
            identity_secret: [18; 32],
        };
        app.social = Arc::new(social::SocialConfig::email_fixture(email.clone()));
        let ip = crypto::random::<16>();
        let subject = crypto::random::<32>();
        let code = "12345678";
        let mut profiles = Vec::new();
        for _ in 0..2 {
            let challenge = crypto::random::<32>();
            sqlx::query("INSERT INTO portal.email_sign_in(challenge_hash,subject_hash,code_hash,expires_at) VALUES($1,$2,$3,$4)")
                .bind(challenge_hash(&email, &challenge).unwrap()).bind(&subject)
                .bind(code_hash(&email, &challenge, code)).bind(now() + LIFETIME)
                .execute(&app.pool).await.unwrap();
            let body = |code| {
                serde_json::to_vec(&json!({"challenge":challenge,"code":code,"register":true}))
                    .unwrap()
            };
            assert_eq!(
                verify(&app, &ip, &body("12345679")).await.unwrap_err().1,
                "invalid_or_expired_code"
            );
            let result = verify(&app, &ip, &body(code)).await.unwrap();
            assert_eq!(result["state"], "signed_in");
            profiles.push(result["profile"]["profile_id"].clone());
            assert_eq!(
                verify(&app, &ip, &body(code)).await.unwrap_err().1,
                "invalid_or_expired_code"
            );
        }
        assert_eq!(profiles[0], profiles[1]);
    }
    #[tokio::test]
    #[ignore = "requires isolated OMOBA_PORTAL_TEST_DATABASE_URL"]
    async fn native_email_binds_code_to_device_intent_and_version() {
        use ed25519_dalek::{Signer, SigningKey};
        use shared::device_account::{DeviceAction, DeviceEnrollment, SignedDeviceEnrollment};
        let url = std::env::var("OMOBA_PORTAL_TEST_DATABASE_URL").unwrap();
        crate::migrate(&url).await.unwrap();
        let mut app = App::connect(
            &url,
            crate::Config {
                origin: "https://players.test".into(),
                secret: [36; 32],
                trust_loopback_proxy: false,
                release_file: None,
            },
        )
        .await
        .unwrap();
        let email = Config {
            mailer: AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous("127.0.0.1").build(),
            from: "test@example.com".parse().unwrap(),
            identity_secret: [38; 32],
        };
        app.social = Arc::new(social::SocialConfig::email_fixture(email.clone()));
        let ip = crypto::random::<16>();
        let subject = crypto::random::<32>();
        let mut profiles = vec![];
        for (intent, subject) in [
            ("login", subject.clone()),
            ("register", subject.clone()),
            ("login", subject.clone()),
            ("link", crypto::random::<32>()),
        ] {
            let key =
                SigningKey::from_bytes(&crypto::decode::<32>(&crypto::random::<32>()).unwrap());
            let e = DeviceEnrollment {
                enrollment_id: crypto::random::<32>(),
                public_key: crypto::hex(key.verifying_key().as_bytes()),
                origin: app.config.origin.clone(),
                label: "Phone".into(),
                expires_at: (now() + 290).to_string(),
            };
            let signed = |action| SignedDeviceEnrollment {
                enrollment: e.clone(),
                action,
                target_profile: None,
                recovery_code: None,
                signature: crypto::hex(&key.sign(&e.signing_bytes(action, None, None)).to_bytes()),
            };
            crate::devices::create(
                &app,
                &serde_json::to_vec(&signed(DeviceAction::Create)).unwrap(),
            )
            .await
            .unwrap();
            let body = json!({"proof":signed(DeviceAction::Status),"nonce":crypto::random::<32>(),"intent":intent,"terms":"1","code":"12345678"});
            let challenge = serde_json::from_value::<NativeEmail>(body.clone())
                .unwrap()
                .challenge(&email.identity_secret)
                .unwrap();
            sqlx::query("INSERT INTO portal.email_sign_in(challenge_hash,subject_hash,code_hash,expires_at) VALUES($1,$2,$3,$4)")
                .bind(challenge_hash(&email,&challenge).unwrap()).bind(&subject).bind(code_hash(&email,&challenge,"12345678")).bind(now()+250).execute(&app.pool).await.unwrap();
            let mut wrong = body.clone();
            wrong["terms"] = json!("0");
            assert_eq!(
                native(&app, &ip, &serde_json::to_vec(&wrong).unwrap(), false)
                    .await
                    .unwrap_err()
                    .1,
                "terms_required"
            );
            let mut wrong = body.clone();
            wrong["intent"] = json!(if intent == "login" {
                "register"
            } else {
                "login"
            });
            assert_eq!(
                native(&app, &ip, &serde_json::to_vec(&wrong).unwrap(), false)
                    .await
                    .unwrap_err()
                    .1,
                "invalid_or_expired_code"
            );
            let bytes = serde_json::to_vec(&body).unwrap();
            let result = native(&app, &ip, &bytes, false).await;
            if profiles.is_empty() && intent == "login" {
                assert!(result.is_err());
                continue;
            }
            let result = result.unwrap();
            assert!(native(&app, &ip, &bytes, false).await.is_err());
            if intent == "link" {
                assert_eq!(result["state"], "social_pending");
                assert!(result["profile_id"].is_null());
            } else {
                assert_eq!(result["state"], "approved");
                profiles.push(result["profile_id"].clone());
            }
        }
        assert_eq!(profiles.len(), 2);
        assert_eq!(profiles[0], profiles[1]);
        let records:i64=sqlx::query_scalar("SELECT COUNT(*) FROM portal.registration_terms WHERE provider='email' AND subject_hash=$1 AND terms_version='1' AND channel='game'").bind(subject).fetch_one(&app.pool).await.unwrap();
        assert_eq!(records, 1);
    }
}
