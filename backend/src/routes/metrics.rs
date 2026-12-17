//! Chart history. Existence and liveness are checked against the snapshot first, so an
//! unknown node is a 404 and an offline one is an empty series rather than an error.

use axum::{Json, extract::State};
use serde::Deserialize;

use super::cluster::{guest_not_found, node_not_found, parse_guest_path};
use crate::{
    domain::*,
    error::{AppError, AppResult},
    extract::{Path, Query},
    state::AppState,
};

#[derive(Debug, Deserialize)]
pub struct RangeQuery {
    range: TimeRange,
}

pub async fn cluster(
    State(s): State<AppState>,
    Query(q): Query<RangeQuery>,
) -> AppResult<Json<Vec<MetricPoint>>> {
    Ok(Json(s.metrics.cluster(q.range).await?))
}

pub async fn node(
    State(s): State<AppState>,
    Path(name): Path<String>,
    Query(q): Query<RangeQuery>,
) -> AppResult<Json<Vec<MetricPoint>>> {
    let data = s.snapshot.data()?;
    let node = data.node(&name).ok_or_else(|| node_not_found(&name))?;
    if node.status != NodeStatus::Online {
        return Ok(Json(Vec::new()));
    }
    Ok(Json(s.metrics.node(&name, q.range).await?))
}

pub async fn instance(
    State(s): State<AppState>,
    Path((kind, vmid)): Path<(String, String)>,
    Query(q): Query<RangeQuery>,
) -> AppResult<Json<Vec<MetricPoint>>> {
    let (kind, vmid) = parse_guest_path(&kind, &vmid)?;
    let data = s.snapshot.data()?;
    let inst = data
        .instance(kind, vmid)
        .ok_or_else(|| guest_not_found(kind, vmid))?;
    if inst.status == InstanceStatus::Unknown {
        return Ok(Json(Vec::new()));
    }
    Ok(Json(s.metrics.instance(kind, vmid, q.range).await?))
}

#[derive(Debug, Deserialize)]
pub struct NetworkQuery {
    range: TimeRange,
    interface: Option<String>,
}

pub async fn network(
    State(s): State<AppState>,
    Query(q): Query<NetworkQuery>,
) -> AppResult<Json<Vec<MetricPoint>>> {
    let interface = q.interface.as_deref().filter(|i| !i.is_empty());
    if let Some(id) = interface {
        let data = s.snapshot.data()?;
        let iface = data.interfaces.iter().find(|i| i.id == id).ok_or_else(|| {
            AppError::not_found(format!("Network interface {id} does not exist."))
        })?;
        if iface.status == LinkStatus::Down {
            return Ok(Json(Vec::new()));
        }
    }
    Ok(Json(s.metrics.network(interface, q.range).await?))
}
