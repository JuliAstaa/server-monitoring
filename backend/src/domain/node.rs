use serde::{Deserialize, Serialize};

use super::{CpuUsage, NodeStatus, Usage};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProxmoxNode {
    pub name: String,
    pub status: NodeStatus,
    pub ip: String,
    pub cpu: CpuUsage,
    pub cpu_model: String,
    pub memory: Usage,
    pub swap: Usage,
    pub rootfs: Usage,
    /// Seconds.
    pub uptime: u64,
    pub load_avg: [f64; 3],
    pub pve_version: String,
    pub kernel: String,
    pub running_vms: u32,
    pub total_vms: u32,
    pub running_lxc: u32,
    pub total_lxc: u32,
}
