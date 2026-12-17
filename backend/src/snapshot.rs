//! The cached cluster state plus connection health, swapped atomically by the poller.

use std::{sync::Arc, time::Duration};

use arc_swap::ArcSwap;
use chrono::{DateTime, Utc};

use crate::{
    domain::{ConnectionState, ConnectionStatus},
    error::{ApiErrorCode, AppError},
    source::ClusterData,
};

#[derive(Debug, Clone)]
pub struct LastError {
    pub code: ApiErrorCode,
    pub message: String,
    pub at: DateTime<Utc>,
}

#[derive(Debug, Clone, Default)]
pub struct Snapshot {
    /// Last successful fetch.
    pub data: Option<Arc<ClusterData>>,
    pub fetched_at: Option<DateTime<Utc>>,
    pub latency_ms: Option<u32>,
    /// Set while the most recent poll failed; cleared by the next success.
    pub last_error: Option<LastError>,
    pub last_checked_at: Option<DateTime<Utc>>,
}

pub struct SnapshotCache {
    inner: ArcSwap<Snapshot>,
    /// How old the last good data may be before list endpoints report the error instead.
    max_staleness: Duration,
}

impl SnapshotCache {
    pub fn new(poll_interval: Duration) -> Self {
        Self {
            inner: ArcSwap::from_pointee(Snapshot::default()),
            max_staleness: poll_interval * 3,
        }
    }

    pub fn load(&self) -> Arc<Snapshot> {
        self.inner.load_full()
    }

    pub fn record_success(&self, data: ClusterData, latency_ms: u32) {
        let now = Utc::now();
        self.inner.store(Arc::new(Snapshot {
            data: Some(Arc::new(data)),
            fetched_at: Some(now),
            latency_ms: Some(latency_ms),
            last_error: None,
            last_checked_at: Some(now),
        }));
    }

    pub fn record_failure(&self, err: &AppError) {
        let now = Utc::now();
        if let AppError::Internal(detail) = err {
            tracing::error!(%detail, "internal error while polling");
        }
        let (code, message) = (err.code(), err.client_message());
        let prev = self.load();
        self.inner.store(Arc::new(Snapshot {
            last_error: Some(LastError {
                code,
                message,
                at: now,
            }),
            last_checked_at: Some(now),
            ..(*prev).clone()
        }));
    }

    /// Data for list endpoints. One failed poll is tolerated (the previous data is still
    /// recent); after that the error is reported rather than silently serving stale state.
    pub fn data(&self) -> Result<Arc<ClusterData>, AppError> {
        let snap = self.load();
        let fresh = |at: DateTime<Utc>| {
            (Utc::now() - at)
                .to_std()
                .is_ok_and(|age| age <= self.max_staleness)
        };
        match (&snap.data, snap.fetched_at, &snap.last_error) {
            (Some(data), Some(_), None) => Ok(data.clone()),
            (Some(data), Some(at), Some(_)) if fresh(at) => Ok(data.clone()),
            (_, _, Some(e)) => Err(AppError::new(e.code, e.message.clone())),
            _ => Err(AppError::new(
                ApiErrorCode::ConnectionFailed,
                "Still connecting to Proxmox. Try again in a moment.",
            )),
        }
    }

    pub fn connection_state(&self, endpoint: String) -> ConnectionState {
        let snap = self.load();
        let cluster_name = snap
            .data
            .as_ref()
            .map(|d| d.cluster_name.clone())
            .unwrap_or_default();
        let last_checked_at = snap.last_checked_at.unwrap_or_else(Utc::now);
        match &snap.last_error {
            None if snap.data.is_some() => ConnectionState {
                status: ConnectionStatus::Healthy,
                endpoint,
                cluster_name,
                latency_ms: snap.latency_ms,
                last_checked_at,
                message: None,
            },
            None => ConnectionState {
                status: ConnectionStatus::Disconnected,
                endpoint,
                cluster_name,
                latency_ms: None,
                last_checked_at,
                message: Some("Connecting to Proxmox…".to_owned()),
            },
            Some(e) => ConnectionState {
                // Unreachable = disconnected; reachable but failing (timeouts, refused token) = error.
                status: if e.code == ApiErrorCode::ConnectionFailed {
                    ConnectionStatus::Disconnected
                } else {
                    ConnectionStatus::Error
                },
                endpoint,
                cluster_name,
                latency_ms: None,
                last_checked_at,
                message: Some(e.message.clone()),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_data_yet_is_reported_as_connecting() {
        let c = SnapshotCache::new(Duration::from_secs(10));
        assert!(c.data().is_err());
        assert_eq!(
            c.connection_state("x".into()).status,
            ConnectionStatus::Disconnected
        );
    }

    #[test]
    fn one_failure_keeps_recent_data_but_reports_the_error() {
        let c = SnapshotCache::new(Duration::from_secs(10));
        c.record_success(
            ClusterData {
                cluster_name: "calm-lab".into(),
                ..Default::default()
            },
            12,
        );
        assert_eq!(
            c.connection_state("x".into()).status,
            ConnectionStatus::Healthy
        );
        c.record_failure(&AppError::new(ApiErrorCode::ConnectionFailed, "refused"));
        assert!(c.data().is_ok(), "recent data survives one failed poll");
        let state = c.connection_state("x".into());
        assert_eq!(state.status, ConnectionStatus::Disconnected);
        assert_eq!(state.message.as_deref(), Some("refused"));
        assert_eq!(state.cluster_name, "calm-lab");
    }

    #[test]
    fn stale_data_is_not_served_while_failing() {
        let c = SnapshotCache::new(Duration::from_millis(1));
        c.record_success(ClusterData::default(), 1);
        std::thread::sleep(Duration::from_millis(10));
        c.record_failure(&AppError::new(ApiErrorCode::Timeout, "slow"));
        let err = c.data().unwrap_err();
        assert!(matches!(
            err,
            AppError::Api {
                code: ApiErrorCode::Timeout,
                ..
            }
        ));
    }
}
