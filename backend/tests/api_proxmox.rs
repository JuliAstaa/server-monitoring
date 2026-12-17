//! The live Proxmox source end to end: a wiremock "Proxmox" serves the redacted fixtures in
//! `tests/fixtures/proxmox/`, and the real router answers the contract from them.

use std::{collections::HashMap, time::Duration};

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode},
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
    matchers::{header, method, path},
};

const DEAD_DB: &str = "postgres://calm:pw@127.0.0.1:1/calm";
const TOKEN_ID: &str = "calm@pve!dashboard";
const SECRET: &str = "00000000-1111-2222-3333-444444444444";

fn fixture(name: &str) -> Value {
    let p = format!(
        "{}/tests/fixtures/proxmox/{name}.json",
        env!("CARGO_MANIFEST_DIR")
    );
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

async fn serve(server: &MockServer, p: &str, body: Value) {
    Mock::given(method("GET"))
        .and(path(format!("/api2/json{p}")))
        .and(header(
            "authorization",
            format!("PVEAPIToken={TOKEN_ID}={SECRET}").as_str(),
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(body))
        .mount(server)
        .await;
}

/// A cluster that answers like the fixtures. Unmatched paths get wiremock's 404, which the
/// source must shrug off (agent not running, guest without interfaces endpoint…).
async fn fake_proxmox() -> MockServer {
    let s = MockServer::start().await;
    serve(&s, "/version", fixture("version")).await;
    serve(&s, "/cluster/resources", fixture("cluster_resources")).await;
    serve(&s, "/cluster/status", fixture("cluster_status")).await;
    for node in ["pve-01", "pve-02"] {
        serve(&s, &format!("/nodes/{node}/status"), fixture("node_status")).await;
        serve(
            &s,
            &format!("/nodes/{node}/network"),
            fixture("node_network"),
        )
        .await;
    }
    serve(&s, "/nodes/pve-02/qemu/105/config", fixture("qemu_config")).await;
    serve(
        &s,
        "/nodes/pve-02/qemu/105/status/current",
        fixture("qemu_status_paused"),
    )
    .await;
    serve(&s, "/nodes/pve-02/lxc/206/config", fixture("lxc_config")).await;
    serve(
        &s,
        "/nodes/pve-01/lxc/200/interfaces",
        fixture("lxc_interfaces"),
    )
    .await;
    serve(
        &s,
        "/nodes/pve-01/qemu/110/config",
        json!({"data": {"ostype": "l26", "agent": "1", "cores": 4, "memory": 8192}}),
    )
    .await;
    serve(
        &s,
        "/nodes/pve-01/qemu/110/agent/get-osinfo",
        fixture("agent_osinfo"),
    )
    .await;
    serve(
        &s,
        "/nodes/pve-01/qemu/110/agent/network-get-interfaces",
        fixture("agent_network"),
    )
    .await;
    s
}

async fn app_for(api_url: &str, extra: &[(&str, &str)]) -> Router {
    let mut env: HashMap<&str, String> = HashMap::from([
        ("DATABASE_URL", DEAD_DB.to_owned()),
        ("APP_ENV", "development".to_owned()),
        ("DEV_AUTH_USER", "wira@pve".to_owned()),
        ("PROXMOX_API_URL", api_url.to_owned()),
        ("PROXMOX_TOKEN_ID", TOKEN_ID.to_owned()),
        ("PROXMOX_TOKEN_SECRET", SECRET.to_owned()),
        ("UPSTREAM_TIMEOUT_SECS", "1".to_owned()),
    ]);
    for (k, v) in extra {
        env.insert(k, v.to_string());
    }
    let config = Config::from_lookup(|k| env.get(k).filter(|v| !v.is_empty()).cloned()).unwrap();
    let (db, _) = store::connect_lazy(&SecretString::from(DEAD_DB.to_owned())).unwrap();
    let state = build_state(config, db);
    poll_once(&state).await;
    routes::router(state)
}

async fn get(app: &Router, uri: &str) -> (StatusCode, Value) {
    let res = app
        .clone()
        .oneshot(Request::get(uri).body(Body::empty()).unwrap())
        .await
        .unwrap();
    let status = res.status();
    let bytes = to_bytes(res.into_body(), 4 << 20).await.unwrap();
    let text = String::from_utf8_lossy(&bytes);
    assert!(!text.contains(SECRET), "secret leaked from {uri}: {text}");
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

async fn post(app: &Router, uri: &str) -> (StatusCode, Value) {
    let req = Request::post(uri)
        .header("x-requested-with", "calm")
        .header("content-type", "application/json")
        .body(Body::from("{}"))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    let status = res.status();
    let bytes = to_bytes(res.into_body(), 1 << 20).await.unwrap();
    assert!(!String::from_utf8_lossy(&bytes).contains(SECRET));
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

fn find<'a>(list: &'a Value, key: &str, val: Value) -> &'a Value {
    list.as_array()
        .unwrap()
        .iter()
        .find(|x| x[key] == val)
        .unwrap_or_else(|| panic!("{key}={val} not in {list}"))
}

#[tokio::test]
async fn the_contract_from_a_live_cluster() {
    let px = fake_proxmox().await;
    let app = app_for(&format!("{}/api2/json", px.uri()), &[]).await;

    let (s, c) = get(&app, "/api/v1/connection").await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(
        (c["status"].as_str(), c["clusterName"].as_str()),
        (Some("healthy"), Some("calm-lab"))
    );
    assert_eq!(c["endpoint"], format!("{}/api2/json", px.uri()));

    let (_, nodes) = get(&app, "/api/v1/nodes").await;
    assert_eq!(nodes.as_array().unwrap().len(), 3);
    let n1 = find(&nodes, "name", json!("pve-01"));
    assert_eq!(n1["ip"], "10.10.0.11");
    assert_eq!(n1["cpuModel"], "AMD EPYC 7313P 16-Core Processor");
    assert_eq!(n1["loadAvg"], json!([4.12, 3.87, 3.6]));
    assert_eq!(n1["pveVersion"], "8.3.2");
    assert_eq!(
        (n1["totalVms"].as_u64(), n1["runningVms"].as_u64()),
        (Some(4), Some(3))
    );
    let n4 = find(&nodes, "name", json!("pve-04"));
    assert_eq!(
        (n4["status"].as_str(), n4["ip"].as_str()),
        (Some("offline"), Some("10.10.0.14"))
    );

    let (_, inst) = get(&app, "/api/v1/instances").await;
    assert_eq!(inst.as_array().unwrap().len(), 10);
    let pg = find(&inst, "vmid", json!(105));
    assert_eq!(pg["status"], "paused");
    assert_eq!(pg["os"], "Linux");
    assert_eq!(pg["ip"], "10.10.0.55", "cloud-init ipconfig0");
    assert_eq!(pg["tags"], json!(["critical", "database"]));
    assert_eq!(find(&inst, "vmid", json!(112))["status"], "unknown");
    let dev = find(&inst, "vmid", json!(110));
    assert_eq!(
        (dev["os"].as_str(), dev["ip"].as_str()),
        (Some("Ubuntu 24.04.1 LTS"), Some("10.10.0.55")),
        "guest agent"
    );
    let minio = find(&inst, "vmid", json!(206));
    assert_eq!(
        (minio["os"].as_str(), minio["ip"].as_str()),
        (Some("Debian"), Some("10.10.0.56"))
    );
    assert_eq!(
        find(&inst, "vmid", json!(200))["ip"],
        "10.10.0.150",
        "LXC interfaces endpoint"
    );
    assert!(
        find(&inst, "vmid", json!(109)).get("ip").is_none(),
        "unknown address is omitted"
    );
    assert_eq!(pg["netIn"], 0.0, "first sample has no rate yet");

    let (_, f) = get(&app, "/api/v1/instances?type=lxc&status=running").await;
    assert_eq!(f.as_array().unwrap().len(), 2);

    let (s, d) = get(&app, "/api/v1/instances/qemu/105").await;
    assert_eq!(s, StatusCode::OK, "{d}");
    assert_eq!(d["config"]["memoryMb"], 16384);
    assert_eq!(d["disks"].as_array().unwrap().len(), 2);
    assert_eq!(d["createdAt"], "2024-05-29T16:26:40.000Z");
    assert_eq!(d["description"], "Primary database.\nBackups nightly.");
    let (_, d) = get(&app, "/api/v1/instances/lxc/206").await;
    assert!(d.get("createdAt").is_none(), "LXC: omitted, not invented");
    assert_eq!(d["config"]["features"], json!(["keyctl", "nesting"]));
    // In the snapshot but its config is gone (just migrated): not a "does not exist".
    let (s, d) = get(&app, "/api/v1/instances/qemu/109").await;
    assert_eq!(
        (s.as_u16(), d["code"].as_str()),
        (500, Some("unknown")),
        "{d}"
    );
    assert!(d["message"].as_str().unwrap().contains("migrated"), "{d}");
    let (s, d) = get(&app, "/api/v1/instances/qemu/112").await;
    assert_eq!(
        (s.as_u16(), d["code"].as_str()),
        (502, Some("connection_failed")),
        "{d}"
    );
    let (s, d) = get(&app, "/api/v1/instances/qemu/999").await;
    assert_eq!(
        (s, d["code"].as_str()),
        (StatusCode::NOT_FOUND, Some("not_found"))
    );

    let (_, st) = get(&app, "/api/v1/storage").await;
    let ids: Vec<(&str, &str)> = st
        .as_array()
        .unwrap()
        .iter()
        .map(|p| (p["id"].as_str().unwrap(), p["node"].as_str().unwrap()))
        .collect();
    assert_eq!(ids.iter().filter(|(id, _)| *id == "ceph-rbd").count(), 1);
    assert!(ids.contains(&("ceph-rbd", "*")));
    assert!(
        !ids.iter().any(|(id, _)| *id == "smb-iso"),
        "unsupported type left out"
    );

    let (_, ifs) = get(&app, "/api/v1/network/interfaces").await;
    assert_eq!(ifs.as_array().unwrap().len(), 14, "7 per online node");
    assert_eq!(
        find(&ifs, "id", json!("pve-02:vmbr0"))["cidr"],
        "10.10.0.11/24"
    );

    let (_, sum) = get(&app, "/api/v1/summary").await;
    assert_eq!(sum["clusterName"], "calm-lab");
    assert_eq!(sum["nodes"], json!({"total": 3, "online": 2}));
    assert_eq!(
        sum["health"]["level"], "critical",
        "pve-04 offline, local-zfs 95%"
    );

    let (s, t) = post(&app, "/api/v1/settings/connection/test").await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(t["ok"], true);
    assert_eq!(
        t["message"],
        "Connected to Proxmox VE 8.3.2 (calm-lab, 2 of 3 nodes online)."
    );

    let (s, m) = get(&app, "/api/v1/metrics/cluster?range=1h").await;
    assert_eq!(
        (s.as_u16(), m["code"].as_str()),
        (503, Some("metrics_unavailable"))
    );

    // Read-only: nothing but GETs ever reached Proxmox, all with the token header.
    let reqs = px.received_requests().await.unwrap();
    assert!(reqs.len() > 10);
    for r in &reqs {
        assert_eq!(r.method.as_str(), "GET", "{}", r.url);
        assert_eq!(
            r.headers["authorization"],
            format!("PVEAPIToken={TOKEN_ID}={SECRET}").as_str()
        );
    }
}

#[tokio::test]
async fn rates_come_from_counter_deltas() {
    let px = MockServer::start().await;
    let resources = |netin: u64| {
        json!({"data": [
            {"id": "node/pve-01", "type": "node", "node": "pve-01", "status": "online", "maxcpu": 4},
            {"id": "lxc/200", "type": "lxc", "vmid": 200, "name": "nginx-proxy", "node": "pve-01", "status": "running", "netin": netin, "netout": 0, "maxcpu": 1}
        ]})
    };
    Mock::given(path("/api2/json/cluster/resources"))
        .respond_with(ResponseTemplate::new(200).set_body_json(resources(1_000)))
        .up_to_n_times(1)
        .mount(&px)
        .await;
    Mock::given(path("/api2/json/cluster/resources"))
        .respond_with(ResponseTemplate::new(200).set_body_json(resources(10_001_000)))
        .mount(&px)
        .await;

    let mut env: HashMap<&str, String> = HashMap::from([
        ("DATABASE_URL", DEAD_DB.to_owned()),
        ("PROXMOX_API_URL", format!("{}/api2/json", px.uri())),
        ("PROXMOX_TOKEN_ID", TOKEN_ID.to_owned()),
        ("PROXMOX_TOKEN_SECRET", SECRET.to_owned()),
    ]);
    env.insert("APP_ENV", "development".into());
    env.insert("DEV_AUTH_USER", "wira@pve".into());
    let config = Config::from_lookup(|k| env.get(k).cloned()).unwrap();
    let (db, _) = store::connect_lazy(&SecretString::from(DEAD_DB.to_owned())).unwrap();
    let state = build_state(config, db);
    poll_once(&state).await;
    tokio::time::sleep(Duration::from_millis(500)).await;
    poll_once(&state).await;
    let data = state.snapshot.data().unwrap();
    let rate = data.instances[0].net_in;
    // 10 MB over ~0.5 s ≈ 20 MB/s (generous bounds for slow CI machines).
    assert!(rate > 2e6 && rate < 2.1e7, "rate {rate}");
    assert_eq!(
        data.cluster_name, "pve-01",
        "standalone node: named after itself"
    );
}

async fn failing(status: u16) -> (Router, MockServer) {
    let px = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(status))
        .mount(&px)
        .await;
    (app_for(&format!("{}/api2/json", px.uri()), &[]).await, px)
}

#[tokio::test]
async fn a_rejected_token_is_permission_denied() {
    let (app, _px) = failing(401).await;
    let (s, b) = get(&app, "/api/v1/nodes").await;
    assert_eq!(
        (s.as_u16(), b["code"].as_str()),
        (403, Some("permission_denied"))
    );
    assert!(
        b["message"]
            .as_str()
            .unwrap()
            .contains("rejected the API token")
    );
    let (_, c) = get(&app, "/api/v1/connection").await;
    assert_eq!(c["status"], "error");
    let (s, t) = post(&app, "/api/v1/settings/connection/test").await;
    assert_eq!((s, t["ok"].as_bool()), (StatusCode::OK, Some(false)));
}

#[tokio::test]
async fn a_token_without_privileges_says_which() {
    let (app, _px) = failing(403).await;
    let (_, b) = get(&app, "/api/v1/summary").await;
    assert_eq!(b["code"], "permission_denied");
    assert!(b["message"].as_str().unwrap().contains("VM.Audit"), "{b}");
}

#[tokio::test]
async fn a_slow_cluster_times_out() {
    let px = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"data": []}))
                .set_delay(Duration::from_secs(3)),
        )
        .mount(&px)
        .await;
    let app = app_for(&format!("{}/api2/json", px.uri()), &[]).await;
    let (s, b) = get(&app, "/api/v1/instances").await;
    assert_eq!(
        (s.as_u16(), b["code"].as_str()),
        (504, Some("timeout")),
        "{b}"
    );
}

#[tokio::test]
async fn an_unreachable_cluster_is_connection_failed() {
    let app = app_for("https://127.0.0.1:1/api2/json", &[]).await;
    let (s, b) = get(&app, "/api/v1/storage").await;
    assert_eq!(
        (s.as_u16(), b["code"].as_str()),
        (502, Some("connection_failed")),
        "{b}"
    );
    let (_, c) = get(&app, "/api/v1/connection").await;
    assert_eq!(c["status"], "disconnected");
    assert_eq!(c["endpoint"], "https://127.0.0.1:1/api2/json");
}

#[tokio::test]
async fn missing_settings_are_named() {
    let app = app_for(
        "https://10.10.0.11:8006/api2/json",
        &[("PROXMOX_TOKEN_SECRET", "")],
    )
    .await;
    let (s, b) = get(&app, "/api/v1/nodes").await;
    assert_eq!(s.as_u16(), 502);
    let msg = b["message"].as_str().unwrap();
    assert!(
        msg.contains("PROXMOX_TOKEN_SECRET") && !msg.contains("PROXMOX_TOKEN_ID"),
        "{msg}"
    );

    let app = app_for(
        "https://10.10.0.11:8006/api2/json",
        &[("PROXMOX_TOKEN_ID", "calm@pve")],
    )
    .await;
    let (_, b) = get(&app, "/api/v1/nodes").await;
    assert!(
        b["message"]
            .as_str()
            .unwrap()
            .contains("user@realm!tokenname"),
        "{b}"
    );
}
