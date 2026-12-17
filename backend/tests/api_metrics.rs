//! Charts end to end: wiremock stands in for Prometheus and for Proxmox (RRD fallback).

use std::collections::HashMap;

use axum::{
    Router,
    body::{Body, to_bytes},
    http::Request,
};
use calm_backend::{
    app::{build_state, poll_once},
    config::Config,
    routes, store,
};
use secrecy::SecretString;
use serde_json::{Value, json};
use tower::ServiceExt;
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{method, path, path_regex},
};

const DEAD_DB: &str = "postgres://calm:pw@127.0.0.1:1/calm";

fn fixture(name: &str) -> Value {
    let p = format!(
        "{}/tests/fixtures/proxmox/{name}.json",
        env!("CARGO_MANIFEST_DIR")
    );
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

fn now() -> i64 {
    chrono::Utc::now().timestamp()
}

/// Proxmox with the stage-4 fixtures plus RRD rows stamped "just now".
async fn proxmox(with_rrd: bool) -> MockServer {
    let s = MockServer::start().await;
    let ok = |b: Value| ResponseTemplate::new(200).set_body_json(b);
    for (p, f) in [
        ("/version", "version"),
        ("/cluster/resources", "cluster_resources"),
        ("/cluster/status", "cluster_status"),
    ] {
        Mock::given(path(format!("/api2/json{p}")))
            .respond_with(ok(fixture(f)))
            .mount(&s)
            .await;
    }
    Mock::given(path_regex(r"^/api2/json/nodes/pve-0[12]/status$"))
        .respond_with(ok(fixture("node_status")))
        .mount(&s)
        .await;
    Mock::given(path_regex(r"^/api2/json/nodes/pve-0[12]/network$"))
        .respond_with(ok(fixture("node_network")))
        .mount(&s)
        .await;
    if with_rrd {
        let t = now() - now() % 60;
        let node_rows: Vec<Value> = (0..3)
            .map(|i| json!({"time": t - 60 * i, "cpu": 0.5, "maxcpu": 8, "memused": 2, "memtotal": 8, "rootused": 1, "roottotal": 4, "netin": 100, "netout": 50}))
            .collect();
        Mock::given(path_regex(r"^/api2/json/nodes/pve-0[12]/rrddata$"))
            .respond_with(ok(json!({"data": node_rows})))
            .mount(&s)
            .await;
        let guest_rows: Vec<Value> =
            (0..2).map(|i| json!({"time": t - 60 * i, "cpu": 0.2, "mem": 1, "maxmem": 4, "netin": 7, "netout": 3, "diskread": 1, "diskwrite": 2})).collect();
        Mock::given(path("/api2/json/nodes/pve-02/qemu/105/rrddata"))
            .respond_with(ok(json!({"data": guest_rows})))
            .mount(&s)
            .await;
    }
    s
}

/// Prometheus answering every range query with one series of three points.
async fn prometheus(value: &str, empty: bool) -> MockServer {
    let s = MockServer::start().await;
    let t = now() - now() % 60;
    let result = if empty {
        json!([])
    } else {
        json!([{"metric": {}, "values": [[t - 120, value], [t - 60, value], [t, "NaN"]]}])
    };
    Mock::given(method("GET"))
        .and(path("/api/v1/query_range"))
        .respond_with(ResponseTemplate::new(200).set_body_json(
            json!({"status": "success", "data": {"resultType": "matrix", "result": result}}),
        ))
        .mount(&s)
        .await;
    let rx = json!([
        {"metric": {"instance": "10.10.0.11:9100", "device": "vmbr0"}, "value": [t, "1234.5"]},
        {"metric": {"instance": "pve-02:9100", "device": "eno1"}, "value": [t, "99"]},
        {"metric": {"instance": "stranger:9100", "device": "eth0"}, "value": [t, "1"]}
    ]);
    Mock::given(method("GET"))
        .and(path("/api/v1/query"))
        .respond_with(ResponseTemplate::new(200).set_body_json(
            json!({"status": "success", "data": {"resultType": "vector", "result": rx}}),
        ))
        .mount(&s)
        .await;
    s
}

async fn app(pve: &MockServer, prom: Option<&str>, rrd: bool) -> Router {
    let mut env: HashMap<&str, String> = HashMap::from([
        ("DATABASE_URL", DEAD_DB.to_owned()),
        ("APP_ENV", "development".to_owned()),
        ("DEV_AUTH_USER", "wira@pve".to_owned()),
        ("PROXMOX_API_URL", format!("{}/api2/json", pve.uri())),
        ("PROXMOX_TOKEN_ID", "calm@pve!dashboard".to_owned()),
        (
            "PROXMOX_TOKEN_SECRET",
            "00000000-1111-2222-3333-444444444444".to_owned(),
        ),
        ("UPSTREAM_TIMEOUT_SECS", "1".to_owned()),
        ("METRICS_RRD_FALLBACK", rrd.to_string()),
    ]);
    if let Some(p) = prom {
        env.insert("PROMETHEUS_URL", p.to_owned());
    }
    let config = Config::from_lookup(|k| env.get(k).cloned()).unwrap();
    let (db, _) = store::connect_lazy(&SecretString::from(DEAD_DB.to_owned())).unwrap();
    let state = build_state(config, db);
    poll_once(&state).await;
    routes::router(state)
}

async fn get(app: &Router, uri: &str) -> (u16, Value) {
    let res = app
        .clone()
        .oneshot(Request::get(uri).body(Body::empty()).unwrap())
        .await
        .unwrap();
    let status = res.status().as_u16();
    let bytes = to_bytes(res.into_body(), 4 << 20).await.unwrap();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

#[tokio::test]
async fn prometheus_series_are_merged_per_timestamp() {
    let (pve, prom) = (proxmox(false).await, prometheus("0.42", false).await);
    let app = app(&pve, Some(&prom.uri()), false).await;

    let (s, pts) = get(&app, "/api/v1/instances/qemu/105/metrics?range=1h").await;
    assert_eq!(s, 200, "{pts}");
    let pts = pts.as_array().unwrap();
    assert_eq!(pts.len(), 2, "NaN sample dropped");
    for key in [
        "cpu",
        "memory",
        "netIn",
        "netOut",
        "disk",
        "diskRead",
        "diskWrite",
    ] {
        assert_eq!(pts[0][key], 0.42, "{key}");
    }
    assert!(pts[0]["t"].as_i64() < pts[1]["t"].as_i64());

    let reqs = prom.received_requests().await.unwrap();
    let queries: Vec<String> = reqs
        .iter()
        .filter_map(|r| {
            r.url
                .query_pairs()
                .find(|(k, _)| k == "query")
                .map(|(_, v)| v.into_owned())
        })
        .collect();
    assert!(
        queries.contains(&r#"max by (id) (pve_cpu_usage_ratio{id="qemu/105"})"#.to_owned()),
        "{queries:?}"
    );
    let step = reqs[0]
        .url
        .query_pairs()
        .find(|(k, _)| k == "step")
        .unwrap()
        .1
        .into_owned();
    assert_eq!(step, "60s");

    // Cached: the same chart again does not hit Prometheus.
    let before = prom.received_requests().await.unwrap().len();
    get(&app, "/api/v1/instances/qemu/105/metrics?range=1h").await;
    assert_eq!(prom.received_requests().await.unwrap().len(), before);

    let (_, c) = get(&app, "/api/v1/connection").await;
    assert_eq!(c["status"], "healthy");
}

#[tokio::test]
async fn prometheus_down_falls_back_to_rrd_and_says_so() {
    let pve = proxmox(true).await;
    let app = app(&pve, Some("http://127.0.0.1:1"), true).await;

    let (s, pts) = get(&app, "/api/v1/nodes/pve-01/metrics?range=1h").await;
    assert_eq!(s, 200, "{pts}");
    assert_eq!(pts.as_array().unwrap().len(), 3);
    assert_eq!(
        (
            pts[0]["cpu"].as_f64(),
            pts[0]["memory"].as_f64(),
            pts[0]["disk"].as_f64()
        ),
        (Some(0.5), Some(0.25), Some(0.25))
    );

    let (_, c) = get(&app, "/api/v1/connection").await;
    assert_eq!(c["status"], "error", "{c}");
    let msg = c["message"].as_str().unwrap();
    assert!(
        msg.contains("Prometheus at http://127.0.0.1:1 is unreachable") && msg.contains("RRD"),
        "{msg}"
    );

    // Live status is unaffected.
    let (s, _) = get(&app, "/api/v1/instances").await;
    assert_eq!(s, 200);
}

#[tokio::test]
async fn rrd_alone_covers_cluster_guest_and_total_traffic() {
    let pve = proxmox(true).await;
    let app = app(&pve, None, true).await;

    let (_, pts) = get(&app, "/api/v1/metrics/cluster?range=1h").await;
    let p = &pts[0];
    assert_eq!(
        (p["cpu"].as_f64(), p["netIn"].as_f64()),
        (Some(0.5), Some(200.0)),
        "two nodes summed: {p}"
    );

    let (_, pts) = get(&app, "/api/v1/instances/qemu/105/metrics?range=1h").await;
    assert_eq!(pts.as_array().unwrap().len(), 2);
    assert!(
        pts[0].get("disk").is_none(),
        "QEMU disk unknown without agent"
    );
    assert_eq!(pts[0]["diskWrite"], 2.0);

    let (_, pts) = get(&app, "/api/v1/network/metrics?range=1h").await;
    assert!(pts[0].get("cpu").is_none() && pts[0]["netOut"] == 100.0);

    let (s, b) = get(
        &app,
        "/api/v1/network/metrics?range=1h&interface=pve-01:vmbr0",
    )
    .await;
    assert_eq!((s, b["code"].as_str()), (503, Some("metrics_unavailable")));
    assert!(
        b["message"]
            .as_str()
            .unwrap()
            .contains("Per-interface history")
    );

    let (_, c) = get(&app, "/api/v1/connection").await;
    assert_eq!(
        c["status"], "healthy",
        "no Prometheus configured is not an error"
    );
}

#[tokio::test]
async fn empty_prometheus_falls_back_to_rrd() {
    let (pve, prom) = (proxmox(true).await, prometheus("1", true).await);
    let app = app(&pve, Some(&prom.uri()), true).await;
    let (_, pts) = get(&app, "/api/v1/nodes/pve-02/metrics?range=1h").await;
    assert_eq!(pts.as_array().unwrap().len(), 3, "RRD filled the gap");
    let (_, c) = get(&app, "/api/v1/connection").await;
    assert_eq!(c["status"], "healthy");
}

#[tokio::test]
async fn when_everything_fails_the_cause_is_named() {
    let pve = proxmox(false).await;
    let app = app(&pve, Some("http://127.0.0.1:1"), true).await;
    let (s, b) = get(&app, "/api/v1/metrics/cluster?range=6h").await;
    assert_eq!((s, b["code"].as_str()), (503, Some("metrics_unavailable")));
    let msg = b["message"].as_str().unwrap();
    assert!(
        msg.contains("Prometheus") && msg.contains("RRD fallback failed"),
        "{msg}"
    );

    let app = self::app(&pve, None, false).await;
    let (s, b) = get(&app, "/api/v1/metrics/cluster?range=1h").await;
    assert_eq!(s, 503);
    assert!(
        b["message"].as_str().unwrap().contains("PROMETHEUS_URL"),
        "{b}"
    );
}

#[tokio::test]
async fn live_interface_rates_come_from_node_exporter() {
    let (pve, prom) = (proxmox(false).await, prometheus("1", false).await);
    let app = app(&pve, Some(&prom.uri()), false).await;
    let (_, ifs) = get(&app, "/api/v1/network/interfaces").await;
    let by = |id: &str| {
        ifs.as_array()
            .unwrap()
            .iter()
            .find(|i| i["id"] == id)
            .unwrap()
            .clone()
    };
    assert_eq!(by("pve-01:vmbr0")["rxRate"], 1234.5, "matched by IP");
    assert_eq!(by("pve-02:eno1")["rxRate"], 99.0, "matched by name");
    assert_eq!(by("pve-02:vmbr0")["rxRate"], 0.0);
    assert_eq!(by("pve-01:eno3")["rxRate"], 0.0, "link down stays 0");
}
