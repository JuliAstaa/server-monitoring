//! PromQL for each chart. Guest and node series come from prometheus-pve-exporter (label
//! `id="qemu/100"`, `id="node/pve-01"`); node NICs and disks from node_exporter.
//!
//! Every pve-exporter selector is wrapped in `max by (id)`, so a cluster scraped through
//! several nodes (each target reporting every guest) is not double counted.
//! `pve_cpu_usage_ratio` is already a 0..1 share of the allocated cores (it is Proxmox's
//! own `cpu` field), so it is used as is.

use super::window::Field;
use crate::domain::InstanceType;

/// Escapes a literal for a regex inside a double-quoted PromQL string (`.` → `\\.`).
pub fn regex_literal(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if r".+*?()|[]{}^$\".contains(c) {
            out.push_str(r"\\");
        }
        if c == '"' {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// A node_exporter target: the node's name and IP, either of which may be the scrape host.
#[derive(Debug, Clone)]
pub struct Host {
    pub name: String,
    pub ip: String,
}

/// `instance=~"(pve-01|10\\.10\\.0\\.11)(:9100)?"` (several hosts are OR-ed together).
pub fn instance_matcher(hosts: &[Host], port: u16) -> String {
    let names: Vec<String> = hosts
        .iter()
        .flat_map(|h| [h.name.as_str(), h.ip.as_str()])
        .filter(|s| !s.is_empty())
        .map(regex_literal)
        .collect();
    format!(r#"instance=~"({})(:{port})?""#, names.join("|"))
}

/// Physical NICs and whole disks, so bridges, taps, bonds and partitions are not counted twice.
const PHYSICAL_NICS: &str =
    r#"device!~"lo|veth.+|tap.+|fw.+|vmbr.+|bond.+|.+\\..+|docker.+|br-.+|ovs.+""#;
const WHOLE_DISKS: &str = r#"device=~"sd[a-z]+|vd[a-z]+|xvd[a-z]+|nvme[0-9]+n[0-9]+""#;

pub enum Target<'a> {
    Cluster,
    Node {
        host: &'a Host,
        port: u16,
    },
    Guest {
        kind: InstanceType,
        vmid: u32,
    },
    Interface {
        host: &'a Host,
        port: u16,
        device: &'a str,
    },
    AllNics {
        hosts: &'a [Host],
        port: u16,
        devices: &'a [String],
    },
}

fn pve(metric: &str, id: &str) -> String {
    format!(r#"max by (id) ({metric}{{{id}}})"#)
}

fn pve_rate(metric: &str, id: &str, window: i64) -> String {
    format!(r#"max by (id) (rate({metric}{{{id}}}[{window}s]))"#)
}

/// The rate window: at least 5 minutes, and never shorter than one step.
pub fn rate_window(step: i64) -> i64 {
    step.max(300)
}

pub fn queries(target: &Target<'_>, step: i64) -> Vec<(Field, String)> {
    let w = rate_window(step);
    match target {
        Target::Guest { kind, vmid } => {
            let id = format!(r#"id="{}/{vmid}""#, kind.as_str());
            vec![
                (Field::Cpu, pve("pve_cpu_usage_ratio", &id)),
                (
                    Field::Memory,
                    format!(
                        "{} / {}",
                        pve("pve_memory_usage_bytes", &id),
                        pve("pve_memory_size_bytes", &id)
                    ),
                ),
                (Field::NetIn, pve_rate("pve_network_receive_bytes", &id, w)),
                (
                    Field::NetOut,
                    pve_rate("pve_network_transmit_bytes", &id, w),
                ),
                (
                    Field::Disk,
                    format!(
                        "{} / {}",
                        pve("pve_disk_usage_bytes", &id),
                        pve("pve_disk_size_bytes", &id)
                    ),
                ),
                (Field::DiskRead, pve_rate("pve_disk_read_bytes", &id, w)),
                (Field::DiskWrite, pve_rate("pve_disk_write_bytes", &id, w)),
            ]
        }
        Target::Node { host, port } => {
            let id = format!(r#"id="node/{}""#, host.name);
            let inst = instance_matcher(std::slice::from_ref(*host), *port);
            vec![
                (Field::Cpu, pve("pve_cpu_usage_ratio", &id)),
                (
                    Field::Memory,
                    format!(
                        "{} / {}",
                        pve("pve_memory_usage_bytes", &id),
                        pve("pve_memory_size_bytes", &id)
                    ),
                ),
                (
                    Field::Disk,
                    format!(
                        "{} / {}",
                        pve("pve_disk_usage_bytes", &id),
                        pve("pve_disk_size_bytes", &id)
                    ),
                ),
                (
                    Field::NetIn,
                    format!(
                        "sum(rate(node_network_receive_bytes_total{{{inst},{PHYSICAL_NICS}}}[{w}s]))"
                    ),
                ),
                (
                    Field::NetOut,
                    format!(
                        "sum(rate(node_network_transmit_bytes_total{{{inst},{PHYSICAL_NICS}}}[{w}s]))"
                    ),
                ),
                (
                    Field::DiskRead,
                    format!("sum(rate(node_disk_read_bytes_total{{{inst},{WHOLE_DISKS}}}[{w}s]))"),
                ),
                (
                    Field::DiskWrite,
                    format!(
                        "sum(rate(node_disk_written_bytes_total{{{inst},{WHOLE_DISKS}}}[{w}s]))"
                    ),
                ),
            ]
        }
        Target::Cluster => {
            let nodes = r#"id=~"node/.+""#;
            let guests = r#"id=~"(qemu|lxc)/.+""#;
            let sum_ratio = |used: &str, size: &str| {
                format!("sum({}) / sum({})", pve(used, nodes), pve(size, nodes))
            };
            vec![
                (
                    Field::Cpu,
                    format!(
                        "sum({} * {}) / sum({})",
                        pve("pve_cpu_usage_ratio", nodes),
                        pve("pve_cpu_usage_limit", nodes),
                        pve("pve_cpu_usage_limit", nodes)
                    ),
                ),
                (
                    Field::Memory,
                    sum_ratio("pve_memory_usage_bytes", "pve_memory_size_bytes"),
                ),
                (
                    Field::Disk,
                    sum_ratio("pve_disk_usage_bytes", "pve_disk_size_bytes"),
                ),
                (
                    Field::NetIn,
                    format!("sum({})", pve_rate("pve_network_receive_bytes", guests, w)),
                ),
                (
                    Field::NetOut,
                    format!("sum({})", pve_rate("pve_network_transmit_bytes", guests, w)),
                ),
                (
                    Field::DiskRead,
                    format!("sum({})", pve_rate("pve_disk_read_bytes", guests, w)),
                ),
                (
                    Field::DiskWrite,
                    format!("sum({})", pve_rate("pve_disk_write_bytes", guests, w)),
                ),
            ]
        }
        Target::Interface { host, port, device } => {
            let sel = format!(
                r#"{},device="{}""#,
                instance_matcher(std::slice::from_ref(*host), *port),
                device.replace('"', "")
            );
            vec![
                (
                    Field::NetIn,
                    format!("sum(rate(node_network_receive_bytes_total{{{sel}}}[{w}s]))"),
                ),
                (
                    Field::NetOut,
                    format!("sum(rate(node_network_transmit_bytes_total{{{sel}}}[{w}s]))"),
                ),
            ]
        }
        Target::AllNics {
            hosts,
            port,
            devices,
        } => {
            let dev = if devices.is_empty() {
                PHYSICAL_NICS.to_owned()
            } else {
                let list: Vec<String> = devices.iter().map(|d| regex_literal(d)).collect();
                format!(r#"device=~"{}""#, list.join("|"))
            };
            let sel = format!("{},{dev}", instance_matcher(hosts, *port));
            vec![
                (
                    Field::NetIn,
                    format!("sum(rate(node_network_receive_bytes_total{{{sel}}}[{w}s]))"),
                ),
                (
                    Field::NetOut,
                    format!("sum(rate(node_network_transmit_bytes_total{{{sel}}}[{w}s]))"),
                ),
            ]
        }
    }
}

/// Instant queries for the live NIC rates on the network page (label `device` per series).
pub fn live_nic_rates(hosts: &[Host], port: u16) -> [(bool, String); 2] {
    let inst = instance_matcher(hosts, port);
    [
        (
            true,
            format!(r#"rate(node_network_receive_bytes_total{{{inst},device!="lo"}}[2m])"#),
        ),
        (
            false,
            format!(r#"rate(node_network_transmit_bytes_total{{{inst},device!="lo"}}[2m])"#),
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn host() -> Host {
        Host {
            name: "pve-01".into(),
            ip: "10.10.0.11".into(),
        }
    }

    #[test]
    fn escaping() {
        assert_eq!(regex_literal("10.10.0.11"), r"10\\.10\\.0\\.11");
        assert_eq!(regex_literal("vmbr0.30"), r"vmbr0\\.30");
        assert_eq!(regex_literal("pve-01"), "pve-01");
        assert_eq!(
            instance_matcher(&[host()], 9100),
            r#"instance=~"(pve-01|10\\.10\\.0\\.11)(:9100)?""#
        );
    }

    #[test]
    fn guest_queries_dedupe_by_id() {
        let q = queries(
            &Target::Guest {
                kind: InstanceType::Qemu,
                vmid: 100,
            },
            60,
        );
        assert_eq!(q.len(), 7);
        assert_eq!(
            q[0].1,
            r#"max by (id) (pve_cpu_usage_ratio{id="qemu/100"})"#
        );
        assert_eq!(
            q[2].1,
            r#"max by (id) (rate(pve_network_receive_bytes{id="qemu/100"}[300s]))"#
        );
        assert!(q[1].1.contains("pve_memory_size_bytes"));
    }

    #[test]
    fn week_rates_average_over_a_whole_step() {
        let q = queries(
            &Target::Guest {
                kind: InstanceType::Lxc,
                vmid: 200,
            },
            7200,
        );
        assert!(q[2].1.contains("[7200s]"));
        assert!(q[2].1.contains(r#"id="lxc/200""#));
    }

    #[test]
    fn cluster_cpu_is_weighted_by_cores() {
        let q = queries(&Target::Cluster, 60);
        assert!(q[0].1.starts_with("sum(max by (id) (pve_cpu_usage_ratio{id=~\"node/.+\"}) * max by (id) (pve_cpu_usage_limit"));
    }

    #[test]
    fn interface_and_all_nics() {
        let h = host();
        let q = queries(
            &Target::Interface {
                host: &h,
                port: 9100,
                device: "vmbr0",
            },
            60,
        );
        assert_eq!(
            q[0].1,
            r#"sum(rate(node_network_receive_bytes_total{instance=~"(pve-01|10\\.10\\.0\\.11)(:9100)?",device="vmbr0"}[300s]))"#
        );
        let hosts = [
            h.clone(),
            Host {
                name: "pve-02".into(),
                ip: "10.10.0.12".into(),
            },
        ];
        let q = queries(
            &Target::AllNics {
                hosts: &hosts,
                port: 9100,
                devices: &["eno1".into(), "eno2".into()],
            },
            60,
        );
        assert!(
            q[0].1.contains(r#"device=~"eno1|eno2""#)
                && q[0].1.contains("pve-02|10\\\\.10\\\\.0\\\\.12")
        );
    }
}
