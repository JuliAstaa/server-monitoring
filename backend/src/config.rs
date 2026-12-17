//! Typed configuration read from the environment (and `.env` in development).
//!
//! Secrets are wrapped in `SecretString`, whose `Debug` output is redacted, so the whole
//! `Config` can be logged at debug level without leaking credentials.

use std::{net::SocketAddr, str::FromStr, time::Duration};

use secrecy::SecretString;
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppEnv {
    Development,
    Production,
}

impl AppEnv {
    pub fn is_development(self) -> bool {
        self == AppEnv::Development
    }
}

impl FromStr for AppEnv {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "development" | "dev" => Ok(AppEnv::Development),
            "production" | "prod" => Ok(AppEnv::Production),
            other => Err(format!(
                "expected `development` or `production`, got `{other}`"
            )),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Config {
    pub app_env: AppEnv,
    pub bind_addr: SocketAddr,
    /// Contains the database password, hence secret.
    pub database_url: SecretString,
    pub auto_migrate: bool,
    pub frontend_origin: Option<String>,
    pub master_key: Option<SecretString>,
    pub proxmox: ProxmoxConfig,
    pub prometheus_url: Option<String>,
    pub metrics_rrd_fallback: bool,
    pub poll_interval: Duration,
    pub upstream_timeout: Duration,
    pub read_only: bool,
    pub activity_retention_days: u32,
    pub summary_retention_days: u32,
    pub dev_auth_user: Option<String>,
    /// Behind a reverse proxy on the same host: take the client IP from the last
    /// `X-Forwarded-For` entry (for sign-in rate limits and the sessions table).
    pub trust_proxy: bool,
    /// How often the task watcher asks Proxmox about a running power action.
    pub task_poll_interval: Duration,
    /// The built frontend (`frontend/build`). Served at `/` when set.
    pub static_dir: Option<std::path::PathBuf>,
    /// `Secure` on the session cookie. Default: on, except in development.
    pub cookie_secure: bool,
}

#[derive(Debug, Clone)]
pub struct ProxmoxConfig {
    pub api_url: Option<String>,
    pub token_id: Option<String>,
    pub token_secret: Option<SecretString>,
    pub ca_cert: Option<String>,
    pub verify_tls: bool,
    pub fake: bool,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ConfigError {
    #[error("{0} is required")]
    Missing(&'static str),
    #[error("{name} is invalid: {reason}")]
    Invalid { name: &'static str, reason: String },
}

impl Config {
    /// Reads the process environment.
    pub fn from_env() -> Result<Self, ConfigError> {
        Self::from_lookup(|k| std::env::var(k).ok())
    }

    /// Builds the config from any key lookup, so tests never touch the process environment.
    pub fn from_lookup(get: impl Fn(&str) -> Option<String>) -> Result<Self, ConfigError> {
        // Empty values (`KEY=` in .env) count as unset.
        let var = |k: &str| {
            get(k)
                .map(|v| v.trim().to_owned())
                .filter(|v| !v.is_empty())
        };

        let app_env = parse_or(&var, "APP_ENV", AppEnv::Production)?;
        let dev_auth_user = var("DEV_AUTH_USER");
        if dev_auth_user.is_some() && !app_env.is_development() {
            return Err(ConfigError::Invalid {
                name: "DEV_AUTH_USER",
                reason: "the login bypass is only allowed when APP_ENV=development".into(),
            });
        }

        let database_url = var("DATABASE_URL").ok_or(ConfigError::Missing("DATABASE_URL"))?;
        if !(database_url.starts_with("postgres://") || database_url.starts_with("postgresql://")) {
            return Err(ConfigError::Invalid {
                name: "DATABASE_URL",
                // Never echo the value: it contains the password.
                reason: "must start with postgres:// or postgresql://".into(),
            });
        }

        let proxmox = ProxmoxConfig {
            api_url: var("PROXMOX_API_URL")
                .map(|u| check_http_url("PROXMOX_API_URL", u))
                .transpose()?,
            token_id: var("PROXMOX_TOKEN_ID"),
            token_secret: var("PROXMOX_TOKEN_SECRET").map(SecretString::from),
            ca_cert: var("PROXMOX_CA_CERT"),
            verify_tls: parse_or(&var, "PROXMOX_VERIFY_TLS", true)?,
            fake: parse_or(&var, "PROXMOX_FAKE", false)?,
        };

        Ok(Config {
            app_env,
            bind_addr: parse_or(&var, "BIND_ADDR", SocketAddr::from(([0, 0, 0, 0], 8080)))?,
            database_url: SecretString::from(database_url),
            auto_migrate: parse_or(&var, "AUTO_MIGRATE", true)?,
            frontend_origin: var("FRONTEND_ORIGIN"),
            master_key: var("CALM_MASTER_KEY")
                .map(SecretString::from)
                .map(|k| {
                    crate::security::crypto::MasterKey::from_base64(&k)
                        .map(|_| k)
                        .map_err(|reason| ConfigError::Invalid {
                            name: "CALM_MASTER_KEY",
                            reason,
                        })
                })
                .transpose()?,
            proxmox,
            prometheus_url: var("PROMETHEUS_URL")
                .map(|u| check_http_url("PROMETHEUS_URL", u))
                .transpose()?,
            metrics_rrd_fallback: parse_or(&var, "METRICS_RRD_FALLBACK", true)?,
            poll_interval: Duration::from_secs(parse_range(
                &var,
                "POLL_INTERVAL_SECS",
                10,
                2..=300,
            )?),
            upstream_timeout: Duration::from_secs(parse_range(
                &var,
                "UPSTREAM_TIMEOUT_SECS",
                10,
                1..=60,
            )?),
            // Safe by default: power actions stay blocked unless explicitly turned off.
            read_only: parse_or(&var, "READ_ONLY", true)?,
            activity_retention_days: parse_range(&var, "ACTIVITY_RETENTION_DAYS", 90, 1..=3650)?
                as u32,
            summary_retention_days: parse_range(&var, "SUMMARY_RETENTION_DAYS", 90, 2..=3650)?
                as u32,
            dev_auth_user,
            trust_proxy: parse_or(&var, "TRUST_PROXY", false)?,
            static_dir: var("STATIC_DIR").map(std::path::PathBuf::from),
            cookie_secure: parse_or(&var, "COOKIE_SECURE", !app_env.is_development())?,
            task_poll_interval: Duration::from_millis(parse_range(
                &var,
                "TASK_POLL_INTERVAL_MS",
                1000,
                50..=10_000,
            )?),
        })
    }
}

fn parse_or<T: ParseValue>(
    var: &impl Fn(&str) -> Option<String>,
    name: &'static str,
    default: T,
) -> Result<T, ConfigError> {
    match var(name) {
        None => Ok(default),
        Some(raw) => T::parse_value(&raw).map_err(|reason| ConfigError::Invalid { name, reason }),
    }
}

fn parse_range(
    var: &impl Fn(&str) -> Option<String>,
    name: &'static str,
    default: u64,
    range: std::ops::RangeInclusive<u64>,
) -> Result<u64, ConfigError> {
    let v: u64 = parse_or(var, name, default)?;
    if range.contains(&v) {
        Ok(v)
    } else {
        Err(ConfigError::Invalid {
            name,
            reason: format!("must be between {} and {}", range.start(), range.end()),
        })
    }
}

fn check_http_url(name: &'static str, url: String) -> Result<String, ConfigError> {
    if url.starts_with("https://") || url.starts_with("http://") {
        Ok(url.trim_end_matches('/').to_owned())
    } else {
        Err(ConfigError::Invalid {
            name,
            reason: "must start with http:// or https://".into(),
        })
    }
}

/// Strict parsing: `READ_ONLY=yes` is a typo-safe "true", while `READ_ONLY=flase` is an error,
/// never a silent default.
trait ParseValue: Sized {
    fn parse_value(raw: &str) -> Result<Self, String>;
}

impl ParseValue for bool {
    fn parse_value(raw: &str) -> Result<Self, String> {
        match raw.to_ascii_lowercase().as_str() {
            "true" | "1" | "yes" | "on" => Ok(true),
            "false" | "0" | "no" | "off" => Ok(false),
            other => Err(format!("expected true or false, got `{other}`")),
        }
    }
}

impl ParseValue for u64 {
    fn parse_value(raw: &str) -> Result<Self, String> {
        raw.parse()
            .map_err(|_| format!("expected a whole number, got `{raw}`"))
    }
}

impl ParseValue for SocketAddr {
    fn parse_value(raw: &str) -> Result<Self, String> {
        raw.parse()
            .map_err(|_| format!("expected host:port such as 0.0.0.0:8080, got `{raw}`"))
    }
}

impl ParseValue for AppEnv {
    fn parse_value(raw: &str) -> Result<Self, String> {
        raw.parse()
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use secrecy::ExposeSecret;

    use super::*;

    fn cfg(pairs: &[(&str, &str)]) -> Result<Config, ConfigError> {
        let map: HashMap<String, String> = pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        Config::from_lookup(|k| map.get(k).cloned())
    }

    const DB: (&str, &str) = (
        "DATABASE_URL",
        "postgres://calm:hunter2@db.lan:5432/calm_infra",
    );

    #[test]
    fn defaults_are_safe() {
        let c = cfg(&[DB]).unwrap();
        assert_eq!(c.app_env, AppEnv::Production);
        assert!(c.read_only, "power actions must be blocked by default");
        assert!(
            c.proxmox.verify_tls,
            "TLS verification must be on by default"
        );
        assert!(c.auto_migrate);
        assert_eq!(c.activity_retention_days, 90);
        assert_eq!(c.summary_retention_days, 90);
        assert_eq!(c.poll_interval, Duration::from_secs(10));
    }

    #[test]
    fn database_url_is_required() {
        assert_eq!(cfg(&[]).unwrap_err(), ConfigError::Missing("DATABASE_URL"));
        assert_eq!(
            cfg(&[("DATABASE_URL", "  ")]).unwrap_err(),
            ConfigError::Missing("DATABASE_URL")
        );
    }

    #[test]
    fn invalid_database_url_error_does_not_echo_the_value() {
        let err = cfg(&[("DATABASE_URL", "mysql://u:topsecret@h/db")])
            .unwrap_err()
            .to_string();
        assert!(!err.contains("topsecret"), "{err}");
    }

    #[test]
    fn dev_login_bypass_is_refused_outside_development() {
        let err = cfg(&[DB, ("DEV_AUTH_USER", "wira@pve")]).unwrap_err();
        assert!(matches!(
            err,
            ConfigError::Invalid {
                name: "DEV_AUTH_USER",
                ..
            }
        ));
        let ok = cfg(&[
            DB,
            ("DEV_AUTH_USER", "wira@pve"),
            ("APP_ENV", "development"),
        ])
        .unwrap();
        assert_eq!(ok.dev_auth_user.as_deref(), Some("wira@pve"));
    }

    #[test]
    fn booleans_are_strict() {
        assert!(!cfg(&[DB, ("READ_ONLY", "off")]).unwrap().read_only);
        assert!(matches!(
            cfg(&[DB, ("READ_ONLY", "flase")]).unwrap_err(),
            ConfigError::Invalid {
                name: "READ_ONLY",
                ..
            }
        ));
    }

    #[test]
    fn numbers_are_range_checked() {
        assert!(cfg(&[DB, ("UPSTREAM_TIMEOUT_SECS", "0")]).is_err());
        assert!(cfg(&[DB, ("POLL_INTERVAL_SECS", "abc")]).is_err());
        assert_eq!(
            cfg(&[DB, ("ACTIVITY_RETENTION_DAYS", "30")])
                .unwrap()
                .activity_retention_days,
            30
        );
    }

    #[test]
    fn urls_are_checked_and_trailing_slash_trimmed() {
        let c = cfg(&[DB, ("PROMETHEUS_URL", "http://10.10.0.40:9090/")]).unwrap();
        assert_eq!(c.prometheus_url.as_deref(), Some("http://10.10.0.40:9090"));
        assert!(cfg(&[DB, ("PROXMOX_API_URL", "10.10.0.11:8006")]).is_err());
    }

    #[test]
    fn debug_output_redacts_secrets() {
        let c = cfg(&[
            DB,
            ("PROXMOX_TOKEN_SECRET", "s3cr3t-token"),
            (
                "CALM_MASTER_KEY",
                "bWFzdGVyLWtleS1mb3ItdGVzdHMtMzItYnl0ZXMhISE=",
            ),
        ])
        .unwrap();
        let dbg = format!("{c:?}");
        for secret in ["hunter2", "s3cr3t-token", "bWFzdGVy"] {
            assert!(!dbg.contains(secret), "Debug leaked `{secret}`");
        }
        assert_eq!(
            c.proxmox.token_secret.unwrap().expose_secret(),
            "s3cr3t-token"
        );
    }

    #[test]
    fn master_key_must_be_32_bytes_of_base64() {
        assert!(cfg(&[DB, ("CALM_MASTER_KEY", "short")]).is_err());
        let ok = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=";
        assert!(
            cfg(&[DB, ("CALM_MASTER_KEY", ok)])
                .unwrap()
                .master_key
                .is_some()
        );
    }
}
