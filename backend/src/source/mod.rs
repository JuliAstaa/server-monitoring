//! Where live cluster state comes from. The poller calls [`ClusterSource::fetch`] on an
//! interval and caches the result; list endpoints read that cache, never the source.
//!
//! Implementations: the demo cluster ([`crate::fake::FakeCluster`], `PROXMOX_FAKE=true`) and,
//! from stage 4, the Proxmox API client.

use async_trait::async_trait;
use chrono::{DateTime, Utc};

use crate::{
    domain::{
        ConnectionTestResult, DiskConfig, Instance, InstanceConfig, InstanceType, NetworkInterface,
        NetworkInterfaceConfig, ProxmoxNode, StoragePool,
    },
    error::{ApiErrorCode, AppError},
};

/// Everything the list endpoints need, fetched in one go.
#[derive(Debug, Clone, Default)]
pub struct ClusterData {
    pub cluster_name: String,
    pub nodes: Vec<ProxmoxNode>,
    pub instances: Vec<Instance>,
    /// Shared pools appear once with `node: "*"`.
    pub storage: Vec<StoragePool>,
    pub interfaces: Vec<NetworkInterface>,
}

impl ClusterData {
    pub fn node(&self, name: &str) -> Option<&ProxmoxNode> {
        self.nodes.iter().find(|n| n.name == name)
    }

    pub fn instance(&self, kind: InstanceType, vmid: u32) -> Option<&Instance> {
        self.instances
            .iter()
            .find(|i| i.kind == kind && i.vmid == vmid)
    }
}

/// Configuration fetched on demand for the detail page.
#[derive(Debug, Clone)]
pub struct InstanceExtras {
    pub config: InstanceConfig,
    pub networks: Vec<NetworkInterfaceConfig>,
    pub disks: Vec<DiskConfig>,
    pub description: Option<String>,
    pub created_at: Option<DateTime<Utc>>,
    pub has_metrics: bool,
}

#[async_trait]
pub trait ClusterSource: Send + Sync {
    /// Human-readable endpoint for `/connection` (never with credentials).
    fn endpoint(&self) -> String;

    async fn fetch(&self) -> Result<ClusterData, AppError>;

    async fn instance_extras(&self, instance: &Instance) -> Result<InstanceExtras, AppError>;

    async fn test_connection(&self) -> ConnectionTestResult;
}

/// Used until a real source is configured: every call explains what to set.
pub struct Unconfigured {
    /// The configured API URL, if any, so `/connection` shows what was meant.
    pub endpoint: Option<String>,
    pub reason: String,
}

#[async_trait]
impl ClusterSource for Unconfigured {
    fn endpoint(&self) -> String {
        self.endpoint
            .clone()
            .unwrap_or_else(|| "(not configured)".to_owned())
    }

    async fn fetch(&self) -> Result<ClusterData, AppError> {
        Err(AppError::new(
            ApiErrorCode::ConnectionFailed,
            self.reason.clone(),
        ))
    }

    async fn instance_extras(&self, _: &Instance) -> Result<InstanceExtras, AppError> {
        Err(AppError::new(
            ApiErrorCode::ConnectionFailed,
            self.reason.clone(),
        ))
    }

    async fn test_connection(&self) -> ConnectionTestResult {
        ConnectionTestResult {
            ok: false,
            latency_ms: None,
            version: None,
            message: self.reason.clone(),
        }
    }
}
