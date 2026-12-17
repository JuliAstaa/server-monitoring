//! Proxmox API response shapes, kept apart from the contract DTOs. Everything is lenient:
//! fields may be missing, numbers may arrive as strings ("1500"), flags as 0/1 or "1".

use std::collections::HashMap;

use serde::{Deserialize, Deserializer};
use serde_json::Value;

/// `{ "data": ... }`, the envelope of every Proxmox response.
#[derive(Debug, Deserialize)]
pub struct Envelope<T> {
    pub data: T,
}

/// A number that may be sent as a JSON number, a numeric string, `null` or not at all.
pub fn num<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
    Ok(match Value::deserialize(d)? {
        Value::Number(n) => n.as_f64().unwrap_or(0.0),
        Value::String(s) => s.trim().parse::<f64>().unwrap_or(0.0),
        Value::Bool(b) => f64::from(u8::from(b)),
        _ => 0.0,
    })
    .map(|v| if v.is_finite() { v } else { 0.0 })
}

/// 0/1, "0"/"1", true/false.
pub fn flag<'de, D: Deserializer<'de>>(d: D) -> Result<bool, D::Error> {
    Ok(match Value::deserialize(d)? {
        Value::Bool(b) => b,
        Value::Number(n) => n.as_f64().is_some_and(|v| v != 0.0),
        Value::String(s) => matches!(s.trim(), "1" | "true" | "yes" | "on"),
        _ => false,
    })
}

/// A VMID as number or string; anything else becomes `None` (the entry is then skipped).
pub fn vmid<'de, D: Deserializer<'de>>(d: D) -> Result<Option<u32>, D::Error> {
    Ok(match Value::deserialize(d)? {
        Value::Number(n) => n.as_u64().and_then(|v| u32::try_from(v).ok()),
        Value::String(s) => s.trim().parse().ok(),
        _ => None,
    })
}

/// One entry of `GET /cluster/resources` (nodes, guests, storage; other types ignored).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Resource {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub node: Option<String>,
    pub status: Option<String>,
    pub name: Option<String>,
    #[serde(deserialize_with = "vmid")]
    pub vmid: Option<u32>,
    #[serde(deserialize_with = "num")]
    pub cpu: f64,
    #[serde(deserialize_with = "num")]
    pub maxcpu: f64,
    #[serde(deserialize_with = "num")]
    pub mem: f64,
    #[serde(deserialize_with = "num")]
    pub maxmem: f64,
    #[serde(deserialize_with = "num")]
    pub disk: f64,
    #[serde(deserialize_with = "num")]
    pub maxdisk: f64,
    #[serde(deserialize_with = "num")]
    pub netin: f64,
    #[serde(deserialize_with = "num")]
    pub netout: f64,
    #[serde(deserialize_with = "num")]
    pub uptime: f64,
    pub tags: Option<String>,
    #[serde(deserialize_with = "flag")]
    pub template: bool,
    pub storage: Option<String>,
    pub plugintype: Option<String>,
    pub content: Option<String>,
    #[serde(deserialize_with = "flag")]
    pub shared: bool,
}

/// One entry of `GET /cluster/status`: the cluster itself or a member node.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct ClusterStatusEntry {
    #[serde(rename = "type")]
    pub kind: String,
    pub name: String,
    pub ip: Option<String>,
    #[serde(deserialize_with = "flag")]
    pub online: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct UsedTotal {
    #[serde(deserialize_with = "num")]
    pub used: f64,
    #[serde(deserialize_with = "num")]
    pub total: f64,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct CpuInfo {
    pub model: String,
    #[serde(deserialize_with = "num")]
    pub cpus: f64,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct CurrentKernel {
    pub release: String,
}

/// `GET /nodes/{node}/status`.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct NodeStatus {
    #[serde(deserialize_with = "num")]
    pub cpu: f64,
    pub cpuinfo: CpuInfo,
    pub memory: UsedTotal,
    pub swap: UsedTotal,
    pub rootfs: UsedTotal,
    pub loadavg: Vec<Value>,
    #[serde(deserialize_with = "num")]
    pub uptime: f64,
    pub pveversion: String,
    pub kversion: String,
    #[serde(rename = "current-kernel")]
    pub current_kernel: Option<CurrentKernel>,
}

/// One entry of `GET /nodes/{node}/network`.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct NetIface {
    pub iface: String,
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(deserialize_with = "flag")]
    pub active: bool,
    pub cidr: Option<String>,
    pub gateway: Option<String>,
    pub bridge_ports: Option<String>,
    pub ovs_ports: Option<String>,
    pub slaves: Option<String>,
    #[serde(rename = "vlan-raw-device")]
    pub vlan_raw_device: Option<String>,
    #[serde(deserialize_with = "flag")]
    pub bridge_vlan_aware: bool,
    #[serde(deserialize_with = "num")]
    pub mtu: f64,
    pub comments: Option<String>,
}

/// `GET /nodes/{node}/{qemu|lxc}/{vmid}/config`: a flat key/value map whose keys vary
/// (`net0`, `scsi1`, `mp3`…), so it stays a map and is parsed in `map.rs`.
pub type GuestConfig = HashMap<String, Value>;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Version {
    pub version: String,
    pub release: String,
}

/// `GET /nodes/{node}/qemu/{vmid}/status/current` (only the fields we use).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct QemuStatus {
    pub status: String,
    pub qmpstatus: Option<String>,
    #[serde(deserialize_with = "flag")]
    pub agent: bool,
}

/// One entry of `GET /nodes/{node}/lxc/{vmid}/interfaces`.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct LxcIface {
    pub name: String,
    pub inet: Option<String>,
}

/// `{ "result": ... }`, the guest agent's own envelope inside `data`.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct AgentResult<T: Default> {
    pub result: T,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct AgentIface {
    pub name: String,
    #[serde(rename = "ip-addresses")]
    pub ip_addresses: Vec<AgentIp>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct AgentIp {
    #[serde(rename = "ip-address")]
    pub address: String,
    #[serde(rename = "ip-address-type")]
    pub kind: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct AgentOsInfo {
    #[serde(rename = "pretty-name")]
    pub pretty_name: Option<String>,
    pub name: Option<String>,
}

/// Like [`num`], but keeps "absent" apart from 0 (RRD rows without data have only `time`).
pub fn opt_num<'de, D: Deserializer<'de>>(d: D) -> Result<Option<f64>, D::Error> {
    Ok(match Value::deserialize(d)? {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().parse::<f64>().ok(),
        _ => None,
    }
    .filter(|v| v.is_finite()))
}

/// One row of `GET …/rrddata`. Guests report `mem`/`maxmem`, nodes `memused`/`memtotal`
/// and `rootused`/`roottotal`; rates (`netin`, `diskread`…) are already bytes per second.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct RrdPoint {
    #[serde(deserialize_with = "num")]
    pub time: f64,
    #[serde(deserialize_with = "opt_num")]
    pub cpu: Option<f64>,
    #[serde(deserialize_with = "opt_num")]
    pub maxcpu: Option<f64>,
    #[serde(deserialize_with = "opt_num")]
    pub mem: Option<f64>,
    #[serde(deserialize_with = "opt_num")]
    pub maxmem: Option<f64>,
    #[serde(deserialize_with = "opt_num")]
    pub memused: Option<f64>,
    #[serde(deserialize_with = "opt_num")]
    pub memtotal: Option<f64>,
    #[serde(deserialize_with = "opt_num")]
    pub netin: Option<f64>,
    #[serde(deserialize_with = "opt_num")]
    pub netout: Option<f64>,
    #[serde(deserialize_with = "opt_num")]
    pub disk: Option<f64>,
    #[serde(deserialize_with = "opt_num")]
    pub maxdisk: Option<f64>,
    #[serde(deserialize_with = "opt_num")]
    pub diskread: Option<f64>,
    #[serde(deserialize_with = "opt_num")]
    pub diskwrite: Option<f64>,
    #[serde(deserialize_with = "opt_num")]
    pub rootused: Option<f64>,
    #[serde(deserialize_with = "opt_num")]
    pub roottotal: Option<f64>,
}

/// `GET /nodes/{node}/tasks/{upid}/status`
#[derive(Debug, Deserialize)]
pub struct TaskStatus {
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub exitstatus: Option<String>,
}

/// One line of `GET /nodes/{node}/tasks/{upid}/log`.
#[derive(Debug, Deserialize)]
pub struct TaskLogLine {
    #[serde(default)]
    pub t: String,
}
