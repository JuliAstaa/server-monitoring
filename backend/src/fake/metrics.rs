//! Chart history for the demo cluster (mirrors the mock's `getXxxMetrics`).

use std::sync::Arc;

use async_trait::async_trait;
use chrono::Utc;

use super::{
    cluster::{FakeCluster, kind_label},
    seed::NODES,
    series::{Profile, generate},
};
use crate::{
    domain::{InstanceStatus, InstanceType, InterfaceType, LinkStatus, MetricPoint, TimeRange},
    error::AppError,
    metrics::MetricsProvider,
};

pub struct FakeMetrics {
    pub cluster: Arc<FakeCluster>,
}

const WEEK_MS: i64 = 7 * 86_400_000;

#[async_trait]
impl MetricsProvider for FakeMetrics {
    async fn cluster(&self, range: TimeRange) -> Result<Vec<MetricPoint>, AppError> {
        let p = Profile {
            cpu: Some(0.4),
            memory: Some(0.73),
            net_in: Some(4.2e7),
            net_out: Some(2.6e7),
            disk: Some(0.66),
            disk_io: Some(1.1e8),
            active_since: None,
        };
        Ok(generate(
            "cluster",
            range,
            &p,
            Utc::now().timestamp_millis(),
        ))
    }

    async fn node(&self, node: &str, range: TimeRange) -> Result<Vec<MetricPoint>, AppError> {
        let Some(n) = NODES.iter().find(|n| n.name == node) else {
            return Err(AppError::not_found(format!("Node {node} does not exist.")));
        };
        if !n.online {
            return Ok(Vec::new());
        }
        let p = Profile {
            cpu: Some(n.cpu),
            memory: Some(n.mem_used / n.mem_total),
            net_in: Some(2.4e7),
            net_out: Some(1.4e7),
            disk: Some(n.rootfs_used / n.rootfs_total),
            disk_io: Some(6e7),
            active_since: None,
        };
        Ok(generate(
            &format!("node-{node}"),
            range,
            &p,
            Utc::now().timestamp_millis(),
        ))
    }

    async fn instance(
        &self,
        kind: InstanceType,
        vmid: u32,
        range: TimeRange,
    ) -> Result<Vec<MetricPoint>, AppError> {
        let now = Utc::now().timestamp_millis();
        let g = self.cluster.guest(kind, vmid).ok_or_else(|| {
            AppError::not_found(format!("{} {vmid} does not exist.", kind_label(kind)))
        })?;
        if g.seed.no_metrics || g.seed.status == InstanceStatus::Unknown {
            return Ok(Vec::new());
        }
        let inst = self.cluster.instance(g, now);
        let p = Profile {
            cpu: Some(g.cpu_level()),
            memory: Some(g.mem_level()),
            net_in: Some(if inst.net_in > 0.0 { inst.net_in } else { 8e5 }),
            net_out: Some(if inst.net_out > 0.0 {
                inst.net_out
            } else {
                5e5
            }),
            disk: Some(g.disk_level),
            disk_io: Some(2e7),
            active_since: g.boot_at.filter(|b| now - b < WEEK_MS),
        };
        let mut series = generate(&format!("inst-{vmid}"), range, &p, now);
        // A stopped guest reports zeros after it went down (2.5 hours ago in the demo).
        if g.seed.status == InstanceStatus::Stopped {
            let stopped_at = now - 9_000_000;
            for m in series.iter_mut().filter(|m| m.t > stopped_at) {
                m.cpu = Some(0.0);
                m.memory = Some(0.0);
                m.net_in = Some(0.0);
                m.net_out = Some(0.0);
                m.disk_read = Some(0.0);
                m.disk_write = Some(0.0);
            }
        }
        Ok(series)
    }

    async fn network(
        &self,
        interface: Option<&str>,
        range: TimeRange,
    ) -> Result<Vec<MetricPoint>, AppError> {
        let ifaces = &self.cluster.interfaces;
        let (key, rx, tx) = match interface {
            Some(id) => {
                let i = ifaces.iter().find(|i| i.id == id).ok_or_else(|| {
                    AppError::not_found(format!("Network interface {id} does not exist."))
                })?;
                if i.status == LinkStatus::Down {
                    return Ok(Vec::new());
                }
                let or = |v: f64| if v > 0.0 { v } else { 1e6 };
                (format!("net-{id}"), or(i.rx_rate), or(i.tx_rate))
            }
            None => {
                let eth = ifaces.iter().filter(|i| i.kind == InterfaceType::Eth);
                (
                    "net-all".to_owned(),
                    eth.clone().map(|i| i.rx_rate).sum(),
                    eth.map(|i| i.tx_rate).sum(),
                )
            }
        };
        let p = Profile {
            net_in: Some(rx),
            net_out: Some(tx),
            ..Default::default()
        };
        Ok(generate(&key, range, &p, Utc::now().timestamp_millis()))
    }
}
