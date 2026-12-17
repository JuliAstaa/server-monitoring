//! Fallback history from Proxmox's own round-robin databases (`…/rrddata`). Coarser than
//! Prometheus (1 min / 30 min / 3 h resolution) and without per-interface data, but it needs
//! nothing beyond the API token.

use std::{collections::BTreeMap, sync::Arc};

use async_trait::async_trait;
use tokio::task::JoinSet;

use super::{
    MetricsProvider,
    window::{Field, merge, window},
};
use crate::{
    domain::{InstanceType, MetricPoint, NodeStatus, TimeRange},
    error::{ApiErrorCode, AppError, AppResult},
    proxmox::{ProxmoxApi, raw::RrdPoint},
    snapshot::SnapshotCache,
};

pub struct RrdMetrics {
    pub api: Arc<dyn ProxmoxApi>,
    pub snapshot: Arc<SnapshotCache>,
}

fn timeframe(range: TimeRange) -> &'static str {
    match range {
        TimeRange::Hour => "hour",
        TimeRange::SixHours | TimeRange::Day => "day",
        TimeRange::Week => "week",
    }
}

fn ratio(used: Option<f64>, total: Option<f64>) -> Option<f64> {
    match (used, total) {
        (Some(u), Some(t)) if t > 0.0 => Some(u / t),
        _ => None,
    }
}

/// Rows inside the range window only (`day` holds ~35 h, trimmed to 6 h or 24 h).
fn in_window(rows: Vec<RrdPoint>, range: TimeRange) -> Vec<RrdPoint> {
    let w = window(range, chrono::Utc::now().timestamp());
    rows.into_iter()
        .filter(|r| (r.time as i64) >= w.start && (r.time as i64) <= w.end)
        .collect()
}

/// Node rows → points (CPU, memory, root disk, network).
pub fn node_points(rows: &[RrdPoint]) -> Vec<MetricPoint> {
    let t = |r: &RrdPoint| (r.time * 1000.0) as i64;
    let pick = |f: &dyn Fn(&RrdPoint) -> Option<f64>| {
        rows.iter()
            .filter_map(|r| Some((t(r), f(r)?)))
            .collect::<Vec<_>>()
    };
    merge(vec![
        (Field::Cpu, pick(&|r| r.cpu)),
        (
            Field::Memory,
            pick(&|r| ratio(r.memused.or(r.mem), r.memtotal.or(r.maxmem))),
        ),
        (Field::Disk, pick(&|r| ratio(r.rootused, r.roottotal))),
        (Field::NetIn, pick(&|r| r.netin)),
        (Field::NetOut, pick(&|r| r.netout)),
    ])
}

/// Guest rows → points. QEMU reports disk usage 0 without the guest agent: that is
/// "unknown", so a series that is all zeros is left out instead of drawn as an empty disk.
pub fn guest_points(rows: &[RrdPoint], kind: InstanceType) -> Vec<MetricPoint> {
    let t = |r: &RrdPoint| (r.time * 1000.0) as i64;
    let pick = |f: &dyn Fn(&RrdPoint) -> Option<f64>| {
        rows.iter()
            .filter_map(|r| Some((t(r), f(r)?)))
            .collect::<Vec<_>>()
    };
    let mut disk = pick(&|r| ratio(r.disk, r.maxdisk));
    if kind == InstanceType::Qemu && disk.iter().all(|(_, v)| *v == 0.0) {
        disk.clear();
    }
    merge(vec![
        (Field::Cpu, pick(&|r| r.cpu)),
        (Field::Memory, pick(&|r| ratio(r.mem, r.maxmem))),
        (Field::Disk, disk),
        (Field::NetIn, pick(&|r| r.netin)),
        (Field::NetOut, pick(&|r| r.netout)),
        (Field::DiskRead, pick(&|r| r.diskread)),
        (Field::DiskWrite, pick(&|r| r.diskwrite)),
    ])
}

/// Cluster = all nodes per timestamp: CPU weighted by cores, memory and disk summed then
/// divided, network summed. `network_only` keeps just the traffic (network page, all NICs).
pub fn aggregate(per_node: &[Vec<RrdPoint>], network_only: bool) -> Vec<MetricPoint> {
    #[derive(Default)]
    struct Acc {
        cpu_w: f64,
        cores: f64,
        mem: (f64, f64),
        root: (f64, f64),
        net: (f64, f64),
        any_net: bool,
    }
    let mut by_t: BTreeMap<i64, Acc> = BTreeMap::new();
    for rows in per_node {
        for r in rows {
            let a = by_t.entry((r.time * 1000.0) as i64).or_default();
            if let (Some(c), Some(m)) = (r.cpu, r.maxcpu) {
                a.cpu_w += c * m;
                a.cores += m;
            }
            if let (Some(u), Some(t)) = (r.memused.or(r.mem), r.memtotal.or(r.maxmem)) {
                a.mem.0 += u;
                a.mem.1 += t;
            }
            if let (Some(u), Some(t)) = (r.rootused, r.roottotal) {
                a.root.0 += u;
                a.root.1 += t;
            }
            if r.netin.is_some() || r.netout.is_some() {
                a.net.0 += r.netin.unwrap_or(0.0);
                a.net.1 += r.netout.unwrap_or(0.0);
                a.any_net = true;
            }
        }
    }
    let mut series: Vec<(Field, Vec<(i64, f64)>)> = [
        Field::Cpu,
        Field::Memory,
        Field::Disk,
        Field::NetIn,
        Field::NetOut,
    ]
    .iter()
    .map(|f| (*f, Vec::new()))
    .collect();
    for (t, a) in by_t {
        if !network_only {
            if a.cores > 0.0 {
                series[0].1.push((t, a.cpu_w / a.cores));
            }
            if a.mem.1 > 0.0 {
                series[1].1.push((t, a.mem.0 / a.mem.1));
            }
            if a.root.1 > 0.0 {
                series[2].1.push((t, a.root.0 / a.root.1));
            }
        }
        if a.any_net {
            series[3].1.push((t, a.net.0));
            series[4].1.push((t, a.net.1));
        }
    }
    merge(series)
}

impl RrdMetrics {
    fn online_nodes(&self) -> AppResult<Vec<String>> {
        Ok(self
            .snapshot
            .data()?
            .nodes
            .iter()
            .filter(|n| n.status == NodeStatus::Online)
            .map(|n| n.name.clone())
            .collect())
    }

    async fn all_nodes(&self, range: TimeRange) -> AppResult<Vec<Vec<RrdPoint>>> {
        let mut set = JoinSet::new();
        for node in self.online_nodes()? {
            let api = self.api.clone();
            set.spawn(async move { api.node_rrd(&node, timeframe(range)).await });
        }
        let (mut ok, mut first_err) = (Vec::new(), None);
        while let Some(j) = set.join_next().await {
            match j {
                Ok(Ok(rows)) => ok.push(in_window(rows, range)),
                Ok(Err(e)) => {
                    first_err.get_or_insert(e);
                }
                Err(e) => {
                    first_err.get_or_insert(AppError::internal(e));
                }
            }
        }
        match (ok.is_empty(), first_err) {
            (true, Some(e)) => Err(e),
            _ => Ok(ok),
        }
    }
}

#[async_trait]
impl MetricsProvider for RrdMetrics {
    async fn cluster(&self, range: TimeRange) -> AppResult<Vec<MetricPoint>> {
        Ok(aggregate(&self.all_nodes(range).await?, false))
    }

    async fn node(&self, node: &str, range: TimeRange) -> AppResult<Vec<MetricPoint>> {
        let rows = self.api.node_rrd(node, timeframe(range)).await?;
        Ok(node_points(&in_window(rows, range)))
    }

    async fn instance(
        &self,
        kind: InstanceType,
        vmid: u32,
        range: TimeRange,
    ) -> AppResult<Vec<MetricPoint>> {
        let data = self.snapshot.data()?;
        let Some(inst) = data.instance(kind, vmid) else {
            return Err(AppError::not_found(format!(
                "{} {vmid} does not exist.",
                kind.as_str()
            )));
        };
        let rows = self
            .api
            .guest_rrd(&inst.node, kind, vmid, timeframe(range))
            .await?;
        Ok(guest_points(&in_window(rows, range), kind))
    }

    async fn network(
        &self,
        interface: Option<&str>,
        range: TimeRange,
    ) -> AppResult<Vec<MetricPoint>> {
        if interface.is_some() {
            return Err(AppError::new(
                ApiErrorCode::MetricsUnavailable,
                "Per-interface history needs Prometheus with node_exporter; Proxmox only keeps per-node totals.",
            ));
        }
        Ok(aggregate(&self.all_nodes(range).await?, true))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(name: &str) -> Vec<RrdPoint> {
        let p = format!(
            "{}/tests/fixtures/proxmox/{name}.json",
            env!("CARGO_MANIFEST_DIR")
        );
        serde_json::from_str::<crate::proxmox::raw::Envelope<Vec<RrdPoint>>>(
            &std::fs::read_to_string(p).unwrap(),
        )
        .unwrap()
        .data
    }

    #[test]
    fn node_rows_become_points_and_gaps_are_skipped() {
        let pts = node_points(&rows("node_rrd_hour"));
        assert_eq!(pts.len(), 3, "the row with only `time` is dropped");
        assert_eq!(pts[0].t, 1_797_206_400_000);
        assert!((pts[0].memory.unwrap() - 0.5).abs() < 1e-9);
        assert!((pts[0].disk.unwrap() - 0.2).abs() < 1e-9);
        assert_eq!(pts[0].net_in, Some(1000.0));
    }

    #[test]
    fn qemu_disk_without_agent_is_left_out() {
        let pts = guest_points(&rows("guest_rrd_hour"), InstanceType::Qemu);
        assert!(
            pts.iter().all(|p| p.disk.is_none()),
            "all-zero QEMU disk is unknown, not empty"
        );
        assert_eq!(pts[1].disk_write, Some(2048.0));
        assert!(
            guest_points(&rows("guest_rrd_hour"), InstanceType::Lxc)
                .iter()
                .all(|p| p.disk == Some(0.0))
        );
    }

    #[test]
    fn cluster_aggregation_weights_cpu_by_cores() {
        let a = vec![RrdPoint {
            time: 60.0,
            cpu: Some(1.0),
            maxcpu: Some(4.0),
            memused: Some(1.0),
            memtotal: Some(4.0),
            netin: Some(10.0),
            ..Default::default()
        }];
        let b = vec![RrdPoint {
            time: 60.0,
            cpu: Some(0.0),
            maxcpu: Some(12.0),
            memused: Some(3.0),
            memtotal: Some(4.0),
            netin: Some(5.0),
            ..Default::default()
        }];
        let pts = aggregate(&[a.clone(), b.clone()], false);
        assert_eq!(pts.len(), 1);
        assert_eq!(pts[0].cpu, Some(0.25));
        assert_eq!(pts[0].memory, Some(0.5));
        assert_eq!((pts[0].net_in, pts[0].net_out), (Some(15.0), Some(0.0)));
        let net = aggregate(&[a, b], true);
        assert!(net[0].cpu.is_none() && net[0].net_in == Some(15.0));
    }
}
