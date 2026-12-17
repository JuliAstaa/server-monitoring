//! Demo audit log and accounts shown while the demo cluster is active.

use chrono::{DateTime, Utc};

use super::{cluster::FakeCluster, random::Rng};
use crate::domain::*;

fn ts(now_ms: i64, mins_ago: i64) -> DateTime<Utc> {
    DateTime::from_timestamp_millis(now_ms - mins_ago * 60_000).unwrap_or_default()
}

/// Newest first.
pub fn activity(now_ms: i64, cluster: &FakeCluster) -> Vec<ActivityEvent> {
    let mut events: Vec<ActivityEvent> = Vec::new();
    let mut add = |mins: i64,
                   user: &str,
                   rt: ResourceType,
                   rid: &str,
                   rname: &str,
                   action: &str,
                   result: ActivityResult,
                   msg: String| {
        events.push(ActivityEvent {
            id: format!("evt-{}", events.len() + 1),
            timestamp: ts(now_ms, mins),
            user: user.into(),
            resource_type: rt,
            resource_id: rid.into(),
            resource_name: rname.into(),
            action: action.into(),
            result,
            message: msg,
        });
    };
    use ActivityResult::*;
    use ResourceType::*;
    add(
        4,
        "wira@pve",
        Vm,
        "110",
        "ubuntu-dev",
        "start",
        Success,
        "VM 110 started on pve-01".into(),
    );
    add(
        17,
        "ops-bot@pve",
        Lxc,
        "208",
        "jellyfin",
        "shutdown",
        Success,
        "Container 208 shut down gracefully".into(),
    );
    add(
        38,
        "system",
        Storage,
        "pve-02/local-zfs",
        "local-zfs",
        "storage_warning",
        Warning,
        "local-zfs on pve-02 is 95% full".into(),
    );
    add(
        52,
        "wira@pve",
        Vm,
        "111",
        "mail-gateway",
        "reboot",
        Failed,
        "TASK ERROR: VM 111 qmp command 'guest-shutdown' failed - got timeout".into(),
    );
    add(
        74,
        "system",
        Node,
        "pve-04",
        "pve-04",
        "node_offline",
        Failed,
        "Node pve-04 stopped responding (corosync link down)".into(),
    );
    add(
        76,
        "system",
        Connection,
        "pve-04",
        "pve-04 API",
        "connection_lost",
        Failed,
        "Lost connection to pve-04:8006".into(),
    );
    add(
        130,
        "dewi@pve",
        Lxc,
        "203",
        "prometheus",
        "reboot",
        Success,
        "Container 203 rebooted".into(),
    );
    add(
        190,
        "system",
        Storage,
        "pve-03/local-lvm",
        "local-lvm",
        "storage_warning",
        Warning,
        "local-lvm on pve-03 is 87% full".into(),
    );
    add(
        260,
        "root@pam",
        System,
        "settings",
        "Monitoring",
        "config_update",
        Info,
        "Scrape interval changed to 15s".into(),
    );

    const USERS: [&str; 4] = ["root@pam", "wira@pve", "ops-bot@pve", "dewi@pve"];
    const ACTIONS: [(&str, &str); 5] = [
        ("start", "started"),
        ("shutdown", "shut down"),
        ("reboot", "rebooted"),
        ("stop", "stopped"),
        ("backup", "backed up"),
    ];
    let mut r = Rng::new(424_242);
    let mut minutes = 300;
    for _ in 0..70 {
        minutes += 40 + (r.float() * 220.0) as i64;
        let g = &cluster.guests[r.below(cluster.guests.len())];
        let (action, verb) = ACTIONS[r.below(ACTIONS.len())];
        let failed = r.float() < 0.08;
        let lxc = g.seed.kind == InstanceType::Lxc;
        let kind = if lxc { "Container" } else { "VM" };
        let user = if action == "backup" {
            "ops-bot@pve"
        } else {
            USERS[r.below(USERS.len())]
        };
        let vmid = g.seed.vmid.to_string();
        let msg = if failed {
            format!("TASK ERROR: {kind} {vmid} {action} failed - lock timeout")
        } else {
            format!("{kind} {vmid} {verb}")
        };
        add(
            minutes,
            user,
            if lxc { Lxc } else { Vm },
            &vmid,
            g.seed.name,
            action,
            if failed { Failed } else { Success },
            msg,
        );
    }
    events
}

pub fn users(now_ms: i64) -> Vec<UserAccount> {
    let user = |id: &str, name: &str, realm, role, enabled, mins_ago: i64| UserAccount {
        id: id.into(),
        name: name.into(),
        email: format!("{}@calm-lab.local", id.split('@').next().unwrap_or(id)),
        realm,
        role,
        enabled,
        last_login: Some(ts(now_ms, mins_ago)),
    };
    vec![
        user(
            "root@pam",
            "Root",
            Realm::Pam,
            Role::Administrator,
            true,
            260,
        ),
        user(
            "wira@pve",
            "Made Wira",
            Realm::Pve,
            Role::Administrator,
            true,
            3,
        ),
        user(
            "dewi@pve",
            "Dewi Lestari",
            Realm::Pve,
            Role::Operator,
            true,
            140,
        ),
        user(
            "ops-bot@pve",
            "Ops automation",
            Realm::Pve,
            Role::Operator,
            true,
            17,
        ),
        user(
            "intern@pve",
            "Guest intern",
            Realm::Pve,
            Role::Viewer,
            false,
            60 * 24 * 21,
        ),
    ]
}
