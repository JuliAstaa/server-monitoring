//! The demo cluster as a [`ClusterSource`]. Live values (CPU, memory, network) wobble every
//! few seconds; everything else is fixed per seed.

use async_trait::async_trait;
use chrono::{DateTime, Utc};

use super::{
    random::{Rng, hash, jitter},
    seed::{self, DAY, GIB, InstanceSeed, MIB, NODES, NodeSeed},
};
use crate::{
    domain::*,
    error::{ApiErrorCode, AppError},
    source::{ClusterData, ClusterSource, InstanceExtras},
};

pub struct Guest {
    pub seed: &'static InstanceSeed,
    pub ip: String,
    /// Epoch ms; `None` when not running.
    pub boot_at: Option<i64>,
    pub disk_level: f64,
    pub created_at: DateTime<Utc>,
    pub networks: Vec<NetworkInterfaceConfig>,
    pub disks: Vec<DiskConfig>,
    pub config: InstanceConfig,
    pub description: Option<String>,
}

impl Guest {
    pub fn cpu_level(&self) -> f64 {
        self.seed.cpu_level.unwrap_or(0.1)
    }
    pub fn mem_level(&self) -> f64 {
        self.seed.mem_level.unwrap_or(0.4)
    }
    pub fn has_tag(&self, t: &str) -> bool {
        self.seed.tags.contains(&t)
    }
}

pub struct FakeCluster {
    pub guests: Vec<Guest>,
    node_boot: Vec<Option<i64>>,
    pub interfaces: Vec<NetworkInterface>,
    /// Simulated power actions (demo mode): state changes land only when the task ends.
    power: std::sync::Mutex<FakePower>,
}

#[derive(Default)]
struct FakePower {
    /// Guest → boot time (`Some` running, `None` stopped), overriding the seed.
    states: std::collections::HashMap<(InstanceType, u32), Option<i64>>,
    tasks: std::collections::HashMap<String, FakeTask>,
    seq: u32,
}

struct FakeTask {
    kind: InstanceType,
    vmid: u32,
    action: PowerAction,
    started_ms: i64,
    /// Set when the task ends with an error instead of changing state.
    failure: Option<String>,
    done: bool,
}

fn storage_for(s: &InstanceSeed) -> &'static str {
    if s.node == "pve-02" {
        return if s.kind == InstanceType::Lxc {
            "local-zfs"
        } else {
            "ceph-rbd"
        };
    }
    if s.tags.contains(&"k8s") || s.tags.contains(&"database") {
        return "ceph-rbd";
    }
    "local-lvm"
}

fn mac_for(vmid: u32, i: u32) -> String {
    let mut r = Rng::new(vmid * 31 + i);
    let mut b = || format!("{:02X}", (r.float() * 256.0) as u8);
    format!("BC:24:11:{}:{}:{}", b(), b(), b())
}

fn build_guest(s: &'static InstanceSeed, now_ms: i64) -> Guest {
    let mut r = Rng::new(hash(s.name));
    let lxc = s.kind == InstanceType::Lxc;
    let suffix = s.vmid - if lxc { 150 } else { 50 };
    let gib = |v: f64| (v * GIB).round() as u64;

    let disks = if lxc {
        let mut d = vec![DiskConfig {
            id: "rootfs".into(),
            storage: storage_for(s).into(),
            size: gib(s.disk_gib.min(32.0)),
            format: None,
            mount_point: Some("/".into()),
            cache: None,
            ssd: None,
        }];
        if s.disk_gib > 32.0 {
            d.push(DiskConfig {
                id: "mp0".into(),
                storage: "ceph-rbd".into(),
                size: gib(s.disk_gib - 32.0),
                format: None,
                mount_point: Some("/data".into()),
                cache: None,
                ssd: None,
            });
        }
        d
    } else {
        let mut d = Vec::new();
        if s.os.starts_with("Windows") {
            d.push(DiskConfig {
                id: "efidisk0".into(),
                storage: storage_for(s).into(),
                size: (4.0 * MIB) as u64,
                format: Some("raw".into()),
                mount_point: None,
                cache: None,
                ssd: None,
            });
        }
        d.push(DiskConfig {
            id: "scsi0".into(),
            storage: storage_for(s).into(),
            size: gib(s.disk_gib),
            format: Some("raw".into()),
            mount_point: None,
            cache: Some("none".into()),
            ssd: Some(true),
        });
        d
    };

    let model = if lxc { "veth" } else { "virtio" };
    let mut networks = vec![NetworkInterfaceConfig {
        id: "net0".into(),
        model: model.into(),
        bridge: "vmbr0".into(),
        mac: mac_for(s.vmid, 0),
        ip: Some(format!("10.10.0.{suffix}/24")),
        vlan_tag: s.tags.contains(&"iot").then_some(30),
        firewall: true,
    }];
    if s.tags.contains(&"database") || s.tags.contains(&"storage") {
        networks.push(NetworkInterfaceConfig {
            id: "net1".into(),
            model: model.into(),
            bridge: "vmbr1".into(),
            mac: mac_for(s.vmid, 1),
            ip: Some(format!("10.20.0.{suffix}/24")),
            vlan_tag: None,
            firewall: false,
        });
    }

    // Same draw order as the mock: boot time, disk level, creation date.
    let running = s.status == InstanceStatus::Running;
    let boot_ago_secs = if running {
        ((0.1 + r.float() * 50.0) * DAY as f64) as i64
    } else {
        0
    };
    let disk_level = s.disk_level.unwrap_or_else(|| 0.2 + r.float() * 0.4);
    let created_days = 90 + (r.float() * 400.0) as i64;
    let created_at =
        DateTime::from_timestamp_millis(now_ms - created_days * DAY * 1000).unwrap_or_default();

    let mem_mb = (s.mem_gib * 1024.0) as u64;
    let critical = s.tags.contains(&"critical");
    let config = if lxc {
        InstanceConfig {
            cores: s.cores,
            sockets: 1,
            memory_mb: mem_mb,
            swap_mb: Some(512),
            balloon_mb: None,
            cpu_type: None,
            bios: None,
            machine: None,
            scsi_controller: None,
            arch: Some("amd64".into()),
            unprivileged: Some(!s.tags.contains(&"storage")),
            features: Some(if s.tags.contains(&"devtools") {
                vec!["nesting".into(), "keyctl".into()]
            } else {
                vec!["nesting".into()]
            }),
            os_type: s.os.split(' ').next().unwrap_or_default().to_lowercase(),
            on_boot: running,
            protection: critical,
            agent: None,
        }
    } else {
        let windows = s.os.starts_with("Windows");
        InstanceConfig {
            cores: s.cores,
            sockets: 1,
            memory_mb: mem_mb,
            swap_mb: None,
            balloon_mb: (s.mem_gib >= 8.0).then_some(mem_mb / 2),
            cpu_type: Some("x86-64-v2-AES".into()),
            bios: Some(if windows { Bios::Ovmf } else { Bios::Seabios }),
            machine: Some("q35".into()),
            scsi_controller: Some("virtio-scsi-single".into()),
            arch: None,
            unprivileged: None,
            features: None,
            os_type: if windows { "win11" } else { "l26" }.into(),
            on_boot: running,
            protection: critical,
            agent: Some(true),
        }
    };

    Guest {
        seed: s,
        ip: format!("10.10.0.{suffix}"),
        boot_at: running.then_some(now_ms - boot_ago_secs * 1000),
        disk_level,
        created_at,
        networks,
        disks,
        config,
        description: s
            .tags
            .contains(&"template")
            .then(|| "Cloud-init ready Debian 12 template.".to_owned()),
    }
}

fn build_interfaces() -> Vec<NetworkInterface> {
    let mut out = Vec::new();
    for (idx, n) in NODES.iter().enumerate() {
        let octet = 11 + idx;
        let mut r = Rng::new(hash(&format!("{}net", n.name)));
        let mut rate = |base: f64| {
            if n.online {
                (base * (0.6 + r.float() * 0.8)).round()
            } else {
                0.0
            }
        };
        let status = if n.online {
            LinkStatus::Up
        } else {
            LinkStatus::Down
        };
        let iface = |name: &str, kind, mtu, rx, tx| NetworkInterface {
            id: format!("{}:{name}", n.name),
            node: n.name.into(),
            name: name.into(),
            kind,
            status,
            cidr: None,
            gateway: None,
            ports: None,
            vlan_aware: None,
            mtu,
            speed_mbps: None,
            rx_rate: rx,
            tx_rate: tx,
            comment: None,
        };
        let (rx, tx) = (rate(38e6), rate(21e6));
        out.push(NetworkInterface {
            speed_mbps: Some(10_000),
            ..iface("eno1", InterfaceType::Eth, 1500, rx, tx)
        });
        let (rx, tx) = (rate(64e6), rate(58e6));
        out.push(NetworkInterface {
            speed_mbps: Some(25_000),
            ..iface("eno2", InterfaceType::Eth, 9000, rx, tx)
        });
        let (rx, tx) = (rate(36e6), rate(20e6));
        out.push(NetworkInterface {
            cidr: Some(format!("10.10.0.{octet}/24")),
            gateway: Some("10.10.0.1".into()),
            ports: Some(vec!["eno1".into()]),
            vlan_aware: Some(true),
            comment: Some("LAN / guest traffic".into()),
            ..iface("vmbr0", InterfaceType::Bridge, 1500, rx, tx)
        });
        let (rx, tx) = (rate(62e6), rate(57e6));
        out.push(NetworkInterface {
            cidr: Some(format!("10.20.0.{octet}/24")),
            ports: Some(vec!["eno2".into()]),
            vlan_aware: Some(false),
            comment: Some("Storage / Ceph".into()),
            ..iface("vmbr1", InterfaceType::Bridge, 9000, rx, tx)
        });
        if n.name == "pve-01" {
            let (rx, tx) = (rate(1.2e6), rate(0.8e6));
            out.push(NetworkInterface {
                status: LinkStatus::Up,
                cidr: Some("10.30.0.11/24".into()),
                comment: Some("IoT VLAN".into()),
                ..iface("vmbr0.30", InterfaceType::Vlan, 1500, rx, tx)
            });
        }
    }
    out
}

impl FakeCluster {
    pub fn new(now_ms: i64) -> Self {
        FakeCluster {
            guests: seed::INSTANCES
                .iter()
                .map(|s| build_guest(s, now_ms))
                .collect(),
            node_boot: NODES
                .iter()
                .map(|n| n.online.then_some(now_ms - n.boot_ago * 1000))
                .collect(),
            interfaces: build_interfaces(),
            power: Default::default(),
        }
    }

    /// Effective status and boot time, after any completed simulated power action.
    fn power_state(&self, g: &Guest) -> (InstanceStatus, Option<i64>) {
        let key = (g.seed.kind, g.seed.vmid);
        match self
            .power
            .lock()
            .ok()
            .and_then(|p| p.states.get(&key).copied())
        {
            Some(Some(boot)) => (InstanceStatus::Running, Some(boot)),
            Some(None) => (InstanceStatus::Stopped, None),
            None => (g.seed.status, g.boot_at),
        }
    }

    pub fn guest(&self, kind: InstanceType, vmid: u32) -> Option<&Guest> {
        self.guests
            .iter()
            .find(|g| g.seed.kind == kind && g.seed.vmid == vmid)
    }

    pub fn instance(&self, g: &Guest, now_ms: i64) -> Instance {
        let s = g.seed;
        let (status, boot_at) = self.power_state(g);
        let running = status == InstanceStatus::Running;
        let mem_total = s.mem_gib * GIB;
        let disk_total = s.disk_gib * GIB;
        let net_base = if g.has_tag("storage") || g.has_tag("database") {
            9e6
        } else if g.has_tag("network") {
            4e6
        } else {
            6e5
        };
        let mut r = Rng::new(hash(&format!("{}net", s.name)));
        let (net_in, net_out) = if running {
            let i = jitter(
                &format!("{}i", s.name),
                net_base * (0.5 + r.float()),
                0.12,
                now_ms,
            );
            let o = jitter(
                &format!("{}o", s.name),
                net_base * 0.6 * (0.5 + r.float()),
                0.12,
                now_ms,
            );
            (i, o)
        } else {
            (0.0, 0.0)
        };
        Instance {
            vmid: s.vmid,
            name: s.name.into(),
            kind: s.kind,
            node: s.node.into(),
            status,
            cpu: CpuUsage {
                usage: if running {
                    jitter(&format!("{}c", s.name), g.cpu_level(), 0.25, now_ms).min(0.99)
                } else {
                    0.0
                },
                cores: s.cores,
            },
            memory: Usage {
                used: if running {
                    jitter(
                        &format!("{}m", s.name),
                        g.mem_level() * mem_total,
                        0.03,
                        now_ms,
                    )
                    .min(mem_total) as u64
                } else {
                    0
                },
                total: mem_total as u64,
            },
            disk: Usage {
                used: (g.disk_level * disk_total) as u64,
                total: disk_total as u64,
            },
            net_in,
            net_out,
            uptime: boot_at
                .map(|b| ((now_ms - b) / 1000).max(0) as u64)
                .unwrap_or(0),
            tags: s.tags.iter().map(|t| t.to_string()).collect(),
            os: s.os.into(),
            ip: Some(g.ip.clone()),
        }
    }

    fn node(&self, idx: usize, n: &NodeSeed, now_ms: i64) -> ProxmoxNode {
        let on = self.guests.iter().filter(|g| g.seed.node == n.name);
        let count = |kind, running: bool| {
            on.clone()
                .filter(|g| {
                    g.seed.kind == kind
                        && (!running || self.power_state(g).0 == InstanceStatus::Running)
                })
                .count() as u32
        };
        let usage = |used: f64, total: f64| Usage {
            used: used.round() as u64,
            total: total.round() as u64,
        };
        ProxmoxNode {
            name: n.name.into(),
            status: if n.online {
                NodeStatus::Online
            } else {
                NodeStatus::Offline
            },
            ip: n.ip.into(),
            cpu: CpuUsage {
                usage: if n.online {
                    jitter(&format!("{}cpu", n.name), n.cpu, 0.15, now_ms).min(0.99)
                } else {
                    0.0
                },
                cores: n.cores,
            },
            cpu_model: n.cpu_model.into(),
            memory: usage(
                if n.online {
                    jitter(&format!("{}mem", n.name), n.mem_used, 0.01, now_ms)
                } else {
                    0.0
                },
                n.mem_total,
            ),
            swap: usage(n.swap_used, n.swap_total),
            rootfs: usage(n.rootfs_used, n.rootfs_total),
            uptime: self.node_boot[idx]
                .map(|b| ((now_ms - b) / 1000).max(0) as u64)
                .unwrap_or(0),
            load_avg: n.load_avg,
            pve_version: n.pve_version.into(),
            kernel: n.kernel.into(),
            running_vms: count(InstanceType::Qemu, true),
            total_vms: count(InstanceType::Qemu, false),
            running_lxc: count(InstanceType::Lxc, true),
            total_lxc: count(InstanceType::Lxc, false),
        }
    }

    pub fn snapshot(&self, now_ms: i64) -> ClusterData {
        ClusterData {
            cluster_name: seed::CLUSTER_NAME.into(),
            nodes: NODES
                .iter()
                .enumerate()
                .map(|(i, n)| self.node(i, n, now_ms))
                .collect(),
            instances: self
                .guests
                .iter()
                .map(|g| self.instance(g, now_ms))
                .collect(),
            storage: seed::storage(),
            interfaces: self
                .interfaces
                .iter()
                .map(|i| NetworkInterface {
                    rx_rate: jitter(&format!("{}rx", i.id), i.rx_rate, 0.15, now_ms),
                    tx_rate: jitter(&format!("{}tx", i.id), i.tx_rate, 0.15, now_ms),
                    ..i.clone()
                })
                .collect(),
        }
    }
}

#[async_trait]
impl ClusterSource for FakeCluster {
    fn endpoint(&self) -> String {
        seed::API_ENDPOINT.to_owned()
    }

    async fn fetch(&self) -> Result<ClusterData, AppError> {
        let now = Utc::now().timestamp_millis();
        // A believable round trip, so the connection indicator does not read "0 ms".
        let latency = jitter("lat", 24.0, 0.3, now);
        tokio::time::sleep(std::time::Duration::from_millis(latency as u64)).await;
        Ok(self.snapshot(now))
    }

    async fn instance_extras(&self, instance: &Instance) -> Result<InstanceExtras, AppError> {
        let g = self.guest(instance.kind, instance.vmid).ok_or_else(|| {
            AppError::not_found(format!(
                "{} {} does not exist.",
                kind_label(instance.kind),
                instance.vmid
            ))
        })?;
        Ok(InstanceExtras {
            config: g.config.clone(),
            networks: g.networks.clone(),
            disks: g.disks.clone(),
            description: g.description.clone(),
            created_at: Some(g.created_at),
            has_metrics: !g.seed.no_metrics,
        })
    }

    async fn test_connection(&self) -> ConnectionTestResult {
        let online = NODES.iter().filter(|n| n.online).count();
        ConnectionTestResult {
            ok: true,
            latency_ms: Some(
                jitter("lat", 24.0, 0.3, Utc::now().timestamp_millis()).round() as u32,
            ),
            version: Some("8.3.2".into()),
            message: format!(
                "Connected to the demo cluster: Proxmox VE 8.3.2 ({}, {online} of {} nodes online).",
                seed::CLUSTER_NAME,
                NODES.len()
            ),
        }
    }
}

pub fn kind_label(kind: InstanceType) -> &'static str {
    match kind {
        InstanceType::Qemu => "VM",
        InstanceType::Lxc => "Container",
    }
}

/// How long a simulated task runs before Proxmox would report it stopped.
const FAKE_TASK_MS: i64 = 2_000;

#[async_trait]
impl crate::proxmox::PowerApi for FakeCluster {
    async fn power(
        &self,
        node: &str,
        kind: InstanceType,
        vmid: u32,
        action: PowerAction,
    ) -> Result<String, AppError> {
        let g = self
            .guest(kind, vmid)
            .filter(|g| g.seed.node == node)
            .ok_or_else(|| {
                AppError::not_found(format!("{} {vmid} is not on {node}.", kind_label(kind)))
            })?;
        let (status, _) = self.power_state(g);
        let running = status == InstanceStatus::Running;
        // What Proxmox itself would refuse.
        if action == PowerAction::Start && running {
            return Err(AppError::new(
                ApiErrorCode::OperationFailed,
                format!(
                    "Proxmox refused to start {} {vmid}: already running",
                    kind_label(kind)
                ),
            ));
        }
        if action != PowerAction::Start && !running {
            return Err(AppError::new(
                ApiErrorCode::OperationFailed,
                format!(
                    "Proxmox refused to {} {} {vmid}: not running",
                    action.as_str(),
                    kind_label(kind)
                ),
            ));
        }
        let now = Utc::now().timestamp_millis();
        let mut p = self
            .power
            .lock()
            .map_err(|_| AppError::internal("fake power lock poisoned"))?;
        p.seq += 1;
        let kind_tag = match (kind, action) {
            (InstanceType::Qemu, a) => format!("qm{}", a.as_str()),
            (InstanceType::Lxc, a) => format!("vz{}", a.as_str()),
        };
        let upid = format!(
            "UPID:{node}:{:08X}:{:08X}:{:08X}:{kind_tag}:{vmid}:calm@pve!dashboard:",
            0x1000 + p.seq,
            now as u32,
            (now / 1000) as u32
        );
        // The demo's "mail-gateway" cannot shut down cleanly, like in the sample activity log.
        let failure = match (vmid, action) {
            (111, PowerAction::Shutdown | PowerAction::Reboot) => Some(format!(
                "VM {vmid} qmp command 'guest-shutdown' failed - got timeout"
            )),
            (111, PowerAction::Start) => Some("start failed: QEMU exited with code 1".to_owned()),
            _ => None,
        };
        p.tasks.insert(
            upid.clone(),
            FakeTask {
                kind,
                vmid,
                action,
                started_ms: now,
                failure,
                done: false,
            },
        );
        Ok(upid)
    }

    async fn task_status(
        &self,
        _node: &str,
        upid: &str,
    ) -> Result<crate::proxmox::ProxmoxTask, AppError> {
        use crate::proxmox::ProxmoxTask;
        let now = Utc::now().timestamp_millis();
        let mut p = self
            .power
            .lock()
            .map_err(|_| AppError::internal("fake power lock poisoned"))?;
        let FakePower { states, tasks, .. } = &mut *p;
        let t = tasks
            .get_mut(upid)
            .ok_or_else(|| AppError::not_found(format!("Proxmox has no task {upid}.")))?;
        if now - t.started_ms < FAKE_TASK_MS {
            return Ok(ProxmoxTask::Running);
        }
        if let Some(err) = &t.failure {
            return Ok(ProxmoxTask::Stopped {
                exitstatus: err.clone(),
            });
        }
        if !t.done {
            t.done = true;
            let next = match t.action {
                PowerAction::Start | PowerAction::Reboot => Some(now),
                PowerAction::Shutdown | PowerAction::Stop => None,
            };
            states.insert((t.kind, t.vmid), next);
        }
        Ok(ProxmoxTask::Stopped {
            exitstatus: "OK".into(),
        })
    }

    async fn task_log_tail(
        &self,
        _node: &str,
        upid: &str,
        lines: usize,
    ) -> Result<Vec<String>, AppError> {
        let p = self
            .power
            .lock()
            .map_err(|_| AppError::internal("fake power lock poisoned"))?;
        let Some(t) = p.tasks.get(upid) else {
            return Ok(Vec::new());
        };
        let mut log = vec![format!(
            "requesting {} of {} {}",
            t.action.as_str(),
            kind_label(t.kind),
            t.vmid
        )];
        match &t.failure {
            Some(e) => log.push(format!("TASK ERROR: {e}")),
            None => log.push("TASK OK".into()),
        }
        Ok(log[log.len().saturating_sub(lines)..].to_vec())
    }
}
