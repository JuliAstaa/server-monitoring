use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use super::serde_helpers::iso_millis;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ResourceType {
    Vm,
    Lxc,
    Node,
    Storage,
    Connection,
    System,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ActivityResult {
    Success,
    Failed,
    Warning,
    Info,
}

macro_rules! text_enum {
    ($t:ty { $($v:ident => $s:literal),* $(,)? }) => {
        impl $t {
            /// The spelling stored in the database (same as the JSON one).
            pub fn as_str(self) -> &'static str {
                match self { $(Self::$v => $s),* }
            }
            pub fn parse(s: &str) -> Option<Self> {
                match s { $($s => Some(Self::$v),)* _ => None }
            }
        }
    };
}

text_enum!(ResourceType { Vm => "vm", Lxc => "lxc", Node => "node", Storage => "storage", Connection => "connection", System => "system" });
text_enum!(ActivityResult { Success => "success", Failed => "failed", Warning => "warning", Info => "info" });

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivityEvent {
    pub id: String,
    #[serde(with = "iso_millis")]
    pub timestamp: DateTime<Utc>,
    /// Username (`name@realm`) or `system`.
    pub user: String,
    pub resource_type: ResourceType,
    pub resource_id: String,
    pub resource_name: String,
    /// Free-form verb: `start`, `reboot`, `node_offline`, `config_update`, ...
    pub action: String,
    pub result: ActivityResult,
    pub message: String,
}

/// `GET /activity` query string. Every filter is optional.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivityQuery {
    pub search: Option<String>,
    #[serde(default, with = "iso_millis::option")]
    pub since: Option<DateTime<Utc>>,
    pub user: Option<String>,
    pub resource_type: Option<ResourceType>,
    pub resource_id: Option<String>,
    pub action: Option<String>,
    pub result: Option<ActivityResult>,
    pub limit: Option<u32>,
}

impl ActivityQuery {
    pub const DEFAULT_LIMIT: u32 = 200;
    pub const MAX_LIMIT: u32 = 500;

    /// The requested limit, defaulted and capped at 500.
    pub fn effective_limit(&self) -> u32 {
        self.limit
            .unwrap_or(Self::DEFAULT_LIMIT)
            .clamp(1, Self::MAX_LIMIT)
    }
}
