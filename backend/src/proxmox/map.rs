//! Proxmox → contract. Pure functions, unit-tested with the fixtures in
//! `tests/fixtures/proxmox/`. Nothing here invents data: what Proxmox does not report is
//! omitted (optional fields) or reported as Proxmox gives it (e.g. QEMU disk usage 0).

use std::collections::HashMap;

use chrono::{DateTime, Utc};
use serde_json::Value;

use super::raw::{self, GuestConfig};
use crate::domain::*;

// ---------- small parsers ----------

/// `"32G"`, `"4M"`, `"512K"`, `"1T"`, `"1073741824"` → bytes (Proxmox units are binary).
pub fn parse_size(s: &str) -> Option<u64> {
    let s = s.trim();
    let (num, mult) = match s.char_indices().last()? {
        (i, 'K' | 'k') => (&s[..i], 1u64 << 10),
        (i, 'M' | 'm') => (&s[..i], 1 << 20),
        (i, 'G' | 'g') => (&s[..i], 1 << 30),
        (i, 'T' | 't') => (&s[..i], 1 << 40),
        _ => (s, 1),
    };
    let v: f64 = num.parse().ok()?;
    (v >= 0.0 && v.is_finite()).then(|| (v * mult as f64).round() as u64)
}

/// A Proxmox property string `"volume,key=value,flag=1"`: the positional head (if any)
/// plus the key/value pairs.
pub fn property_string(s: &str) -> (Option<&str>, HashMap<&str, &str>) {
    let mut head = None;
    let mut kv = HashMap::new();
    for (i, part) in s
        .split(',')
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .enumerate()
    {
        match part.split_once('=') {
            Some((k, v)) => {
                kv.insert(k.trim(), v.trim());
            }
            None if i == 0 => head = Some(part),
            None => {}
        }
    }
    (head, kv)
}

/// Tags are `;`-separated (older versions also used `,` or spaces).
pub fn tags(s: Option<&str>) -> Vec<String> {
    s.unwrap_or_default()
        .split([';', ',', ' '])
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(str::to_owned)
        .collect()
}

fn text(cfg: &GuestConfig, key: &str) -> Option<String> {
    match cfg.get(key)? {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(if *b { "1" } else { "0" }.to_owned()),
        _ => None,
    }
}

fn number(cfg: &GuestConfig, key: &str) -> Option<u64> {
    text(cfg, key)?
        .trim()
        .parse::<f64>()
        .ok()
        .filter(|v| *v >= 0.0)
        .map(|v| v as u64)
}

fn flag(cfg: &GuestConfig, key: &str) -> bool {
    text(cfg, key).is_some_and(|v| {
        let (head, kv) = property_string(&v);
        head == Some("1") || kv.get("enabled") == Some(&"1")
    })
}

/// Numbered keys (`net0`, `net10`, `scsi2`) in numeric order.
fn numbered<'a>(cfg: &'a GuestConfig, prefix: &str) -> Vec<(&'a str, String)> {
    let mut keys: Vec<(u32, &str)> = cfg
        .keys()
        .filter_map(|k| Some((k.strip_prefix(prefix)?.parse::<u32>().ok()?, k.as_str())))
        .collect();
    keys.sort_unstable();
    keys.into_iter()
        .filter_map(|(_, k)| Some((k, text(cfg, k)?)))
        .collect()
}

/// `ostype` → a readable OS name for the list (the guest agent's name wins when known).
pub fn os_label(ostype: &str) -> String {
    let known = match ostype {
        "l26" | "l24" => "Linux",
        "win11" => "Windows 11 / Server 2022+",
        "win10" => "Windows 10 / Server 2016–2019",
        "win8" => "Windows 8 / Server 2012",
        "win7" => "Windows 7 / Server 2008 R2",
        "wvista" | "w2k8" | "w2k3" | "w2k" | "wxp" => "Windows (legacy)",
        "solaris" => "Solaris",
        "other" | "" => "Other",
        "archlinux" => "Arch Linux",
        "opensuse" => "openSUSE",
        "nixos" => "NixOS",
        "centos" => "CentOS",
        "unmanaged" => "Unmanaged",
        _ => "",
    };
    if !known.is_empty() {
        return known.to_owned();
    }
    // debian, ubuntu, alpine, fedora, gentoo, devuan…
    let mut c = ostype.chars();
    c.next()
        .map(|f| f.to_uppercase().chain(c).collect())
        .unwrap_or_default()
}

/// `"pve-manager/8.3.2/3e76eec2"` → `"8.3.2"`.
pub fn pve_version(s: &str) -> String {
    s.split('/').nth(1).unwrap_or(s).to_owned()
}

fn ratio(v: f64) -> f64 {
    if v.is_finite() {
        v.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

fn bytes(v: f64) -> u64 {
    if v.is_finite() && v > 0.0 {
        v.round() as u64
    } else {
        0
    }
}

// ---------- nodes ----------

pub struct GuestCountsOnNode {
    pub running_vms: u32,
    pub total_vms: u32,
    pub running_lxc: u32,
    pub total_lxc: u32,
}

pub fn node(
    res: &raw::Resource,
    status: Option<&raw::NodeStatus>,
    ip: Option<&str>,
    counts: GuestCountsOnNode,
) -> ProxmoxNode {
    let online = res.status.as_deref() == Some("online");
    let name = res.node.clone().unwrap_or_default();
    let usage = |used: f64, total: f64| Usage {
        used: bytes(used),
        total: bytes(total),
    };
    let (cpu_model, swap, rootfs, load_avg, pve, kernel, cores) = match status {
        Some(s) => {
            let mut load = [0.0; 3];
            for (slot, v) in load.iter_mut().zip(&s.loadavg) {
                *slot = match v {
                    Value::Number(n) => n.as_f64().unwrap_or(0.0),
                    Value::String(t) => t.trim().parse().unwrap_or(0.0),
                    _ => 0.0,
                };
            }
            let kernel = s
                .current_kernel
                .as_ref()
                .map(|k| k.release.clone())
                .filter(|r| !r.is_empty())
                .unwrap_or_else(|| {
                    s.kversion
                        .split_whitespace()
                        .nth(1)
                        .unwrap_or_default()
                        .to_owned()
                });
            (
                s.cpuinfo.model.clone(),
                usage(s.swap.used, s.swap.total),
                usage(s.rootfs.used, s.rootfs.total),
                load,
                pve_version(&s.pveversion),
                kernel,
                s.cpuinfo.cpus,
            )
        }
        None => (
            String::new(),
            Usage::default(),
            usage(res.disk, res.maxdisk),
            [0.0; 3],
            String::new(),
            String::new(),
            0.0,
        ),
    };
    let cores = if res.maxcpu > 0.0 { res.maxcpu } else { cores };
    ProxmoxNode {
        status: if online {
            NodeStatus::Online
        } else {
            NodeStatus::Offline
        },
        ip: ip.unwrap_or_default().to_owned(),
        cpu: CpuUsage {
            usage: if online { ratio(res.cpu) } else { 0.0 },
            cores: cores as u32,
        },
        cpu_model,
        memory: if online {
            usage(res.mem, res.maxmem)
        } else {
            Usage::default()
        },
        swap,
        rootfs,
        uptime: if online { bytes(res.uptime) } else { 0 },
        load_avg,
        pve_version: pve,
        kernel,
        running_vms: counts.running_vms,
        total_vms: counts.total_vms,
        running_lxc: counts.running_lxc,
        total_lxc: counts.total_lxc,
        name,
    }
}

// ---------- guests ----------

/// What the slower refresh learned about a guest (config, agent, status/current).
#[derive(Debug, Clone, Default)]
pub struct GuestInfo {
    pub os: Option<String>,
    pub ip: Option<String>,
    pub paused: bool,
}

pub fn guest_kind(res: &raw::Resource) -> Option<InstanceType> {
    match res.kind.as_str() {
        "qemu" => Some(InstanceType::Qemu),
        "lxc" => Some(InstanceType::Lxc),
        _ => None,
    }
}

pub fn instance(
    res: &raw::Resource,
    node_online: bool,
    info: Option<&GuestInfo>,
    rates: (f64, f64),
) -> Option<Instance> {
    let kind = guest_kind(res)?;
    let vmid = res.vmid?;
    let status = match res.status.as_deref() {
        _ if !node_online => InstanceStatus::Unknown,
        Some("running") if info.is_some_and(|i| i.paused) => InstanceStatus::Paused,
        Some("running") => InstanceStatus::Running,
        Some("stopped") => InstanceStatus::Stopped,
        _ => InstanceStatus::Unknown,
    };
    let running = status == InstanceStatus::Running || status == InstanceStatus::Paused;
    Some(Instance {
        vmid,
        name: res
            .name
            .clone()
            .unwrap_or_else(|| format!("{}-{vmid}", kind.as_str())),
        kind,
        node: res.node.clone().unwrap_or_default(),
        status,
        cpu: CpuUsage {
            usage: if running { ratio(res.cpu) } else { 0.0 },
            cores: res.maxcpu.max(0.0) as u32,
        },
        memory: Usage {
            used: if running { bytes(res.mem) } else { 0 },
            total: bytes(res.maxmem),
        },
        disk: Usage {
            used: bytes(res.disk),
            total: bytes(res.maxdisk),
        },
        net_in: if running { rates.0 } else { 0.0 },
        net_out: if running { rates.1 } else { 0.0 },
        uptime: if running { bytes(res.uptime) } else { 0 },
        tags: tags(res.tags.as_deref()),
        os: info.and_then(|i| i.os.clone()).unwrap_or_default(),
        ip: info.and_then(|i| i.ip.clone()),
    })
}

// ---------- storage ----------

pub fn storage_type(plugin: &str) -> Option<StorageType> {
    Some(match plugin {
        "dir" => StorageType::Dir,
        "lvm" => StorageType::Lvm,
        "lvmthin" => StorageType::Lvmthin,
        "zfspool" => StorageType::Zfspool,
        "nfs" => StorageType::Nfs,
        "cephfs" => StorageType::Cephfs,
        "rbd" => StorageType::Rbd,
        "pbs" => StorageType::Pbs,
        _ => return None,
    })
}

/// Storage entries; shared pools (reported once per node) collapse into one `node: "*"`
/// entry, preferring a node that reports it available. Returns the pools and the plugin
/// types the contract cannot express (those pools are left out).
pub fn storage(resources: &[raw::Resource]) -> (Vec<StoragePool>, Vec<String>) {
    let mut out: Vec<StoragePool> = Vec::new();
    let mut unsupported: Vec<String> = Vec::new();
    for r in resources.iter().filter(|r| r.kind == "storage") {
        let (Some(id), Some(node)) = (r.storage.clone(), r.node.clone()) else {
            continue;
        };
        let plugin = r.plugintype.clone().unwrap_or_default();
        let Some(kind) = storage_type(&plugin) else {
            let label = format!("{id} ({plugin})");
            if !unsupported.contains(&label) {
                unsupported.push(label);
            }
            continue;
        };
        let available = r.status.as_deref() == Some("available");
        let total = bytes(r.maxdisk);
        let used = bytes(r.disk).min(total);
        let pool = StoragePool {
            node: if r.shared {
                StoragePool::SHARED_NODE.to_owned()
            } else {
                node
            },
            kind,
            content: r
                .content
                .as_deref()
                .unwrap_or_default()
                .split(',')
                .map(str::trim)
                .filter(|c| !c.is_empty())
                .map(str::to_owned)
                .collect(),
            shared: r.shared,
            total,
            used,
            available: total - used,
            status: if available {
                StorageStatus::Available
            } else {
                StorageStatus::Unavailable
            },
            id,
        };
        if r.shared
            && let Some(existing) = out.iter_mut().find(|p| p.shared && p.id == pool.id)
        {
            if existing.status == StorageStatus::Unavailable && available {
                *existing = pool;
            }
            continue;
        }
        out.push(pool);
    }
    (out, unsupported)
}

// ---------- network ----------

pub fn interface_type(kind: &str) -> Option<InterfaceType> {
    Some(match kind {
        "eth" => InterfaceType::Eth,
        "bridge" | "OVSBridge" => InterfaceType::Bridge,
        "bond" | "OVSBond" => InterfaceType::Bond,
        "vlan" | "OVSIntPort" => InterfaceType::Vlan,
        _ => return None, // alias, unknown, OVSPort
    })
}

fn word_list(s: Option<&str>) -> Option<Vec<String>> {
    let v: Vec<String> = s?.split_whitespace().map(str::to_owned).collect();
    (!v.is_empty()).then_some(v)
}

/// Rates stay 0 until node_exporter is wired in (stage 5); Proxmox does not report them.
pub fn interfaces(node: &str, raw: &[raw::NetIface], node_online: bool) -> Vec<NetworkInterface> {
    raw.iter()
        .filter_map(|i| {
            let kind = interface_type(&i.kind)?;
            let ports = match kind {
                InterfaceType::Bridge => word_list(i.bridge_ports.as_deref())
                    .or_else(|| word_list(i.ovs_ports.as_deref())),
                InterfaceType::Bond => word_list(i.slaves.as_deref()),
                InterfaceType::Vlan => word_list(i.vlan_raw_device.as_deref()),
                InterfaceType::Eth => None,
            };
            Some(NetworkInterface {
                id: format!("{node}:{}", i.iface),
                node: node.to_owned(),
                name: i.iface.clone(),
                kind,
                status: if node_online && i.active {
                    LinkStatus::Up
                } else {
                    LinkStatus::Down
                },
                cidr: i.cidr.clone().filter(|c| !c.is_empty()),
                gateway: i.gateway.clone().filter(|g| !g.is_empty()),
                ports,
                vlan_aware: (kind == InterfaceType::Bridge).then_some(i.bridge_vlan_aware),
                mtu: if i.mtu > 0.0 { i.mtu as u32 } else { 1500 },
                speed_mbps: None,
                rx_rate: 0.0,
                tx_rate: 0.0,
                comment: i
                    .comments
                    .as_deref()
                    .map(str::trim)
                    .filter(|c| !c.is_empty())
                    .map(str::to_owned),
            })
        })
        .collect()
}

// ---------- guest config ----------

#[derive(Debug, Clone)]
pub struct ParsedConfig {
    pub config: InstanceConfig,
    pub networks: Vec<NetworkInterfaceConfig>,
    pub disks: Vec<DiskConfig>,
    pub description: Option<String>,
    pub created_at: Option<DateTime<Utc>>,
    /// A static address from the config (LXC `ip=`, cloud-init `ipconfigN`), without prefix.
    pub static_ip: Option<String>,
}

const QEMU_NIC_MODELS: &[&str] = &[
    "virtio", "e1000", "e1000e", "rtl8139", "vmxnet3", "i82551", "i82557b", "i82559er", "ne2k_pci",
    "ne2k_isa", "pcnet",
];
const QEMU_DISK_BUSES: &[&str] = &["scsi", "virtio", "sata", "ide"];

fn static_address(ip: Option<&str>) -> Option<String> {
    let ip = ip?;
    (!matches!(ip, "dhcp" | "manual" | "auto" | "")).then(|| ip.to_owned())
}

fn disk(id: &str, value: &str, lxc: bool) -> Option<DiskConfig> {
    let (head, kv) = property_string(value);
    let volume = head.or_else(|| kv.get("file").copied())?;
    if kv.get("media") == Some(&"cdrom") || volume == "none" {
        return None;
    }
    let storage = match volume.split_once(':') {
        Some((store, _)) if !volume.starts_with('/') => store.to_owned(),
        _ => volume.to_owned(), // passthrough device or bind mount: the host path
    };
    let format = kv.get("format").map(|f| f.to_string()).or_else(|| {
        if lxc {
            None
        } else if volume.ends_with(".qcow2") {
            Some("qcow2".into())
        } else if volume.ends_with(".vmdk") {
            Some("vmdk".into())
        } else {
            None
        }
    });
    Some(DiskConfig {
        id: id.to_owned(),
        storage,
        size: kv.get("size").and_then(|s| parse_size(s)).unwrap_or(0),
        format,
        mount_point: if lxc {
            Some(if id == "rootfs" {
                "/".to_owned()
            } else {
                kv.get("mp")?.to_string()
            })
        } else {
            None
        },
        cache: kv.get("cache").map(|c| c.to_string()),
        ssd: kv.get("ssd").map(|v| *v == "1"),
    })
}

pub fn guest_config(kind: InstanceType, cfg: &GuestConfig, fallback_cores: u32) -> ParsedConfig {
    let lxc = kind == InstanceType::Lxc;
    let mut networks = Vec::new();
    let mut static_ip = None;
    for (key, value) in numbered(cfg, "net") {
        let (_, kv) = property_string(&value);
        let (model, mac, ip) = if lxc {
            let ip = kv.get("ip").map(|s| s.to_string());
            (
                kv.get("type").unwrap_or(&"veth").to_string(),
                kv.get("hwaddr").unwrap_or(&"").to_string(),
                ip,
            )
        } else {
            let model = QEMU_NIC_MODELS
                .iter()
                .find(|m| kv.contains_key(**m))
                .copied()
                .unwrap_or("virtio");
            let ipcfg = text(cfg, &key.replacen("net", "ipconfig", 1));
            let ip = ipcfg
                .as_deref()
                .and_then(|v| property_string(v).1.get("ip").map(|s| s.to_string()));
            (
                model.to_owned(),
                kv.get(model).unwrap_or(&"").to_string(),
                ip,
            )
        };
        if static_ip.is_none() {
            static_ip = static_address(ip.as_deref())
                .map(|ip| ip.split('/').next().unwrap_or_default().to_owned());
        }
        networks.push(NetworkInterfaceConfig {
            id: key.to_owned(),
            model,
            bridge: kv.get("bridge").unwrap_or(&"").to_string(),
            mac: mac.to_uppercase(),
            ip,
            vlan_tag: kv.get("tag").and_then(|t| t.parse().ok()),
            firewall: kv.get("firewall") == Some(&"1"),
        });
    }

    let mut disks = Vec::new();
    if lxc {
        if let Some(v) = text(cfg, "rootfs") {
            disks.extend(disk("rootfs", &v, true));
        }
        for (key, v) in numbered(cfg, "mp") {
            disks.extend(disk(key, &v, true));
        }
    } else {
        if let Some(v) = text(cfg, "efidisk0") {
            disks.extend(disk("efidisk0", &v, false));
        }
        for bus in QEMU_DISK_BUSES {
            for (key, v) in numbered(cfg, bus) {
                disks.extend(disk(key, &v, false));
            }
        }
    }

    let ostype = text(cfg, "ostype").unwrap_or_else(|| {
        if lxc {
            "unmanaged".into()
        } else {
            "other".into()
        }
    });
    let memory_mb = number(cfg, "memory").unwrap_or(512);
    let config = if lxc {
        let features = text(cfg, "features").map(|f| {
            let (_, kv) = property_string(&f);
            let mut v: Vec<String> = kv
                .iter()
                .filter(|(_, val)| **val != "0")
                .map(|(k, _)| k.to_string())
                .collect();
            v.sort();
            v
        });
        InstanceConfig {
            cores: number(cfg, "cores")
                .map(|c| c as u32)
                .unwrap_or(fallback_cores),
            sockets: 1,
            memory_mb,
            swap_mb: Some(number(cfg, "swap").unwrap_or(512)),
            balloon_mb: None,
            cpu_type: None,
            bios: None,
            machine: None,
            scsi_controller: None,
            arch: Some(text(cfg, "arch").unwrap_or_else(|| "amd64".into())),
            unprivileged: Some(flag(cfg, "unprivileged")),
            features: features.filter(|f| !f.is_empty()),
            os_type: ostype,
            on_boot: flag(cfg, "onboot"),
            protection: flag(cfg, "protection"),
            agent: None,
        }
    } else {
        InstanceConfig {
            cores: number(cfg, "cores").map(|c| c as u32).unwrap_or(1),
            sockets: number(cfg, "sockets").map(|c| c as u32).unwrap_or(1),
            memory_mb,
            swap_mb: None,
            // balloon=0 disables the device; absent means "same as memory".
            balloon_mb: number(cfg, "balloon").filter(|b| *b > 0),
            cpu_type: text(cfg, "cpu").and_then(|c| {
                property_string(&c)
                    .0
                    .map(str::to_owned)
                    .or_else(|| property_string(&c).1.get("cputype").map(|s| s.to_string()))
            }),
            bios: Some(if text(cfg, "bios").as_deref() == Some("ovmf") {
                Bios::Ovmf
            } else {
                Bios::Seabios
            }),
            machine: text(cfg, "machine"),
            scsi_controller: Some(text(cfg, "scsihw").unwrap_or_else(|| "lsi".into())),
            arch: None,
            unprivileged: None,
            features: None,
            os_type: ostype,
            on_boot: flag(cfg, "onboot"),
            protection: flag(cfg, "protection"),
            agent: Some(flag(cfg, "agent")),
        }
    };

    let created_at = text(cfg, "meta")
        .and_then(|m| {
            property_string(&m)
                .1
                .get("ctime")
                .and_then(|t| t.parse::<i64>().ok())
        })
        .and_then(|secs| DateTime::from_timestamp(secs, 0));

    ParsedConfig {
        config,
        networks,
        disks,
        description: text(cfg, "description")
            .map(|d| d.trim().to_owned())
            .filter(|d| !d.is_empty()),
        created_at,
        static_ip,
    }
}

// ---------- addresses ----------

fn usable_ipv4(ip: &str) -> bool {
    ip.parse::<std::net::Ipv4Addr>()
        .is_ok_and(|a| !a.is_loopback() && !a.is_link_local() && !a.is_unspecified())
}

/// Container-runtime and tunnel interfaces whose addresses are not how you reach the guest.
fn virtual_iface(name: &str) -> bool {
    name == "lo"
        || [
            "docker",
            "br-",
            "veth",
            "cni",
            "flannel",
            "cali",
            "vxlan",
            "kube",
            "virbr",
            "lxcbr",
            "tailscale",
            "zt",
            "wg",
        ]
        .iter()
        .any(|p| name.starts_with(p))
}

pub fn agent_ip(ifaces: &[raw::AgentIface]) -> Option<String> {
    ifaces
        .iter()
        .filter(|i| !virtual_iface(&i.name))
        .flat_map(|i| &i.ip_addresses)
        .find(|a| a.kind == "ipv4" && usable_ipv4(&a.address))
        .map(|a| a.address.clone())
}

pub fn lxc_ip(ifaces: &[raw::LxcIface]) -> Option<String> {
    ifaces
        .iter()
        .filter(|i| !virtual_iface(&i.name))
        .filter_map(|i| i.inet.as_deref()?.split('/').next())
        .find(|a| usable_ipv4(a))
        .map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture<T: serde::de::DeserializeOwned>(name: &str) -> T {
        let path = format!(
            "{}/tests/fixtures/proxmox/{name}.json",
            env!("CARGO_MANIFEST_DIR")
        );
        let text = std::fs::read_to_string(&path).unwrap();
        serde_json::from_str::<raw::Envelope<T>>(&text)
            .unwrap()
            .data
    }

    fn resources() -> Vec<raw::Resource> {
        fixture("cluster_resources")
    }

    #[test]
    fn sizes() {
        assert_eq!(parse_size("32G"), Some(32 << 30));
        assert_eq!(parse_size("4M"), Some(4 << 20));
        assert_eq!(parse_size("1.5T"), Some(3 << 39));
        assert_eq!(parse_size("1024"), Some(1024));
        assert_eq!(parse_size("big"), None);
        assert_eq!(parse_size(""), None);
    }

    #[test]
    fn tags_accept_every_separator() {
        assert_eq!(tags(Some("network;critical")), ["network", "critical"]);
        assert_eq!(tags(Some("lab windows")), ["lab", "windows"]);
        assert_eq!(tags(Some(" a, b ;;")), ["a", "b"]);
        assert!(tags(None).is_empty());
    }

    #[test]
    fn string_numbers_and_missing_fields() {
        let r = resources();
        let k8s = r.iter().find(|r| r.id == "qemu/101").unwrap();
        assert_eq!(k8s.netin, 200_000_000.0);
        assert_eq!(k8s.uptime, 86_400.0);
        let offline = r.iter().find(|r| r.id == "node/pve-04").unwrap();
        assert_eq!(offline.maxmem, 0.0);
    }

    #[test]
    fn node_with_status_and_offline_node() {
        let r = resources();
        let status: raw::NodeStatus = fixture("node_status");
        let counts = || GuestCountsOnNode {
            running_vms: 1,
            total_vms: 2,
            running_lxc: 0,
            total_lxc: 0,
        };
        let n = node(&r[0], Some(&status), Some("10.10.0.11"), counts());
        assert_eq!(n.name, "pve-01");
        assert_eq!(n.status, NodeStatus::Online);
        assert_eq!(n.cpu.cores, 32);
        assert_eq!(n.cpu_model, "AMD EPYC 7313P 16-Core Processor");
        assert_eq!(n.load_avg, [4.12, 3.87, 3.6]);
        assert_eq!(n.pve_version, "8.3.2");
        assert_eq!(n.kernel, "6.8.12-5-pve");
        assert_eq!(n.swap.total, 8 << 30);

        let off = node(&r[2], None, Some("10.10.0.14"), counts());
        assert_eq!(off.status, NodeStatus::Offline);
        assert_eq!((off.cpu.usage, off.memory.used, off.uptime), (0.0, 0, 0));
        assert_eq!(off.ip, "10.10.0.14");
    }

    #[test]
    fn guests_status_paused_unknown_and_template() {
        let r = resources();
        let find = |id: &str| r.iter().find(|x| x.id == id).unwrap();
        let paused = GuestInfo {
            paused: true,
            os: Some("Debian 12".into()),
            ip: Some("10.10.0.55".into()),
        };
        let i = instance(find("qemu/105"), true, Some(&paused), (10.0, 20.0)).unwrap();
        assert_eq!(i.status, InstanceStatus::Paused);
        assert_eq!(i.tags, ["critical", "database"]);
        assert_eq!(
            (i.os.as_str(), i.ip.as_deref()),
            ("Debian 12", Some("10.10.0.55"))
        );
        assert_eq!((i.net_in, i.net_out), (10.0, 20.0));

        let on_offline_node = instance(find("qemu/112"), false, None, (0.0, 0.0)).unwrap();
        assert_eq!(on_offline_node.status, InstanceStatus::Unknown);
        assert_eq!(on_offline_node.memory.total, 0);

        let stopped = instance(find("qemu/109"), true, None, (5.0, 5.0)).unwrap();
        assert_eq!(
            (stopped.status, stopped.net_in, stopped.uptime),
            (InstanceStatus::Stopped, 0.0, 0)
        );
        assert_eq!(stopped.os, "", "unknown until the config is read");
        assert!(stopped.ip.is_none());

        let tpl = instance(find("qemu/113"), true, None, (0.0, 0.0)).unwrap();
        assert_eq!(tpl.status, InstanceStatus::Stopped);
        assert!(instance(find("node/pve-01"), true, None, (0.0, 0.0)).is_none());
    }

    #[test]
    fn shared_storage_is_listed_once_and_unsupported_types_are_reported() {
        let (pools, unsupported) = storage(&resources());
        let ids: Vec<(&str, &str)> = pools
            .iter()
            .map(|p| (p.id.as_str(), p.node.as_str()))
            .collect();
        assert_eq!(
            ids,
            [
                ("local", "pve-01"),
                ("local-lvm", "pve-01"),
                ("local-zfs", "pve-02"),
                ("ceph-rbd", "*"),
                ("local", "pve-04")
            ]
        );
        let ceph = &pools[3];
        assert_eq!((ceph.status, ceph.shared), (StorageStatus::Available, true));
        assert_eq!(ceph.available, ceph.total - ceph.used);
        assert_eq!(pools[2].used, 1_891_136_995_574, "string numbers");
        assert_eq!(pools[1].content, ["rootdir", "images"]);
        assert_eq!(pools[4].status, StorageStatus::Unavailable);
        assert_eq!(unsupported, ["smb-iso (cifs)"]);
    }

    #[test]
    fn node_interfaces() {
        let raw: Vec<raw::NetIface> = fixture("node_network");
        let ifs = interfaces("pve-01", &raw, true);
        let names: Vec<&str> = ifs.iter().map(|i| i.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "eno1", "eno2", "eno3", "vmbr0", "vmbr1", "bond0", "vmbr0.30"
            ],
            "alias skipped"
        );
        let by = |n: &str| ifs.iter().find(|i| i.name == n).unwrap();
        assert_eq!(by("eno2").mtu, 9000);
        assert_eq!(by("eno3").status, LinkStatus::Down);
        let vmbr0 = by("vmbr0");
        assert_eq!(vmbr0.id, "pve-01:vmbr0");
        assert_eq!(vmbr0.ports.as_deref(), Some(&["eno1".to_owned()][..]));
        assert_eq!(
            (vmbr0.vlan_aware, vmbr0.comment.as_deref()),
            (Some(true), Some("LAN / guest traffic"))
        );
        assert_eq!(by("vmbr1").kind, InterfaceType::Bridge, "OVS bridge");
        assert_eq!(by("vmbr1").ports.as_deref(), Some(&["eno2".to_owned()][..]));
        assert_eq!(by("bond0").ports.as_ref().unwrap().len(), 2);
        assert!(
            interfaces("pve-04", &raw, false)
                .iter()
                .all(|i| i.status == LinkStatus::Down)
        );
    }

    #[test]
    fn qemu_config() {
        let cfg: GuestConfig = fixture("qemu_config");
        let p = guest_config(InstanceType::Qemu, &cfg, 1);
        let c = &p.config;
        assert_eq!(
            (c.cores, c.sockets, c.memory_mb, c.balloon_mb),
            (4, 1, 16384, Some(8192))
        );
        assert_eq!(c.cpu_type.as_deref(), Some("x86-64-v2-AES"));
        assert_eq!(
            (c.bios, c.machine.as_deref()),
            (Some(Bios::Seabios), Some("q35"))
        );
        assert_eq!(c.scsi_controller.as_deref(), Some("virtio-scsi-single"));
        assert_eq!((c.on_boot, c.protection, c.agent), (true, true, Some(true)));
        assert_eq!(c.os_type, "l26");

        let disks: Vec<(&str, &str, u64)> = p
            .disks
            .iter()
            .map(|d| (d.id.as_str(), d.storage.as_str(), d.size))
            .collect();
        assert_eq!(
            disks,
            [
                ("efidisk0", "ceph-rbd", 4 << 20),
                ("scsi0", "ceph-rbd", 256 << 30)
            ],
            "cdrom and unused skipped"
        );
        assert_eq!(
            (p.disks[1].cache.as_deref(), p.disks[1].ssd),
            (Some("none"), Some(true))
        );

        assert_eq!(p.networks.len(), 2);
        assert_eq!(
            (p.networks[0].model.as_str(), p.networks[0].mac.as_str()),
            ("virtio", "BC:24:11:5A:10:01")
        );
        assert_eq!(
            p.networks[0].ip.as_deref(),
            Some("10.10.0.55/24"),
            "from ipconfig0"
        );
        assert_eq!(
            (p.networks[1].vlan_tag, p.networks[1].firewall),
            (Some(20), false)
        );
        assert_eq!(p.static_ip.as_deref(), Some("10.10.0.55"));
        assert_eq!(
            p.description.as_deref(),
            Some("Primary database.\nBackups nightly.")
        );
        assert_eq!(p.created_at.unwrap().timestamp(), 1_717_000_000);
    }

    #[test]
    fn lxc_config() {
        let cfg: GuestConfig = fixture("lxc_config");
        let p = guest_config(InstanceType::Lxc, &cfg, 2);
        let c = &p.config;
        assert_eq!((c.cores, c.memory_mb, c.swap_mb), (2, 4096, Some(512)));
        assert_eq!(
            (c.arch.as_deref(), c.unprivileged),
            (Some("amd64"), Some(true))
        );
        assert_eq!(
            c.features.as_deref(),
            Some(&["keyctl".to_owned(), "nesting".to_owned()][..])
        );
        assert!(c.bios.is_none() && c.agent.is_none());
        let disks: Vec<(&str, &str, Option<&str>)> = p
            .disks
            .iter()
            .map(|d| (d.id.as_str(), d.storage.as_str(), d.mount_point.as_deref()))
            .collect();
        assert_eq!(
            disks,
            [
                ("rootfs", "local-zfs", Some("/")),
                ("mp0", "ceph-rbd", Some("/data")),
                ("mp1", "/mnt/host-share", Some("/share"))
            ]
        );
        assert_eq!(p.disks[1].size, 468 << 30);
        assert_eq!(p.networks[0].model, "veth");
        assert_eq!(p.networks[1].ip.as_deref(), Some("dhcp"));
        assert_eq!(p.static_ip.as_deref(), Some("10.10.0.56"));
        assert!(p.created_at.is_none(), "LXC has no creation time");
    }

    #[test]
    fn addresses_skip_loopback_and_container_bridges() {
        let a: raw::AgentResult<Vec<raw::AgentIface>> = fixture("agent_network");
        assert_eq!(agent_ip(&a.result).as_deref(), Some("10.10.0.55"));
        let l: Vec<raw::LxcIface> = fixture("lxc_interfaces");
        assert_eq!(lxc_ip(&l).as_deref(), Some("10.10.0.150"));
        assert_eq!(agent_ip(&[]), None);
    }

    #[test]
    fn os_labels() {
        assert_eq!(os_label("l26"), "Linux");
        assert_eq!(os_label("debian"), "Debian");
        assert_eq!(os_label("archlinux"), "Arch Linux");
        assert_eq!(os_label("win11"), "Windows 11 / Server 2022+");
    }
}
