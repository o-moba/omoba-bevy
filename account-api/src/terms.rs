//! Agreement acceptance only. Never infer consent to optional processing.
use crate::*;
use sqlx::{Postgres, Transaction};

pub(crate) fn version() -> Option<String> {
    let v = match shared::market::MARKET {
        shared::market::Market::Ru => shared::market::MARKET.legal().version?.to_owned(),
        shared::market::Market::Global => std::env::var("OMOBA_GLOBAL_LEGAL_VERSION").ok()?,
        _ => return None,
    };
    valid(&v).then_some(v)
}

fn valid(v: &str) -> bool {
    let alnum = |c: u8| c.is_ascii_lowercase() || c.is_ascii_digit();
    v.len() <= 32
        && !v.contains("..")
        && v.bytes().next().is_some_and(alnum)
        && v.bytes().all(|c| alnum(c) || matches!(c, b'.' | b'-'))
}

pub(crate) fn check(received: Option<&str>) -> Result<String> {
    version()
        .filter(|v| Some(v.as_str()) == received)
        .ok_or(Error(StatusCode::PRECONDITION_REQUIRED, "terms_required"))
}

pub(crate) async fn record(
    tx: &mut Transaction<'_, Postgres>,
    provider: &str,
    subject: &str,
    edition: &str,
    channel: &str,
) -> Result<()> {
    sqlx::query("INSERT INTO portal.registration_terms(provider,subject_hash,terms_version,channel) VALUES($1,$2,$3,$4) ON CONFLICT DO NOTHING")
        .bind(provider).bind(subject).bind(edition).bind(channel).execute(&mut **tx).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn invalid_editions_cannot_accept() {
        for v in ["", "../1", "?", "0/1", " A", "1..2", "1\n"] {
            assert!(!valid(v));
        }
        assert!(valid("1"));
        assert!(check(None).is_err());
        assert!(check(Some("")).is_err());
    }
}
