use axum::{body::Body, extract::ConnectInfo, http::Request};
use omoba_account_api::{App, Config, crypto, migrate, router};
use serde_json::json;
use std::net::SocketAddr;
use tower::ServiceExt;

async fn send(app: &App, key: &str, message: &str, region: &str) -> u16 {
    let body = json!({"category":"idea","platform":"ios","locale":"en","message":message});
    let request = Request::post("/v1/feedback")
        .header("x-omoba-account-region", region)
        .header("idempotency-key", key)
        .extension(ConnectInfo(
            "192.0.2.23:1234".parse::<SocketAddr>().unwrap(),
        ))
        .body(Body::from(body.to_string()))
        .unwrap();
    router(app.clone())
        .oneshot(request)
        .await
        .unwrap()
        .status()
        .as_u16()
}

#[tokio::test]
#[ignore = "requires isolated owner OMOBA_PORTAL_TEST_DATABASE_URL"]
async fn anonymous_feedback_is_regional_bounded_and_idempotent() {
    let url = std::env::var("OMOBA_PORTAL_TEST_DATABASE_URL").unwrap();
    migrate(&url).await.unwrap();
    let mut secret = [0; 32];
    getrandom::fill(&mut secret).unwrap();
    let app = App::connect(
        &url,
        Config {
            origin: "https://players.example".into(),
            secret,
            trust_loopback_proxy: false,
            release_file: None,
        },
    )
    .await
    .unwrap();
    let region = shared::market::MARKET.key();
    let key = crypto::random::<16>();
    let text = "🌿".repeat(2000);
    assert_eq!(send(&app, &key, "hello", "wrong").await, 409);
    assert_eq!(send(&app, &key, "  ", region).await, 400);
    assert_eq!(send(&app, &key, &format!("{text}x"), region).await, 400);
    let (left, right) = tokio::join!(
        send(&app, &key, &text, region),
        send(&app, &key, &text, region)
    );
    assert_eq!((left, right), (200, 200));
    assert_eq!(send(&app, &key, "changed", region).await, 409);
    for _ in 0..4 {
        assert_eq!(
            send(&app, &crypto::random::<16>(), "hello", region).await,
            200
        );
    }
    let blocked = crypto::random::<16>();
    assert_eq!(send(&app, &blocked, "hello", region).await, 429);
    assert_eq!(send(&app, &key, &text, region).await, 200);
    let hash = crypto::hash(key.as_bytes());
    let keys = [hash.clone(), crypto::hash(blocked.as_bytes())];
    let count = || {
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM portal.feedback WHERE request_hash=ANY($1)",
        )
        .bind(keys.to_vec())
        .fetch_one(&app.pool)
    };
    assert_eq!(count().await.unwrap(), 1);
    sqlx::query(
        "UPDATE portal.feedback SET submitted_at=now()-interval '91 days' WHERE request_hash=$1",
    )
    .bind(hash)
    .execute(&app.pool)
    .await
    .unwrap();
    app.cleanup().await.unwrap();
    assert_eq!(count().await.unwrap(), 0);
}
