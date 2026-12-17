//! Wiring: picks the cluster source, metrics provider and repositories from the config.

use std::{sync::Arc, time::Duration};

use chrono::Utc;
use secrecy::{ExposeSecret, SecretString};
use sqlx::PgPool;
use tokio::{
    sync::{Notify, watch},
    task::JoinHandle,
};

use crate::{
    config::Config,
    domain::AppSettings,
    fake::{self, FakeCluster, FakeMetrics},
    metrics::{
        MetricsProvider, Unavailable,
        chain::MetricsChain,
        prometheus::{PromClient, PrometheusMetrics},
        rrd::RrdMetrics,
    },
    poller::Poller,
    proxmox::{ClientOptions, HttpProxmox, PowerApi, ProxmoxApi, ProxmoxSource},
    runtime::{Live, Runtime, SwitchMetrics, SwitchSource},
    services::{
        power::PowerService,
        settings::{SettingsService, defaults_from_config},
    },
    snapshot::SnapshotCache,
    source::{ClusterSource, Unconfigured},
    state::AppState,
    store::{
        pg::{self, PgActivity, PgSamples, PgSessions, PgSettings, PgTasks, PgUsers},
        repos::{
            ActivityRepo, MemoryActivity, MemorySamples, MemorySettingsStore, MemoryTasks,
            MemoryUsers, NoSessions, SampleStore, SessionRepo, SettingsRepo, SettingsStore,
            TaskRepo, UserRepo,
        },
    },
};

struct Stores {
    activity: Arc<dyn ActivityRepo>,
    users: Arc<dyn UserRepo>,
    sessions: Arc<dyn SessionRepo>,
    tasks: Arc<dyn TaskRepo>,
    samples: Arc<dyn SampleStore>,
    settings: Arc<dyn SettingsStore>,
}

pub fn build_state(config: Config, db: PgPool) -> AppState {
    let snapshot = Arc::new(SnapshotCache::new(config.poll_interval));
    let now = Utc::now().timestamp_millis();
    // Demo mode keeps everything in memory (nothing touches the database); live mode
    // persists to PostgreSQL.
    let fake_cluster = config.proxmox.fake.then(|| Arc::new(FakeCluster::new(now)));
    let stores = match &fake_cluster {
        Some(cluster) => Stores {
            activity: Arc::new(MemoryActivity::new(fake::demo::activity(now, cluster))),
            users: Arc::new(MemoryUsers(fake::demo::users(now))),
            sessions: Arc::new(NoSessions),
            tasks: Arc::new(MemoryTasks::default()),
            samples: Arc::new(MemorySamples::default()),
            settings: Arc::new(MemorySettingsStore::default()),
        },
        None => Stores {
            activity: Arc::new(PgActivity(db.clone())),
            users: Arc::new(PgUsers(db.clone())),
            sessions: Arc::new(PgSessions(db.clone())),
            tasks: Arc::new(PgTasks(db.clone())),
            samples: Arc::new(PgSamples::new(db.clone())),
            settings: Arc::new(PgSettings(db.clone())),
        },
    };
    let Stores {
        activity,
        users,
        sessions,
        tasks,
        samples,
        settings: store,
    } = stores;
    let settings = Arc::new(SettingsService::new(&config, store, activity.clone()));
    let live = match fake_cluster {
        Some(cluster) => Live {
            source: cluster.clone(),
            metrics: Arc::new(FakeMetrics {
                cluster: cluster.clone(),
            }),
            api: None,
            power: Some(cluster),
        },
        None => {
            // Until the stored row is loaded, the environment is the configuration.
            let secret = Ok(config
                .proxmox
                .token_secret
                .clone()
                .filter(|s| !s.expose_secret().trim().is_empty()));
            let repo: Arc<dyn SettingsRepo> = settings.clone();
            build_live(
                &config,
                &defaults_from_config(&config),
                secret,
                &snapshot,
                &repo,
            )
        }
    };
    let runtime = Runtime::new(live);
    let refresh = Arc::new(Notify::new());
    let power = PowerService::new(
        tasks,
        activity.clone(),
        runtime.clone(),
        snapshot.clone(),
        refresh.clone(),
        config.read_only,
        config.task_poll_interval,
    );

    AppState {
        snapshot,
        config: Arc::new(config),
        db,
        source: Arc::new(SwitchSource(runtime.clone())),
        metrics: Arc::new(SwitchMetrics(runtime.clone())),
        runtime,
        refresh,
        power,
        activity,
        users,
        sessions,
        login_limits: Default::default(),
        samples,
        settings,
    }
}

/// The live Proxmox source and metrics chain for the given (effective) settings.
pub fn build_live(
    config: &Config,
    settings: &AppSettings,
    secret: Result<Option<SecretString>, String>,
    snapshot: &Arc<SnapshotCache>,
    settings_repo: &Arc<dyn SettingsRepo>,
) -> Live {
    let (source, api, power) = live_source(config, settings, secret);
    let metrics = live_metrics(config, settings, api.clone(), snapshot, settings_repo);
    Live {
        source,
        metrics,
        api,
        power,
    }
}

/// Prometheus (if `PROMETHEUS_URL` is set) with the Proxmox RRD as fallback (if
/// `METRICS_RRD_FALLBACK` and Proxmox is configured).
fn live_metrics(
    config: &Config,
    current: &AppSettings,
    api: Option<Arc<dyn ProxmoxApi>>,
    snapshot: &Arc<SnapshotCache>,
    settings: &Arc<dyn SettingsRepo>,
) -> Arc<dyn MetricsProvider> {
    let timeout = Duration::from_secs(u64::from(current.connection.timeout_sec));
    let url = current.monitoring.prometheus_url.trim();
    let prometheus =
        (!url.is_empty())
            .then_some(url)
            .and_then(|url| match PromClient::new(url, timeout) {
                Ok(client) => Some(Arc::new(PrometheusMetrics {
                    client: Arc::new(client),
                    snapshot: snapshot.clone(),
                    settings: settings.clone(),
                })),
                Err(reason) => {
                    tracing::warn!(%reason, "Prometheus not available");
                    None
                }
            });
    let rrd = api.filter(|_| config.metrics_rrd_fallback).map(|api| {
        Arc::new(RrdMetrics {
            api,
            snapshot: snapshot.clone(),
        })
    });
    tracing::info!(
        prometheus = prometheus.is_some(),
        rrd_fallback = rrd.is_some(),
        "metrics sources"
    );
    if prometheus.is_none() && rrd.is_none() {
        return Arc::new(Unavailable {
            reason:
                "Historical charts need Prometheus (Settings → Monitoring, or PROMETHEUS_URL) or a \
                     working Proxmox connection with METRICS_RRD_FALLBACK=true."
                    .into(),
        });
    }
    Arc::new(MetricsChain::new(prometheus, rrd))
}

/// The Proxmox source, or an explanation of what is missing. Never fails startup: the API
/// stays up and `/connection` tells the user what to fix.
type LiveSource = (
    Arc<dyn ClusterSource>,
    Option<Arc<dyn ProxmoxApi>>,
    Option<Arc<dyn PowerApi>>,
);

fn live_source(
    config: &Config,
    current: &AppSettings,
    secret: Result<Option<SecretString>, String>,
) -> LiveSource {
    let c = &current.connection;
    let api_url = Some(c.api_url.trim().to_owned()).filter(|u| !u.is_empty());
    let unconfigured = |reason: String| -> LiveSource {
        tracing::warn!(%reason, "Proxmox source not available");
        let source: Arc<dyn ClusterSource> = Arc::new(Unconfigured {
            endpoint: api_url.clone(),
            reason,
        });
        (source, None, None)
    };
    let secret = match secret {
        Ok(s) => s,
        Err(reason) => return unconfigured(reason),
    };
    let token_id = Some(c.token_id.trim().to_owned()).filter(|t| !t.is_empty());
    let missing: Vec<&str> = [
        ("API URL (PROXMOX_API_URL)", api_url.is_none()),
        ("token ID (PROXMOX_TOKEN_ID)", token_id.is_none()),
        ("token secret (PROXMOX_TOKEN_SECRET)", secret.is_none()),
    ]
    .into_iter()
    .filter_map(|(name, absent)| absent.then_some(name))
    .collect();
    let (Some(api_url), Some(token_id), Some(token_secret)) = (api_url.clone(), token_id, secret)
    else {
        return unconfigured(format!(
            "Proxmox is not configured yet: set the {} in Settings → Connection or backend/.env, \
             or PROXMOX_FAKE=true for the demo cluster.",
            missing.join(", ")
        ));
    };
    let ca_pem = match &config.proxmox.ca_cert {
        Some(path) => match std::fs::read(path) {
            Ok(pem) => Some(pem),
            Err(e) => {
                return unconfigured(format!("PROXMOX_CA_CERT ({path}) could not be read: {e}."));
            }
        },
        None => None,
    };
    if !c.verify_tls {
        tracing::warn!(
            "Proxmox TLS verification is OFF (Settings → Connection); prefer PROXMOX_CA_CERT"
        );
    }
    match HttpProxmox::new(ClientOptions {
        api_url,
        token_id,
        token_secret,
        ca_pem,
        verify_tls: c.verify_tls,
        timeout: Duration::from_secs(u64::from(c.timeout_sec)),
    }) {
        Ok(client) => {
            let client = Arc::new(client);
            let api: Arc<dyn ProxmoxApi> = client.clone();
            (
                Arc::new(ProxmoxSource::new(api.clone())),
                Some(api),
                Some(client),
            )
        }
        Err(reason) => unconfigured(reason),
    }
}

/// Background work: poller, settings hydration + client rebuilds, retention. All stop when
/// `shutdown` flips.
pub fn spawn_background(
    state: &AppState,
    shutdown: watch::Receiver<bool>,
    migrations: Option<JoinHandle<()>>,
) -> Vec<JoinHandle<()>> {
    let poller = Poller {
        source: state.source.clone(),
        metrics: state.metrics.clone(),
        cache: state.snapshot.clone(),
        settings: state.settings.clone(),
        activity: state.activity.clone(),
        samples: state.samples.clone(),
        interval: state.config.poll_interval,
        refresh_now: state.refresh.clone(),
    };
    let mut tasks = vec![tokio::spawn(poller.run(shutdown.clone()))];
    tasks.push(tokio::spawn(settings_task(
        state.clone(),
        shutdown.clone(),
        migrations,
    )));
    if !state.config.proxmox.fake {
        tasks.push(tokio::spawn(retention_task(state.clone(), shutdown)));
    }
    tasks
}

/// Loads the stored settings once the database is ready, then rebuilds the clients whenever
/// a connection-relevant setting changes.
async fn settings_task(
    s: AppState,
    mut shutdown: watch::Receiver<bool>,
    migrations: Option<JoinHandle<()>>,
) {
    if let Some(m) = migrations {
        tokio::select! {
            _ = m => {}
            _ = shutdown.changed() => return,
        }
    }
    let mut changes = s.settings.subscribe();
    loop {
        match s.settings.hydrate().await {
            Ok(()) => break,
            Err(e) => tracing::warn!(error = %e, "settings not loaded yet; retrying in 10s"),
        }
        tokio::select! {
            _ = tokio::time::sleep(Duration::from_secs(10)) => {}
            _ = shutdown.changed() => return,
        }
    }
    // Tasks a restart interrupted: follow them to their real outcome.
    match s.power.resume().await {
        Ok(0) => {}
        Ok(n) => tracing::info!(tasks = n, "resumed unfinished power actions"),
        Err(e) => tracing::warn!(error = %e, "could not resume unfinished tasks"),
    }
    if s.config.proxmox.fake {
        return;
    }
    let repo: Arc<dyn SettingsRepo> = s.settings.clone();
    // Hydration may already have changed the connection (stored row differs from env).
    let mut pending = changes.has_changed().unwrap_or(false);
    loop {
        if pending {
            changes.mark_unchanged();
            let current = s
                .settings
                .get()
                .await
                .unwrap_or_else(|_| defaults_from_config(&s.config));
            let secret = s.settings.token_secret().await;
            tracing::info!(endpoint = %current.connection.api_url, "connection settings changed; reconnecting");
            s.runtime
                .replace(build_live(&s.config, &current, secret, &s.snapshot, &repo));
            s.refresh.notify_one();
        }
        tokio::select! {
            r = changes.changed() => if r.is_err() { return },
            _ = shutdown.changed() => return,
        }
        // `changed()` has marked the value seen; that it returned is the signal.
        pending = true;
    }
}

/// Daily: drop activity and summary samples past their retention.
async fn retention_task(s: AppState, mut shutdown: watch::Receiver<bool>) {
    let mut next = tokio::time::Instant::now() + Duration::from_secs(60);
    loop {
        tokio::select! {
            _ = tokio::time::sleep_until(next) => {}
            _ = shutdown.changed() => return,
        }
        next += Duration::from_secs(24 * 3600);
        match pg::prune(
            &s.db,
            s.config.activity_retention_days,
            s.config.summary_retention_days,
        )
        .await
        {
            Ok((a, smp)) => {
                tracing::info!(activity = a, samples = smp, "retention: old rows removed")
            }
            Err(e) => tracing::warn!(error = %e, "retention job failed; retrying tomorrow"),
        }
    }
}

/// For tests: fill the snapshot once, synchronously, instead of running the poller.
pub async fn poll_once(state: &AppState) {
    let started = std::time::Instant::now();
    match state.source.fetch().await {
        Ok(data) => state.snapshot.record_success(
            data,
            u32::try_from(started.elapsed().as_millis()).unwrap_or(u32::MAX),
        ),
        Err(e) => state.snapshot.record_failure(&e),
    }
}

pub const SHUTDOWN_GRACE: Duration = Duration::from_secs(5);
