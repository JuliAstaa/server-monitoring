//! Every GET route against the demo cluster (`PROXMOX_FAKE=true`), plus error mapping.
//! No database is needed: the pool is lazy and these routes do not touch it yet.

use std::collections::HashMap;

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode, header},
};
use calm_backend::{
    app::{build_state, poll_once},
    config::Config,
    routes, store,
};
use secrecy::SecretString;
use serde_json::{Value, json};
use tower::ServiceExt;

const DEAD_DB: &str = "postgres://calm:pw@127.0.0.1:1/calm";

async fn app_with(extra: &[(&str, &str)]) -> Router {
    let mut env: HashMap<&str, &str> = HashMap::from([
        ("DATABASE_URL", DEAD_DB),
        ("APP_ENV", "development"),
        ("PROXMOX_FAKE", "true"),
    ]);
    env.extend(extra.iter().copied());
    let config = Config::from_lookup(|k| env.get(k).map(|v| v.to_string())).unwrap();
    let (db, _) = store::connect_lazy(&SecretString::from(DEAD_DB.to_owned())).unwrap();
    let state = build_state(config, db);
    poll_once(&state).await;
    routes::router(state)
}

async fn demo() -> Router {
    app_with(&[]).await
}

async fn call(app: &Router, req: Request<Body>) -> (StatusCode, Value) {
    let res = app.clone().oneshot(req).await.unwrap();
    let status = res.status();
    let bytes = to_bytes(res.into_body(), 4 * 1024 * 1024).await.unwrap();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

async fn get(app: &Router, uri: &str) -> (StatusCode, Value) {
    call(app, Request::get(uri).body(Body::empty()).unwrap()).await
}

async fn send_json(app: &Router, method: &str, uri: &str, body: Value) -> (StatusCode, Value) {
    let req = Request::builder()
        .method(method)
        .header("x-requested-with", "calm")
        .uri(uri)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(body.to_string()))
        .unwrap();
    call(app, req).await
}

fn assert_error(status: StatusCode, body: &Value, want_status: u16, code: &str) {
    assert_eq!(status.as_u16(), want_status, "{body}");
    assert_eq!(body["code"], code, "{body}");
    assert!(
        body["message"].as_str().is_some_and(|m| !m.is_empty()),
        "{body}"
    );
    assert_eq!(
        body.as_object().unwrap().len(),
        2,
        "only code + message: {body}"
    );
}

#[tokio::test]
async fn every_get_route_answers_with_demo_data() {
    let app = demo().await;
    let (s, b) = get(&app, "/api/v1/connection").await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(b["status"], "healthy");
    assert_eq!(b["clusterName"], "calm-lab");

    let (_, b) = get(&app, "/api/v1/summary").await;
    assert_eq!(b["nodes"], json!({"total": 4, "online": 3}));
    assert_eq!(b["health"]["level"], "critical");

    let (_, b) = get(&app, "/api/v1/nodes").await;
    assert_eq!(b.as_array().unwrap().len(), 4);
    let (_, b) = get(&app, "/api/v1/nodes/pve-02").await;
    assert_eq!(b["cpuModel"], "Intel Xeon Silver 4310");

    let (_, b) = get(&app, "/api/v1/instances").await;
    assert_eq!(b.as_array().unwrap().len(), 28);
    let (_, b) = get(
        &app,
        "/api/v1/instances?type=lxc&node=pve-01&status=running",
    )
    .await;
    let names: Vec<&str> = b
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        [
            "nginx-proxy",
            "grafana",
            "minio",
            "wireguard",
            "home-assistant"
        ]
    );

    let (_, b) = get(&app, "/api/v1/instances/qemu/105").await;
    assert_eq!(b["name"], "postgres-primary");
    assert_eq!(b["networks"].as_array().unwrap().len(), 2);
    assert_eq!(b["config"]["bios"], "seabios");
    let (_, b) = get(&app, "/api/v1/instances/lxc/206").await;
    assert_eq!(b["disks"][1]["mountPoint"], "/data");

    let (_, b) = get(&app, "/api/v1/storage").await;
    assert_eq!(
        b.as_array()
            .unwrap()
            .iter()
            .filter(|p| p["node"] == "*")
            .count(),
        3
    );
    let (_, b) = get(&app, "/api/v1/network/interfaces").await;
    assert_eq!(b.as_array().unwrap().len(), 17);

    let (_, b) = get(&app, "/api/v1/activity").await;
    assert_eq!(b.as_array().unwrap().len(), 79);
    let (_, b) = get(&app, "/api/v1/users").await;
    assert_eq!(b.as_array().unwrap().len(), 5);

    let (_, b) = get(&app, "/api/v1/settings").await;
    assert_eq!(b["general"]["displayName"], "Calm Lab");
    assert!(b["connection"].get("tokenSecret").is_none());
}

#[tokio::test]
async fn metrics_follow_the_range_table() {
    let app = demo().await;
    for (range, points) in [("1h", 60), ("6h", 72), ("24h", 96), ("7d", 84)] {
        let (s, b) = get(&app, &format!("/api/v1/metrics/cluster?range={range}")).await;
        assert_eq!(s, StatusCode::OK);
        let pts = b.as_array().unwrap();
        assert_eq!(pts.len(), points, "{range}");
        assert!(
            pts.windows(2)
                .all(|w| w[0]["t"].as_i64() < w[1]["t"].as_i64()),
            "sorted by t"
        );
    }
    let (_, b) = get(&app, "/api/v1/nodes/pve-01/metrics?range=1h").await;
    assert_eq!(b.as_array().unwrap().len(), 60);
    let (_, b) = get(&app, "/api/v1/instances/qemu/100/metrics?range=6h").await;
    assert!(!b.as_array().unwrap().is_empty());
    let (_, b) = get(
        &app,
        "/api/v1/network/metrics?range=1h&interface=pve-01:vmbr0",
    )
    .await;
    assert_eq!(b.as_array().unwrap().len(), 60);
    assert!(b[0].get("cpu").is_none() && b[0]["netIn"].is_number());
}

#[tokio::test]
async fn empty_series_instead_of_errors_where_there_is_no_history() {
    let app = demo().await;
    for uri in [
        "/api/v1/nodes/pve-04/metrics?range=1h",       // offline node
        "/api/v1/instances/qemu/112/metrics?range=1h", // guest on offline node (unknown)
        "/api/v1/instances/qemu/113/metrics?range=1h", // template without metrics
        "/api/v1/network/metrics?range=1h&interface=pve-04:eno1", // link down
    ] {
        let (s, b) = get(&app, uri).await;
        assert_eq!(s, StatusCode::OK, "{uri}");
        assert_eq!(b, json!([]), "{uri}");
    }
}

#[tokio::test]
async fn unknown_things_are_404() {
    let app = demo().await;
    for uri in [
        "/api/v1/nodes/pve-99",
        "/api/v1/nodes/pve-99/metrics?range=1h",
        "/api/v1/instances/qemu/999",
        "/api/v1/instances/lxc/100",
        "/api/v1/instances/docker/100",
        "/api/v1/instances/qemu/abc",
        "/api/v1/instances/qemu/-1/metrics?range=1h",
        "/api/v1/network/metrics?range=1h&interface=pve-01:nope",
        "/api/v1/tasks/UPID:pve-01:0001",
    ] {
        let (s, b) = get(&app, uri).await;
        assert_error(s, &b, 404, "not_found");
    }
}

#[tokio::test]
async fn bad_query_values_are_400_invalid_request() {
    let app = demo().await;
    for uri in [
        "/api/v1/metrics/cluster",
        "/api/v1/metrics/cluster?range=2h",
        "/api/v1/instances?type=docker",
        "/api/v1/instances?status=sleeping",
        "/api/v1/activity?limit=501",
        "/api/v1/activity?limit=0",
        "/api/v1/activity?limit=ten",
        "/api/v1/activity?result=maybe",
        "/api/v1/activity?since=yesterday",
    ] {
        let (s, b) = get(&app, uri).await;
        assert_error(s, &b, 400, "invalid_request");
    }
    let (_, b) = get(&app, "/api/v1/metrics/cluster?range=2h").await;
    assert!(
        b["message"].as_str().unwrap().contains("range"),
        "names the field: {b}"
    );
}

#[tokio::test]
async fn activity_filters() {
    let app = demo().await;
    let (_, b) = get(&app, "/api/v1/activity?search=local-zfs").await;
    assert_eq!(b.as_array().unwrap().len(), 1);
    let (_, b) = get(&app, "/api/v1/activity?resourceType=node&result=failed").await;
    assert_eq!(b[0]["resourceId"], "pve-04");
    let (_, b) = get(&app, "/api/v1/activity?limit=3").await;
    let ts: Vec<&str> = b
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["timestamp"].as_str().unwrap())
        .collect();
    assert_eq!(ts.len(), 3);
    assert!(ts.windows(2).all(|w| w[0] >= w[1]), "newest first");
}

#[tokio::test]
async fn power_actions_are_blocked_in_read_only_mode() {
    let app = demo().await;
    let body = json!({"action": "reboot", "node": "pve-01"});
    let (s, b) = send_json(
        &app,
        "POST",
        "/api/v1/instances/qemu/100/actions",
        body.clone(),
    )
    .await;
    assert_error(s, &b, 403, "permission_denied");
    assert_eq!(b["message"], "This deployment is read-only.");

    let (s, b) = send_json(
        &app,
        "POST",
        "/api/v1/instances/qemu/100/actions",
        json!({"action": "destroy", "node": "pve-01"}),
    )
    .await;
    assert_error(s, &b, 400, "invalid_request");
    let (s, b) = send_json(
        &app,
        "POST",
        "/api/v1/instances/qemu/100/actions",
        json!({"action": "stop", "node": "pve-01", "force": true}),
    )
    .await;
    assert_error(s, &b, 400, "invalid_request");
    let (s, b) = send_json(&app, "POST", "/api/v1/instances/vm/100/actions", body).await;
    assert_error(s, &b, 404, "not_found");
}

#[tokio::test]
async fn settings_body_errors_never_echo_the_secret() {
    let app = demo().await;
    let (s, b) = send_json(
        &app,
        "PATCH",
        "/api/v1/settings",
        json!({"connection": {"tokenSecret": "s3cr3t-value", "bogus": 1}}),
    )
    .await;
    assert_error(s, &b, 400, "invalid_request");
    assert!(!b.to_string().contains("s3cr3t"), "{b}");

    let req = Request::builder()
        .method("PATCH")
        .header("x-requested-with", "calm")
        .uri("/api/v1/settings")
        .body(Body::from("{}"))
        .unwrap();
    let (s, b) = call(&app, req).await;
    assert_error(s, &b, 400, "invalid_request");
}

#[tokio::test]
async fn connection_test_reports_the_demo_cluster() {
    let app = demo().await;
    let (s, b) = send_json(&app, "POST", "/api/v1/settings/connection/test", json!({})).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(b["ok"], true);
    assert_eq!(b["version"], "8.3.2");
}

#[tokio::test]
async fn without_a_source_list_routes_explain_what_to_set() {
    let app = app_with(&[("PROXMOX_FAKE", "false"), ("DEV_AUTH_USER", "wira@pve")]).await;
    let (s, b) = get(&app, "/api/v1/nodes").await;
    assert_error(s, &b, 502, "connection_failed");
    assert!(b["message"].as_str().unwrap().contains("PROXMOX_FAKE"));
    let (s, b) = get(&app, "/api/v1/connection").await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(b["status"], "disconnected");
    let (s, b) = get(&app, "/api/v1/metrics/cluster?range=1h").await;
    assert_error(s, &b, 503, "metrics_unavailable");
}
