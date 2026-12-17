//! PostgreSQL implementations of the repository ports. Queries are checked at compile time
//! against `.sqlx/` (see `.cargo/config.toml`).

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::PgPool;
use uuid::Uuid;

use super::repos::{
    ActivityRepo, NewActivity, NewUser, Sample, SampleStore, SecretWrite, SessionRepo, SessionUser,
    SettingsStore, StoredSettings, TaskRepo, UserRecord, UserRepo,
};
use crate::{
    domain::{
        ActivityEvent, ActivityQuery, ActivityResult, AppSettings, InstanceType, PowerAction,
        Realm, ResourceType, Role, Task, TaskStatus, TaskTarget, UserAccount,
    },
    error::{AppError, AppResult},
};

#[derive(Clone)]
pub struct PgActivity(pub PgPool);

/// `%term%` for ILIKE, with the wildcards in the term itself escaped.
fn like_pattern(search: &str) -> String {
    let mut p = String::with_capacity(search.len() + 2);
    p.push('%');
    for c in search.chars() {
        if matches!(c, '%' | '_' | '\\') {
            p.push('\\');
        }
        p.push(c);
    }
    p.push('%');
    p
}

#[async_trait]
impl ActivityRepo for PgActivity {
    async fn list(&self, q: &ActivityQuery) -> AppResult<Vec<ActivityEvent>> {
        let search = q
            .search
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(like_pattern);
        let rows = sqlx::query!(
            r#"SELECT id, ts, actor, resource_type, resource_id, resource_name, action, result, message
               FROM activity_events
               WHERE ($1::timestamptz IS NULL OR ts >= $1)
                 AND ($2::text IS NULL OR actor = $2)
                 AND ($3::text IS NULL OR resource_type = $3)
                 AND ($4::text IS NULL OR resource_id = $4)
                 AND ($5::text IS NULL OR action = $5)
                 AND ($6::text IS NULL OR result = $6)
                 AND ($7::text IS NULL OR resource_name ILIKE $7 OR resource_id ILIKE $7
                      OR message ILIKE $7 OR actor ILIKE $7 OR action ILIKE $7)
               ORDER BY ts DESC, id DESC
               LIMIT $8"#,
            q.since,
            q.user.as_deref(),
            q.resource_type.map(ResourceType::as_str),
            q.resource_id.as_deref(),
            q.action.as_deref(),
            q.result.map(ActivityResult::as_str),
            search.as_deref(),
            i64::from(q.effective_limit()),
        )
        .fetch_all(&self.0)
        .await?;
        rows.into_iter()
            .map(|r| {
                Ok(ActivityEvent {
                    id: r.id.to_string(),
                    timestamp: r.ts,
                    user: r.actor,
                    resource_type: ResourceType::parse(&r.resource_type).ok_or_else(|| {
                        AppError::internal(format_args!("bad resource_type {}", r.resource_type))
                    })?,
                    resource_id: r.resource_id,
                    resource_name: r.resource_name,
                    action: r.action,
                    result: ActivityResult::parse(&r.result).ok_or_else(|| {
                        AppError::internal(format_args!("bad result {}", r.result))
                    })?,
                    message: r.message,
                })
            })
            .collect()
    }

    async fn record(&self, e: NewActivity) -> AppResult<()> {
        sqlx::query!(
            "INSERT INTO activity_events (id, actor, resource_type, resource_id, resource_name, action, result, message)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
            Uuid::now_v7(),
            e.actor,
            e.resource_type.as_str(),
            e.resource_id,
            e.resource_name,
            e.action,
            e.result.as_str(),
            e.message,
        )
        .execute(&self.0)
        .await?;
        Ok(())
    }
}

#[derive(Clone)]
pub struct PgSettings(pub PgPool);

#[async_trait]
impl SettingsStore for PgSettings {
    async fn load(&self) -> AppResult<Option<StoredSettings>> {
        let row = sqlx::query!(
            "SELECT data, token_secret_ciphertext, token_secret_nonce FROM settings WHERE id = 1"
        )
        .fetch_optional(&self.0)
        .await?;
        Ok(row.map(|r| StoredSettings {
            data: r.data,
            sealed: r.token_secret_ciphertext.zip(r.token_secret_nonce),
        }))
    }

    async fn save(&self, data: &AppSettings, secret: SecretWrite) -> AppResult<()> {
        let json = serde_json::to_value(data)
            .map_err(|e| AppError::internal(format_args!("settings json: {e}")))?;
        match secret {
            SecretWrite::Keep => {
                sqlx::query!(
                    "INSERT INTO settings (id, data) VALUES (1, $1)
                     ON CONFLICT (id) DO UPDATE SET data = EXCLUDED.data, updated_at = now()",
                    json,
                )
                .execute(&self.0)
                .await?;
            }
            SecretWrite::Set(sealed) => {
                sqlx::query!(
                    "INSERT INTO settings (id, data, token_secret_ciphertext, token_secret_nonce) VALUES (1, $1, $2, $3)
                     ON CONFLICT (id) DO UPDATE SET data = EXCLUDED.data,
                         token_secret_ciphertext = EXCLUDED.token_secret_ciphertext,
                         token_secret_nonce = EXCLUDED.token_secret_nonce, updated_at = now()",
                    json,
                    sealed.ciphertext,
                    sealed.nonce,
                )
                .execute(&self.0)
                .await?;
            }
        }
        Ok(())
    }
}

/// Stored samples never change, so found ones are remembered.
#[derive(Clone)]
pub struct PgSamples {
    pool: PgPool,
    seen: std::sync::Arc<std::sync::Mutex<std::collections::HashMap<DateTime<Utc>, Sample>>>,
}

impl PgSamples {
    pub fn new(pool: PgPool) -> Self {
        Self {
            pool,
            seen: Default::default(),
        }
    }
}

#[async_trait]
impl SampleStore for PgSamples {
    async fn record(&self, hour: DateTime<Utc>, s: Sample) -> AppResult<()> {
        sqlx::query!(
            "INSERT INTO summary_samples (hour, vms, lxc, running) VALUES ($1, $2, $3, $4)
             ON CONFLICT (hour) DO NOTHING",
            hour,
            s.vms,
            s.lxc,
            s.running,
        )
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn at(&self, hour: DateTime<Utc>) -> AppResult<Option<Sample>> {
        if let Some(s) = self.seen.lock().ok().and_then(|m| m.get(&hour).copied()) {
            return Ok(Some(s));
        }
        let row = sqlx::query!(
            "SELECT vms, lxc, running FROM summary_samples WHERE hour = $1",
            hour
        )
        .fetch_optional(&self.pool)
        .await?;
        let found = row.map(|r| Sample {
            vms: r.vms,
            lxc: r.lxc,
            running: r.running,
        });
        if let (Some(s), Ok(mut m)) = (found, self.seen.lock()) {
            m.retain(|h, _| *h > hour - chrono::TimeDelta::days(2));
            m.insert(hour, s);
        }
        Ok(found)
    }
}

#[derive(Clone)]
pub struct PgUsers(pub PgPool);

#[allow(clippy::too_many_arguments)]
fn account(
    username: String,
    display_name: String,
    email: String,
    realm: &str,
    role: &str,
    enabled: bool,
    last_login_at: Option<DateTime<Utc>>,
) -> AppResult<UserAccount> {
    Ok(UserAccount {
        id: username,
        name: display_name,
        email,
        realm: Realm::parse(realm)
            .ok_or_else(|| AppError::internal(format_args!("bad realm {realm}")))?,
        role: Role::parse(role)
            .ok_or_else(|| AppError::internal(format_args!("bad role {role}")))?,
        enabled,
        last_login: last_login_at,
    })
}

#[async_trait]
impl UserRepo for PgUsers {
    async fn list(&self) -> AppResult<Vec<UserAccount>> {
        sqlx::query!(
            "SELECT username, display_name, email, realm, role, enabled, last_login_at FROM users ORDER BY username"
        )
        .fetch_all(&self.0)
        .await?
        .into_iter()
        .map(|r| account(r.username, r.display_name, r.email, &r.realm, &r.role, r.enabled, r.last_login_at))
        .collect()
    }

    async fn find(&self, username: &str) -> AppResult<Option<UserRecord>> {
        let Some(r) = sqlx::query!(
            "SELECT id, username, display_name, email, realm, role, enabled, last_login_at, password_hash
             FROM users WHERE username = $1",
            username
        )
        .fetch_optional(&self.0)
        .await?
        else {
            return Ok(None);
        };
        Ok(Some(UserRecord {
            id: r.id,
            account: account(
                r.username,
                r.display_name,
                r.email,
                &r.realm,
                &r.role,
                r.enabled,
                r.last_login_at,
            )?,
            password_hash: r.password_hash,
        }))
    }

    async fn record_login(&self, id: Uuid) -> AppResult<()> {
        sqlx::query!("UPDATE users SET last_login_at = now() WHERE id = $1", id)
            .execute(&self.0)
            .await?;
        Ok(())
    }
}

/// Account administration for the `calm-backend user …` command line.
impl PgUsers {
    /// Creates the user, or updates role/name/email/password of an existing one.
    pub async fn upsert(&self, u: &NewUser) -> AppResult<bool> {
        let row = sqlx::query!(
            r#"INSERT INTO users (id, username, display_name, email, realm, role, password_hash)
               VALUES ($1, $2, $3, $4, $5, $6, $7)
               ON CONFLICT (username) DO UPDATE SET display_name = EXCLUDED.display_name,
                   email = EXCLUDED.email, role = EXCLUDED.role, password_hash = EXCLUDED.password_hash,
                   enabled = TRUE
               RETURNING (xmax = 0) AS "created!""#,
            Uuid::now_v7(),
            u.username,
            u.display_name,
            u.email,
            u.realm.as_str(),
            u.role.as_str(),
            u.password_hash,
        )
        .fetch_one(&self.0)
        .await?;
        Ok(row.created)
    }

    /// Sets a new password and signs the user out everywhere. False when the user is unknown.
    pub async fn set_password(&self, username: &str, hash: &str) -> AppResult<bool> {
        let mut tx = self.0.begin().await?;
        let id = sqlx::query_scalar!(
            "UPDATE users SET password_hash = $2 WHERE username = $1 RETURNING id",
            username,
            hash
        )
        .fetch_optional(&mut *tx)
        .await?;
        if let Some(id) = id {
            sqlx::query!("DELETE FROM sessions WHERE user_id = $1", id)
                .execute(&mut *tx)
                .await?;
        }
        tx.commit().await?;
        Ok(id.is_some())
    }

    /// Enables or disables the user; disabling also ends their sessions.
    pub async fn set_enabled(&self, username: &str, enabled: bool) -> AppResult<bool> {
        let mut tx = self.0.begin().await?;
        let id = sqlx::query_scalar!(
            "UPDATE users SET enabled = $2 WHERE username = $1 RETURNING id",
            username,
            enabled
        )
        .fetch_optional(&mut *tx)
        .await?;
        if let (Some(id), false) = (id, enabled) {
            sqlx::query!("DELETE FROM sessions WHERE user_id = $1", id)
                .execute(&mut *tx)
                .await?;
        }
        tx.commit().await?;
        Ok(id.is_some())
    }
}

#[derive(Clone)]
pub struct PgSessions(pub PgPool);

#[async_trait]
impl SessionRepo for PgSessions {
    async fn create(
        &self,
        id_hash: &[u8],
        user_id: Uuid,
        expires_at: DateTime<Utc>,
        ip: Option<String>,
        user_agent: Option<String>,
    ) -> AppResult<()> {
        sqlx::query!(
            "INSERT INTO sessions (id_hash, user_id, expires_at, ip, user_agent) VALUES ($1, $2, $3, $4::text::inet, $5)",
            id_hash,
            user_id,
            expires_at,
            ip,
            user_agent,
        )
        .execute(&self.0)
        .await?;
        Ok(())
    }

    async fn find(&self, id_hash: &[u8], idle_secs: i64) -> AppResult<Option<SessionUser>> {
        let Some(r) = sqlx::query!(
            "SELECT s.user_id, s.last_seen_at, u.username, u.display_name, u.email, u.realm, u.role, u.enabled,
                    u.last_login_at
             FROM sessions s JOIN users u ON u.id = s.user_id
             WHERE s.id_hash = $1 AND u.enabled AND s.expires_at > now()
               AND s.last_seen_at > now() - make_interval(secs => $2)",
            id_hash,
            idle_secs as f64,
        )
        .fetch_optional(&self.0)
        .await?
        else {
            return Ok(None);
        };
        Ok(Some(SessionUser {
            user_id: r.user_id,
            account: account(
                r.username,
                r.display_name,
                r.email,
                &r.realm,
                &r.role,
                r.enabled,
                r.last_login_at,
            )?,
            last_seen_at: r.last_seen_at,
        }))
    }

    async fn touch(&self, id_hash: &[u8]) -> AppResult<()> {
        sqlx::query!(
            "UPDATE sessions SET last_seen_at = now() WHERE id_hash = $1",
            id_hash
        )
        .execute(&self.0)
        .await?;
        Ok(())
    }

    async fn delete(&self, id_hash: &[u8]) -> AppResult<()> {
        sqlx::query!("DELETE FROM sessions WHERE id_hash = $1", id_hash)
            .execute(&self.0)
            .await?;
        Ok(())
    }
}

#[derive(Clone)]
pub struct PgTasks(pub PgPool);

#[allow(clippy::too_many_arguments)]
fn task_row(
    upid: String,
    guest_type: &str,
    vmid: i32,
    node: String,
    guest_name: String,
    action: &str,
    status: &str,
    error: Option<String>,
    started_at: DateTime<Utc>,
    finished_at: Option<DateTime<Utc>>,
) -> AppResult<Task> {
    let bad = |what: &str, v: &str| AppError::internal(format_args!("bad task {what} {v}"));
    Ok(Task {
        id: upid,
        action: match action {
            "start" => PowerAction::Start,
            "shutdown" => PowerAction::Shutdown,
            "reboot" => PowerAction::Reboot,
            "stop" => PowerAction::Stop,
            other => return Err(bad("action", other)),
        },
        target: TaskTarget {
            kind: match guest_type {
                "qemu" => InstanceType::Qemu,
                "lxc" => InstanceType::Lxc,
                other => return Err(bad("type", other)),
            },
            vmid: u32::try_from(vmid).map_err(|_| bad("vmid", &vmid.to_string()))?,
            node,
            name: guest_name,
        },
        status: match status {
            "pending" => TaskStatus::Pending,
            "running" => TaskStatus::Running,
            "success" => TaskStatus::Success,
            "failed" => TaskStatus::Failed,
            other => return Err(bad("status", other)),
        },
        started_at,
        finished_at,
        error,
    })
}

fn type_str(kind: InstanceType) -> &'static str {
    match kind {
        InstanceType::Qemu => "qemu",
        InstanceType::Lxc => "lxc",
    }
}

fn status_str(s: TaskStatus) -> &'static str {
    match s {
        TaskStatus::Pending => "pending",
        TaskStatus::Running => "running",
        TaskStatus::Success => "success",
        TaskStatus::Failed => "failed",
    }
}

macro_rules! to_task {
    ($r:expr) => {
        task_row(
            $r.upid,
            &$r.guest_type,
            $r.vmid,
            $r.node,
            $r.guest_name,
            &$r.action,
            &$r.status,
            $r.error,
            $r.started_at,
            $r.finished_at,
        )
    };
}

#[async_trait]
impl TaskRepo for PgTasks {
    async fn insert(&self, t: &Task, user_id: Option<Uuid>) -> AppResult<()> {
        let result = sqlx::query!(
            "INSERT INTO tasks (upid, guest_type, vmid, node, guest_name, action, status, user_id, started_at)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
            t.id,
            type_str(t.target.kind),
            t.target.vmid as i32,
            t.target.node,
            t.target.name,
            t.action.as_str(),
            status_str(t.status),
            user_id,
            t.started_at,
        )
        .execute(&self.0)
        .await;
        match result {
            Ok(_) => Ok(()),
            // tasks_one_active_per_guest: someone else's click won the race.
            Err(sqlx::Error::Database(e)) if e.code().as_deref() == Some("23505") => {
                Err(super::repos::already_active(t.target.kind, t.target.vmid))
            }
            Err(e) => Err(e.into()),
        }
    }

    async fn get(&self, upid: &str) -> AppResult<Option<Task>> {
        sqlx::query!(
            "SELECT upid, guest_type, vmid, node, guest_name, action, status, error, started_at, finished_at
             FROM tasks WHERE upid = $1",
            upid
        )
        .fetch_optional(&self.0)
        .await?
        .map(|r| to_task!(r))
        .transpose()
    }

    async fn active_for(&self, kind: InstanceType, vmid: u32) -> AppResult<Option<Task>> {
        sqlx::query!(
            "SELECT upid, guest_type, vmid, node, guest_name, action, status, error, started_at, finished_at
             FROM tasks WHERE guest_type = $1 AND vmid = $2 AND status IN ('pending', 'running')",
            type_str(kind),
            vmid as i32
        )
        .fetch_optional(&self.0)
        .await?
        .map(|r| to_task!(r))
        .transpose()
    }

    async fn set_running(&self, upid: &str) -> AppResult<()> {
        sqlx::query!(
            "UPDATE tasks SET status = 'running' WHERE upid = $1 AND status = 'pending'",
            upid
        )
        .execute(&self.0)
        .await?;
        Ok(())
    }

    async fn finish(
        &self,
        upid: &str,
        status: TaskStatus,
        error: Option<String>,
    ) -> AppResult<Option<Task>> {
        sqlx::query!(
            "UPDATE tasks SET status = $2, error = $3, finished_at = now()
             WHERE upid = $1 AND status IN ('pending', 'running')
             RETURNING upid, guest_type, vmid, node, guest_name, action, status, error, started_at, finished_at",
            upid,
            status_str(status),
            error,
        )
        .fetch_optional(&self.0)
        .await?
        .map(|r| to_task!(r))
        .transpose()
    }

    async fn unfinished(&self) -> AppResult<Vec<Task>> {
        sqlx::query!(
            "SELECT upid, guest_type, vmid, node, guest_name, action, status, error, started_at, finished_at
             FROM tasks WHERE status IN ('pending', 'running') ORDER BY started_at"
        )
        .fetch_all(&self.0)
        .await?
        .into_iter()
        .map(|r| to_task!(r))
        .collect()
    }
}

/// Deletes rows past their retention (and expired sessions). Returns (activity events,
/// summary samples) removed.
pub async fn prune(pool: &PgPool, activity_days: u32, summary_days: u32) -> AppResult<(u64, u64)> {
    sqlx::query!(
        "DELETE FROM sessions WHERE expires_at < now() OR last_seen_at < now() - make_interval(secs => $1)",
        crate::security::session::IDLE.as_secs() as f64
    )
    .execute(pool)
    .await?;
    let a = sqlx::query!(
        "DELETE FROM activity_events WHERE ts < now() - make_interval(days => $1)",
        activity_days as i32
    )
    .execute(pool)
    .await?
    .rows_affected();
    let s = sqlx::query!(
        "DELETE FROM summary_samples WHERE hour < now() - make_interval(days => $1)",
        summary_days as i32
    )
    .execute(pool)
    .await?
    .rows_affected();
    Ok((a, s))
}

#[cfg(test)]
mod tests {
    use super::like_pattern;

    #[test]
    fn search_wildcards_are_escaped() {
        assert_eq!(like_pattern("50%_a\\b"), "%50\\%\\_a\\\\b%");
    }
}
