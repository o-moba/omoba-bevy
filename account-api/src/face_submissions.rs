//! Owner-scoped receipts and an operator-only queue. Nothing here equips a
//! remote asset or publishes a profile. Approval exports only the reviewed art.
use crate::{auth::Session, *};
use ekza_bevy_sdk::face::{FaceAnimation, MAX_BYTES};

pub async fn list(app: &App, owner: &Session, query: Option<&str>) -> Result<Value> {
    if query.is_some() {
        return Err(invalid());
    }
    let rows=sqlx::query("SELECT id,sha256,status,document::json->>'name' AS name FROM portal.face_submissions WHERE profile_id=$1 ORDER BY created_at DESC LIMIT 50")
        .bind(&owner.profile_id).fetch_all(&app.pool).await?;
    let entries = rows
        .iter()
        .map(|r| {
            Ok(json!({
                "id":row_text(r,"id")?,"name":row_text(r,"name")?,"status":row_text(r,"status")?,
                "sha256":row_text(r,"sha256")?
            }))
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(json!({"submissions":entries}))
}

pub async fn submit(app: &App, owner: &Session, query: Option<&str>, body: &[u8]) -> Result<Value> {
    if query != Some("permission=omoba-v1") {
        return Err(invalid());
    }
    if body.len() > MAX_BYTES {
        return Err(Error(StatusCode::PAYLOAD_TOO_LARGE, "body_too_large"));
    }
    let animation = FaceAnimation::from_json(body)
        .map_err(|_| Error(StatusCode::BAD_REQUEST, "invalid_face"))?;
    let canonical = animation.to_json();
    let hash = crypto::hash(&canonical);
    let document = String::from_utf8(canonical).map_err(|_| invalid())?;
    let mut tx = app.pool.begin().await?;
    // Serialize quota and retry checks for one profile across web sessions.
    sqlx::query("SELECT profile_id FROM career_profiles WHERE profile_id=$1 FOR UPDATE")
        .bind(&owner.profile_id)
        .fetch_one(&mut *tx)
        .await?;
    let active:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM portal.web_sessions WHERE session_id=$1 AND profile_id=$2 AND authorization_version=2 AND NOT revoked AND expires_at>$3 AND last_seen>$3-86400)")
        .bind(&owner.session_id).bind(&owner.profile_id).bind(now()).fetch_one(&mut *tx).await?;
    if !active {
        return Err(Error(StatusCode::UNAUTHORIZED, "session_expired"));
    }
    if let Some(r) = sqlx::query(
        "SELECT id,status FROM portal.face_submissions WHERE profile_id=$1 AND sha256=$2",
    )
    .bind(&owner.profile_id)
    .bind(&hash)
    .fetch_optional(&mut *tx)
    .await?
    {
        return Ok(json!({"id":row_text(&r,"id")?,"status":row_text(&r,"status")?,"sha256":hash}));
    }
    let count:i64=sqlx::query_scalar("SELECT count(*) FROM portal.face_submissions WHERE profile_id=$1 AND (status='pending' OR created_at>clock_timestamp()-interval '1 day')")
        .bind(&owner.profile_id).fetch_one(&mut *tx).await?;
    if count >= 10 {
        return Err(Error(
            StatusCode::TOO_MANY_REQUESTS,
            "face_submission_limit",
        ));
    }
    let id = crypto::random::<32>();
    sqlx::query("INSERT INTO portal.face_submissions(id,profile_id,sha256,document,permission) VALUES($1,$2,$3,$4,'omoba-v1')")
        .bind(&id).bind(&owner.profile_id).bind(&hash).bind(document).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(json!({"id":id,"status":"pending","sha256":hash}))
}

pub async fn review(pool: &sqlx::PgPool, args: &[String]) -> std::result::Result<String, String> {
    if !shared::market::FEATURES.ekza {
        return Err("Faces are unavailable in this market".into());
    }
    let fail = |_: sqlx::Error| "Face review database error".to_owned();
    if args == ["pending"] {
        let rows:Vec<(String,String)>=sqlx::query_as("SELECT id,sha256 FROM portal.face_submissions WHERE status='pending' ORDER BY created_at LIMIT 100").fetch_all(pool).await.map_err(fail)?;
        return Ok(rows
            .into_iter()
            .map(|(id, hash)| format!("{id} {hash}\n"))
            .collect());
    }
    let [action, id, hash] = args else {
        return Err("Use faces pending or faces preview|approve|reject|export ID SHA256".into());
    };
    if crypto::decode::<32>(id).is_none() || crypto::decode::<32>(hash).is_none() {
        return Err("Invalid ID or digest".into());
    }
    let mut tx = pool.begin().await.map_err(fail)?;
    let (document, status): (String, String) = sqlx::query_as(
        "SELECT document,status FROM portal.face_submissions WHERE id=$1 AND sha256=$2 FOR UPDATE",
    )
    .bind(id)
    .bind(hash)
    .fetch_one(&mut *tx)
    .await
    .map_err(fail)?;
    if crypto::hash(document.as_bytes()) != *hash {
        return Err("Face digest mismatch".into());
    }
    FaceAnimation::from_json(document.as_bytes()).map_err(str::to_owned)?;
    match (action.as_str(), status.as_str()) {
        ("preview", "pending") | ("export", "approved") => Ok(document),
        ("approve" | "reject", "pending") => {
            let next = if action == "approve" {
                "approved"
            } else {
                "rejected"
            };
            sqlx::query("UPDATE portal.face_submissions SET status=$2,reviewed_at=clock_timestamp() WHERE id=$1").bind(id).bind(next).execute(&mut *tx).await.map_err(fail)?;
            tx.commit().await.map_err(fail)?;
            Ok(format!("{next}\n"))
        }
        _ => Err("Invalid review action or state".into()),
    }
}
