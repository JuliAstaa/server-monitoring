use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use super::{
    CpuUsage, InstanceStatus, InstanceType, Usage,
    serde_helpers::{bytes, iso_millis},
};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Instance {
    pub vmid: u32,
    pub name: String,
    #[serde(rename = "type")]
    pub kind: InstanceType,
    pub node: String,
    pub status: InstanceStatus,
    pub cpu: CpuUsage,
    pub memory: Usage,
    /// Disk for VMs, root filesystem for LXC.
    pub disk: Usage,
    /// Bytes per second.
    pub net_in: f64,
    /// Bytes per second.
    pub net_out: f64,
    /// Seconds.
    pub uptime: u64,
    pub tags: Vec<String>,
    pub os: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ip: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkInterfaceConfig {
    /// net0, net1
    pub id: String,
    /// virtio, e1000, veth
    pub model: String,
    pub bridge: String,
    pub mac: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ip: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vlan_tag: Option<u16>,
    pub firewall: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskConfig {
    /// scsi0, rootfs, mp0
    pub id: String,
    pub storage: String,
    /// Bytes.
    #[serde(with = "bytes")]
    pub size: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub format: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mount_point: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cache: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ssd: Option<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Bios {
    Seabios,
    Ovmf,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstanceConfig {
    pub cores: u32,
    pub sockets: u32,
    pub memory_mb: u64,
    /// LXC only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub swap_mb: Option<u64>,
    /// QEMU only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub balloon_mb: Option<u64>,
    /// QEMU only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cpu_type: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bios: Option<Bios>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub machine: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scsi_controller: Option<String>,
    /// LXC only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arch: Option<String>,
    /// LXC only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unprivileged: Option<bool>,
    /// LXC only: nesting, keyctl, ...
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub features: Option<Vec<String>>,
    pub os_type: String,
    pub on_boot: bool,
    pub protection: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<bool>,
}

/// `Instance` plus configuration (TS: `interface InstanceDetail extends Instance`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstanceDetail {
    #[serde(flatten)]
    pub instance: Instance,
    pub config: InstanceConfig,
    pub networks: Vec<NetworkInterfaceConfig>,
    pub disks: Vec<DiskConfig>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Proxmox records this only for VMs (`meta: ctime=`); omitted otherwise.
    #[serde(
        default,
        with = "iso_millis::option",
        skip_serializing_if = "Option::is_none"
    )]
    pub created_at: Option<DateTime<Utc>>,
    pub has_metrics: bool,
}
