//! Live state, served from the snapshot cache (never a Proxmox call per request).

use axum::{Json, extract::State};
use serde::Deserialize;

use crate::{
    domain::*,
    error::{AppError, AppResult},
    extract::{Path, Query},
    fake::cluster::kind_label,
    services::summary,
    state::AppState,
    store::repos::SettingsRepo as _,
};

/// Proxmox health from the snapshot; a healthy cluster with a failing metrics backend
/// reads as `error` with a message naming Prometheus (live data keeps working).
pub async fn connection(State(s): State<AppState>) -> Json<ConnectionState> {
    let mut state = s.snapshot.connection_state(s.source.endpoint());
    if state.status == ConnectionStatus::Healthy
        && let Some(problem) = s.metrics.health()
    {
        state.status = ConnectionStatus::Error;
        state.message = Some(problem);
    }
    Json(state)
}

pub async fn summary(State(s): State<AppState>) -> AppResult<Json<ClusterSummary>> {
    let data = s.snapshot.data()?;
    let settings = s.settings.get().await?;
    let day_ago = crate::poller::hour_of(chrono::Utc::now()) - chrono::TimeDelta::hours(24);
    // Trends are a nicety: a database hiccup must not break the overview.
    let past = match tokio::time::timeout(std::time::Duration::from_secs(1), s.samples.at(day_ago))
        .await
    {
        Ok(Ok(found)) => found,
        Ok(Err(e)) => {
            tracing::debug!(error = %e, "no summary sample");
            None
        }
        Err(_) => None,
    };
    let trends = crate::services::events::trends(crate::services::events::sample(&data), past);
    Ok(Json(summary::summarize(
        &data,
        &settings.monitoring,
        trends,
    )))
}

pub async fn nodes(State(s): State<AppState>) -> AppResult<Json<Vec<ProxmoxNode>>> {
    Ok(Json(s.snapshot.data()?.nodes.clone()))
}

pub async fn node(
    State(s): State<AppState>,
    Path(name): Path<String>,
) -> AppResult<Json<ProxmoxNode>> {
    let data = s.snapshot.data()?;
    data.node(&name)
        .cloned()
        .map(Json)
        .ok_or_else(|| node_not_found(&name))
}

pub fn node_not_found(name: &str) -> AppError {
    AppError::not_found(format!("Node {name} does not exist."))
}

#[derive(Debug, Deserialize)]
pub struct InstanceFilter {
    #[serde(rename = "type")]
    kind: Option<InstanceType>,
    node: Option<String>,
    status: Option<InstanceStatus>,
}

pub async fn instances(
    State(s): State<AppState>,
    Query(f): Query<InstanceFilter>,
) -> AppResult<Json<Vec<Instance>>> {
    let data = s.snapshot.data()?;
    let node = f.node.as_deref().filter(|n| !n.is_empty());
    Ok(Json(
        data.instances
            .iter()
            .filter(|i| f.kind.is_none_or(|k| i.kind == k))
            .filter(|i| node.is_none_or(|n| i.node == n))
            .filter(|i| f.status.is_none_or(|st| i.status == st))
            .cloned()
            .collect(),
    ))
}

/// `/instances/{type}/{vmid}`: anything that does not parse names nothing, hence 404.
pub fn parse_guest_path(kind: &str, vmid: &str) -> AppResult<(InstanceType, u32)> {
    match (kind.parse::<InstanceType>(), vmid.parse::<u32>()) {
        (Ok(k), Ok(v)) => Ok((k, v)),
        (Ok(k), Err(_)) => Err(AppError::not_found(format!(
            "{} {vmid} does not exist.",
            kind_label(k)
        ))),
        _ => Err(AppError::not_found(format!(
            "Nothing exists at /instances/{kind}/{vmid}."
        ))),
    }
}

pub fn guest_not_found(kind: InstanceType, vmid: u32) -> AppError {
    AppError::not_found(format!("{} {vmid} does not exist.", kind_label(kind)))
}

pub async fn instance(
    State(s): State<AppState>,
    Path((kind, vmid)): Path<(String, String)>,
) -> AppResult<Json<InstanceDetail>> {
    let (kind, vmid) = parse_guest_path(&kind, &vmid)?;
    let data = s.snapshot.data()?;
    let instance = data
        .instance(kind, vmid)
        .cloned()
        .ok_or_else(|| guest_not_found(kind, vmid))?;
    let extras = s.source.instance_extras(&instance).await?;
    Ok(Json(InstanceDetail {
        instance,
        config: extras.config,
        networks: extras.networks,
        disks: extras.disks,
        description: extras.description,
        created_at: extras.created_at,
        has_metrics: extras.has_metrics,
    }))
}

pub async fn storage(State(s): State<AppState>) -> AppResult<Json<Vec<StoragePool>>> {
    Ok(Json(s.snapshot.data()?.storage.clone()))
}

/// Interfaces from the snapshot, with live rates from node_exporter when Prometheus has them.
pub async fn network_interfaces(
    State(s): State<AppState>,
) -> AppResult<Json<Vec<NetworkInterface>>> {
    let mut list = s.snapshot.data()?.interfaces.clone();
    if let Some(rates) = s.metrics.interface_rates().await {
        for i in list.iter_mut().filter(|i| i.status == LinkStatus::Up) {
            if let Some(&(rx, tx)) = rates.get(&i.id) {
                (i.rx_rate, i.tx_rate) = (rx.max(0.0), tx.max(0.0));
            }
        }
    }
    Ok(Json(list))
}
