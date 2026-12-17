//! Repository ports. In-memory implementations serve the demo and the early stages;
//! PostgreSQL implementations replace them in stages 6 (settings, activity) and 7 (users).

use std::collections::HashMap;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use tokio::sync::RwLock;

use crate::{
    domain::{
        ActivityEvent, ActivityQuery, ActivityResult, AppSettings, ResourceType, UserAccount,
    },
    error::AppResult,
    security::crypto::Sealed,
};

/// An audit event to record; id and timestamp are assigned on insert.
#[derive(Debug, Clone)]
pub struct NewActivity {
    pub actor: String,
    pub resource_type: ResourceType,
    pub resource_id: String,
    pub resource_name: String,
    pub action: String,
    pub result: ActivityResult,
    pub message: String,
}

impl NewActivity {
    pub fn system(
        resource_type: ResourceType,
        id: &str,
        name: &str,
        action: &str,
        result: ActivityResult,
        message: String,
    ) -> Self {
        Self {
            actor: "system".into(),
            resource_type,
            resource_id: id.into(),
            resource_name: name.into(),
            action: action.into(),
            result,
            message,
        }
    }

    pub fn into_event(self, id: String, timestamp: DateTime<Utc>) -> ActivityEvent {
        ActivityEvent {
            id,
            timestamp,
            user: self.actor,
            resource_type: self.resource_type,
            resource_id: self.resource_id,
            resource_name: self.resource_name,
            action: self.action,
            result: self.result,
            message: self.message,
        }
    }
}

#[async_trait]
pub trait ActivityRepo: Send + Sync {
    /// Newest first, filtered, at most `query.effective_limit()` events.
    async fn list(&self, query: &ActivityQuery) -> AppResult<Vec<ActivityEvent>>;
    async fn record(&self, event: NewActivity) -> AppResult<()>;
}

/// A dashboard account as stored, with what sign-in needs.
#[derive(Debug, Clone)]
pub struct UserRecord {
    pub id: uuid::Uuid,
    pub account: UserAccount,
    pub password_hash: Option<String>,
}

pub struct NewUser {
    pub username: String,
    pub display_name: String,
    pub email: String,
    pub realm: crate::domain::Realm,
    pub role: crate::domain::Role,
    pub password_hash: String,
}

#[async_trait]
pub trait UserRepo: Send + Sync {
    async fn list(&self) -> AppResult<Vec<UserAccount>>;
    async fn find(&self, username: &str) -> AppResult<Option<UserRecord>>;
    async fn record_login(&self, id: uuid::Uuid) -> AppResult<()>;
}

/// A live session joined with its (enabled) user.
#[derive(Debug, Clone)]
pub struct SessionUser {
    pub user_id: uuid::Uuid,
    pub account: UserAccount,
    pub last_seen_at: DateTime<Utc>,
}

#[async_trait]
pub trait SessionRepo: Send + Sync {
    async fn create(
        &self,
        id_hash: &[u8],
        user_id: uuid::Uuid,
        expires_at: DateTime<Utc>,
        ip: Option<String>,
        user_agent: Option<String>,
    ) -> AppResult<()>;
    /// Only sessions within both the idle and absolute limits, of enabled users.
    async fn find(&self, id_hash: &[u8], idle_secs: i64) -> AppResult<Option<SessionUser>>;
    async fn touch(&self, id_hash: &[u8]) -> AppResult<()>;
    async fn delete(&self, id_hash: &[u8]) -> AppResult<()>;
}

/// Power-action tasks, keyed by UPID.
#[async_trait]
pub trait TaskRepo: Send + Sync {
    /// Fails with `operation_failed` when the guest already has an active task.
    async fn insert(
        &self,
        task: &crate::domain::Task,
        user_id: Option<uuid::Uuid>,
    ) -> AppResult<()>;
    async fn get(&self, upid: &str) -> AppResult<Option<crate::domain::Task>>;
    async fn active_for(
        &self,
        kind: crate::domain::InstanceType,
        vmid: u32,
    ) -> AppResult<Option<crate::domain::Task>>;
    async fn set_running(&self, upid: &str) -> AppResult<()>;
    /// Only moves an unfinished task to its terminal state (never rewrites a finished one).
    async fn finish(
        &self,
        upid: &str,
        status: crate::domain::TaskStatus,
        error: Option<String>,
    ) -> AppResult<Option<crate::domain::Task>>;
    async fn unfinished(&self) -> AppResult<Vec<crate::domain::Task>>;
}

#[derive(Default)]
pub struct MemoryTasks(RwLock<Vec<crate::domain::Task>>);

pub fn already_active(kind: crate::domain::InstanceType, vmid: u32) -> crate::error::AppError {
    let label = match kind {
        crate::domain::InstanceType::Qemu => "VM",
        crate::domain::InstanceType::Lxc => "Container",
    };
    crate::error::AppError::new(
        crate::error::ApiErrorCode::OperationFailed,
        format!("{label} {vmid} already has a task in progress. Wait for it to finish."),
    )
}

#[async_trait]
impl TaskRepo for MemoryTasks {
    async fn insert(&self, task: &crate::domain::Task, _: Option<uuid::Uuid>) -> AppResult<()> {
        let mut tasks = self.0.write().await;
        if tasks.iter().any(|t| {
            t.target.kind == task.target.kind
                && t.target.vmid == task.target.vmid
                && !t.status.is_terminal()
        }) {
            return Err(already_active(task.target.kind, task.target.vmid));
        }
        tasks.push(task.clone());
        Ok(())
    }
    async fn get(&self, upid: &str) -> AppResult<Option<crate::domain::Task>> {
        Ok(self.0.read().await.iter().find(|t| t.id == upid).cloned())
    }
    async fn active_for(
        &self,
        kind: crate::domain::InstanceType,
        vmid: u32,
    ) -> AppResult<Option<crate::domain::Task>> {
        Ok(self
            .0
            .read()
            .await
            .iter()
            .find(|t| t.target.kind == kind && t.target.vmid == vmid && !t.status.is_terminal())
            .cloned())
    }
    async fn set_running(&self, upid: &str) -> AppResult<()> {
        if let Some(t) = self
            .0
            .write()
            .await
            .iter_mut()
            .find(|t| t.id == upid && t.status == crate::domain::TaskStatus::Pending)
        {
            t.status = crate::domain::TaskStatus::Running;
        }
        Ok(())
    }
    async fn finish(
        &self,
        upid: &str,
        status: crate::domain::TaskStatus,
        error: Option<String>,
    ) -> AppResult<Option<crate::domain::Task>> {
        let mut tasks = self.0.write().await;
        let Some(t) = tasks
            .iter_mut()
            .find(|t| t.id == upid && !t.status.is_terminal())
        else {
            return Ok(None);
        };
        t.status = status;
        t.error = error;
        t.finished_at = Some(Utc::now());
        Ok(Some(t.clone()))
    }
    async fn unfinished(&self) -> AppResult<Vec<crate::domain::Task>> {
        Ok(self
            .0
            .read()
            .await
            .iter()
            .filter(|t| !t.status.is_terminal())
            .cloned()
            .collect())
    }
}

/// Demo mode has no sign-in (everyone is the demo administrator), so no sessions exist.
pub struct NoSessions;

#[async_trait]
impl SessionRepo for NoSessions {
    async fn create(
        &self,
        _: &[u8],
        _: uuid::Uuid,
        _: DateTime<Utc>,
        _: Option<String>,
        _: Option<String>,
    ) -> AppResult<()> {
        Ok(())
    }
    async fn find(&self, _: &[u8], _: i64) -> AppResult<Option<SessionUser>> {
        Ok(None)
    }
    async fn touch(&self, _: &[u8]) -> AppResult<()> {
        Ok(())
    }
    async fn delete(&self, _: &[u8]) -> AppResult<()> {
        Ok(())
    }
}

/// Read access to the effective settings (implemented by the settings service).
#[async_trait]
pub trait SettingsRepo: Send + Sync {
    async fn get(&self) -> AppResult<AppSettings>;
}

/// The settings row as stored: JSON document plus the sealed token secret.
#[derive(Debug, Clone)]
pub struct StoredSettings {
    pub data: serde_json::Value,
    pub sealed: Option<(Vec<u8>, Vec<u8>)>,
}

pub enum SecretWrite {
    Keep,
    Set(Sealed),
}

#[async_trait]
pub trait SettingsStore: Send + Sync {
    async fn load(&self) -> AppResult<Option<StoredSettings>>;
    async fn save(&self, data: &AppSettings, secret: SecretWrite) -> AppResult<()>;
}

/// Hourly counts for the "vs 24h ago" trends.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Sample {
    pub vms: i32,
    pub lxc: i32,
    pub running: i32,
}

#[async_trait]
pub trait SampleStore: Send + Sync {
    /// First sample of an hour wins; later ones in the same hour are ignored.
    async fn record(&self, hour: DateTime<Utc>, sample: Sample) -> AppResult<()>;
    async fn at(&self, hour: DateTime<Utc>) -> AppResult<Option<Sample>>;
}

pub struct MemoryActivity {
    events: RwLock<Vec<ActivityEvent>>,
}

impl MemoryActivity {
    pub fn new(mut events: Vec<ActivityEvent>) -> Self {
        events.sort_by_key(|e| std::cmp::Reverse(e.timestamp));
        Self {
            events: RwLock::new(events),
        }
    }
}

/// The filter semantics every implementation must follow (the SQL version mirrors it).
pub fn matches(e: &ActivityEvent, q: &ActivityQuery) -> bool {
    let eq = |filter: &Option<String>, value: &str| filter.as_deref().is_none_or(|f| f == value);
    q.since.is_none_or(|since| e.timestamp >= since)
        && eq(&q.user, &e.user)
        && q.resource_type.is_none_or(|t| t == e.resource_type)
        && eq(&q.resource_id, &e.resource_id)
        && eq(&q.action, &e.action)
        && q.result.is_none_or(|r| r == e.result)
        && q.search
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .is_none_or(|s| {
                let s = s.to_lowercase();
                [
                    &e.resource_name,
                    &e.resource_id,
                    &e.message,
                    &e.user,
                    &e.action,
                ]
                .iter()
                .any(|f| f.to_lowercase().contains(&s))
            })
}

#[async_trait]
impl ActivityRepo for MemoryActivity {
    async fn record(&self, event: NewActivity) -> AppResult<()> {
        let e = event.into_event(uuid::Uuid::now_v7().to_string(), Utc::now());
        self.events.write().await.insert(0, e);
        Ok(())
    }

    async fn list(&self, q: &ActivityQuery) -> AppResult<Vec<ActivityEvent>> {
        let events = self.events.read().await;
        Ok(events
            .iter()
            .filter(|e| matches(e, q))
            .take(q.effective_limit() as usize)
            .cloned()
            .collect())
    }
}

pub struct MemoryUsers(pub Vec<UserAccount>);

#[async_trait]
impl UserRepo for MemoryUsers {
    async fn list(&self) -> AppResult<Vec<UserAccount>> {
        Ok(self.0.clone())
    }
    async fn find(&self, username: &str) -> AppResult<Option<UserRecord>> {
        Ok(self
            .0
            .iter()
            .find(|u| u.id == username)
            .map(|u| UserRecord {
                id: uuid::Uuid::nil(),
                account: u.clone(),
                password_hash: None,
            }))
    }

    async fn record_login(&self, _: uuid::Uuid) -> AppResult<()> {
        Ok(())
    }
}

#[derive(Default)]
pub struct MemorySettingsStore(RwLock<Option<StoredSettings>>);

#[async_trait]
impl SettingsStore for MemorySettingsStore {
    async fn load(&self) -> AppResult<Option<StoredSettings>> {
        Ok(self.0.read().await.clone())
    }

    async fn save(&self, data: &AppSettings, secret: SecretWrite) -> AppResult<()> {
        let mut slot = self.0.write().await;
        let sealed = match secret {
            SecretWrite::Keep => slot.as_ref().and_then(|s| s.sealed.clone()),
            SecretWrite::Set(s) => Some((s.ciphertext, s.nonce)),
        };
        *slot = Some(StoredSettings {
            data: serde_json::to_value(data).unwrap_or_default(),
            sealed,
        });
        Ok(())
    }
}

#[derive(Default)]
pub struct MemorySamples(RwLock<HashMap<DateTime<Utc>, Sample>>);

#[async_trait]
impl SampleStore for MemorySamples {
    async fn record(&self, hour: DateTime<Utc>, sample: Sample) -> AppResult<()> {
        self.0.write().await.entry(hour).or_insert(sample);
        Ok(())
    }

    async fn at(&self, hour: DateTime<Utc>) -> AppResult<Option<Sample>> {
        Ok(self.0.read().await.get(&hour).copied())
    }
}

#[cfg(test)]
mod tests {
    use chrono::{Duration, Utc};

    use super::*;
    use crate::domain::{ActivityResult, ResourceType};

    fn ev(id: &str, mins_ago: i64, user: &str, result: ActivityResult, msg: &str) -> ActivityEvent {
        ActivityEvent {
            id: id.into(),
            timestamp: Utc::now() - Duration::minutes(mins_ago),
            user: user.into(),
            resource_type: ResourceType::Vm,
            resource_id: "100".into(),
            resource_name: "opnsense-fw".into(),
            action: "reboot".into(),
            result,
            message: msg.into(),
        }
    }

    #[tokio::test]
    async fn filters_search_order_and_limit() {
        let repo = MemoryActivity::new(vec![
            ev(
                "old",
                300,
                "root@pam",
                ActivityResult::Success,
                "VM 100 rebooted",
            ),
            ev(
                "new",
                5,
                "wira@pve",
                ActivityResult::Failed,
                "TASK ERROR: lock timeout",
            ),
            ev(
                "mid",
                60,
                "wira@pve",
                ActivityResult::Success,
                "VM 100 rebooted",
            ),
        ]);
        let ids = |v: Vec<ActivityEvent>| v.into_iter().map(|e| e.id).collect::<Vec<_>>();

        assert_eq!(
            ids(repo.list(&ActivityQuery::default()).await.unwrap()),
            ["new", "mid", "old"]
        );
        let q = ActivityQuery {
            user: Some("wira@pve".into()),
            ..Default::default()
        };
        assert_eq!(ids(repo.list(&q).await.unwrap()), ["new", "mid"]);
        let q = ActivityQuery {
            search: Some("LOCK".into()),
            ..Default::default()
        };
        assert_eq!(ids(repo.list(&q).await.unwrap()), ["new"]);
        let q = ActivityQuery {
            since: Some(Utc::now() - Duration::minutes(90)),
            ..Default::default()
        };
        assert_eq!(ids(repo.list(&q).await.unwrap()), ["new", "mid"]);
        let q = ActivityQuery {
            result: Some(ActivityResult::Success),
            limit: Some(1),
            ..Default::default()
        };
        assert_eq!(ids(repo.list(&q).await.unwrap()), ["mid"]);
    }
}
