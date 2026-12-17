//! `ClusterSource` backed by the Proxmox API.
//!
//! Every poll: `/cluster/resources`, `/cluster/status`, `/nodes/{n}/status` for online
//! nodes. Every `SLOW_REFRESH` (and on the first poll): node networks, guest configs (OS
//! type, static IP), QEMU `status/current` (paused, agent) and, where available, the
//! guest agent / LXC interfaces for addresses. A failure of one of those per-node or
//! per-guest calls never fails the poll; the item just keeps its last known values.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, MutexGuard},
    time::{Duration, Instant},
};

use async_trait::async_trait;
use tokio::{sync::Semaphore, task::JoinSet};

use super::{api::ProxmoxApi, map, rates::RateTracker, raw};
use crate::{
    domain::*,
    error::{ApiErrorCode, AppError, AppResult},
    source::{ClusterData, ClusterSource, InstanceExtras},
};

const SLOW_REFRESH: Duration = Duration::from_secs(60);
const DETAIL_TTL: Duration = Duration::from_secs(10);
/// Concurrent per-guest calls during the slow refresh.
const FAN_OUT: usize = 6;

type GuestKey = (InstanceType, u32);

#[derive(Default)]
struct State {
    rates: RateTracker,
    slow_at: Option<Instant>,
    guests: HashMap<GuestKey, map::GuestInfo>,
    configs: HashMap<GuestKey, map::ParsedConfig>,
    networks: HashMap<String, Vec<raw::NetIface>>,
    details: HashMap<GuestKey, (Instant, map::ParsedConfig)>,
    unsupported_storage: Vec<String>,
}

pub struct ProxmoxSource {
    api: Arc<dyn ProxmoxApi>,
    started: Instant,
    state: Mutex<State>,
}

impl ProxmoxSource {
    pub fn new(api: Arc<dyn ProxmoxApi>) -> Self {
        Self {
            api,
            started: Instant::now(),
            state: Mutex::new(State::default()),
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        // The state is a cache; a panic elsewhere must not take the API down with it.
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn slow_refresh_due(&self) -> bool {
        self.state()
            .slow_at
            .is_none_or(|at| at.elapsed() >= SLOW_REFRESH)
    }

    /// Node networks and per-guest details. Runs with bounded concurrency.
    async fn slow_refresh(&self, resources: &[raw::Resource], online: &[String]) {
        let sem = Arc::new(Semaphore::new(FAN_OUT));

        let mut nets = JoinSet::new();
        for node in online {
            let (api, node, sem) = (self.api.clone(), node.clone(), sem.clone());
            nets.spawn(async move {
                let _permit = sem.acquire_owned().await;
                (node.clone(), api.node_network(&node).await)
            });
        }

        let mut guests = JoinSet::new();
        for r in resources {
            let (Some(kind), Some(vmid), Some(node)) = (map::guest_kind(r), r.vmid, r.node.clone())
            else {
                continue;
            };
            if !online.contains(&node) {
                continue;
            }
            let running = r.status.as_deref() == Some("running");
            let fallback_cores = r.maxcpu.max(1.0) as u32;
            let (api, sem) = (self.api.clone(), sem.clone());
            guests.spawn(async move {
                let _permit = sem.acquire_owned().await;
                let parsed = api
                    .guest_config(&node, kind, vmid)
                    .await
                    .ok()
                    .map(|c| map::guest_config(kind, &c, fallback_cores));
                let mut info = map::GuestInfo {
                    os: parsed.as_ref().map(|p| map::os_label(&p.config.os_type)),
                    ip: parsed.as_ref().and_then(|p| p.static_ip.clone()),
                    paused: false,
                };
                if running {
                    match kind {
                        InstanceType::Qemu => {
                            let agent_configured = parsed
                                .as_ref()
                                .is_some_and(|p| p.config.agent == Some(true));
                            if let Ok(st) = api.qemu_status(&node, vmid).await {
                                info.paused = st.qmpstatus.as_deref() == Some("paused");
                            }
                            // The agent only answers while the guest runs it; errors are normal.
                            if agent_configured && !info.paused {
                                if let Ok(os) = api.agent_osinfo(&node, vmid).await {
                                    info.os = os.pretty_name.or(os.name).or(info.os);
                                }
                                if let Ok(ifaces) = api.agent_network(&node, vmid).await {
                                    info.ip = map::agent_ip(&ifaces).or(info.ip);
                                }
                            }
                        }
                        InstanceType::Lxc if info.ip.is_none() => {
                            if let Ok(ifaces) = api.lxc_interfaces(&node, vmid).await {
                                info.ip = map::lxc_ip(&ifaces);
                            }
                        }
                        InstanceType::Lxc => {}
                    }
                }
                ((kind, vmid), info, parsed)
            });
        }

        let mut net_results = Vec::new();
        while let Some(joined) = nets.join_next().await {
            if let Ok((node, res)) = joined {
                match res {
                    Ok(list) => net_results.push((node, list)),
                    Err(e) => tracing::debug!(node, error = %e, "node network not refreshed"),
                }
            }
        }
        let mut guest_results = Vec::new();
        while let Some(joined) = guests.join_next().await {
            if let Ok(r) = joined {
                guest_results.push(r);
            }
        }

        let mut st = self.state();
        for (node, list) in net_results {
            st.networks.insert(node, list);
        }
        for (key, info, parsed) in guest_results {
            // Keep the last known OS/IP when this round could not read them.
            let prev = st.guests.remove(&key).unwrap_or_default();
            st.guests.insert(
                key,
                map::GuestInfo {
                    os: info.os.or(prev.os),
                    ip: info.ip.or(prev.ip),
                    paused: info.paused,
                },
            );
            if let Some(p) = parsed {
                st.configs.insert(key, p);
            }
        }
        st.slow_at = Some(Instant::now());
    }
}

#[async_trait]
impl ClusterSource for ProxmoxSource {
    fn endpoint(&self) -> String {
        self.api.endpoint()
    }

    async fn fetch(&self) -> Result<ClusterData, AppError> {
        let (resources, status) =
            tokio::join!(self.api.cluster_resources(), self.api.cluster_status());
        let resources = resources?;
        // A standalone node answers /cluster/status too; treat a failure as "no extra info".
        let status = status.unwrap_or_else(|e| {
            tracing::debug!(error = %e, "cluster status unavailable");
            Vec::new()
        });

        let node_res: Vec<&raw::Resource> = resources
            .iter()
            .filter(|r| r.kind == "node" && r.node.is_some())
            .collect();
        let online: Vec<String> = node_res
            .iter()
            .filter(|r| r.status.as_deref() == Some("online"))
            .filter_map(|r| r.node.clone())
            .collect();

        let mut statuses = JoinSet::new();
        for node in &online {
            let (api, node) = (self.api.clone(), node.clone());
            statuses.spawn(async move { (node.clone(), api.node_status(&node).await) });
        }
        if self.slow_refresh_due() {
            self.slow_refresh(&resources, &online).await;
        }
        let mut node_status: HashMap<String, raw::NodeStatus> = HashMap::new();
        while let Some(joined) = statuses.join_next().await {
            match joined {
                Ok((node, Ok(s))) => {
                    node_status.insert(node, s);
                }
                Ok((node, Err(e))) => tracing::debug!(node, error = %e, "node status unavailable"),
                Err(_) => {}
            }
        }

        let cluster_name = status
            .iter()
            .find(|e| e.kind == "cluster")
            .map(|e| e.name.clone())
            .or_else(|| node_res.first().and_then(|r| r.node.clone()))
            .unwrap_or_default();
        let ips: HashMap<&str, &str> = status
            .iter()
            .filter(|e| e.kind == "node")
            .filter_map(|e| Some((e.name.as_str(), e.ip.as_deref()?)))
            .collect();

        let now = self.started.elapsed().as_secs_f64();
        let mut st = self.state();
        let mut instances = Vec::new();
        for r in resources.iter().filter(|r| map::guest_kind(r).is_some()) {
            let node_online = r.node.as_ref().is_some_and(|n| online.contains(n));
            let (Some(kind), Some(vmid)) = (map::guest_kind(r), r.vmid) else {
                continue;
            };
            let rates = st.rates.update(&r.id, r.netin, r.netout, now);
            if let Some(i) = map::instance(r, node_online, st.guests.get(&(kind, vmid)), rates) {
                instances.push(i);
            }
        }
        instances.sort_by_key(|i| (i.vmid, i.kind.as_str()));
        let ids: Vec<String> = resources.iter().map(|r| r.id.clone()).collect();
        st.rates.retain(|k| ids.iter().any(|id| id == k));

        let nodes = node_res
            .iter()
            .map(|r| {
                let name = r.node.as_deref().unwrap_or_default();
                let on = instances.iter().filter(|i| i.node == name);
                let count = |kind: InstanceType, running: bool| {
                    on.clone()
                        .filter(|i| {
                            i.kind == kind && (!running || i.status == InstanceStatus::Running)
                        })
                        .count() as u32
                };
                map::node(
                    r,
                    node_status.get(name),
                    ips.get(name).copied(),
                    map::GuestCountsOnNode {
                        running_vms: count(InstanceType::Qemu, true),
                        total_vms: count(InstanceType::Qemu, false),
                        running_lxc: count(InstanceType::Lxc, true),
                        total_lxc: count(InstanceType::Lxc, false),
                    },
                )
            })
            .collect::<Vec<_>>();
        let mut nodes = nodes;
        nodes.sort_by(|a, b| a.name.cmp(&b.name));

        let (storage, unsupported) = map::storage(&resources);
        if unsupported != st.unsupported_storage {
            if !unsupported.is_empty() {
                tracing::info!(pools = ?unsupported, "storage types the dashboard cannot show yet are left out");
            }
            st.unsupported_storage = unsupported;
        }

        let mut interfaces = Vec::new();
        for n in &nodes {
            if let Some(list) = st.networks.get(&n.name) {
                interfaces.extend(map::interfaces(
                    &n.name,
                    list,
                    n.status == NodeStatus::Online,
                ));
            }
        }

        Ok(ClusterData {
            cluster_name,
            nodes,
            instances,
            storage,
            interfaces,
        })
    }

    async fn instance_extras(&self, instance: &Instance) -> Result<InstanceExtras, AppError> {
        let key = (instance.kind, instance.vmid);
        let cached = {
            let st = self.state();
            st.details
                .get(&key)
                .filter(|(at, _)| at.elapsed() < DETAIL_TTL)
                .map(|(_, p)| p.clone())
        };
        let parsed = match cached {
            Some(p) => p,
            None => {
                let fresh: AppResult<map::ParsedConfig> = if instance.status
                    == InstanceStatus::Unknown
                {
                    Err(AppError::new(
                        crate::error::ApiErrorCode::ConnectionFailed,
                        format!("Node {} is offline.", instance.node),
                    ))
                } else {
                    self.api
                        .guest_config(&instance.node, instance.kind, instance.vmid)
                        .await
                        .map(|c| map::guest_config(instance.kind, &c, instance.cpu.cores.max(1)))
                        // The guest is in the snapshot, so "not found" here means it moved or
                        // vanished since the last poll: say that, rather than "does not exist".
                        .map_err(|e| match e.code() {
                            ApiErrorCode::NotFound => AppError::new(
                                ApiErrorCode::Unknown,
                                format!(
                                    "Proxmox did not return the configuration of {} {} on {}. It may have just been \
                                     migrated or removed; try again in a few seconds.",
                                    if instance.kind == InstanceType::Qemu { "VM" } else { "container" },
                                    instance.vmid,
                                    instance.node
                                ),
                            ),
                            _ => e,
                        })
                };
                let mut st = self.state();
                match fresh {
                    Ok(p) => {
                        st.details.insert(key, (Instant::now(), p.clone()));
                        st.configs.insert(key, p.clone());
                        p
                    }
                    // Offline node or a transient error: the configuration seen last is still
                    // the best answer (the page also shows the guest's unknown status).
                    Err(e) => st.configs.get(&key).cloned().ok_or(e)?,
                }
            }
        };
        Ok(InstanceExtras {
            config: parsed.config,
            networks: parsed.networks,
            disks: parsed.disks,
            description: parsed.description,
            created_at: parsed.created_at,
            // Charts come from Prometheus/RRD (stage 5); a template never has any.
            has_metrics: !instance.tags.iter().any(|t| t == "template")
                && instance.status != InstanceStatus::Unknown,
        })
    }

    async fn test_connection(&self) -> ConnectionTestResult {
        let started = Instant::now();
        let (version, status) = tokio::join!(self.api.version(), self.api.cluster_status());
        let latency = u32::try_from(started.elapsed().as_millis()).unwrap_or(u32::MAX);
        match version {
            Ok(v) => {
                let nodes: Vec<&raw::ClusterStatusEntry> = status
                    .as_deref()
                    .unwrap_or_default()
                    .iter()
                    .filter(|e| e.kind == "node")
                    .collect();
                let cluster = status
                    .as_deref()
                    .unwrap_or_default()
                    .iter()
                    .find(|e| e.kind == "cluster")
                    .map(|e| e.name.clone());
                let online = nodes.iter().filter(|n| n.online).count();
                let scope = match cluster {
                    Some(name) => format!(" ({name}, {online} of {} nodes online)", nodes.len()),
                    None if nodes.len() == 1 => " (standalone node)".to_owned(),
                    None => String::new(),
                };
                ConnectionTestResult {
                    ok: true,
                    latency_ms: Some(latency),
                    version: Some(v.version.clone()),
                    message: format!("Connected to Proxmox VE {}{scope}.", v.version),
                }
            }
            Err(e) => ConnectionTestResult {
                ok: false,
                latency_ms: None,
                version: None,
                message: e.client_message(),
            },
        }
    }
}
