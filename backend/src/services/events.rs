//! Turns consecutive poll results into activity events: node online↔offline, Proxmox
//! connection lost/restored, storage crossing a threshold. Only transitions are logged; the
//! first poll just sets the baseline.

use std::collections::HashMap;

use crate::{
    domain::*,
    error::AppError,
    source::ClusterData,
    store::repos::{NewActivity, Sample},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Level {
    Ok,
    Warning,
    Critical,
    Unavailable,
}

/// Failures in a row before the connection counts as lost (one slow poll is not an outage).
const LOST_AFTER: u32 = 2;

#[derive(Default)]
pub struct Transitions {
    nodes: HashMap<String, NodeStatus>,
    storage: HashMap<String, Level>,
    /// `None` until the first successful poll.
    connected: Option<bool>,
    failures: u32,
}

fn storage_key(s: &StoragePool) -> String {
    if s.shared {
        s.id.clone()
    } else {
        format!("{}/{}", s.node, s.id)
    }
}

fn storage_level(s: &StoragePool, m: &MonitoringSettings) -> (Level, f64) {
    if s.status == StorageStatus::Unavailable {
        return (Level::Unavailable, 0.0);
    }
    let pct = Usage {
        used: s.used,
        total: s.total,
    }
    .ratio()
        * 100.0;
    let level = if pct >= f64::from(m.storage_critical_pct) {
        Level::Critical
    } else if pct >= f64::from(m.storage_warn_pct) {
        Level::Warning
    } else {
        Level::Ok
    };
    (level, pct)
}

impl Transitions {
    pub fn on_success(
        &mut self,
        d: &ClusterData,
        m: &MonitoringSettings,
        endpoint: &str,
    ) -> Vec<NewActivity> {
        let mut out = Vec::new();
        if self.connected == Some(false) {
            out.push(NewActivity::system(
                ResourceType::Connection,
                endpoint,
                "Proxmox API",
                "connection_restored",
                ActivityResult::Success,
                format!("Connection to {endpoint} restored"),
            ));
        }
        let baseline = self.connected.is_none();
        self.connected = Some(true);
        self.failures = 0;

        for n in &d.nodes {
            let prev = self.nodes.insert(n.name.clone(), n.status);
            if baseline || prev.is_none() || prev == Some(n.status) {
                continue;
            }
            match n.status {
                NodeStatus::Offline => out.push(NewActivity::system(
                    ResourceType::Node,
                    &n.name,
                    &n.name,
                    "node_offline",
                    ActivityResult::Failed,
                    format!("Node {} went offline", n.name),
                )),
                NodeStatus::Online => out.push(NewActivity::system(
                    ResourceType::Node,
                    &n.name,
                    &n.name,
                    "node_online",
                    ActivityResult::Success,
                    format!("Node {} is back online", n.name),
                )),
                NodeStatus::Unknown => {}
            }
        }

        for s in &d.storage {
            let key = storage_key(s);
            let (level, pct) = storage_level(s, m);
            let prev = self.storage.insert(key.clone(), level);
            let Some(prev) = prev.filter(|_| !baseline) else {
                continue;
            };
            if prev == level {
                continue;
            }
            let place = if s.shared {
                "shared storage".to_owned()
            } else {
                format!("on {}", s.node)
            };
            let (action, result, message) = match level {
                Level::Unavailable => (
                    "storage_unavailable",
                    ActivityResult::Failed,
                    format!("{} {place} became unavailable", s.id),
                ),
                Level::Critical | Level::Warning if level > prev || prev == Level::Unavailable => (
                    "storage_warning",
                    ActivityResult::Warning,
                    format!("{} {place} is {:.0}% full", s.id, pct),
                ),
                _ => (
                    "storage_recovered",
                    ActivityResult::Success,
                    format!("{} {place} is back to {:.0}% used", s.id, pct),
                ),
            };
            out.push(NewActivity::system(
                ResourceType::Storage,
                &key,
                &s.id,
                action,
                result,
                message,
            ));
        }
        out
    }

    pub fn on_failure(&mut self, err: &AppError, endpoint: &str) -> Vec<NewActivity> {
        self.failures += 1;
        if self.connected == Some(true) && self.failures >= LOST_AFTER {
            self.connected = Some(false);
            return vec![NewActivity::system(
                ResourceType::Connection,
                endpoint,
                "Proxmox API",
                "connection_lost",
                ActivityResult::Failed,
                format!("Lost connection to {endpoint}: {}", err.client_message()),
            )];
        }
        Vec::new()
    }
}

/// Counts stored once per hour for the "vs 24h ago" trends.
pub fn sample(d: &ClusterData) -> Sample {
    let count = |kind: InstanceType| d.instances.iter().filter(|i| i.kind == kind).count() as i32;
    Sample {
        vms: count(InstanceType::Qemu),
        lxc: count(InstanceType::Lxc),
        running: d
            .instances
            .iter()
            .filter(|i| i.status == InstanceStatus::Running)
            .count() as i32,
    }
}

pub fn trends(now: Sample, day_ago: Option<Sample>) -> Trends {
    match day_ago {
        Some(p) => Trends {
            running: now.running - p.running,
            vms: now.vms - p.vms,
            lxc: now.lxc - p.lxc,
        },
        None => Trends::default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{error::ApiErrorCode, fake::FakeCluster};

    fn data() -> ClusterData {
        FakeCluster::new(1_797_146_400_000).snapshot(1_797_146_400_000)
    }

    fn monitoring() -> MonitoringSettings {
        MonitoringSettings {
            prometheus_url: String::new(),
            scrape_interval_sec: 15,
            node_exporter_port: 9100,
            retention_days: 30,
            cpu_warn_pct: 85,
            memory_warn_pct: 85,
            storage_warn_pct: 85,
            storage_critical_pct: 95,
        }
    }

    fn actions(v: &[NewActivity]) -> Vec<&str> {
        v.iter().map(|e| e.action.as_str()).collect()
    }

    #[test]
    fn first_poll_is_only_a_baseline() {
        let mut t = Transitions::default();
        assert!(t.on_success(&data(), &monitoring(), "pve").is_empty());
        assert!(
            t.on_success(&data(), &monitoring(), "pve").is_empty(),
            "no change, no event"
        );
    }

    #[test]
    fn node_transitions_both_ways() {
        let mut t = Transitions::default();
        let mut d = data();
        t.on_success(&d, &monitoring(), "pve");
        d.nodes[0].status = NodeStatus::Offline;
        let ev = t.on_success(&d, &monitoring(), "pve");
        assert_eq!(actions(&ev), ["node_offline"]);
        assert_eq!(ev[0].actor, "system");
        assert_eq!(ev[0].result, ActivityResult::Failed);
        d.nodes[0].status = NodeStatus::Online;
        assert_eq!(
            actions(&t.on_success(&d, &monitoring(), "pve")),
            ["node_online"]
        );
    }

    #[test]
    fn storage_crossings_are_logged_once() {
        let m = monitoring();
        let mut t = Transitions::default();
        let mut d = data();
        let i = d
            .storage
            .iter()
            .position(|s| storage_level(s, &m).0 == Level::Ok)
            .unwrap();
        let healthy = d.storage[i].used;
        t.on_success(&d, &m, "pve");
        d.storage[i].used = d.storage[i].total * 90 / 100;
        let ev = t.on_success(&d, &m, "pve");
        assert_eq!(actions(&ev), ["storage_warning"]);
        assert_eq!(ev[0].result, ActivityResult::Warning);
        assert!(ev[0].message.contains("90% full"), "{}", ev[0].message);
        assert!(t.on_success(&d, &m, "pve").is_empty(), "not every poll");
        d.storage[i].used = d.storage[i].total * 96 / 100;
        assert_eq!(
            actions(&t.on_success(&d, &m, "pve")),
            ["storage_warning"],
            "warning → critical"
        );
        d.storage[i].used = healthy;
        assert_eq!(actions(&t.on_success(&d, &m, "pve")), ["storage_recovered"]);
    }

    #[test]
    fn connection_lost_needs_two_failures_and_restores() {
        let mut t = Transitions::default();
        let err = AppError::new(
            ApiErrorCode::Timeout,
            "Proxmox did not answer within 10 seconds.",
        );
        assert!(
            t.on_failure(&err, "pve").is_empty(),
            "never connected: nothing lost"
        );
        t.on_success(&data(), &monitoring(), "pve");
        assert!(t.on_failure(&err, "pve").is_empty());
        let ev = t.on_failure(&err, "https://10.10.0.11:8006");
        assert_eq!(actions(&ev), ["connection_lost"]);
        assert!(ev[0].message.contains("did not answer"));
        assert!(t.on_failure(&err, "pve").is_empty());
        assert_eq!(
            actions(&t.on_success(&data(), &monitoring(), "pve")),
            ["connection_restored"]
        );
    }

    #[test]
    fn trends_compare_with_a_day_ago() {
        let now = sample(&data());
        assert_eq!(trends(now, None), Trends::default());
        let ago = Sample {
            vms: now.vms - 2,
            lxc: now.lxc,
            running: now.running + 1,
        };
        assert_eq!(
            trends(now, Some(ago)),
            Trends {
                running: -1,
                vms: 2,
                lxc: 0
            }
        );
    }
}
