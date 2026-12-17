use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use async_trait::async_trait;
use secrecy::{ExposeSecret, SecretString};
use tokio::sync::{Mutex, RwLock, watch};

use crate::{
    config::Config,
    domain::*,
    error::{ApiErrorCode, AppError, AppResult},
    security::crypto::MasterKey,
    store::repos::{ActivityRepo, NewActivity, SecretWrite, SettingsRepo, SettingsStore},
};

/// First-start settings, seeded from the environment (spec: env seeds the `settings` row;
/// afterwards the stored row wins). The secret itself is never part of `AppSettings`.
pub fn defaults_from_config(c: &Config) -> AppSettings {
    let fake = c.proxmox.fake;
    AppSettings {
        general: GeneralSettings {
            display_name: if fake {
                "Calm Lab"
            } else {
                "Calm Infrastructure"
            }
            .into(),
            landing_page: LandingPage::Overview,
            refresh_interval_sec: 15,
            timezone: "UTC".into(),
            date_format: DateFormat::Relative,
        },
        connection: ConnectionSettings {
            api_url: if fake {
                crate::fake::seed::API_ENDPOINT.into()
            } else {
                c.proxmox.api_url.clone().unwrap_or_default()
            },
            token_id: c.proxmox.token_id.clone().unwrap_or_default(),
            has_token_secret: c
                .proxmox
                .token_secret
                .as_ref()
                .is_some_and(|s| !s.expose_secret().is_empty()),
            verify_tls: c.proxmox.verify_tls,
            timeout_sec: c.upstream_timeout.as_secs() as u32,
        },
        monitoring: MonitoringSettings {
            prometheus_url: c.prometheus_url.clone().unwrap_or_default(),
            scrape_interval_sec: 15,
            node_exporter_port: 9100,
            retention_days: 30,
            cpu_warn_pct: 85,
            memory_warn_pct: 85,
            storage_warn_pct: 85,
            storage_critical_pct: 95,
        },
        notifications: NotificationSettings {
            email: false,
            webhook: false,
            webhook_url: String::new(),
            events: NotificationEvents {
                node_offline: true,
                storage_warning: true,
                operation_failed: true,
                connection_lost: true,
                instance_state_change: false,
            },
        },
    }
}

/// Recursively lays `stored` over `base`, so a row written by an older version (missing
/// newer fields) still loads, with defaults for what it lacks.
fn overlay(base: &mut serde_json::Value, stored: serde_json::Value) {
    match (base, stored) {
        (serde_json::Value::Object(b), serde_json::Value::Object(s)) => {
            for (k, v) in s {
                match b.get_mut(&k) {
                    Some(slot) => overlay(slot, v),
                    None => {
                        b.insert(k, v);
                    }
                }
            }
        }
        (slot, v) => *slot = v,
    }
}

struct Current {
    settings: AppSettings,
    sealed: Option<(Vec<u8>, Vec<u8>)>,
}

/// The effective settings: seeded from the environment, then the stored row wins (except the
/// token secret, where `PROXMOX_TOKEN_SECRET` always wins). Reads are served from memory.
pub struct SettingsService {
    store: Arc<dyn SettingsStore>,
    activity: Arc<dyn ActivityRepo>,
    key: Option<MasterKey>,
    env_secret: Option<SecretString>,
    current: RwLock<Current>,
    writes: Mutex<()>,
    hydrated: AtomicBool,
    /// Bumped when anything the Proxmox/Prometheus clients are built from changes.
    changed: watch::Sender<u64>,
}

/// Connection-relevant fields: a change here means the clients must be rebuilt.
fn connection_key(s: &AppSettings) -> (String, String, bool, u32, String) {
    (
        s.connection.api_url.clone(),
        s.connection.token_id.clone(),
        s.connection.verify_tls,
        s.connection.timeout_sec,
        s.monitoring.prometheus_url.clone(),
    )
}

impl SettingsService {
    pub fn new(
        config: &Config,
        store: Arc<dyn SettingsStore>,
        activity: Arc<dyn ActivityRepo>,
    ) -> Self {
        let env_secret = config
            .proxmox
            .token_secret
            .clone()
            .filter(|s| !s.expose_secret().trim().is_empty());
        // Already validated in `Config::from_env`.
        let key = config
            .master_key
            .as_ref()
            .and_then(|k| MasterKey::from_base64(k).ok());
        Self {
            store,
            activity,
            key,
            env_secret,
            current: RwLock::new(Current {
                settings: defaults_from_config(config),
                sealed: None,
            }),
            writes: Mutex::new(()),
            hydrated: AtomicBool::new(false),
            changed: watch::Sender::new(0),
        }
    }

    pub fn subscribe(&self) -> watch::Receiver<u64> {
        self.changed.subscribe()
    }

    pub fn is_hydrated(&self) -> bool {
        self.hydrated.load(Ordering::Acquire)
    }

    fn has_secret(&self, sealed: &Option<(Vec<u8>, Vec<u8>)>) -> bool {
        self.env_secret.is_some() || sealed.is_some()
    }

    /// Loads the stored row, or seeds it from the environment on first start.
    pub async fn hydrate(&self) -> AppResult<()> {
        let _w = self.writes.lock().await;
        let before = connection_key(&self.current.read().await.settings);
        let stored = self.store.load().await?;
        let mut cur = self.current.write().await;
        match stored {
            None => {
                self.store.save(&cur.settings, SecretWrite::Keep).await?;
                tracing::info!("settings seeded from the environment");
            }
            Some(row) => {
                let mut merged = serde_json::to_value(&cur.settings).unwrap_or_default();
                overlay(&mut merged, row.data);
                match serde_json::from_value::<AppSettings>(merged) {
                    Ok(s) if s.validate().is_ok() => cur.settings = s,
                    Ok(_) | Err(_) => {
                        tracing::error!(
                            "stored settings are invalid; using the environment defaults until saved again"
                        )
                    }
                }
                cur.sealed = row.sealed;
            }
        }
        cur.settings.connection.has_token_secret = self.has_secret(&cur.sealed);
        let after = connection_key(&cur.settings);
        let secret_stored = cur.sealed.is_some();
        drop(cur);
        self.hydrated.store(true, Ordering::Release);
        if before != after || (secret_stored && self.env_secret.is_none()) {
            self.changed.send_modify(|v| *v += 1);
        }
        Ok(())
    }

    /// The token secret to use: the environment's, else the stored one decrypted.
    pub async fn token_secret(&self) -> Result<Option<SecretString>, String> {
        if let Some(s) = &self.env_secret {
            return Ok(Some(s.clone()));
        }
        let cur = self.current.read().await;
        match (&cur.sealed, &self.key) {
            (None, _) => Ok(None),
            (Some(_), None) => Err("A token secret is stored but CALM_MASTER_KEY is not set, so it cannot be decrypted.".into()),
            (Some((ct, nonce)), Some(key)) => key.open(ct, nonce).map(Some),
        }
    }

    /// `PATCH /settings`. `actor` is recorded in the activity log.
    pub async fn update(&self, update: SettingsUpdate, actor: &str) -> AppResult<AppSettings> {
        let _w = self.writes.lock().await;
        if !self.is_hydrated() {
            drop(_w);
            self.hydrate().await.map_err(|_| {
                AppError::new(
                    ApiErrorCode::ConnectionFailed,
                    "The database is unreachable, so settings cannot be saved right now.",
                )
            })?;
            return Box::pin(self.update(update, actor)).await;
        }
        let before = self.current.read().await.settings.clone();
        let mut next = before.clone();
        next.apply(&update);
        next.validate().map_err(AppError::invalid)?;

        let secret = match &update.token_secret {
            None => SecretWrite::Keep,
            Some(s) if s.expose_secret().trim().is_empty() => {
                return Err(AppError::invalid("The token secret cannot be empty."));
            }
            Some(_) if self.env_secret.is_some() => {
                return Err(AppError::new(
                    ApiErrorCode::OperationFailed,
                    "PROXMOX_TOKEN_SECRET is set in the server environment and always takes precedence. \
                     Remove it there to manage the secret from Settings.",
                ));
            }
            Some(s) => {
                let key = self.key.as_ref().ok_or_else(|| {
                    AppError::new(
                        ApiErrorCode::OperationFailed,
                        "The server has no CALM_MASTER_KEY, so it cannot store a token secret. \
                         Set it in backend/.env (openssl rand -base64 32) and restart.",
                    )
                })?;
                SecretWrite::Set(
                    key.seal(&SecretString::from(s.expose_secret().trim().to_owned()))
                        .map_err(AppError::internal)?,
                )
            }
        };
        let secret_changed = matches!(secret, SecretWrite::Set(_));
        self.store.save(&next, secret).await?;

        let mut cur = self.current.write().await;
        if secret_changed {
            // Re-read the sealed pair so memory matches what was stored.
            cur.sealed = self.store.load().await?.and_then(|r| r.sealed);
        }
        next.connection.has_token_secret = self.has_secret(&cur.sealed);
        cur.settings = next.clone();
        drop(cur);

        let mut changed = AppSettings::changed_fields(&before, &next);
        changed.retain(|f| f != "connection.hasTokenSecret");
        if secret_changed {
            changed.push("connection.tokenSecret".into());
        }
        if !changed.is_empty() {
            if before.connection.verify_tls && !next.connection.verify_tls {
                tracing::warn!("TLS verification for Proxmox was turned OFF in Settings");
            }
            let message = format!("Settings updated: {}", changed.join(", "));
            if let Err(e) = self
                .activity
                .record(NewActivity {
                    actor: actor.into(),
                    resource_type: ResourceType::System,
                    resource_id: "settings".into(),
                    resource_name: "Settings".into(),
                    action: "config_update".into(),
                    result: ActivityResult::Info,
                    message,
                })
                .await
            {
                tracing::warn!(error = %e, "could not record the settings change");
            }
        }
        if secret_changed || connection_key(&before) != connection_key(&next) {
            self.changed.send_modify(|v| *v += 1);
        }
        Ok(next)
    }
}

#[async_trait]
impl SettingsRepo for SettingsService {
    async fn get(&self) -> AppResult<AppSettings> {
        Ok(self.current.read().await.settings.clone())
    }
}

#[cfg(test)]
mod tests {
    use secrecy::ExposeSecret;

    use super::*;
    use crate::store::repos::{MemoryActivity, MemorySettingsStore};

    const KEY: &str = "bWFzdGVyLWtleS1mb3ItdGVzdHMtMzItYnl0ZXMhISE=";

    fn config(vars: &[(&str, &str)]) -> Config {
        let mut all = vec![
            ("DATABASE_URL", "postgres://u:p@127.0.0.1:1/db"),
            ("PROXMOX_API_URL", "https://10.10.0.11:8006/api2/json"),
        ];
        all.extend_from_slice(vars);
        Config::from_lookup(|k| {
            all.iter()
                .find(|(n, _)| *n == k)
                .map(|(_, v)| v.to_string())
        })
        .unwrap()
    }

    fn service(
        vars: &[(&str, &str)],
    ) -> (
        SettingsService,
        Arc<MemorySettingsStore>,
        Arc<MemoryActivity>,
    ) {
        let store = Arc::new(MemorySettingsStore::default());
        let activity = Arc::new(MemoryActivity::new(Vec::new()));
        (
            SettingsService::new(&config(vars), store.clone(), activity.clone()),
            store,
            activity,
        )
    }

    fn patch(json: &str) -> SettingsUpdate {
        serde_json::from_str(json).unwrap()
    }

    #[tokio::test]
    async fn seeds_then_stored_row_wins() {
        let (svc, store, _) = service(&[]);
        svc.hydrate().await.unwrap();
        assert!(
            store.load().await.unwrap().is_some(),
            "first start seeds the row"
        );
        svc.update(patch(r#"{"general":{"displayName":"Lab"}}"#), "wira@pve")
            .await
            .unwrap();

        // A restart with the same store keeps the saved value over the env default.
        let svc2 = SettingsService::new(
            &config(&[]),
            store.clone(),
            Arc::new(MemoryActivity::new(Vec::new())),
        );
        svc2.hydrate().await.unwrap();
        assert_eq!(svc2.get().await.unwrap().general.display_name, "Lab");
    }

    #[tokio::test]
    async fn secret_is_encrypted_and_never_returned() {
        let (svc, store, activity) = service(&[("CALM_MASTER_KEY", KEY)]);
        svc.hydrate().await.unwrap();
        let mut rx = svc.subscribe();
        let out = svc
            .update(patch(r#"{"tokenSecret":"s3cr3t-value"}"#), "wira@pve")
            .await
            .unwrap();
        assert!(out.connection.has_token_secret);
        assert!(rx.has_changed().unwrap(), "clients are rebuilt");
        let row = store.load().await.unwrap().unwrap();
        let (ct, _) = row.sealed.unwrap();
        assert!(!String::from_utf8_lossy(&ct).contains("s3cr3t"));
        assert!(!row.data.to_string().contains("s3cr3t"));
        assert_eq!(
            svc.token_secret().await.unwrap().unwrap().expose_secret(),
            "s3cr3t-value"
        );
        let log = activity.list(&ActivityQuery::default()).await.unwrap();
        assert_eq!(log[0].message, "Settings updated: connection.tokenSecret");
        assert!(!serde_json::to_string(&log).unwrap().contains("s3cr3t"));
        rx.mark_unchanged();
        svc.update(patch(r#"{"general":{"displayName":"X"}}"#), "wira@pve")
            .await
            .unwrap();
        assert!(
            !rx.has_changed().unwrap(),
            "unrelated fields do not reconnect"
        );
    }

    #[tokio::test]
    async fn secret_rules() {
        let (svc, _, _) = service(&[]);
        let e = svc
            .update(patch(r#"{"tokenSecret":"x"}"#), "a@pve")
            .await
            .unwrap_err();
        assert!(e.client_message().contains("CALM_MASTER_KEY"));
        let (svc, _, _) = service(&[
            ("CALM_MASTER_KEY", KEY),
            ("PROXMOX_TOKEN_SECRET", "envsecret"),
        ]);
        let e = svc
            .update(patch(r#"{"tokenSecret":"x"}"#), "a@pve")
            .await
            .unwrap_err();
        assert!(e.client_message().contains("PROXMOX_TOKEN_SECRET"));
        assert_eq!(
            svc.token_secret().await.unwrap().unwrap().expose_secret(),
            "envsecret"
        );
        let e = svc
            .update(patch(r#"{"tokenSecret":"  "}"#), "a@pve")
            .await
            .unwrap_err();
        assert_eq!(e.code(), ApiErrorCode::InvalidRequest);
    }

    #[tokio::test]
    async fn invalid_update_changes_nothing() {
        let (svc, _, activity) = service(&[]);
        let e = svc
            .update(
                patch(r#"{"monitoring":{"storageWarnPct":96,"storageCriticalPct":95}}"#),
                "a@pve",
            )
            .await
            .unwrap_err();
        assert_eq!(e.code(), ApiErrorCode::InvalidRequest);
        assert_eq!(svc.get().await.unwrap().monitoring.storage_warn_pct, 85);
        assert!(
            activity
                .list(&ActivityQuery::default())
                .await
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn overlay_keeps_defaults_for_missing_fields() {
        let mut base = serde_json::json!({"a": {"x": 1, "y": 2}, "b": 3});
        overlay(&mut base, serde_json::json!({"a": {"x": 9}}));
        assert_eq!(base, serde_json::json!({"a": {"x": 9, "y": 2}, "b": 3}));
    }
}
