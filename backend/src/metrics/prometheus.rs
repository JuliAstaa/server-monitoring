//! Prometheus HTTP API client (`/api/v1/query_range`, `/api/v1/query`) and the provider
//! that turns chart requests into PromQL (see `promql.rs`).

use std::{collections::HashMap, sync::Arc, time::Duration};

use async_trait::async_trait;
use serde::Deserialize;
use tokio::task::JoinSet;

use super::{
    MetricsProvider,
    promql::{self, Host, Target},
    window::{Field, Window, merge, window},
};
use crate::{
    domain::{InstanceType, InterfaceType, MetricPoint, NodeStatus, TimeRange},
    error::{ApiErrorCode, AppError, AppResult},
    snapshot::SnapshotCache,
    store::repos::SettingsRepo,
};

pub struct PromClient {
    http: reqwest::Client,
    base: String,
}

#[derive(Debug, Deserialize)]
struct PromResponse {
    status: String,
    #[serde(default)]
    data: Option<PromData>,
    #[serde(default)]
    error: Option<String>,
}

#[derive(Debug, Deserialize)]
struct PromData {
    #[serde(default)]
    result: Vec<PromSeries>,
}

#[derive(Debug, Deserialize)]
struct PromSeries {
    #[serde(default)]
    metric: HashMap<String, String>,
    /// Matrix results.
    #[serde(default)]
    values: Vec<(f64, String)>,
    /// Vector results.
    #[serde(default)]
    value: Option<(f64, String)>,
}

/// Labels plus `(epoch ms, value)` samples.
pub type Series = (HashMap<String, String>, Vec<(i64, f64)>);

fn sample(t: f64, v: &str) -> Option<(i64, f64)> {
    let v: f64 = v.parse().ok()?;
    v.is_finite().then_some(((t * 1000.0).round() as i64, v))
}

impl PromClient {
    pub fn new(base: &str, timeout: Duration) -> Result<Self, String> {
        let base = base.trim_end_matches('/').to_owned();
        reqwest::Url::parse(&base).map_err(|_| "PROMETHEUS_URL is not a valid URL.".to_owned())?;
        let http = reqwest::Client::builder()
            .timeout(timeout)
            .connect_timeout(timeout.min(Duration::from_secs(5)))
            .no_proxy()
            .user_agent(concat!("calm-infrastructure/", env!("CARGO_PKG_VERSION")))
            .build()
            .map_err(|e| format!("Could not set up the Prometheus client: {e}"))?;
        Ok(Self { http, base })
    }

    pub fn base(&self) -> &str {
        &self.base
    }

    fn unavailable(&self, why: impl std::fmt::Display) -> AppError {
        AppError::new(
            ApiErrorCode::MetricsUnavailable,
            format!("Prometheus at {} {why}", self.base),
        )
    }

    async fn call(&self, path: &str, params: &[(&str, String)]) -> AppResult<Vec<PromSeries>> {
        let mut url = reqwest::Url::parse(&format!("{}{path}", self.base))
            .map_err(|_| self.unavailable("has an invalid URL."))?;
        url.query_pairs_mut()
            .extend_pairs(params.iter().map(|(k, v)| (*k, v.as_str())));
        let res = self.http.get(url).send().await.map_err(|e| {
            if e.is_timeout() {
                self.unavailable("did not answer in time.")
            } else {
                self.unavailable("is unreachable.")
            }
        })?;
        let status = res.status();
        // Errors come back as JSON too ({"status":"error","error":"…"}), with 400/422/503.
        let body: PromResponse = match res.json().await {
            Ok(b) => b,
            Err(_) => {
                return Err(self.unavailable(format!(
                    "answered HTTP {} without a Prometheus response.",
                    status.as_u16()
                )));
            }
        };
        if body.status != "success" {
            let detail = body.error.unwrap_or_default();
            tracing::warn!(error = %detail, "Prometheus query failed");
            return Err(self.unavailable(format!("rejected the query: {detail}")));
        }
        Ok(body.data.map(|d| d.result).unwrap_or_default())
    }

    pub async fn range(&self, query: &str, w: Window) -> AppResult<Vec<Series>> {
        let params = [
            ("query", query.to_owned()),
            ("start", w.start.to_string()),
            ("end", w.end.to_string()),
            ("step", format!("{}s", w.step)),
        ];
        Ok(self
            .call("/api/v1/query_range", &params)
            .await?
            .into_iter()
            .map(|s| {
                (
                    s.metric,
                    s.values.iter().filter_map(|(t, v)| sample(*t, v)).collect(),
                )
            })
            .collect())
    }

    pub async fn instant(&self, query: &str) -> AppResult<Vec<(HashMap<String, String>, f64)>> {
        Ok(self
            .call("/api/v1/query", &[("query", query.to_owned())])
            .await?
            .into_iter()
            .filter_map(|s| {
                let (_, v) = sample(s.value.as_ref()?.0, &s.value.as_ref()?.1)?;
                Some((s.metric, v))
            })
            .collect())
    }

    /// Cheap liveness check: Prometheus evaluates `vector(1)` without touching the TSDB.
    pub async fn ping(&self) -> AppResult<()> {
        self.instant("vector(1)").await.map(|_| ())
    }
}

pub struct PrometheusMetrics {
    pub client: Arc<PromClient>,
    pub snapshot: Arc<SnapshotCache>,
    pub settings: Arc<dyn SettingsRepo>,
}

impl PrometheusMetrics {
    async fn port(&self) -> u16 {
        self.settings
            .get()
            .await
            .map(|s| s.monitoring.node_exporter_port)
            .unwrap_or(9100)
    }

    fn hosts(&self, online_only: bool) -> Vec<Host> {
        self.snapshot
            .data()
            .map(|d| {
                d.nodes
                    .iter()
                    .filter(|n| !online_only || n.status == NodeStatus::Online)
                    .map(|n| Host {
                        name: n.name.clone(),
                        ip: n.ip.clone(),
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    fn host(&self, node: &str) -> Host {
        self.hosts(false)
            .into_iter()
            .find(|h| h.name == node)
            .unwrap_or_else(|| Host {
                name: node.to_owned(),
                ip: String::new(),
            })
    }

    /// Runs every query of a chart concurrently and merges them. Fails only when all fail
    /// (an exporter that is not installed yields empty series, not errors).
    async fn run(
        &self,
        queries: Vec<(Field, String)>,
        range: TimeRange,
    ) -> AppResult<Vec<MetricPoint>> {
        let w = window(range, chrono::Utc::now().timestamp());
        let mut set = JoinSet::new();
        for (field, q) in queries {
            let client = self.client.clone();
            set.spawn(async move { (field, client.range(&q, w).await) });
        }
        let (mut ok, mut first_err) = (Vec::new(), None);
        while let Some(joined) = set.join_next().await {
            match joined {
                Ok((field, Ok(series))) => ok.push((
                    field,
                    series
                        .into_iter()
                        .next()
                        .map(|(_, v)| v)
                        .unwrap_or_default(),
                )),
                Ok((_, Err(e))) => {
                    first_err.get_or_insert(e);
                }
                Err(e) => {
                    first_err.get_or_insert(AppError::internal(e));
                }
            }
        }
        match (ok.is_empty(), first_err) {
            (true, Some(e)) => Err(e),
            _ => Ok(merge(ok)),
        }
    }
}

#[async_trait]
impl MetricsProvider for PrometheusMetrics {
    async fn cluster(&self, range: TimeRange) -> AppResult<Vec<MetricPoint>> {
        let (_, step) = range.points_and_step_secs();
        self.run(promql::queries(&Target::Cluster, step as i64), range)
            .await
    }

    async fn node(&self, node: &str, range: TimeRange) -> AppResult<Vec<MetricPoint>> {
        let (_, step) = range.points_and_step_secs();
        let (host, port) = (self.host(node), self.port().await);
        self.run(
            promql::queries(&Target::Node { host: &host, port }, step as i64),
            range,
        )
        .await
    }

    async fn instance(
        &self,
        kind: InstanceType,
        vmid: u32,
        range: TimeRange,
    ) -> AppResult<Vec<MetricPoint>> {
        let (_, step) = range.points_and_step_secs();
        self.run(
            promql::queries(&Target::Guest { kind, vmid }, step as i64),
            range,
        )
        .await
    }

    async fn network(
        &self,
        interface: Option<&str>,
        range: TimeRange,
    ) -> AppResult<Vec<MetricPoint>> {
        let (_, step) = range.points_and_step_secs();
        let port = self.port().await;
        let queries = match interface.and_then(|i| i.split_once(':')) {
            Some((node, device)) => {
                let host = self.host(node);
                promql::queries(
                    &Target::Interface {
                        host: &host,
                        port,
                        device,
                    },
                    step as i64,
                )
            }
            None => {
                let hosts = self.hosts(true);
                let devices: Vec<String> = self
                    .snapshot
                    .data()
                    .map(|d| {
                        let mut v: Vec<String> = d
                            .interfaces
                            .iter()
                            .filter(|i| i.kind == InterfaceType::Eth)
                            .map(|i| i.name.clone())
                            .collect();
                        v.sort();
                        v.dedup();
                        v
                    })
                    .unwrap_or_default();
                promql::queries(
                    &Target::AllNics {
                        hosts: &hosts,
                        port,
                        devices: &devices,
                    },
                    step as i64,
                )
            }
        };
        self.run(queries, range).await
    }

    async fn interface_rates(&self) -> Option<HashMap<String, (f64, f64)>> {
        let hosts = self.hosts(true);
        if hosts.is_empty() {
            return None;
        }
        let port = self.port().await;
        let mut out: HashMap<String, (f64, f64)> = HashMap::new();
        for (rx, q) in promql::live_nic_rates(&hosts, port) {
            let Ok(rows) = self.client.instant(&q).await else {
                return None;
            };
            for (labels, v) in rows {
                let (Some(instance), Some(device)) = (labels.get("instance"), labels.get("device"))
                else {
                    continue;
                };
                let host = instance
                    .rsplit_once(':')
                    .map_or(instance.as_str(), |(h, _)| h);
                let Some(node) = hosts.iter().find(|h| h.name == host || h.ip == host) else {
                    continue;
                };
                let e = out.entry(format!("{}:{device}", node.name)).or_default();
                if rx { e.0 = v } else { e.1 = v }
            }
        }
        Some(out)
    }
}
