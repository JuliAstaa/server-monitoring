//! Contract tests: every response sample exported from the frontend mock
//! (`npm run contract:fixtures`, see `frontend/scripts/export-contract-fixtures.mjs`) must
//! survive a round trip through the Rust DTOs with an identical shape: the same keys at
//! every level (nothing renamed, dropped, added, or `null` where the field should be
//! omitted), the same strings and booleans, and numbers equal up to rounding (the mock
//! produces fractional byte counts; the backend sends whole bytes).

use std::path::Path;

use serde::{Serialize, de::DeserializeOwned};
use serde_json::Value;

use super::*;

const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/contract");

fn fixture(name: &str) -> Value {
    let path = Path::new(FIXTURES).join(format!("{name}.json"));
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap()
}

/// Deserializes the fixture as `T`, serializes it back and compares shapes.
fn round_trip<T: Serialize + DeserializeOwned>(name: &str) {
    let original = fixture(name);
    let typed: T = serde_json::from_value(original.clone())
        .unwrap_or_else(|e| panic!("{name}: does not parse: {e}"));
    let back = serde_json::to_value(&typed).unwrap();
    let mut diffs = Vec::new();
    compare(&original, &back, name.to_owned(), &mut diffs);
    assert!(
        diffs.is_empty(),
        "{name}: shape differs from the frontend contract:\n  {}",
        diffs.join("\n  ")
    );
}

fn compare(expected: &Value, actual: &Value, path: String, diffs: &mut Vec<String>) {
    match (expected, actual) {
        (Value::Object(e), Value::Object(a)) => {
            for k in e.keys().filter(|k| !a.contains_key(*k)) {
                diffs.push(format!("{path}.{k}: missing in Rust output"));
            }
            for k in a.keys().filter(|k| !e.contains_key(*k)) {
                diffs.push(format!("{path}.{k}: extra in Rust output ({})", a[k]));
            }
            for (k, ev) in e {
                if let Some(av) = a.get(k) {
                    compare(ev, av, format!("{path}.{k}"), diffs);
                }
            }
        }
        (Value::Array(e), Value::Array(a)) => {
            if e.len() != a.len() {
                diffs.push(format!(
                    "{path}: {} items expected, {} produced",
                    e.len(),
                    a.len()
                ));
            }
            for (i, (ev, av)) in e.iter().zip(a).enumerate() {
                compare(ev, av, format!("{path}[{i}]"), diffs);
            }
        }
        (Value::Number(e), Value::Number(a)) => {
            let (e, a) = (
                e.as_f64().unwrap_or(f64::NAN),
                a.as_f64().unwrap_or(f64::NAN),
            );
            // Whole-byte rounding is the only change allowed.
            if (e - a).abs() > 0.5 + e.abs() * 1e-12 {
                diffs.push(format!("{path}: {e} became {a}"));
            }
        }
        (e, a) if e == a => {}
        (e, a) => diffs.push(format!("{path}: {e} became {a}")),
    }
}

#[test]
fn connection() {
    round_trip::<ConnectionState>("connection");
    round_trip::<ConnectionTestResult>("connection_test");
}

#[test]
fn summary() {
    round_trip::<ClusterSummary>("summary");
}

#[test]
fn nodes() {
    round_trip::<Vec<ProxmoxNode>>("nodes");
    round_trip::<ProxmoxNode>("node_offline");
}

#[test]
fn instances() {
    round_trip::<Vec<Instance>>("instances");
    round_trip::<InstanceDetail>("instance_detail_qemu");
    round_trip::<InstanceDetail>("instance_detail_lxc");
}

#[test]
fn metrics() {
    for name in [
        "cluster_metrics",
        "node_metrics",
        "instance_metrics",
        "network_metrics",
    ] {
        round_trip::<Vec<MetricPoint>>(name);
    }
}

#[test]
fn storage_and_network() {
    round_trip::<Vec<StoragePool>>("storage");
    round_trip::<Vec<NetworkInterface>>("network_interfaces");
}

#[test]
fn activity() {
    round_trip::<Vec<ActivityEvent>>("activity");
}

#[test]
fn tasks() {
    round_trip::<Task>("task_pending");
    round_trip::<Task>("task_finished");
    // Only Proxmox's "OK" may produce success; the fixture is a finished mock task.
    let done: Task = serde_json::from_value(fixture("task_finished")).unwrap();
    assert!(done.status.is_terminal() && done.finished_at.is_some());
}

#[test]
fn settings_and_users() {
    round_trip::<AppSettings>("settings");
    round_trip::<Vec<UserAccount>>("users");
}

#[test]
fn timestamps_use_javascript_iso_format() {
    let t: Task = serde_json::from_value(fixture("task_pending")).unwrap();
    let json = serde_json::to_value(&t).unwrap();
    let s = json["startedAt"].as_str().unwrap();
    // YYYY-MM-DDTHH:MM:SS.mmmZ
    assert_eq!(s.len(), 24, "{s}");
    assert!(s.ends_with('Z') && s.as_bytes()[19] == b'.', "{s}");
}

#[test]
fn optional_fields_are_omitted_not_null() {
    let p = MetricPoint {
        t: 1,
        cpu: Some(0.5),
        ..Default::default()
    };
    assert_eq!(serde_json::to_string(&p).unwrap(), r#"{"t":1,"cpu":0.5}"#);
}

#[test]
fn power_action_body_is_strict() {
    let ok: PowerActionBody =
        serde_json::from_str(r#"{"action":"reboot","node":"pve-01"}"#).unwrap();
    assert_eq!(ok.action, PowerAction::Reboot);
    assert!(
        serde_json::from_str::<PowerActionBody>(r#"{"action":"destroy","node":"pve-01"}"#).is_err()
    );
    assert!(
        serde_json::from_str::<PowerActionBody>(
            r#"{"action":"stop","node":"pve-01","force":true}"#
        )
        .is_err()
    );
}

/// `docs/contract/` must stay a verbatim copy of the frontend contract files.
#[test]
fn contract_copy_matches_frontend() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let frontend = root.join("../frontend/src/lib/api");
    if !frontend.exists() {
        eprintln!("skipped: frontend not checked out next to backend");
        return;
    }
    for file in ["types.ts", "http-client.ts", "errors.ts"] {
        let ours = std::fs::read_to_string(root.join("docs/contract").join(file)).unwrap();
        let theirs = std::fs::read_to_string(frontend.join(file)).unwrap();
        assert!(
            ours == theirs,
            "docs/contract/{file} is out of date: copy it from frontend/src/lib/api/{file}"
        );
    }
}

/// The backend's error codes must be exactly the frontend's `ApiErrorCode` union.
#[test]
fn error_codes_match_frontend() {
    use crate::error::ApiErrorCode::*;
    let ours: Vec<String> = [
        ConnectionFailed,
        Timeout,
        PermissionDenied,
        NotFound,
        MetricsUnavailable,
        OperationFailed,
        InvalidRequest,
        Unauthenticated,
        Unknown,
    ]
    .iter()
    .map(|c| {
        serde_json::to_value(c)
            .unwrap()
            .as_str()
            .unwrap()
            .to_owned()
    })
    .collect();
    let ts = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/contract/errors.ts"),
    )
    .unwrap();
    let union = &ts[ts.find("export type ApiErrorCode").unwrap()..];
    let union = &union[..union.find(';').unwrap()];
    let theirs: Vec<String> = union
        .split('"')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect();
    assert_eq!(ours, theirs);
}
