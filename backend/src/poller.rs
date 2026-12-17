//! Background loop that refreshes the snapshot every `POLL_INTERVAL_SECS`, and records what
//! the snapshots imply: activity events for transitions and one summary sample per hour.

use std::{sync::Arc, time::Duration};

use chrono::{DateTime, DurationRound, TimeDelta, Utc};
use tokio::{
    sync::{Notify, watch},
    time::{Instant, MissedTickBehavior},
};

use crate::{
    error::{ApiErrorCode, AppError},
    metrics::MetricsProvider,
    services::events::{self, Transitions},
    snapshot::SnapshotCache,
    source::ClusterSource,
    store::repos::{ActivityRepo, NewActivity, SampleStore, SettingsRepo},
};

pub struct Poller {
    pub source: Arc<dyn ClusterSource>,
    pub metrics: Arc<dyn MetricsProvider>,
    pub cache: Arc<SnapshotCache>,
    pub settings: Arc<dyn SettingsRepo>,
    pub activity: Arc<dyn ActivityRepo>,
    pub samples: Arc<dyn SampleStore>,
    pub interval: Duration,
    /// Wakes the loop early (after a power action, a settings change).
    pub refresh_now: Arc<Notify>,
}

pub fn hour_of(t: DateTime<Utc>) -> DateTime<Utc> {
    t.duration_trunc(TimeDelta::hours(1)).unwrap_or(t)
}

impl Poller {
    /// Polls immediately, then on every tick or when notified. Stops on shutdown.
    pub async fn run(self, mut shutdown: watch::Receiver<bool>) {
        let mut ticker = tokio::time::interval(self.interval);
        ticker.set_missed_tick_behavior(MissedTickBehavior::Delay);
        let mut state = LoopState::default();
        loop {
            tokio::select! {
                _ = ticker.tick() => {}
                _ = self.refresh_now.notified() => {}
                _ = shutdown.changed() => return,
            }
            self.tick(&mut state).await;
        }
    }

    pub async fn tick(&self, st: &mut LoopState) {
        let settings = self.settings.get().await.ok();
        let timeout = Duration::from_secs(
            settings
                .as_ref()
                .map_or(10, |s| u64::from(s.connection.timeout_sec)),
        );
        let endpoint = self.source.endpoint();
        let started = Instant::now();
        let result = match tokio::time::timeout(timeout, self.source.fetch()).await {
            Ok(r) => r,
            Err(_) => Err(AppError::new(
                ApiErrorCode::Timeout,
                format!(
                    "Proxmox did not answer within {} seconds.",
                    timeout.as_secs()
                ),
            )),
        };
        let events = match result {
            Ok(data) => {
                let latency = u32::try_from(started.elapsed().as_millis()).unwrap_or(u32::MAX);
                if st.failing {
                    tracing::info!(latency_ms = latency, "cluster poll recovered");
                    st.failing = false;
                }
                let events = settings
                    .as_ref()
                    .map(|s| st.transitions.on_success(&data, &s.monitoring, &endpoint))
                    .unwrap_or_default();
                let hour = hour_of(Utc::now());
                if st.sampled_hour != Some(hour) {
                    match self.samples.record(hour, events::sample(&data)).await {
                        Ok(()) => st.sampled_hour = Some(hour),
                        Err(e) => tracing::debug!(error = %e, "summary sample not stored"),
                    }
                }
                self.cache.record_success(data, latency);
                events
            }
            Err(e) => {
                // Log transitions, not every failed tick.
                if !st.failing {
                    tracing::warn!(error = %e, "cluster poll failed");
                    st.failing = true;
                }
                self.cache.record_failure(&e);
                st.transitions.on_failure(&e, &endpoint)
            }
        };
        record_all(&*self.activity, events).await;
        // Keeps Prometheus health current for /connection (throttled inside).
        self.metrics.probe().await;
    }
}

#[derive(Default)]
pub struct LoopState {
    failing: bool,
    transitions: Transitions,
    sampled_hour: Option<DateTime<Utc>>,
}

pub async fn record_all(activity: &dyn ActivityRepo, events: Vec<NewActivity>) {
    for e in events {
        tracing::info!(action = %e.action, resource = %e.resource_id, "{}", e.message);
        if let Err(err) = activity.record(e).await {
            tracing::warn!(error = %err, "activity event not stored");
        }
    }
}
