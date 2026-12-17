use serde::{Deserialize, Serialize};

use super::serde_helpers::bytes;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StorageType {
    Dir,
    Lvm,
    Lvmthin,
    Zfspool,
    Nfs,
    Cephfs,
    Rbd,
    Pbs,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StorageStatus {
    Available,
    Unavailable,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoragePool {
    /// Storage name, e.g. `local-lvm`.
    pub id: String,
    /// Node name, or `"*"` for shared storage (listed once).
    pub node: String,
    #[serde(rename = "type")]
    pub kind: StorageType,
    pub content: Vec<String>,
    pub shared: bool,
    #[serde(with = "bytes")]
    pub total: u64,
    #[serde(with = "bytes")]
    pub used: u64,
    #[serde(with = "bytes")]
    pub available: u64,
    pub status: StorageStatus,
}

impl StoragePool {
    pub const SHARED_NODE: &'static str = "*";
}
