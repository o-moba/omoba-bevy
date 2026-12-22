//! Anonymous website feedback. Never include the text in responses or logs.
use crate::{App, Error, Result, conflict, crypto, invalid, now, parse};
use axum::http::{HeaderMap, StatusCode};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Report {
    category: String,
    platform: String,
    locale: String,
    message: String,
}

impl Report {
    fn validate(&self) -> Result<()> {
        if !matches!(self.category.as_str(), "bug" | "idea" | "balance" | "other")
            || !matches!(
                self.platform.as_str(),
                "web" | "android" | "ios" | "windows" | "macos" | "linux" | "other"
            )
            || !matches!(self.locale.as_str(), "en" | "ru" | "zh")
            || self.message.trim().is_empty()
            || self.message.chars().count() > 2000
            || self
                .message
                .chars()
                .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
        {
            return Err(invalid());
        }
        Ok(())
    }
}

pub(crate) async fn submit(app: &App, ip: &str, headers: &HeaderMap, body: &[u8]) -> Result<Value> {
    let region = shared::market::MARKET.key();
    if !matches!(region, "ru" | "global")
        || headers
            .get("x-omoba-account-region")
            .is_none_or(|v| v != region)
    {
        return Err(crate::forbidden());
    }
    app.rate(ip, "feedback-attempt", 20).await?;
    let key = headers
        .get("idempotency-key")
        .and_then(|v| v.to_str().ok())
        .filter(|v| {
            (16..=128).contains(&v.len())
                && v.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
        })
        .ok_or_else(invalid)?;
    let report: Report = parse(body)?;
    report.validate()?;
    let request = crypto::hash(key.as_bytes());
    let payload = crypto::hash(body);
    let mut tx = app.pool.begin().await?;
    let written = sqlx::query("INSERT INTO portal.feedback(request_hash,payload_hash,region,category,platform,locale,message)
        VALUES($1,$2,$3,$4,$5,$6,$7) ON CONFLICT(request_hash) DO NOTHING")
        .bind(&request).bind(&payload).bind(region).bind(report.category).bind(report.platform)
        .bind(report.locale).bind(report.message.trim()).execute(&mut *tx).await?.rows_affected();
    if written == 0 {
        let previous: String =
            sqlx::query_scalar("SELECT payload_hash FROM portal.feedback WHERE request_hash=$1")
                .bind(request)
                .fetch_one(&mut *tx)
                .await?;
        if previous != payload {
            return Err(conflict());
        }
    } else {
        // Charge only new reports. Rotate the address hash every UTC hour.
        let hour = now() / 3600;
        let identity = crypto::mac(&app.config.secret, &format!("feedback-{hour}"), ip);
        let hits: i32 = sqlx::query_scalar(
            "INSERT INTO portal.feedback_limits(bucket, identity_hash, hits)
            VALUES($1,$2,1) ON CONFLICT(bucket, identity_hash)
            DO UPDATE SET hits=portal.feedback_limits.hits+1 RETURNING hits",
        )
        .bind(hour)
        .bind(identity)
        .fetch_one(&mut *tx)
        .await?;
        if hits > 5 {
            return Err(Error(StatusCode::TOO_MANY_REQUESTS, "feedback_limit"));
        }
    }
    tx.commit().await?;
    Ok(json!({"received":true}))
}

pub(crate) async fn cleanup(app: &App) -> Result<()> {
    sqlx::query("DELETE FROM portal.feedback WHERE request_hash IN (SELECT request_hash FROM portal.feedback WHERE submitted_at < now() - interval '90 days' ORDER BY submitted_at LIMIT 1000)").execute(&app.pool).await?;
    sqlx::query("DELETE FROM portal.feedback_limits WHERE bucket < $1")
        .bind(now() / 3600)
        .execute(&app.pool)
        .await?;
    Ok(())
}
