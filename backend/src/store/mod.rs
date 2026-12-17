//! PostgreSQL access: pool setup and migrations, plus the repository ports.

pub mod pg;
pub mod repos;

use std::{str::FromStr, time::Duration};

use secrecy::{ExposeSecret, SecretString};
use sqlx::{
    PgPool,
    migrate::Migrator,
    postgres::{PgConnectOptions, PgPoolOptions},
};
use tokio::sync::watch;

pub static MIGRATOR: Migrator = sqlx::migrate!("./migrations");

/// Where the database is, without credentials: safe to log.
#[derive(Debug, Clone)]
pub struct DbTarget {
    pub host: String,
    pub port: u16,
    pub database: Option<String>,
}

/// Creates the pool **lazily**: the server starts and serves `/healthz` even while the
/// database is down; `/readyz` reports it until the database comes back.
pub fn connect_lazy(url: &SecretString) -> Result<(PgPool, DbTarget), String> {
    // The parse error is not forwarded: it can quote the URL, which holds the password.
    let options = PgConnectOptions::from_str(url.expose_secret())
        .map_err(|_| "DATABASE_URL could not be parsed as a PostgreSQL URL".to_owned())?
        .application_name("calm-backend");
    let target = DbTarget {
        host: options.get_host().to_owned(),
        port: options.get_port(),
        database: options.get_database().map(str::to_owned),
    };
    let pool = PgPoolOptions::new()
        .max_connections(10)
        // Keep one connection warm: opening one costs several round trips (TCP, TLS, SCRAM),
        // which adds up quickly when the database sits behind a VPN.
        .min_connections(1)
        .acquire_timeout(Duration::from_secs(5))
        .connect_lazy_with(options);
    Ok((pool, target))
}

/// Generous enough for a database reached over a high-latency link, where a cold
/// connection alone can take a couple of seconds.
const PING_TIMEOUT: Duration = Duration::from_secs(5);

/// Pings the database with a deadline.
pub async fn ping(pool: &PgPool) -> Result<(), String> {
    match tokio::time::timeout(PING_TIMEOUT, sqlx::query("SELECT 1").execute(pool)).await {
        Ok(Ok(_)) => Ok(()),
        Ok(Err(e)) => Err(e.to_string()),
        Err(_) => Err(format!("timed out after {}s", PING_TIMEOUT.as_secs())),
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum MigrationState {
    UpToDate,
    Pending { applied: usize, known: usize },
}

/// Compares the migrations embedded in the binary with those recorded in the database.
pub async fn migration_state(pool: &PgPool) -> Result<MigrationState, sqlx::Error> {
    let known: Vec<i64> = MIGRATOR
        .iter()
        .filter(|m| m.migration_type.is_up_migration())
        .map(|m| m.version)
        .collect();
    let applied: Vec<i64> = match sqlx::query_scalar(
        "SELECT version FROM _sqlx_migrations WHERE success ORDER BY version",
    )
    .fetch_all(pool)
    .await
    {
        Ok(v) => v,
        // 42P01 = undefined_table: nothing has been migrated yet.
        Err(sqlx::Error::Database(e)) if e.code().as_deref() == Some("42P01") => Vec::new(),
        Err(e) => return Err(e),
    };
    let applied_known = known.iter().filter(|v| applied.contains(v)).count();
    Ok(if applied_known == known.len() {
        MigrationState::UpToDate
    } else {
        MigrationState::Pending {
            applied: applied_known,
            known: known.len(),
        }
    })
}

/// Runs pending migrations, retrying every `retry` while the database is unreachable,
/// until it succeeds or shutdown is requested.
/// The database could not be reached (down, network, TLS, pool exhausted): worth retrying.
fn is_unreachable(e: &sqlx::migrate::MigrateError) -> bool {
    use sqlx::migrate::MigrateError;
    match e {
        MigrateError::Execute(inner) | MigrateError::ExecuteMigration(inner, _) => matches!(
            inner,
            sqlx::Error::Io(_) | sqlx::Error::Tls(_) | sqlx::Error::PoolTimedOut
        ),
        _ => false,
    }
}

pub async fn migrate_with_retry(
    pool: PgPool,
    retry: Duration,
    mut shutdown: watch::Receiver<bool>,
) {
    loop {
        match MIGRATOR.run(&pool).await {
            Ok(()) => {
                tracing::info!(
                    migrations = MIGRATOR.iter().count(),
                    "database migrations are up to date"
                );
                return;
            }
            Err(e) if is_unreachable(&e) => {
                tracing::warn!(error = %e, retry_in_secs = retry.as_secs(), "database not ready for migrations");
            }
            // Anything else (a failing statement, an edited or missing migration) needs a
            // human; retrying cannot fix it.
            Err(e) => {
                tracing::error!(error = %e, "a database migration failed; fix it and restart the server");
                return;
            }
        }
        tokio::select! {
            _ = tokio::time::sleep(retry) => {}
            _ = shutdown.changed() => return,
        }
    }
}

#[cfg(test)]
mod tests {
    use sqlx::migrate::MigrateError;

    use super::is_unreachable;

    #[test]
    fn only_connectivity_errors_are_retried() {
        assert!(is_unreachable(&MigrateError::Execute(
            sqlx::Error::PoolTimedOut
        )));
        let refused = std::io::Error::from(std::io::ErrorKind::ConnectionRefused);
        assert!(is_unreachable(&MigrateError::Execute(sqlx::Error::Io(
            refused
        ))));
        assert!(!is_unreachable(&MigrateError::VersionMismatch(1)));
        assert!(!is_unreachable(&MigrateError::Dirty(1)));
        assert!(!is_unreachable(&MigrateError::ExecuteMigration(
            sqlx::Error::RowNotFound,
            1
        )));
    }
}
