//! The only state-changing calls this service makes to Proxmox: the four power actions, plus
//! reading the resulting task. Nothing here can create, delete, migrate or reconfigure.

use async_trait::async_trait;

use crate::{
    domain::{InstanceType, PowerAction},
    error::AppResult,
};

/// A Proxmox task as `GET /nodes/{node}/tasks/{upid}/status` reports it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProxmoxTask {
    Running,
    /// `exitstatus` verbatim: `"OK"` is the only success.
    Stopped {
        exitstatus: String,
    },
}

#[async_trait]
pub trait PowerApi: Send + Sync {
    /// Starts the action; returns the task's UPID.
    async fn power(
        &self,
        node: &str,
        kind: InstanceType,
        vmid: u32,
        action: PowerAction,
    ) -> AppResult<String>;
    async fn task_status(&self, node: &str, upid: &str) -> AppResult<ProxmoxTask>;
    /// The last `lines` lines of the task log (for failure details).
    async fn task_log_tail(&self, node: &str, upid: &str, lines: usize) -> AppResult<Vec<String>>;
}

/// Graceful shutdown waits this long inside Proxmox before giving up.
pub const SHUTDOWN_TIMEOUT_SECS: u32 = 180;

/// `UPID:node:pid:pstart:starttime:type:id:user:`: checked before it goes into a URL.
pub fn valid_upid(upid: &str, node: &str) -> bool {
    upid.len() <= 256
        && upid.starts_with("UPID:")
        && upid.split(':').nth(1) == Some(node)
        && upid
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || ":@!._-=".contains(c))
}

/// Percent-encodes a UPID for a path segment.
pub fn encode_segment(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 2);
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upids_are_checked_and_encoded() {
        let u = "UPID:pve-01:000A1B2C:0123ABCD:675C1A2B:qmreboot:110:calm@pve!dashboard:";
        assert!(valid_upid(u, "pve-01"));
        assert!(!valid_upid(u, "pve-02"), "must belong to the node we ask");
        assert!(!valid_upid("UPID:pve-01:../../x", "pve-01"));
        assert!(!valid_upid("pve-01:abc", "pve-01"));
        assert_eq!(encode_segment("UPID:a@b!c"), "UPID%3Aa%40b%21c");
    }
}
