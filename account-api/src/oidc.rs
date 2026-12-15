//! Google authorization-code exchange followed by ID-token verification.
use crate::*;
use jsonwebtoken::{Algorithm, DecodingKey, Validation, decode, decode_header, jwk::JwkSet};
use reqwest::{Client, Url};
use ring::digest::{SHA256, digest};
use serde::Deserialize;

const TOKEN_URL: &str = "https://oauth2.googleapis.com/token";
const JWKS_URL: &str = "https://www.googleapis.com/oauth2/v3/certs";

#[derive(Clone)]
pub(crate) struct Config {
    client_id: String,
    client_secret: String,
    identity_secret: [u8; 32],
    client: Client,
}

impl Config {
    pub(crate) fn from_env() -> std::result::Result<Option<Self>, &'static str> {
        let (client_id, client_secret) = match (
            std::env::var("OMOBA_GOOGLE_CLIENT_ID").ok(),
            std::env::var("OMOBA_GOOGLE_CLIENT_SECRET").ok(),
        ) {
            (None, None) => return Ok(None),
            (Some(id), Some(secret)) if !id.is_empty() && !secret.is_empty() => (id, secret),
            _ => return Err("Set both OMOBA_GOOGLE_CLIENT_ID and OMOBA_GOOGLE_CLIENT_SECRET"),
        };
        if shared::market::MARKET != shared::market::Market::Global {
            return Err("Google sign-in requires the global Account API");
        }
        let client = Client::builder()
            .connect_timeout(Duration::from_secs(3))
            .timeout(Duration::from_secs(8))
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|_| "Cannot initialize the Google transport")?;
        Ok(Some(Self {
            client_id,
            client_secret,
            identity_secret: [0; 32],
            client,
        }))
    }

    pub(crate) fn with_identity_secret(mut self, secret: [u8; 32]) -> Self {
        self.identity_secret = secret;
        self
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SignIn {
    code: String,
    code_verifier: String,
    #[serde(default)]
    register: bool,
}

#[derive(Deserialize)]
struct Token {
    id_token: String,
}

#[derive(Deserialize)]
struct Identity {
    sub: String,
    nonce: String,
    iat: u64,
    azp: Option<String>,
    aud: Value,
}

fn nonce_for(code_verifier: &str) -> String {
    let hash = digest(&SHA256, format!("{code_verifier}:nonce").as_bytes());
    crypto::hex(hash.as_ref())
}

fn verified_subject(token: &str, keys: &JwkSet, client_id: &str, nonce: &str) -> Result<String> {
    if token.len() > 8192 {
        return Err(provider_error());
    }
    let header = decode_header(token).map_err(|_| provider_error())?;
    if header.alg != Algorithm::RS256 {
        return Err(provider_error());
    }
    let key_id = header.kid.as_deref().ok_or_else(provider_error)?;
    let jwk = keys.find(key_id).ok_or_else(provider_error)?;
    let key = DecodingKey::from_jwk(jwk).map_err(|_| provider_error())?;
    let mut validation = Validation::new(Algorithm::RS256);
    validation.set_issuer(&["https://accounts.google.com", "accounts.google.com"]);
    validation.set_audience(&[client_id]);
    validation.set_required_spec_claims(&["exp", "iss", "aud", "sub", "iat"]);
    validation.leeway = 30;
    validation.validate_nbf = true;
    let identity = decode::<Identity>(token, &key, &validation)
        .map_err(|_| provider_error())?
        .claims;
    let now = now() as u64;
    if identity.nonce != nonce
        || identity.iat > now.saturating_add(30)
        || now.saturating_sub(identity.iat) > 600
        || identity
            .azp
            .as_deref()
            .is_some_and(|presenter| presenter != client_id)
        || (identity
            .aud
            .as_array()
            .is_some_and(|audiences| audiences.len() > 1)
            && identity.azp.as_deref() != Some(client_id))
        || identity.sub.is_empty()
        || identity.sub.len() > 255
        || !identity.sub.is_ascii()
    {
        return Err(provider_error());
    }
    Ok(identity.sub)
}

async fn bounded_response<T: serde::de::DeserializeOwned>(
    response: reqwest::Response,
) -> Result<T> {
    let mut response = response.error_for_status().map_err(|_| provider_error())?;
    let mut value = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|_| provider_error())? {
        if value.len() + chunk.len() > 64 * 1024 {
            return Err(provider_error());
        }
        value.extend_from_slice(&chunk);
    }
    serde_json::from_slice(&value).map_err(|_| provider_error())
}

fn provider_error() -> Error {
    Error(StatusCode::BAD_GATEWAY, "provider_rejected")
}

pub(crate) async fn sign_in(app: &App, body: &[u8]) -> Result<Value> {
    let config = app.social.google().ok_or_else(forbidden)?;
    let request: SignIn = parse(body)?;
    if request.code.is_empty()
        || request.code.len() > 2048
        || !request.code.bytes().all(|c| c.is_ascii_graphic())
        || !(43..=128).contains(&request.code_verifier.len())
        || !request
            .code_verifier
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"-._~".contains(&c))
    {
        return Err(invalid());
    }
    let redirect = Url::parse(&format!("{}/api/auth/google/callback", app.config.origin))
        .map_err(|_| invalid())?;
    let response = config
        .client
        .post(TOKEN_URL)
        .form(&[
            ("grant_type", "authorization_code"),
            ("client_id", &config.client_id),
            ("client_secret", &config.client_secret),
            ("code_verifier", &request.code_verifier),
            ("code", &request.code),
            ("redirect_uri", redirect.as_str()),
        ])
        .send()
        .await
        .map_err(|_| provider_error())?;
    let token: Token = bounded_response(response).await?;
    let keys: JwkSet = bounded_response(
        config
            .client
            .get(JWKS_URL)
            .send()
            .await
            .map_err(|_| provider_error())?,
    )
    .await?;
    let identity = verified_subject(
        &token.id_token,
        &keys,
        &config.client_id,
        &nonce_for(&request.code_verifier),
    )?;
    let subject = crypto::mac(&config.identity_secret, "google-identity", &identity);
    social::sign_in_verified(
        app,
        "google",
        &subject,
        "google",
        "Google",
        "Google",
        request.register,
    )
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
    use jsonwebtoken::{EncodingKey, Header, encode};
    use rsa::{
        RsaPrivateKey, pkcs1::EncodeRsaPrivateKey, rand_core::OsRng, traits::PublicKeyParts,
    };

    #[test]
    fn google_requires_a_signed_recent_token_for_this_client_and_attempt() {
        let private = RsaPrivateKey::new(&mut OsRng, 2048).unwrap();
        let keys: JwkSet = serde_json::from_value(json!({"keys":[{
            "kty":"RSA", "alg":"RS256", "kid":"oidc-fixture",
            "n":URL_SAFE_NO_PAD.encode(private.n().to_bytes_be()),
            "e":URL_SAFE_NO_PAD.encode(private.e().to_bytes_be())
        }]}))
        .unwrap();
        let private = private.to_pkcs1_der().unwrap();
        let key = EncodingKey::from_rsa_der(private.as_bytes());
        let mut header = Header::new(Algorithm::RS256);
        header.kid = Some("oidc-fixture".into());
        let nonce = nonce_for(&"a".repeat(64));
        let issued = now();
        let claims = json!({"iss":"https://accounts.google.com", "aud":"expected-client", "exp":issued+300,
            "iat":issued, "nonce":nonce, "sub":"some-stable-subject"});
        let signed = encode(&header, &claims, &key).unwrap();
        assert_eq!(
            verified_subject(&signed, &keys, "expected-client", &nonce).unwrap(),
            "some-stable-subject"
        );
        assert!(verified_subject(&signed, &keys, "other-client", &nonce).is_err());
        assert!(verified_subject(&signed, &keys, "expected-client", "other-attempt").is_err());
        for (claim, value) in [
            ("iss", json!("https://accounts.example")),
            ("exp", json!(issued - 60)),
            ("iat", json!(issued - 601)),
            ("azp", json!("other-client")),
        ] {
            let mut changed = claims.clone();
            changed[claim] = value;
            let token = encode(&header, &changed, &key).unwrap();
            assert!(
                verified_subject(&token, &keys, "expected-client", &nonce).is_err(),
                "accepted {claim}"
            );
        }
        let (message, _) = signed.rsplit_once('.').unwrap();
        let altered = format!("{message}.{}", URL_SAFE_NO_PAD.encode([0; 256]));
        assert!(verified_subject(&altered, &keys, "expected-client", &nonce).is_err());
    }
}
