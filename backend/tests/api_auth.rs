//! Sign-in, sessions, CSRF and roles against a real PostgreSQL (see `tests/common`).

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
    state::AppState,
    store::{self, pg::PgUsers, repos::NewUser},
};
use secrecy::SecretString;
use serde_json::{Value, json};
use tower::ServiceExt;

const PASSWORD: &str = "a long enough passphrase";

fn state_for(db: &common::TestDb) -> AppState {
    let env: HashMap<&str, String> = HashMap::from([
        ("DATABASE_URL", db.url.clone()),
        ("APP_ENV", "development".to_owned()),
        ("FRONTEND_ORIGIN", "http://localhost:5173".to_owned()),
    ]);
    let config = Config::from_lookup(|k| env.get(k).cloned()).unwrap();
    let (pool, _) = store::connect_lazy(&SecretString::from(db.url.clone())).unwrap();
    build_state(config, pool)
}

async fn add_user(s: &AppState, username: &str, role: Role) {
    PgUsers(s.db.clone())
        .upsert(&NewUser {
            username: username.into(),
            display_name: username.into(),
            email: String::new(),
            realm: Realm::Pve,
            role,
            password_hash: password::hash(PASSWORD).unwrap(),
        })
        .await
        .unwrap();
}

struct Res {
    status: StatusCode,
    body: Value,
    cookie: Option<String>,
}

async fn call(
    app: &Router,
    method: &str,
    uri: &str,
    cookie: Option<&str>,
    body: Option<Value>,
    csrf: bool,
) -> Res {
    let mut req = Request::builder()
        .method(method)
        .uri(uri)
        .header("content-type", "application/json");
    if csrf {
        req = req.header("x-requested-with", "calm");
    }
    if let Some(c) = cookie {
        req = req.header(header::COOKIE, c);
    }
    let res = app
        .clone()
        .oneshot(
            req.body(body.map_or_else(Body::empty, |b| Body::from(b.to_string())))
                .unwrap(),
        )
        .await
        .unwrap();
    let status = res.status();
    let cookie = res
        .headers()
        .get(header::SET_COOKIE)
        .map(|v| v.to_str().unwrap().to_owned());
    let bytes = to_bytes(res.into_body(), 1 << 20).await.unwrap();
    let text = String::from_utf8_lossy(&bytes);
    assert!(
        !text.contains(PASSWORD) && !text.contains("$argon2"),
        "leak from {uri}: {text}"
    );
    Res {
        status,
        body: serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        cookie,
    }
}

async fn login(app: &Router, user: &str, pw: &str) -> Res {
    call(
        app,
        "POST",
        "/api/v1/auth/login",
        None,
        Some(json!({"username": user, "password": pw})),
        true,
    )
    .await
}

/// `calm_session=…` from a Set-Cookie header, ready for a Cookie header.
fn session_of(set_cookie: &str) -> String {
    set_cookie.split(';').next().unwrap().to_owned()
}

#[tokio::test]
async fn sign_in_session_and_sign_out() {
    let db = test_db!();
    let s = state_for(&db);
    add_user(&s, "admin@pve", Role::Administrator).await;
    let app = routes::router(s.clone());

    // Signed out: the API refuses, probes do not.
    let r = call(&app, "GET", "/api/v1/nodes", None, None, true).await;
    assert_eq!(
        (r.status, r.body["code"].as_str()),
        (StatusCode::UNAUTHORIZED, Some("unauthenticated"))
    );
    assert_eq!(
        call(&app, "GET", "/api/v1/auth/me", None, None, true)
            .await
            .status,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        call(&app, "GET", "/healthz", None, None, false)
            .await
            .status,
        StatusCode::OK
    );

    // Wrong password and unknown user look the same.
    let wrong = login(&app, "admin@pve", "not the password").await;
    let unknown = login(&app, "ghost@pve", PASSWORD).await;
    assert_eq!(wrong.status, StatusCode::UNAUTHORIZED);
    assert_eq!(wrong.body, unknown.body);
    assert!(wrong.cookie.is_none());

    let ok = login(&app, "Admin@PVE", PASSWORD).await;
    assert_eq!(ok.status, StatusCode::OK, "{}", ok.body);
    assert_eq!(ok.body["id"], "admin@pve");
    assert_eq!(ok.body["role"], "Administrator");
    let set = ok.cookie.unwrap();
    assert!(
        set.contains("HttpOnly") && set.contains("SameSite=Lax") && set.contains("Path=/"),
        "{set}"
    );
    assert!(!set.contains("Secure"), "plain http in development");
    let cookie = session_of(&set);

    // Only the SHA-256 of the token is stored.
    let token = cookie.split_once('=').unwrap().1;
    let stored: Vec<Vec<u8>> = sqlx::query_scalar("SELECT id_hash FROM sessions")
        .fetch_all(&s.db)
        .await
        .unwrap();
    assert_eq!(stored.len(), 1);
    assert_eq!(stored[0].len(), 32);
    assert!(!String::from_utf8_lossy(&stored[0]).contains(token));

    let me = call(&app, "GET", "/api/v1/auth/me", Some(&cookie), None, true).await;
    assert_eq!(me.body["id"], "admin@pve");
    assert!(me.body["lastLogin"].is_string());
    assert_eq!(
        call(&app, "GET", "/api/v1/users", Some(&cookie), None, true)
            .await
            .status,
        StatusCode::OK
    );

    // Signing in again from the same browser rotates the session.
    let again = call(
        &app,
        "POST",
        "/api/v1/auth/login",
        Some(&cookie),
        Some(json!({"username": "admin@pve", "password": PASSWORD})),
        true,
    )
    .await;
    let cookie2 = session_of(&again.cookie.unwrap());
    assert_ne!(cookie, cookie2);
    assert_eq!(
        call(&app, "GET", "/api/v1/auth/me", Some(&cookie), None, true)
            .await
            .status,
        StatusCode::UNAUTHORIZED
    );

    // The activity log records sign-ins, never the password.
    let log = call(
        &app,
        "GET",
        "/api/v1/activity?resourceType=system",
        Some(&cookie2),
        None,
        true,
    )
    .await;
    let actions: Vec<&str> = log
        .body
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["action"].as_str().unwrap())
        .collect();
    assert_eq!(actions.iter().filter(|a| **a == "login").count(), 2);
    assert_eq!(actions.iter().filter(|a| **a == "login_failed").count(), 2);

    // Sign out ends the session server-side and clears the cookie.
    let out = call(
        &app,
        "POST",
        "/api/v1/auth/logout",
        Some(&cookie2),
        None,
        true,
    )
    .await;
    assert_eq!(out.status, StatusCode::NO_CONTENT);
    assert!(out.cookie.unwrap().contains("Max-Age=0"));
    assert_eq!(
        call(&app, "GET", "/api/v1/auth/me", Some(&cookie2), None, true)
            .await
            .status,
        StatusCode::UNAUTHORIZED
    );

    s.db.close().await;
    db.drop_db().await;
}

#[tokio::test]
async fn roles_csrf_limits_and_revocation() {
    let db = test_db!();
    let s = state_for(&db);
    for (u, r) in [
        ("viewer@pve", Role::Viewer),
        ("operator@pve", Role::Operator),
        ("admin@pve", Role::Administrator),
    ] {
        add_user(&s, u, r).await;
    }
    let app = routes::router(s.clone());
    let cookie = |name: &'static str| {
        let app = app.clone();
        async move { session_of(&login(&app, name, PASSWORD).await.cookie.unwrap()) }
    };
    let viewer = cookie("viewer@pve").await;
    let operator = cookie("operator@pve").await;
    let admin = cookie("admin@pve").await;
    let action = json!({"action": "reboot", "node": "pve-01"});

    // Viewer: reads everything but users; no actions, no settings.
    assert_eq!(
        call(&app, "GET", "/api/v1/activity", Some(&viewer), None, true)
            .await
            .status,
        StatusCode::OK
    );
    let r = call(&app, "GET", "/api/v1/users", Some(&viewer), None, true).await;
    assert_eq!(
        (r.status, r.body["code"].as_str()),
        (StatusCode::FORBIDDEN, Some("permission_denied"))
    );
    let r = call(
        &app,
        "POST",
        "/api/v1/instances/qemu/100/actions",
        Some(&viewer),
        Some(action.clone()),
        true,
    )
    .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    assert!(r.body["message"].as_str().unwrap().contains("Operator"));
    let r = call(
        &app,
        "PATCH",
        "/api/v1/settings",
        Some(&viewer),
        Some(json!({"general": {"displayName": "X"}})),
        true,
    )
    .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    // Operator: passes the role check, then meets read-only mode.
    let r = call(
        &app,
        "POST",
        "/api/v1/instances/qemu/100/actions",
        Some(&operator),
        Some(action),
        true,
    )
    .await;
    assert_eq!(r.body["message"], "This deployment is read-only.");
    assert_eq!(
        call(&app, "GET", "/api/v1/users", Some(&operator), None, true)
            .await
            .status,
        StatusCode::FORBIDDEN
    );
    // Administrator: settings and users.
    let r = call(
        &app,
        "PATCH",
        "/api/v1/settings",
        Some(&admin),
        Some(json!({"general": {"displayName": "X"}})),
        true,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    let log = call(
        &app,
        "GET",
        "/api/v1/activity?action=config_update",
        Some(&admin),
        None,
        true,
    )
    .await;
    assert_eq!(
        log.body[0]["user"], "admin@pve",
        "changes are attributed to the signed-in user"
    );

    // CSRF: no custom header, or a foreign Origin, is refused even with a valid session.
    let r = call(
        &app,
        "PATCH",
        "/api/v1/settings",
        Some(&admin),
        Some(json!({})),
        false,
    )
    .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    let req = Request::post("/api/v1/auth/logout")
        .header("x-requested-with", "calm")
        .header(header::ORIGIN, "https://evil.example")
        .header(header::HOST, "calm.lan")
        .header(header::COOKIE, &admin)
        .body(Body::empty())
        .unwrap();
    assert_eq!(
        app.clone().oneshot(req).await.unwrap().status(),
        StatusCode::FORBIDDEN
    );
    let req = Request::post("/api/v1/auth/logout")
        .header("x-requested-with", "calm")
        .header(header::ORIGIN, "http://localhost:5173")
        .header(header::COOKIE, &operator)
        .body(Body::empty())
        .unwrap();
    assert_eq!(
        app.clone().oneshot(req).await.unwrap().status(),
        StatusCode::NO_CONTENT,
        "FRONTEND_ORIGIN is allowed"
    );

    // Idle sessions expire.
    sqlx::query("UPDATE sessions SET last_seen_at = now() - interval '13 hours'")
        .execute(&s.db)
        .await
        .unwrap();
    assert_eq!(
        call(&app, "GET", "/api/v1/nodes", Some(&viewer), None, true)
            .await
            .status,
        StatusCode::UNAUTHORIZED
    );

    // A changed password or a disabled account ends sessions; disabled cannot sign in.
    let users = PgUsers(s.db.clone());
    let admin = cookie("admin@pve").await;
    assert!(
        users
            .set_password(
                "admin@pve",
                &password::hash("another long passphrase").unwrap()
            )
            .await
            .unwrap()
    );
    assert_eq!(
        call(&app, "GET", "/api/v1/auth/me", Some(&admin), None, true)
            .await
            .status,
        StatusCode::UNAUTHORIZED
    );
    let viewer = cookie("viewer@pve").await;
    assert!(users.set_enabled("viewer@pve", false).await.unwrap());
    assert_eq!(
        call(&app, "GET", "/api/v1/auth/me", Some(&viewer), None, true)
            .await
            .status,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        login(&app, "viewer@pve", PASSWORD).await.status,
        StatusCode::UNAUTHORIZED
    );

    // Five failures lock the username for a while, even for the right password.
    for _ in 0..5 {
        assert_eq!(
            login(&app, "operator@pve", "wrong wrong wrong")
                .await
                .status,
            StatusCode::UNAUTHORIZED
        );
    }
    let r = login(&app, "operator@pve", PASSWORD).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    assert!(
        r.body["message"]
            .as_str()
            .unwrap()
            .contains("Too many failed sign-ins")
    );

    s.db.close().await;
    db.drop_db().await;
}
