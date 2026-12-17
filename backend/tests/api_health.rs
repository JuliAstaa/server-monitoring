//! Probes, error body shape and request ids. Runs without a database; the DB-backed test
//! runs only when `TEST_DATABASE_URL` points at a disposable PostgreSQL database.

use std::collections::HashMap;

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode},
};
use calm_backend::{app::build_state, config::Config, routes, store};
use secrecy::SecretString;
use serde_json::Value;
use tower::ServiceExt;

fn app(database_url: &str) -> (Router, sqlx::PgPool) {
    let env: HashMap<&str, &str> =
        HashMap::from([("DATABASE_URL", database_url), ("APP_ENV", "development")]);
    let config = Config::from_lookup(|k| env.get(k).map(|v| v.to_string())).unwrap();
    let (db, _) = store::connect_lazy(&SecretString::from(database_url.to_owned())).unwrap();
    (routes::router(build_state(config, db.clone())), db)
}

/// Nothing listens on port 1, so the database is "down".
const DEAD_DB: &str = "postgres://calm:pw@127.0.0.1:1/calm";

async fn get(app: &Router, uri: &str) -> (StatusCode, axum::http::HeaderMap, Value) {
    let res = app
        .clone()
        .oneshot(Request::get(uri).body(Body::empty()).unwrap())
        .await
        .unwrap();
    let (parts, body) = res.into_parts();
    let bytes = to_bytes(body, 64 * 1024).await.unwrap();
    (
        parts.status,
        parts.headers,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

#[tokio::test]
async fn healthz_works_while_the_database_is_down() {
    let (app, _) = app(DEAD_DB);
    let (status, _, body) = get(&app, "/healthz").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["status"], "ok");
}

#[tokio::test]
async fn readyz_reports_an_unreachable_database() {
    let (app, _) = app(DEAD_DB);
    let (status, _, body) = get(&app, "/readyz").await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(body["code"], "connection_failed");
    assert!(
        !body.to_string().contains("pw@"),
        "credentials leaked: {body}"
    );
}

#[tokio::test]
async fn unknown_routes_return_the_error_body() {
    let (app, _) = app(DEAD_DB);
    for uri in ["/api/v1/nope", "/nope"] {
        let (status, _, body) = get(&app, uri).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{uri}");
        assert_eq!(body["code"], "not_found");
        assert!(
            body["message"]
                .as_str()
                .unwrap()
                .contains(uri.trim_start_matches("/api/v1")),
            "{body}"
        );
    }
}

#[tokio::test]
async fn every_response_carries_a_request_id() {
    let (app, _) = app(DEAD_DB);
    let (_, headers, _) = get(&app, "/healthz").await;
    let id = headers
        .get("x-request-id")
        .expect("x-request-id header")
        .to_str()
        .unwrap();
    assert_eq!(id.len(), 36, "uuid expected, got {id}");

    // A caller-supplied id is kept, so logs can be correlated across services.
    let res = app
        .clone()
        .oneshot(
            Request::get("/healthz")
                .header("x-request-id", "trace-abc")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.headers()["x-request-id"], "trace-abc");
}

#[tokio::test]
async fn readyz_becomes_ready_after_migrations() {
    let Ok(url) = std::env::var("TEST_DATABASE_URL") else {
        eprintln!("skipped: set TEST_DATABASE_URL to a disposable database to run this test");
        return;
    };
    let (app, db) = app(&url);
    store::MIGRATOR.run(&db).await.expect("migrations apply");
    assert_eq!(
        store::migration_state(&db).await.unwrap(),
        store::MigrationState::UpToDate
    );
    let (status, _, body) = get(&app, "/readyz").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["status"], "ready");
}
