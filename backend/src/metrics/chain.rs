//! Prometheus first, Proxmox RRD second, with a short cache in front.
//!
//! - Prometheus answers with data → served.
//! - Prometheus answers but has nothing for this chart (exporter not installed) → RRD.
//! - Prometheus fails → recorded for `/connection`, then RRD.
//! - Nothing configured, or everything failed → `503 metrics_unavailable` naming the cause.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, MutexGuard},
    time::{Duration, Instant},
};

use async_trait::async_trait;

use super::{MetricsProvider, prometheus::PrometheusMetrics, rrd::RrdMetrics};
use crate::{
    domain::{InstanceType, MetricPoint, TimeRange},
    error::{ApiErrorCode, AppError, AppResult},
};

/// Long enough to absorb several dashboards polling every 60 s, short enough to feel live.
const CACHE_TTL: Duration = Duration::from_secs(20);
const RATES_TTL: Duration = Duration::from_secs(10);
const PROBE_EVERY: Duration = Duration::from_secs(30);
const MAX_ENTRIES: usize = 512;

#[derive(Debug, Clone)]
enum Query {
    Cluster(TimeRange),
    Node(String, TimeRange),
    Instance(InstanceType, u32, TimeRange),
    Network(Option<String>, TimeRange),
}

async fn run(p: &dyn MetricsProvider, q: &Query) -> AppResult<Vec<MetricPoint>> {
    match q {
        Query::Cluster(r) => p.cluster(*r).await,
        Query::Node(n, r) => p.node(n, *r).await,
        Query::Instance(k, v, r) => p.instance(*k, *v, *r).await,
        Query::Network(i, r) => p.network(i.as_deref(), *r).await,
    }
}

/// rx/tx bytes per second per interface id.
type Rates = HashMap<String, (f64, f64)>;

#[derive(Default)]
struct State {
    cache: HashMap<String, (Instant, Vec<MetricPoint>)>,
    rates: Option<(Instant, Option<Rates>)>,
    prom_error: Option<String>,
    probed_at: Option<Instant>,
}

pub struct MetricsChain {
    pub prometheus: Option<Arc<PrometheusMetrics>>,
    pub rrd: Option<Arc<RrdMetrics>>,
    state: Mutex<State>,
}

impl MetricsChain {
    pub fn new(prometheus: Option<Arc<PrometheusMetrics>>, rrd: Option<Arc<RrdMetrics>>) -> Self {
        Self {
            prometheus,
            rrd,
            state: Mutex::new(State::default()),
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn prom_failed(&self, e: &AppError) {
        let msg = e.client_message();
        let mut st = self.state();
        if st.prom_error.as_deref() != Some(msg.as_str()) {
            tracing::warn!(error = %msg, "Prometheus unavailable");
        }
        st.prom_error = Some(msg);
    }

    fn prom_ok(&self) {
        let mut st = self.state();
        if st.prom_error.take().is_some() {
            tracing::info!("Prometheus reachable again");
        }
    }

    async fn get(&self, q: Query) -> AppResult<Vec<MetricPoint>> {
        let key = format!("{q:?}");
        if let Some((at, v)) = self.state().cache.get(&key)
            && at.elapsed() < CACHE_TTL
        {
            return Ok(v.clone());
        }
        let result = self.resolve(&q).await;
        if let Ok(points) = &result {
            let mut st = self.state();
            if st.cache.len() >= MAX_ENTRIES {
                st.cache.retain(|_, (at, _)| at.elapsed() < CACHE_TTL);
            }
            st.cache.insert(key, (Instant::now(), points.clone()));
        }
        result
    }

    async fn resolve(&self, q: &Query) -> AppResult<Vec<MetricPoint>> {
        let mut prom_result: Option<AppResult<Vec<MetricPoint>>> = None;
        if let Some(p) = &self.prometheus {
            match run(p.as_ref(), q).await {
                Ok(points) => {
                    self.prom_ok();
                    if !points.is_empty() || self.rrd.is_none() {
                        return Ok(points);
                    }
                    prom_result = Some(Ok(points));
                }
                Err(e) => {
                    self.prom_failed(&e);
                    prom_result = Some(Err(e));
                }
            }
        }
        if let Some(r) = &self.rrd {
            match run(r.as_ref(), q).await {
                Ok(points) => return Ok(points),
                Err(e) => {
                    tracing::debug!(error = %e, "RRD fallback failed");
                    return match prom_result {
                        // Prometheus had no data and RRD cannot help: an empty chart.
                        Some(Ok(points)) => Ok(points),
                        Some(Err(pe)) => Err(AppError::new(
                            ApiErrorCode::MetricsUnavailable,
                            format!(
                                "{} The Proxmox RRD fallback failed too: {}",
                                pe.client_message(),
                                e.client_message()
                            ),
                        )),
                        None => Err(match e.code() {
                            ApiErrorCode::MetricsUnavailable => e,
                            _ => AppError::new(
                                ApiErrorCode::MetricsUnavailable,
                                format!(
                                    "History from Proxmox (RRD) is unavailable: {}",
                                    e.client_message()
                                ),
                            ),
                        }),
                    };
                }
            }
        }
        match prom_result {
            Some(r) => r,
            None => Err(AppError::new(
                ApiErrorCode::MetricsUnavailable,
                "No metrics source is configured. Set PROMETHEUS_URL, or METRICS_RRD_FALLBACK=true to use Proxmox's own history.",
            )),
        }
    }
}

#[async_trait]
impl MetricsProvider for MetricsChain {
    async fn cluster(&self, range: TimeRange) -> AppResult<Vec<MetricPoint>> {
        self.get(Query::Cluster(range)).await
    }

    async fn node(&self, node: &str, range: TimeRange) -> AppResult<Vec<MetricPoint>> {
        self.get(Query::Node(node.to_owned(), range)).await
    }

    async fn instance(
        &self,
        kind: InstanceType,
        vmid: u32,
        range: TimeRange,
    ) -> AppResult<Vec<MetricPoint>> {
        self.get(Query::Instance(kind, vmid, range)).await
    }

    async fn network(
        &self,
        interface: Option<&str>,
        range: TimeRange,
    ) -> AppResult<Vec<MetricPoint>> {
        self.get(Query::Network(interface.map(str::to_owned), range))
            .await
    }

    fn health(&self) -> Option<String> {
        let err = self.state().prom_error.clone()?;
        Some(if self.rrd.is_some() {
            format!("{err} Charts fall back to Proxmox's own history (RRD).")
        } else {
            format!("{err} Live status still works; historical charts are unavailable.")
        })
    }

    async fn probe(&self) {
        let Some(p) = &self.prometheus else { return };
        {
            let mut st = self.state();
            if st.probed_at.is_some_and(|at| at.elapsed() < PROBE_EVERY) {
                return;
            }
            st.probed_at = Some(Instant::now());
        }
        match p.client.ping().await {
            Ok(()) => self.prom_ok(),
            Err(e) => self.prom_failed(&e),
        }
    }

    async fn interface_rates(&self) -> Option<HashMap<String, (f64, f64)>> {
        let p = self.prometheus.as_ref()?;
        if let Some((at, v)) = &self.state().rates
            && at.elapsed() < RATES_TTL
        {
            return v.clone();
        }
        let v = p.interface_rates().await;
        self.state().rates = Some((Instant::now(), v.clone()));
        v
    }
}
