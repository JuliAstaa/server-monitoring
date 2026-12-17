//! Persistence against a real PostgreSQL. Each test gets its own fresh database, created from
//! `TEST_DATABASE_URL` (any database on a disposable server, e.g. a scratch Postgres on
//! another port) and dropped afterwards. Without `TEST_DATABASE_URL` these tests are skipped.

mod common;

use std::{collections::HashMap, time::Duration};

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode},
};
use calm_backend::{
    app::{build_state, poll_once, spawn_background},
    config::Config,
    domain::{ActivityQuery, ActivityResult, ResourceType},
    poller::hour_of,
    routes,
    state::AppState,
    store::{self, pg, repos::NewActivity},
};
use secrecy::SecretString;
use serde_json::{Value, json};
use tower::ServiceExt;
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{header, method, path},
};

const KEY: &str = "bWFzdGVyLWtleS1mb3ItdGVzdHMtMzItYnl0ZXMhISE=";
const TOKEN_ID: &str = "calm@pve!dashboard";
const SECRET: &str = "00000000-1111-2222-3333-444444444444";

fn state_for(db: &common::TestDb, extra: &[(&str, &str)]) -> AppState {
    let mut env: HashMap<&str, String> = HashMap::from([
        ("DATABASE_URL", db.url.clone()),
        ("APP_ENV", "development".to_owned()),
        ("DEV_AUTH_USER", "wira@pve".to_owned()),
        ("CALM_MASTER_KEY", KEY.to_owned()),
        ("POLL_INTERVAL_SECS", "60".to_owned()),
    ]);
    for (k, v) in extra {
        env.insert(k, v.to_string());
    }
    let config = Config::from_lookup(|k| env.get(k).filter(|v| !v.is_empty()).cloned()).unwrap();
    let (pool, _) = store::connect_lazy(&SecretString::from(db.url.clone())).unwrap();
    build_state(config, pool)
}

async fn call(app: &Router, method: &str, uri: &str, body: Option<Value>) -> (StatusCode, Value) {
    let req = Request::builder()
        .method(method)
        .uri(uri)
        .header("x-requested-with", "calm")
        .header("content-type", "application/json")
        .body(body.map_or_else(Body::empty, |b| Body::from(b.to_string())))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    let status = res.status();
    let bytes = to_bytes(res.into_body(), 4 << 20).await.unwrap();
    let text = String::from_utf8_lossy(&bytes);
    assert!(
        !text.contains(SECRET) && !text.contains("s3cr3t"),
        "secret leaked from {uri}: {text}"
    );
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

#[tokio::test]
async fn settings_are_stored_encrypted_logged_and_reloaded() {
    let db = test_db!();
    let state = state_for(&db, &[]);
    state.settings.hydrate().await.unwrap();
    let app = routes::router(state.clone());

    let (status, body) = call(
        &app,
        "PATCH",
        "/api/v1/settings",
        Some(json!({"general": {"displayName": "Lab"}, "monitoring": {"cpuWarnPct": 70}, "tokenSecret": "s3cr3t-token"})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["general"]["displayName"], "Lab");
    assert_eq!(body["connection"]["hasTokenSecret"], true);
    assert!(body["connection"].get("tokenSecret").is_none());

    // At rest: JSON without the secret, ciphertext that is not the secret.
    let (data, ct, nonce): (Value, Vec<u8>, Vec<u8>) =
        sqlx::query_as("SELECT data, token_secret_ciphertext, token_secret_nonce FROM settings")
            .fetch_one(&state.db)
            .await
            .unwrap();
    assert!(!data.to_string().contains("s3cr3t"));
    assert!(!String::from_utf8_lossy(&ct).contains("s3cr3t"));
    assert_eq!(nonce.len(), 12);

    let (_, log) = call(&app, "GET", "/api/v1/activity?action=config_update", None).await;
    assert_eq!(log.as_array().unwrap().len(), 1);
    assert_eq!(
        log[0]["message"],
        "Settings updated: general.displayName, monitoring.cpuWarnPct, connection.tokenSecret"
    );

    // Invalid values are rejected and change nothing.
    let (status, err) = call(
        &app,
        "PATCH",
        "/api/v1/settings",
        Some(json!({"connection": {"timeoutSec": 0}})),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(err["code"], "invalid_request");
    let (status, _) = call(
        &app,
        "PATCH",
        "/api/v1/settings",
        Some(json!({"connection": {"hasTokenSecret": false}})),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::BAD_REQUEST,
        "hasTokenSecret is not writable"
    );

    // A restart loads the stored row over the environment defaults, and can decrypt.
    let again = state_for(&db, &[]);
    again.settings.hydrate().await.unwrap();
    let (_, body) = call(
        &routes::router(again.clone()),
        "GET",
        "/api/v1/settings",
        None,
    )
    .await;
    assert_eq!(body["general"]["displayName"], "Lab");
    assert_eq!(body["monitoring"]["cpuWarnPct"], 70);
    assert_eq!(body["connection"]["hasTokenSecret"], true);
    assert!(again.settings.token_secret().await.unwrap().is_some());

    // A different master key cannot read it, and says why.
    let other = state_for(
        &db,
        &[(
            "CALM_MASTER_KEY",
            "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=",
        )],
    );
    other.settings.hydrate().await.unwrap();
    assert!(
        other
            .settings
            .token_secret()
            .await
            .unwrap_err()
            .contains("CALM_MASTER_KEY")
    );

    state.db.close().await;
    again.db.close().await;
    other.db.close().await;
    db.drop_db().await;
}

fn fixture(name: &str) -> Value {
    let p = format!(
        "{}/tests/fixtures/proxmox/{name}.json",
        env!("CARGO_MANIFEST_DIR")
    );
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

async fn fake_proxmox() -> MockServer {
    let s = MockServer::start().await;
    let mut routes = vec![
        ("/version".to_owned(), "version"),
        ("/cluster/resources".to_owned(), "cluster_resources"),
        ("/cluster/status".to_owned(), "cluster_status"),
    ];
    for node in ["pve-01", "pve-02"] {
        routes.push((format!("/nodes/{node}/status"), "node_status"));
        routes.push((format!("/nodes/{node}/network"), "node_network"));
    }
    for (p, f) in routes {
        Mock::given(method("GET"))
            .and(path(format!("/api2/json{p}")))
            .and(header(
                "authorization",
                format!("PVEAPIToken={TOKEN_ID}={SECRET}").as_str(),
            ))
            .respond_with(ResponseTemplate::new(200).set_body_json(fixture(f)))
            .mount(&s)
            .await;
    }
    s
}

#[tokio::test]
async fn saving_the_connection_reconnects_without_a_restart() {
    let db = test_db!();
    let pve = fake_proxmox().await;
    let state = state_for(&db, &[]);
    let (tx, rx) = tokio::sync::watch::channel(false);
    let tasks = spawn_background(&state, rx, None);
    let app = routes::router(state.clone());

    let wait_for = |want: &'static str| {
        let app = app.clone();
        async move {
            for _ in 0..50 {
                let (_, c) = call(&app, "GET", "/api/v1/connection", None).await;
                if c["status"] == want
                    && !c["message"]
                        .as_str()
                        .unwrap_or("")
                        .starts_with("Connecting")
                {
                    return c;
                }
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
            panic!("connection never became {want}");
        }
    };
    let c = wait_for("disconnected").await;
    assert!(
        c["message"].as_str().unwrap().contains("not configured"),
        "{c}"
    );

    let (status, body) = call(
        &app,
        "PATCH",
        "/api/v1/settings",
        Some(json!({
            "connection": {"apiUrl": format!("{}/api2/json", pve.uri()), "tokenId": TOKEN_ID, "verifyTls": true},
            "tokenSecret": SECRET
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let c = wait_for("healthy").await;
    assert!(
        c["endpoint"]
            .as_str()
            .unwrap()
            .starts_with("http://127.0.0.1"),
        "{c}"
    );
    let (_, nodes) = call(&app, "GET", "/api/v1/nodes", None).await;
    assert!(!nodes.as_array().unwrap().is_empty());

    let _ = tx.send(true);
    for t in tasks {
        let _ = tokio::time::timeout(Duration::from_secs(5), t).await;
    }
    state.db.close().await;
    db.drop_db().await;
}

#[tokio::test]
async fn activity_filters_retention_and_trends() {
    let db = test_db!();
    let pve = fake_proxmox().await;
    let url = format!("{}/api2/json", pve.uri());
    let state = state_for(
        &db,
        &[
            ("PROXMOX_API_URL", &url),
            ("PROXMOX_TOKEN_ID", TOKEN_ID),
            ("PROXMOX_TOKEN_SECRET", SECRET),
        ],
    );
    let ev = |rt, id: &str, action: &str, result, msg: &str| NewActivity {
        actor: "system".into(),
        resource_type: rt,
        resource_id: id.into(),
        resource_name: id.into(),
        action: action.into(),
        result,
        message: msg.into(),
    };
    state
        .activity
        .record(ev(
            ResourceType::Node,
            "pve-02",
            "node_offline",
            ActivityResult::Failed,
            "Node pve-02 went offline",
        ))
        .await
        .unwrap();
    state
        .activity
        .record(ev(
            ResourceType::Storage,
            "pve-01/local",
            "storage_warning",
            ActivityResult::Warning,
            "local is 90% full",
        ))
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO activity_events (id, ts, actor, resource_type, resource_id, resource_name, action, result, message)
         VALUES ($1, now() - interval '100 days', 'system', 'node', 'pve-09', 'pve-09', 'node_online', 'success', '100% old')",
    )
    .bind(uuid::Uuid::now_v7())
    .execute(&state.db)
    .await
    .unwrap();

    let list = |q: ActivityQuery| {
        let a = state.activity.clone();
        async move { a.list(&q).await.unwrap() }
    };
    assert_eq!(list(ActivityQuery::default()).await.len(), 3);
    assert_eq!(
        list(ActivityQuery {
            resource_type: Some(ResourceType::Node),
            ..Default::default()
        })
        .await
        .len(),
        2
    );
    let found = list(ActivityQuery {
        search: Some("90%".into()),
        ..Default::default()
    })
    .await;
    assert_eq!(found.len(), 1, "% is literal, not a wildcard");
    assert_eq!(found[0].action, "storage_warning");
    assert_eq!(
        list(ActivityQuery {
            search: Some("PVE-02".into()),
            ..Default::default()
        })
        .await
        .len(),
        1
    );
    let newest = list(ActivityQuery {
        limit: Some(1),
        ..Default::default()
    })
    .await;
    assert_eq!(newest[0].action, "storage_warning", "newest first");

    let (removed, _) = pg::prune(&state.db, 90, 90).await.unwrap();
    assert_eq!(removed, 1);
    assert_eq!(list(ActivityQuery::default()).await.len(), 2);

    // Trends: compare the live counts with the sample from 24h ago.
    poll_once(&state).await;
    let app = routes::router(state.clone());
    let (_, now) = call(&app, "GET", "/api/v1/summary", None).await;
    assert_eq!(
        now["trends"],
        json!({"running": 0, "vms": 0, "lxc": 0}),
        "no history yet"
    );
    let hour = hour_of(chrono::Utc::now()) - chrono::TimeDelta::hours(24);
    let vms = now["vms"]["total"].as_i64().unwrap() as i32;
    let lxc = now["lxc"]["total"].as_i64().unwrap() as i32;
    let running = now["running"].as_i64().unwrap() as i32;
    sqlx::query("INSERT INTO summary_samples (hour, vms, lxc, running) VALUES ($1, $2, $3, $4)")
        .bind(hour)
        .bind(vms - 2)
        .bind(lxc)
        .bind(running + 1)
        .execute(&state.db)
        .await
        .unwrap();
    let (_, now) = call(&app, "GET", "/api/v1/summary", None).await;
    assert_eq!(now["trends"], json!({"running": -1, "vms": 2, "lxc": 0}));

    state.db.close().await;
    db.drop_db().await;
}
