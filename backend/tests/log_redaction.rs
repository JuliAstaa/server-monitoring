//! Log redaction: everything logged at TRACE level while signing in and storing a token
//! secret must be free of passwords, secrets and session tokens. Its own test binary, because
//! tracing caches per-callsite interest process-wide and concurrent tests would hide events.

mod common;

use std::collections::HashMap;

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode, header},
};
use calm_backend::{
    app::build_state,
    config::Config,
    domain::{Realm, Role},
    routes,
    security::password,
    store::{self, pg::PgUsers, repos::NewUser},
};
use secrecy::SecretString;
use serde_json::{Value, json};
use tower::ServiceExt;

const PASSWORD: &str = "a long enough passphrase";

async fn post(
    app: &Router,
    uri: &str,
    method: &str,
    cookie: Option<&str>,
    body: Value,
) -> (StatusCode, Option<String>) {
    let mut req = Request::builder()
        .method(method)
        .uri(uri)
        .header("content-type", "application/json")
        .header("x-requested-with", "calm");
    if let Some(c) = cookie {
        req = req.header(header::COOKIE, c);
    }
    let res = app
        .clone()
        .oneshot(req.body(Body::from(body.to_string())).unwrap())
        .await
        .unwrap();
    let status = res.status();
    let cookie = res
        .headers()
        .get(header::SET_COOKIE)
        .map(|v| v.to_str().unwrap().split(';').next().unwrap().to_owned());
    let _ = to_bytes(res.into_body(), 1 << 20).await.unwrap();
    (status, cookie)
}

#[derive(Clone, Default)]
struct Captured(std::sync::Arc<std::sync::Mutex<Vec<u8>>>);

impl std::io::Write for Captured {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Everything logged at TRACE level while signing in and storing a token secret.
#[tokio::test]
async fn logs_never_contain_passwords_or_secrets() {
    let db = test_db!();
    let buf = Captured::default();
    let writer = buf.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_max_level(tracing::Level::TRACE)
        .with_writer(move || writer.clone())
        .finish();
    let _guard = tracing::subscriber::set_default(subscriber);

    let env: HashMap<&str, String> = HashMap::from([
        ("DATABASE_URL", db.url.clone()),
        ("APP_ENV", "development".to_owned()),
        (
            "CALM_MASTER_KEY",
            "bWFzdGVyLWtleS1mb3ItdGVzdHMtMzItYnl0ZXMhISE=".to_owned(),
        ),
    ]);
    let config = Config::from_lookup(|k| env.get(k).cloned()).unwrap();
    let (pool, _) = store::connect_lazy(&SecretString::from(db.url.clone())).unwrap();
    let s = build_state(config, pool);
    PgUsers(s.db.clone())
        .upsert(&NewUser {
            username: "admin@pve".into(),
            display_name: "Admin".into(),
            email: String::new(),
            realm: Realm::Pve,
            role: Role::Administrator,
            password_hash: password::hash(PASSWORD).unwrap(),
        })
        .await
        .unwrap();
    s.settings.hydrate().await.unwrap();
    let app = routes::router(s.clone());
    let login = |pw: &'static str| {
        post(
            &app,
            "/api/v1/auth/login",
            "POST",
            None,
            json!({"username": "admin@pve", "password": pw}),
        )
    };
    assert_eq!(
        login("wrong but secret-ish 123").await.0,
        StatusCode::UNAUTHORIZED
    );
    let cookie = login(PASSWORD).await.1.unwrap();
    let token_secret = "aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee";
    let (status, _) = post(
        &app,
        "/api/v1/settings",
        "PATCH",
        Some(&cookie),
        json!({"tokenSecret": token_secret}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let logs = String::from_utf8(buf.0.lock().unwrap().clone()).unwrap();
    assert!(logs.contains("sign-in failed"), "capture works: {logs}");
    for secret in [
        PASSWORD,
        "wrong but secret-ish 123",
        token_secret,
        cookie.split_once('=').unwrap().1,
    ] {
        assert!(!logs.contains(secret), "log leaked `{secret}`");
    }
    s.db.close().await;
    db.drop_db().await;
}
