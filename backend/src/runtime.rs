//! The live clients (cluster source, metrics, Proxmox API) behind one swappable handle, so a
//! saved connection setting takes effect without a restart. Handlers and the poller hold the
//! `Switch*` adapters, which always delegate to the current clients.

use std::{collections::HashMap, sync::Arc};

use arc_swap::ArcSwap;
use async_trait::async_trait;

use crate::{
    domain::{ConnectionTestResult, Instance, InstanceType, MetricPoint, TimeRange},
    error::AppError,
    metrics::MetricsProvider,
    proxmox::{PowerApi, ProxmoxApi},
    source::{ClusterData, ClusterSource, InstanceExtras},
};

pub struct Live {
    pub source: Arc<dyn ClusterSource>,
    pub metrics: Arc<dyn MetricsProvider>,
    /// `None` in demo mode and while Proxmox is not configured.
    pub api: Option<Arc<dyn ProxmoxApi>>,
    /// The four power actions and their tasks (`None` while Proxmox is not configured).
    pub power: Option<Arc<dyn PowerApi>>,
}

pub struct Runtime(ArcSwap<Live>);

impl Runtime {
    pub fn new(live: Live) -> Arc<Self> {
        Arc::new(Self(ArcSwap::from_pointee(live)))
    }

    pub fn current(&self) -> Arc<Live> {
        self.0.load_full()
    }

    pub fn replace(&self, live: Live) {
        self.0.store(Arc::new(live));
    }
}

pub struct SwitchSource(pub Arc<Runtime>);

#[async_trait]
impl ClusterSource for SwitchSource {
    fn endpoint(&self) -> String {
        self.0.current().source.endpoint()
    }
    async fn fetch(&self) -> Result<ClusterData, AppError> {
        self.0.current().source.fetch().await
    }
    async fn instance_extras(&self, instance: &Instance) -> Result<InstanceExtras, AppError> {
        self.0.current().source.instance_extras(instance).await
    }
    async fn test_connection(&self) -> ConnectionTestResult {
        self.0.current().source.test_connection().await
    }
}

pub struct SwitchMetrics(pub Arc<Runtime>);

#[async_trait]
impl MetricsProvider for SwitchMetrics {
    async fn cluster(&self, range: TimeRange) -> Result<Vec<MetricPoint>, AppError> {
        self.0.current().metrics.cluster(range).await
    }
    async fn node(&self, node: &str, range: TimeRange) -> Result<Vec<MetricPoint>, AppError> {
        self.0.current().metrics.node(node, range).await
    }
    async fn instance(
        &self,
        kind: InstanceType,
        vmid: u32,
        range: TimeRange,
    ) -> Result<Vec<MetricPoint>, AppError> {
        self.0.current().metrics.instance(kind, vmid, range).await
    }
    async fn network(
        &self,
        interface: Option<&str>,
        range: TimeRange,
    ) -> Result<Vec<MetricPoint>, AppError> {
        self.0.current().metrics.network(interface, range).await
    }
    fn health(&self) -> Option<String> {
        self.0.current().metrics.health()
    }
    async fn probe(&self) {
        self.0.current().metrics.probe().await
    }
    async fn interface_rates(&self) -> Option<HashMap<String, (f64, f64)>> {
        self.0.current().metrics.interface_rates().await
    }
}
