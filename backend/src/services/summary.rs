//! `GET /summary`: counts, totals and health issues computed from the snapshot.

use crate::{domain::*, source::ClusterData};

fn pct(u: &Usage) -> f64 {
    u.ratio() * 100.0
}

/// Health issues, most important first: nodes (offline, CPU, memory), then storage.
pub fn health_issues(d: &ClusterData, m: &MonitoringSettings) -> Vec<HealthIssue> {
    let mut issues = Vec::new();
    let issue = |id: String, level, title: &str, resource: String, href: &str| HealthIssue {
        id,
        level,
        title: title.into(),
        resource,
        href: Some(href.into()),
    };
    for n in &d.nodes {
        let href = format!("/nodes/{}", n.name);
        if n.status != NodeStatus::Online {
            issues.push(issue(
                format!("node-{}", n.name),
                IssueLevel::Critical,
                "Node offline",
                n.name.clone(),
                &href,
            ));
            continue;
        }
        if n.cpu.usage * 100.0 >= f64::from(m.cpu_warn_pct) {
            issues.push(issue(
                format!("cpu-{}", n.name),
                IssueLevel::Warning,
                "High CPU load",
                n.name.clone(),
                &href,
            ));
        }
        if pct(&n.memory) >= f64::from(m.memory_warn_pct) {
            issues.push(issue(
                format!("mem-{}", n.name),
                IssueLevel::Warning,
                "High memory pressure",
                n.name.clone(),
                &href,
            ));
        }
    }
    for s in d
        .storage
        .iter()
        .filter(|s| s.status == StorageStatus::Available && s.total > 0)
    {
        let where_ = if s.shared {
            s.id.clone()
        } else {
            format!("{}/{}", s.node, s.id)
        };
        let used = pct(&Usage {
            used: s.used,
            total: s.total,
        });
        if used >= f64::from(m.storage_critical_pct) {
            issues.push(issue(
                format!("st-{where_}"),
                IssueLevel::Critical,
                "Storage almost full",
                where_,
                "/storage",
            ));
        } else if used >= f64::from(m.storage_warn_pct) {
            issues.push(issue(
                format!("st-{where_}"),
                IssueLevel::Warning,
                "Storage above threshold",
                where_,
                "/storage",
            ));
        }
    }
    issues
}

pub fn summarize(d: &ClusterData, m: &MonitoringSettings, trends: Trends) -> ClusterSummary {
    let online: Vec<&ProxmoxNode> = d
        .nodes
        .iter()
        .filter(|n| n.status == NodeStatus::Online)
        .collect();
    let guests = |kind| {
        let of_kind = d.instances.iter().filter(move |i| i.kind == kind);
        GuestCounts {
            total: of_kind.clone().count() as u32,
            running: of_kind
                .filter(|i| i.status == InstanceStatus::Running)
                .count() as u32,
        }
    };
    let count = |status| d.instances.iter().filter(|i| i.status == status).count() as u32;
    let cores: u32 = online.iter().map(|n| n.cpu.cores).sum();
    let weighted_cpu: f64 = online
        .iter()
        .map(|n| n.cpu.usage * f64::from(n.cpu.cores))
        .sum();
    let pools = d
        .storage
        .iter()
        .filter(|s| s.status == StorageStatus::Available);
    let issues = health_issues(d, m);
    let level = if issues.iter().any(|i| i.level == IssueLevel::Critical) {
        HealthLevel::Critical
    } else if issues.is_empty() {
        HealthLevel::Healthy
    } else {
        HealthLevel::Warning
    };
    ClusterSummary {
        cluster_name: d.cluster_name.clone(),
        nodes: NodeCounts {
            total: d.nodes.len() as u32,
            online: online.len() as u32,
        },
        vms: guests(InstanceType::Qemu),
        lxc: guests(InstanceType::Lxc),
        running: count(InstanceStatus::Running),
        stopped: count(InstanceStatus::Stopped),
        health: Health { level, issues },
        cpu: CpuUsage {
            usage: if cores == 0 {
                0.0
            } else {
                weighted_cpu / f64::from(cores)
            },
            cores,
        },
        memory: Usage {
            used: online.iter().map(|n| n.memory.used).sum(),
            total: online.iter().map(|n| n.memory.total).sum(),
        },
        storage: Usage {
            used: pools.clone().map(|s| s.used).sum(),
            total: pools.map(|s| s.total).sum(),
        },
        network: NetworkRates {
            rx: d.instances.iter().map(|i| i.net_in).sum(),
            tx: d.instances.iter().map(|i| i.net_out).sum(),
        },
        trends,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake::FakeCluster;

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

    #[test]
    fn demo_cluster_summary_matches_the_mock_story() {
        let d = FakeCluster::new(1_797_146_400_000).snapshot(1_797_146_400_000);
        let s = summarize(&d, &monitoring(), Trends::default());
        assert_eq!((s.nodes.total, s.nodes.online), (4, 3));
        assert_eq!((s.vms.total, s.vms.running), (15, 11));
        assert_eq!((s.lxc.total, s.lxc.running), (13, 10));
        assert_eq!((s.running, s.stopped), (21, 5));
        assert_eq!(s.cpu.cores, 72, "only online nodes count");
        assert_eq!(s.health.level, HealthLevel::Critical);
        let ids: Vec<&str> = s.health.issues.iter().map(|i| i.id.as_str()).collect();
        assert_eq!(
            ids,
            [
                "mem-pve-02",
                "node-pve-04",
                "st-pve-02/local-zfs",
                "st-pve-03/local-lvm"
            ]
        );
    }

    #[test]
    fn thresholds_come_from_settings() {
        let d = FakeCluster::new(1_797_146_400_000).snapshot(1_797_146_400_000);
        let m = MonitoringSettings {
            storage_warn_pct: 60,
            memory_warn_pct: 99,
            ..monitoring()
        };
        let issues = health_issues(&d, &m);
        assert!(!issues.iter().any(|i| i.id.starts_with("mem-")));
        let storage = issues.iter().filter(|i| i.id.starts_with("st-")).count();
        assert_eq!(storage, 5, "{issues:#?}");
    }
}
