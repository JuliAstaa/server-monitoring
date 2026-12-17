//! Historical series for the charts: Prometheus first, the Proxmox RRD as fallback
//! ([`chain::MetricsChain`]); the demo cluster has its own generator.

pub mod chain;
pub mod prometheus;
pub mod promql;
pub mod rrd;
pub mod window;

use std::collections::HashMap;

use async_trait::async_trait;

use crate::{
    domain::{InstanceType, MetricPoint, TimeRange},
    error::{ApiErrorCode, AppError},
};

#[async_trait]
pub trait MetricsProvider: Send + Sync {
    async fn cluster(&self, range: TimeRange) -> Result<Vec<MetricPoint>, AppError>;
    async fn node(&self, node: &str, range: TimeRange) -> Result<Vec<MetricPoint>, AppError>;
    async fn instance(
        &self,
        kind: InstanceType,
        vmid: u32,
        range: TimeRange,
    ) -> Result<Vec<MetricPoint>, AppError>;
    /// `interface` is `node:iface`; `None` = all physical interfaces.
    async fn network(
        &self,
        interface: Option<&str>,
        range: TimeRange,
    ) -> Result<Vec<MetricPoint>, AppError>;

    /// A problem worth showing on `/connection` (e.g. Prometheus unreachable), if any.
    fn health(&self) -> Option<String> {
        None
    }

    /// Called by the poller on every tick; implementations throttle themselves.
    async fn probe(&self) {}

    /// Live rx/tx bytes per second per interface id (`node:iface`), when known.
    async fn interface_rates(&self) -> Option<HashMap<String, (f64, f64)>> {
        None
    }
}

/// No metrics backend configured: every chart reports `metrics_unavailable`.
pub struct Unavailable {
    pub reason: String,
}

impl Unavailable {
    fn err<T>(&self) -> Result<T, AppError> {
        Err(AppError::new(
            ApiErrorCode::MetricsUnavailable,
            self.reason.clone(),
        ))
    }
}

#[async_trait]
impl MetricsProvider for Unavailable {
    async fn cluster(&self, _: TimeRange) -> Result<Vec<MetricPoint>, AppError> {
        self.err()
    }
    async fn node(&self, _: &str, _: TimeRange) -> Result<Vec<MetricPoint>, AppError> {
        self.err()
    }
    async fn instance(
        &self,
        _: InstanceType,
        _: u32,
        _: TimeRange,
    ) -> Result<Vec<MetricPoint>, AppError> {
        self.err()
    }
    async fn network(&self, _: Option<&str>, _: TimeRange) -> Result<Vec<MetricPoint>, AppError> {
        self.err()
    }
}
