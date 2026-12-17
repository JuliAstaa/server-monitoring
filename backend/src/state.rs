use std::sync::Arc;

use sqlx::PgPool;
use tokio::sync::Notify;

use crate::{
    config::Config,
    metrics::MetricsProvider,
    routes::auth::LoginLimits,
    runtime::Runtime,
    services::{power::PowerService, settings::SettingsService},
    snapshot::SnapshotCache,
    source::ClusterSource,
    store::repos::{ActivityRepo, SampleStore, SessionRepo, UserRepo},
};

/// Shared by every handler. Cheap to clone; tests swap in fakes.
#[derive(Clone)]
pub struct AppState {
    pub config: Arc<Config>,
    pub db: PgPool,
    /// The current live clients; `source` and `metrics` below always delegate to them.
    pub runtime: Arc<Runtime>,
    pub source: Arc<dyn ClusterSource>,
    pub metrics: Arc<dyn MetricsProvider>,
    pub snapshot: Arc<SnapshotCache>,
    /// Wakes the poller for an immediate refresh.
    pub refresh: Arc<Notify>,
    pub power: Arc<PowerService>,
    pub activity: Arc<dyn ActivityRepo>,
    pub users: Arc<dyn UserRepo>,
    pub sessions: Arc<dyn SessionRepo>,
    pub login_limits: Arc<LoginLimits>,
    pub samples: Arc<dyn SampleStore>,
    pub settings: Arc<SettingsService>,
}
