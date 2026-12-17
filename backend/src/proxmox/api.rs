//! The Proxmox port. Read-only in this stage: every method is a GET. Power actions
//! (the only writes this service will ever make) are added in stage 8.

use async_trait::async_trait;

use super::raw;
use crate::{domain::InstanceType, error::AppResult};

#[async_trait]
pub trait ProxmoxApi: Send + Sync {
    /// `https://host:8006/api2/json`, for `/connection` (never with credentials).
    fn endpoint(&self) -> String;

    async fn version(&self) -> AppResult<raw::Version>;
    async fn cluster_resources(&self) -> AppResult<Vec<raw::Resource>>;
    async fn cluster_status(&self) -> AppResult<Vec<raw::ClusterStatusEntry>>;
    async fn node_status(&self, node: &str) -> AppResult<raw::NodeStatus>;
    async fn node_network(&self, node: &str) -> AppResult<Vec<raw::NetIface>>;
    async fn guest_config(
        &self,
        node: &str,
        kind: InstanceType,
        vmid: u32,
    ) -> AppResult<raw::GuestConfig>;
    async fn qemu_status(&self, node: &str, vmid: u32) -> AppResult<raw::QemuStatus>;
    async fn lxc_interfaces(&self, node: &str, vmid: u32) -> AppResult<Vec<raw::LxcIface>>;
    async fn agent_network(&self, node: &str, vmid: u32) -> AppResult<Vec<raw::AgentIface>>;
    async fn agent_osinfo(&self, node: &str, vmid: u32) -> AppResult<raw::AgentOsInfo>;
    /// `timeframe`: `hour` (1 min resolution), `day` (30 min), `week` (3 h).
    async fn node_rrd(&self, node: &str, timeframe: &str) -> AppResult<Vec<raw::RrdPoint>>;
    async fn guest_rrd(
        &self,
        node: &str,
        kind: InstanceType,
        vmid: u32,
        timeframe: &str,
    ) -> AppResult<Vec<raw::RrdPoint>>;
}

/// Node names come from Proxmox itself, but they end up in URL paths: allow only what
/// Proxmox allows for node names (letters, digits, `-`, `.`).
pub fn valid_node_name(node: &str) -> bool {
    !node.is_empty()
        && node.len() <= 64
        && node
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.')
}
