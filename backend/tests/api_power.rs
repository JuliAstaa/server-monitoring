//! Power actions end to end: a wiremock "Proxmox" (fixtures + scripted task states), a real
//! PostgreSQL for the `tasks` table, and the real router.

mod common;

use std::{
    collections::HashMap,
    sync::atomic::{AtomicUsize, Ordering},
    time::Duration,
};

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode},
};
use calm_backend::{
    app::{build_state, poll_once, spawn_background},
    config::Config,
    routes,
    state::AppState,
    store,
};
use secrecy::SecretString;
use serde_json::{Value, json};
use tower::ServiceExt;
use wiremock::{
    Mock, MockServer, Respond, ResponseTemplate,
    matchers::{body_string_contains, method, path, path_regex},
};

const TOKEN_ID: &str = "calm@pve!dashboard";
const SECRET: &str = "00000000-1111-2222-3333-444444444444";

fn upid(node: &str, kind: &str, vmid: u32) -> String {
    format!("UPID:{node}:000A1B2C:0123ABCD:675C1A2B:{kind}:{vmid}:{TOKEN_ID}:")
}

fn fixture(name: &str) -> Value {
    let p = format!(
        "{}/tests/fixtures/proxmox/{name}.json",
        env!("CARGO_MANIFEST_DIR")
    );
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

async fn serve_get(s: &MockServer, p: &str, body: Value) {
    Mock::given(method("GET"))
        .and(path(format!("/api2/json{p}")))
        .respond_with(ResponseTemplate::new(200).set_body_json(body))
        .mount(s)
        .await;
}

async fn fake_proxmox() -> MockServer {
    let s = MockServer::start().await;
    serve_get(&s, "/version", fixture("version")).await;
    serve_get(&s, "/cluster/resources", fixture("cluster_resources")).await;
    serve_get(&s, "/cluster/status", fixture("cluster_status")).await;
    for node in ["pve-01", "pve-02"] {
        serve_get(&s, &format!("/nodes/{node}/status"), fixture("node_status")).await;
        serve_get(
            &s,
            &format!("/nodes/{node}/network"),
            fixture("node_network"),
        )
        .await;
    }
    s
}

/// Proxmox accepts the action and returns `upid`.
async fn accept(s: &MockServer, node: &str, kind: &str, vmid: u32, action: &str, upid: &str) {
    Mock::given(method("POST"))
        .and(path(format!(
            "/api2/json/nodes/{node}/{kind}/{vmid}/status/{action}"
        )))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"data": upid})))
        .mount(s)
        .await;
}

/// `running` for the first `running_for` polls, then `stopped` with `exit`.
struct Script {
    polls: AtomicUsize,
    running_for: usize,
    exit: &'static str,
}

impl Respond for Script {
    fn respond(&self, _: &wiremock::Request) -> ResponseTemplate {
        let i = self.polls.fetch_add(1, Ordering::SeqCst);
        let data = if i < self.running_for {
            json!({"status": "running", "upid": "x"})
        } else {
            json!({"status": "stopped", "exitstatus": self.exit})
        };
        ResponseTemplate::new(200).set_body_json(json!({"data": data}))
    }
}

async fn script(s: &MockServer, vmid: u32, running_for: usize, exit: &'static str) {
    Mock::given(method("GET"))
        .and(path_regex(format!(
            r"^/api2/json/nodes/pve-0\d/tasks/UPID%3A.*%3A{vmid}%3A.*/status$"
        )))
        .respond_with(Script {
            polls: AtomicUsize::new(0),
            running_for,
            exit,
        })
        .mount(s)
        .await;
}

fn state_for(db: &common::TestDb, pve: &MockServer, extra: &[(&str, &str)]) -> AppState {
    let mut env: HashMap<&str, String> = HashMap::from([
        ("DATABASE_URL", db.url.clone()),
        ("APP_ENV", "development".to_owned()),
        ("DEV_AUTH_USER", "wira@pve".to_owned()),
        ("READ_ONLY", "false".to_owned()),
        ("TASK_POLL_INTERVAL_MS", "50".to_owned()),
        ("PROXMOX_API_URL", format!("{}/api2/json", pve.uri())),
        ("PROXMOX_TOKEN_ID", TOKEN_ID.to_owned()),
        ("PROXMOX_TOKEN_SECRET", SECRET.to_owned()),
        ("POLL_INTERVAL_SECS", "60".to_owned()),
    ]);
    for (k, v) in extra {
        env.insert(k, v.to_string());
    }
    let config = Config::from_lookup(|k| env.get(k).cloned()).unwrap();
    let (pool, _) = store::connect_lazy(&SecretString::from(db.url.clone())).unwrap();
    build_state(config, pool)
}

async fn call(app: &Router, method: &str, uri: &str, body: Option<Value>) -> (StatusCode, Value) {
    let req = Request::builder()
        .method(method)
        .uri(uri)
        .header("content-type", "application/json")
        .header("x-requested-with", "calm")
        .body(body.map_or_else(Body::empty, |b| Body::from(b.to_string())))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    let status = res.status();
    let bytes = to_bytes(res.into_body(), 1 << 20).await.unwrap();
    let text = String::from_utf8_lossy(&bytes);
    assert!(!text.contains(SECRET), "secret leaked: {text}");
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

fn task_uri(id: &str) -> String {
    format!(
        "/api/v1/tasks/{}",
        id.replace(':', "%3A")
            .replace('@', "%40")
            .replace('!', "%21")
    )
}

/// Polls `GET /tasks/{id}` until terminal; checks it never reports success early.
async fn wait_terminal(app: &Router, id: &str) -> Value {
    for _ in 0..200 {
        let (s, t) = call(app, "GET", &task_uri(id), None).await;
        assert_eq!(s, StatusCode::OK, "{t}");
        if t["status"] == "success" || t["status"] == "failed" {
            return t;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("task {id} never finished");
}

async fn only_power_endpoints_were_posted(pve: &MockServer) {
    for r in pve.received_requests().await.unwrap() {
        if r.method.as_str() != "GET" {
            let p = r.url.path();
            assert!(
                regex_lite_match(p),
                "unexpected {} {p}: only the four power actions may mutate Proxmox",
                r.method
            );
        }
    }
}

fn regex_lite_match(p: &str) -> bool {
    let parts: Vec<&str> = p.trim_start_matches("/api2/json/").split('/').collect();
    matches!(parts.as_slice(), ["nodes", _, "qemu" | "lxc", vmid, "status", "start" | "shutdown" | "reboot" | "stop"] if vmid.parse::<u32>().is_ok())
}

#[tokio::test]
async fn success_and_failure_are_what_proxmox_says() {
    let db = test_db!();
    let pve = fake_proxmox().await;
    let ok_upid = upid("pve-01", "qmreboot", 110);
    accept(&pve, "pve-01", "qemu", 110, "reboot", &ok_upid).await;
    script(&pve, 110, 4, "OK").await;
    // Graceful shutdown carries Proxmox's own timeout.
    let bad_upid = upid("pve-01", "qmshutdown", 100);
    Mock::given(method("POST"))
        .and(path("/api2/json/nodes/pve-01/qemu/100/status/shutdown"))
        .and(body_string_contains("timeout=180"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"data": bad_upid})))
        .mount(&pve)
        .await;
    script(
        &pve,
        100,
        1,
        "VM 100 qmp command 'guest-shutdown' failed - got timeout",
    )
    .await;
    Mock::given(method("GET"))
        .and(path_regex(
            r"^/api2/json/nodes/pve-01/tasks/UPID%3A.*%3A100%3A.*/log$",
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"data": [
            {"n": 1, "t": "trying to acquire lock..."},
            {"n": 2, "t": " OK"},
            {"n": 3, "t": "VM 100 qmp command 'guest-shutdown' failed - got timeout"},
            {"n": 4, "t": "TASK ERROR: VM 100 qmp command 'guest-shutdown' failed - got timeout"}
        ]})))
        .mount(&pve)
        .await;

    let s = state_for(&db, &pve, &[]);
    poll_once(&s).await;
    let app = routes::router(s.clone());

    let (status, task) = call(
        &app,
        "POST",
        "/api/v1/instances/qemu/110/actions",
        Some(json!({"action": "reboot", "node": "pve-01"})),
    )
    .await;
    assert_eq!(status, StatusCode::ACCEPTED, "{task}");
    assert_eq!(task["status"], "pending");
    assert_eq!(task["id"], ok_upid);
    assert_eq!(
        task["target"],
        json!({"type": "qemu", "vmid": 110, "node": "pve-01", "name": "ubuntu-dev"})
    );

    // One task per guest at a time.
    let (status, err) = call(
        &app,
        "POST",
        "/api/v1/instances/qemu/110/actions",
        Some(json!({"action": "stop", "node": "pve-01"})),
    )
    .await;
    assert_eq!(
        (status, err["code"].as_str()),
        (StatusCode::CONFLICT, Some("operation_failed"))
    );
    assert!(
        err["message"]
            .as_str()
            .unwrap()
            .contains("already has a task")
    );

    let done = wait_terminal(&app, &ok_upid).await;
    assert_eq!(done["status"], "success");
    assert!(done["finishedAt"].is_string() && done.get("error").is_none());

    let (status, _) = call(
        &app,
        "POST",
        "/api/v1/instances/qemu/100/actions",
        Some(json!({"action": "shutdown", "node": "pve-01"})),
    )
    .await;
    assert_eq!(status, StatusCode::ACCEPTED);
    let failed = wait_terminal(&app, &bad_upid).await;
    assert_eq!(failed["status"], "failed");
    let error = failed["error"].as_str().unwrap();
    assert!(
        error.starts_with("VM 100 qmp command 'guest-shutdown' failed"),
        "{error}"
    );
    assert!(
        error.contains("trying to acquire lock"),
        "log tail included: {error}"
    );

    let (_, log) = call(&app, "GET", "/api/v1/activity?resourceId=110", None).await;
    let rows: Vec<(String, String, String)> = log
        .as_array()
        .unwrap()
        .iter()
        .map(|e| {
            (
                e["result"].as_str().unwrap().into(),
                e["user"].as_str().unwrap().into(),
                e["message"].as_str().unwrap().into(),
            )
        })
        .collect();
    assert_eq!(
        rows[0],
        (
            "success".into(),
            "wira@pve".into(),
            "VM 110 rebooted on pve-01".into()
        )
    );
    assert_eq!(
        rows[1],
        (
            "info".into(),
            "wira@pve".into(),
            "Reboot requested for VM 110 on pve-01".into()
        )
    );
    let (_, log) = call(
        &app,
        "GET",
        "/api/v1/activity?resourceId=100&result=failed",
        None,
    )
    .await;
    assert_eq!(log.as_array().unwrap().len(), 1);

    only_power_endpoints_were_posted(&pve).await;
    s.db.close().await;
    db.drop_db().await;
}

#[tokio::test]
async fn invalid_requests_never_reach_proxmox() {
    let db = test_db!();
    let pve = fake_proxmox().await;
    Mock::given(method("POST"))
        .and(path("/api2/json/nodes/pve-02/qemu/109/status/start"))
        .respond_with(
            ResponseTemplate::new(500)
                .set_body_json(json!({"data": null, "message": "VM 109 is locked (backup)"})),
        )
        .mount(&pve)
        .await;
    let s = state_for(&db, &pve, &[]);
    poll_once(&s).await;
    let app = routes::router(s.clone());
    let act = |vmid: u32, kind: &str, action: &str, node: &str| {
        let app = app.clone();
        let uri = format!("/api/v1/instances/{kind}/{vmid}/actions");
        let body = json!({"action": action, "node": node});
        async move { call(&app, "POST", &uri, Some(body)).await }
    };

    let (s1, e) = act(999, "qemu", "start", "pve-01").await;
    assert_eq!(
        (s1, e["code"].as_str()),
        (StatusCode::NOT_FOUND, Some("not_found"))
    );
    let (s1, e) = act(110, "qemu", "start", "pve-01").await;
    assert_eq!(s1, StatusCode::CONFLICT);
    assert_eq!(e["message"], "Cannot start VM 110 while it is running.");
    let (s1, e) = act(208, "lxc", "reboot", "pve-02").await;
    assert_eq!(
        e["message"], "Cannot reboot Container 208 while it is stopped.",
        "{s1}"
    );
    let (_, e) = act(113, "qemu", "start", "pve-01").await;
    assert!(e["message"].as_str().unwrap().contains("template"), "{e}");
    let (s1, e) = act(112, "qemu", "stop", "pve-04").await;
    assert_eq!(
        (s1, e["message"].as_str()),
        (StatusCode::BAD_GATEWAY, Some("Node pve-04 is offline."))
    );
    let (_, e) = act(110, "qemu", "stop", "pve-02").await;
    assert!(
        e["message"].as_str().unwrap().contains("is on pve-01 now"),
        "{e}"
    );
    let (s1, e) = call(
        &app,
        "POST",
        "/api/v1/instances/qemu/110/actions",
        Some(json!({"action": "destroy", "node": "pve-01"})),
    )
    .await;
    assert_eq!(
        (s1, e["code"].as_str()),
        (StatusCode::BAD_REQUEST, Some("invalid_request"))
    );
    assert!(
        pve.received_requests()
            .await
            .unwrap()
            .iter()
            .all(|r| r.method.as_str() == "GET"),
        "nothing was sent"
    );

    // Proxmox's own refusal is relayed as 409, and nothing is recorded as a task.
    let (s1, e) = act(109, "qemu", "start", "pve-02").await;
    assert_eq!(s1, StatusCode::CONFLICT);
    assert_eq!(
        e["message"],
        "Proxmox refused to start VM 109: VM 109 is locked (backup)"
    );
    let rows: i64 = sqlx::query_scalar("SELECT count(*) FROM tasks")
        .fetch_one(&s.db)
        .await
        .unwrap();
    assert_eq!(rows, 0);

    // Read-only deployments refuse before anything else.
    let ro = state_for(&db, &pve, &[("READ_ONLY", "true")]);
    poll_once(&ro).await;
    let (s1, e) = call(
        &routes::router(ro.clone()),
        "POST",
        "/api/v1/instances/qemu/110/actions",
        Some(json!({"action": "reboot", "node": "pve-01"})),
    )
    .await;
    assert_eq!(
        (s1, e["message"].as_str()),
        (StatusCode::FORBIDDEN, Some("This deployment is read-only."))
    );

    only_power_endpoints_were_posted(&pve).await;
    s.db.close().await;
    ro.db.close().await;
    db.drop_db().await;
}

#[tokio::test]
async fn an_outage_ends_in_failed_never_success() {
    let db = test_db!();
    let pve = fake_proxmox().await;
    let id = upid("pve-02", "vzstop", 206);
    accept(&pve, "pve-02", "lxc", 206, "stop", &id).await;
    // No status endpoint: every poll fails (wiremock 404).
    let s = state_for(&db, &pve, &[]);
    poll_once(&s).await;
    let app = routes::router(s.clone());
    let (status, _) = call(
        &app,
        "POST",
        "/api/v1/instances/lxc/206/actions",
        Some(json!({"action": "stop", "node": "pve-02"})),
    )
    .await;
    assert_eq!(status, StatusCode::ACCEPTED);
    let mut last = Value::Null;
    for _ in 0..300 {
        let (_, t) = call(&app, "GET", &task_uri(&id), None).await;
        assert_ne!(t["status"], "success");
        if t["status"] == "failed" {
            last = t;
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    let error = last["error"].as_str().expect("task failed");
    assert!(
        error.contains("Lost contact with Proxmox") && error.contains("outcome is unknown"),
        "{error}"
    );
    s.db.close().await;
    db.drop_db().await;
}

#[tokio::test]
async fn unfinished_tasks_are_resumed_after_a_restart() {
    let db = test_db!();
    let pve = fake_proxmox().await;
    let id = upid("pve-01", "vzreboot", 200);
    script(&pve, 200, 1, "OK").await;
    let s = state_for(&db, &pve, &[]);
    sqlx::query(
        "INSERT INTO tasks (upid, guest_type, vmid, node, guest_name, action, status) VALUES ($1, 'lxc', 200, 'pve-01', 'nginx-proxy', 'reboot', 'running')",
    )
    .bind(&id)
    .execute(&s.db)
    .await
    .unwrap();
    let (tx, rx) = tokio::sync::watch::channel(false);
    let tasks = spawn_background(&s, rx, None);
    let app = routes::router(s.clone());
    let done = wait_terminal(&app, &id).await;
    assert_eq!(done["status"], "success");
    let (_, log) = call(&app, "GET", "/api/v1/activity?resourceId=200", None).await;
    assert_eq!(log[0]["message"], "Container 200 rebooted on pve-01");
    assert_eq!(log[0]["user"], "system");
    let _ = tx.send(true);
    for t in tasks {
        let _ = tokio::time::timeout(Duration::from_secs(5), t).await;
    }
    s.db.close().await;
    db.drop_db().await;
}
