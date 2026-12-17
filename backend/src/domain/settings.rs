use secrecy::SecretString;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LandingPage {
    Overview,
    Monitoring,
    Vms,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DateFormat {
    Relative,
    Absolute,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GeneralSettings {
    pub display_name: String,
    pub landing_page: LandingPage,
    /// 0 = manual refresh only.
    pub refresh_interval_sec: u32,
    pub timezone: String,
    pub date_format: DateFormat,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionSettings {
    pub api_url: String,
    pub token_id: String,
    /// The secret itself is never part of any response.
    pub has_token_secret: bool,
    pub verify_tls: bool,
    pub timeout_sec: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MonitoringSettings {
    pub prometheus_url: String,
    pub scrape_interval_sec: u32,
    pub node_exporter_port: u16,
    pub retention_days: u32,
    pub cpu_warn_pct: u8,
    pub memory_warn_pct: u8,
    pub storage_warn_pct: u8,
    pub storage_critical_pct: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NotificationEvents {
    pub node_offline: bool,
    pub storage_warning: bool,
    pub operation_failed: bool,
    pub connection_lost: bool,
    pub instance_state_change: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NotificationSettings {
    pub email: bool,
    pub webhook: bool,
    pub webhook_url: String,
    pub events: NotificationEvents,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub general: GeneralSettings,
    pub connection: ConnectionSettings,
    pub monitoring: MonitoringSettings,
    pub notifications: NotificationSettings,
}

/* ---------------------------- PATCH /settings ---------------------------- */

/// `PATCH /settings` body: every section and field optional (TS `SettingsUpdate`).
/// Unknown fields are rejected so a typo never silently does nothing.
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SettingsUpdate {
    pub general: Option<GeneralUpdate>,
    pub connection: Option<ConnectionUpdate>,
    pub monitoring: Option<MonitoringUpdate>,
    pub notifications: Option<NotificationsUpdate>,
    /// Write-only. `SecretString` keeps it out of `Debug` output and logs.
    pub token_secret: Option<SecretString>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GeneralUpdate {
    pub display_name: Option<String>,
    pub landing_page: Option<LandingPage>,
    pub refresh_interval_sec: Option<u32>,
    pub timezone: Option<String>,
    pub date_format: Option<DateFormat>,
}

/// `hasTokenSecret` is server state and cannot be written; it is rejected like any unknown field.
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConnectionUpdate {
    pub api_url: Option<String>,
    pub token_id: Option<String>,
    pub verify_tls: Option<bool>,
    pub timeout_sec: Option<u32>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MonitoringUpdate {
    pub prometheus_url: Option<String>,
    pub scrape_interval_sec: Option<u32>,
    pub node_exporter_port: Option<u16>,
    pub retention_days: Option<u32>,
    pub cpu_warn_pct: Option<u8>,
    pub memory_warn_pct: Option<u8>,
    pub storage_warn_pct: Option<u8>,
    pub storage_critical_pct: Option<u8>,
}

/// `events` is replaced as a whole, as in the TS type (`Partial` is shallow).
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NotificationsUpdate {
    pub email: Option<bool>,
    pub webhook: Option<bool>,
    pub webhook_url: Option<String>,
    pub events: Option<NotificationEvents>,
}

fn set<T>(slot: &mut T, value: Option<T>) {
    if let Some(v) = value {
        *slot = v;
    }
}

impl AppSettings {
    /// Applies the non-secret part of an update. The secret is handled by the settings
    /// service (encryption at rest), never stored in `AppSettings`.
    pub fn apply(&mut self, u: &SettingsUpdate) {
        if let Some(g) = &u.general {
            set(&mut self.general.display_name, g.display_name.clone());
            set(&mut self.general.landing_page, g.landing_page);
            set(
                &mut self.general.refresh_interval_sec,
                g.refresh_interval_sec,
            );
            set(&mut self.general.timezone, g.timezone.clone());
            set(&mut self.general.date_format, g.date_format);
        }
        if let Some(c) = &u.connection {
            set(&mut self.connection.api_url, c.api_url.clone());
            set(&mut self.connection.token_id, c.token_id.clone());
            set(&mut self.connection.verify_tls, c.verify_tls);
            set(&mut self.connection.timeout_sec, c.timeout_sec);
        }
        if let Some(m) = &u.monitoring {
            set(
                &mut self.monitoring.prometheus_url,
                m.prometheus_url.clone(),
            );
            set(
                &mut self.monitoring.scrape_interval_sec,
                m.scrape_interval_sec,
            );
            set(
                &mut self.monitoring.node_exporter_port,
                m.node_exporter_port,
            );
            set(&mut self.monitoring.retention_days, m.retention_days);
            set(&mut self.monitoring.cpu_warn_pct, m.cpu_warn_pct);
            set(&mut self.monitoring.memory_warn_pct, m.memory_warn_pct);
            set(&mut self.monitoring.storage_warn_pct, m.storage_warn_pct);
            set(
                &mut self.monitoring.storage_critical_pct,
                m.storage_critical_pct,
            );
        }
        if let Some(n) = &u.notifications {
            set(&mut self.notifications.email, n.email);
            set(&mut self.notifications.webhook, n.webhook);
            set(&mut self.notifications.webhook_url, n.webhook_url.clone());
            set(&mut self.notifications.events, n.events);
        }
    }
}

fn http_url(v: &str) -> bool {
    (v.starts_with("http://") || v.starts_with("https://"))
        && v.len() > 8
        && !v.chars().any(char::is_whitespace)
}

impl AppSettings {
    /// Server-side checks, mirroring `frontend/src/lib/components/settings/validate.ts`
    /// plus what only the server can insist on (URL schemes, token id shape).
    pub fn validate(&self) -> Result<(), String> {
        let g = &self.general;
        let name = g.display_name.trim();
        if name.is_empty() || name.chars().count() > 64 {
            return Err("Display name must be 1 to 64 characters.".into());
        }
        if !(5..=3600).contains(&g.refresh_interval_sec) {
            return Err("Refresh interval must be 5 to 3600 seconds.".into());
        }
        if g.timezone.trim().is_empty() || g.timezone.len() > 64 {
            return Err("Timezone must be an IANA name such as Asia/Jakarta.".into());
        }
        let c = &self.connection;
        if !c.api_url.is_empty() && !http_url(&c.api_url) {
            return Err("Proxmox API URL must start with https:// (or http://).".into());
        }
        if !c.token_id.is_empty() && !crate::proxmox::client::valid_token_id(&c.token_id) {
            return Err("Token ID must look like user@realm!tokenname.".into());
        }
        if !(1..=60).contains(&c.timeout_sec) {
            return Err("Timeout must be 1 to 60 seconds.".into());
        }
        let m = &self.monitoring;
        if !m.prometheus_url.is_empty() && !http_url(&m.prometheus_url) {
            return Err("Prometheus URL must start with http:// or https://.".into());
        }
        if !(1..=3600).contains(&m.scrape_interval_sec) {
            return Err("Scrape interval must be 1 to 3600 seconds.".into());
        }
        if m.node_exporter_port == 0 {
            return Err("Node Exporter port must be 1 to 65535.".into());
        }
        if !(1..=3650).contains(&m.retention_days) {
            return Err("Retention must be 1 to 3650 days.".into());
        }
        for (label, v) in [
            ("CPU warning", m.cpu_warn_pct),
            ("Memory warning", m.memory_warn_pct),
            ("Storage warning", m.storage_warn_pct),
            ("Storage critical", m.storage_critical_pct),
        ] {
            if !(1..=100).contains(&v) {
                return Err(format!("{label} threshold must be 1 to 100%."));
            }
        }
        if m.storage_critical_pct <= m.storage_warn_pct {
            return Err(
                "Storage critical threshold must be higher than the warning threshold.".into(),
            );
        }
        let n = &self.notifications;
        if n.webhook && !http_url(&n.webhook_url) {
            return Err("Webhook URL must be an http(s) URL.".into());
        }
        Ok(())
    }

    /// Which fields an update touched, for the audit log ("Monitoring: cpuWarnPct, …").
    pub fn changed_fields(before: &AppSettings, after: &AppSettings) -> Vec<String> {
        let (Ok(a), Ok(b)) = (serde_json::to_value(before), serde_json::to_value(after)) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for section in ["general", "connection", "monitoring", "notifications"] {
            let (Some(x), Some(y)) = (a[section].as_object(), b[section].as_object()) else {
                continue;
            };
            let mut keys: Vec<&String> = y.keys().filter(|k| x.get(*k) != y.get(*k)).collect();
            keys.sort();
            out.extend(keys.into_iter().map(|k| format!("{section}.{k}")));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use secrecy::ExposeSecret;

    use super::*;

    fn sample() -> AppSettings {
        serde_json::from_str(include_str!("../../tests/fixtures/contract/settings.json")).unwrap()
    }

    #[test]
    fn partial_update_changes_only_given_fields() {
        let mut s = sample();
        let before = s.clone();
        let u: SettingsUpdate = serde_json::from_str(
            r#"{"general":{"displayName":"Lab"},"monitoring":{"storageWarnPct":70}}"#,
        )
        .unwrap();
        s.apply(&u);
        assert_eq!(s.general.display_name, "Lab");
        assert_eq!(s.monitoring.storage_warn_pct, 70);
        assert_eq!(s.general.timezone, before.general.timezone);
        assert_eq!(s.connection, before.connection);
        assert_eq!(s.notifications, before.notifications);
    }

    #[test]
    fn token_secret_is_write_only_and_redacted() {
        let u: SettingsUpdate = serde_json::from_str(r#"{"tokenSecret":"s3cr3t-value"}"#).unwrap();
        assert_eq!(
            u.token_secret.as_ref().unwrap().expose_secret(),
            "s3cr3t-value"
        );
        assert!(
            !format!("{u:?}").contains("s3cr3t-value"),
            "Debug must redact the secret"
        );
        // And it can never appear in a response: AppSettings has no field for it.
        let json = serde_json::to_string(&sample()).unwrap();
        assert!(json.contains("hasTokenSecret") && !json.contains("tokenSecret\""));
    }

    #[test]
    fn unknown_or_read_only_fields_are_rejected() {
        assert!(
            serde_json::from_str::<SettingsUpdate>(r#"{"general":{"displayNmae":"x"}}"#).is_err()
        );
        assert!(
            serde_json::from_str::<SettingsUpdate>(r#"{"connection":{"hasTokenSecret":true}}"#)
                .is_err()
        );
        assert!(
            serde_json::from_str::<SettingsUpdate>(r#"{"monitoring":{"cpuWarnPct":300}}"#).is_err(),
            "u8 overflow"
        );
    }

    #[test]
    fn validation_mirrors_the_frontend() {
        assert_eq!(sample().validate(), Ok(()));
        let bad = |edit: &dyn Fn(&mut AppSettings)| {
            let mut s = sample();
            edit(&mut s);
            s.validate().unwrap_err()
        };
        assert!(
            bad(&|s| s.monitoring.storage_critical_pct = s.monitoring.storage_warn_pct)
                .contains("higher")
        );
        assert!(bad(&|s| s.monitoring.cpu_warn_pct = 0).contains("CPU"));
        assert!(bad(&|s| s.connection.timeout_sec = 61).contains("Timeout"));
        assert!(bad(&|s| s.connection.api_url = "10.10.0.11:8006".into()).contains("https://"));
        assert!(bad(&|s| s.connection.token_id = "calm@pve".into()).contains("user@realm"));
        assert!(
            bad(&|s| {
                s.notifications.webhook = true;
                s.notifications.webhook_url = String::new();
            })
            .contains("Webhook")
        );
        assert!(bad(&|s| s.general.display_name = "  ".into()).contains("Display name"));
    }

    #[test]
    fn changed_fields_are_listed_per_section() {
        let a = sample();
        let mut b = a.clone();
        b.monitoring.cpu_warn_pct = 50;
        b.general.display_name = "X".into();
        assert_eq!(
            AppSettings::changed_fields(&a, &b),
            ["general.displayName", "monitoring.cpuWarnPct"]
        );
    }
}
