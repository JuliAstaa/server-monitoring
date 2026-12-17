use serde::{Deserialize, Serialize};

use super::{CpuUsage, HealthLevel, Usage};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct NodeCounts {
    pub total: u32,
    pub online: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct GuestCounts {
    pub total: u32,
    pub running: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Health {
    pub level: HealthLevel,
    pub issues: Vec<HealthIssue>,
}

/// Bytes per second across the cluster.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct NetworkRates {
    #[serde(rename = "in")]
    pub rx: f64,
    #[serde(rename = "out")]
    pub tx: f64,
}

/// Change versus 24 hours ago.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Trends {
    pub running: i32,
    pub vms: i32,
    pub lxc: i32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClusterSummary {
    pub cluster_name: String,
    pub nodes: NodeCounts,
    pub vms: GuestCounts,
    pub lxc: GuestCounts,
    pub running: u32,
    pub stopped: u32,
    pub health: Health,
    pub cpu: CpuUsage,
    pub memory: Usage,
    pub storage: Usage,
    pub network: NetworkRates,
    pub trends: Trends,
}

/// TS: `Exclude<HealthLevel, "healthy" | "unknown">`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum IssueLevel {
    Warning,
    Critical,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HealthIssue {
    pub id: String,
    pub level: IssueLevel,
    pub title: String,
    pub resource: String,
    /// Frontend route, e.g. `/nodes/pve-04`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub href: Option<String>,
}
