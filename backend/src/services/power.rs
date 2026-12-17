//! Power actions: validate against the snapshot, call Proxmox, record the task, then watch it
//! until Proxmox reports it stopped. `success` only ever comes from `exitstatus: "OK"`.

use std::{
    collections::HashSet,
    sync::{Arc, Mutex},
    time::Duration,
};

use chrono::Utc;
use tokio::sync::Notify;

use crate::{
    domain::*,
    error::{ApiErrorCode, AppError, AppResult},
    poller::record_all,
    proxmox::{PowerApi, ProxmoxTask},
    runtime::Runtime,
    security::auth::CurrentUser,
    snapshot::SnapshotCache,
    store::repos::{ActivityRepo, NewActivity, TaskRepo},
};

/// Upstream unreachable for this many polls (60 s at the default 1 s) → `failed`, never a
/// guessed success.
const OUTAGE_POLLS: u32 = 60;
/// A task still running after this many polls (15 min at 1 s) is reported failed.
const MAX_POLLS: u32 = 900;
/// Lines of the Proxmox task log quoted in a failure.
const LOG_TAIL: usize = 5;

pub struct PowerService {
    pub tasks: Arc<dyn TaskRepo>,
    pub activity: Arc<dyn ActivityRepo>,
    pub runtime: Arc<Runtime>,
    pub snapshot: Arc<SnapshotCache>,
    pub refresh: Arc<Notify>,
    pub read_only: bool,
    pub poll: Duration,
    /// Guests with a request between validation and the task row (double-click guard).
    in_flight: Mutex<HashSet<(InstanceType, u32)>>,
}

fn label(kind: InstanceType) -> &'static str {
    match kind {
        InstanceType::Qemu => "VM",
        InstanceType::Lxc => "Container",
    }
}

fn resource_type(kind: InstanceType) -> ResourceType {
    match kind {
        InstanceType::Qemu => ResourceType::Vm,
        InstanceType::Lxc => ResourceType::Lxc,
    }
}

fn requested(a: PowerAction) -> &'static str {
    match a {
        PowerAction::Start => "Start",
        PowerAction::Shutdown => "Shutdown",
        PowerAction::Reboot => "Reboot",
        PowerAction::Stop => "Force stop",
    }
}

fn done(a: PowerAction) -> &'static str {
    match a {
        PowerAction::Start => "started",
        PowerAction::Shutdown => "shut down",
        PowerAction::Reboot => "rebooted",
        PowerAction::Stop => "stopped (forced)",
    }
}

fn event(t: &Task, actor: &str, result: ActivityResult, message: String) -> NewActivity {
    NewActivity {
        actor: actor.into(),
        resource_type: resource_type(t.target.kind),
        resource_id: t.target.vmid.to_string(),
        resource_name: t.target.name.clone(),
        action: t.action.as_str().into(),
        result,
        message,
    }
}

/// Removes the double-click guard however the request ends.
struct InFlight<'a>(&'a PowerService, (InstanceType, u32));

impl Drop for InFlight<'_> {
    fn drop(&mut self) {
        if let Ok(mut set) = self.0.in_flight.lock() {
            set.remove(&self.1);
        }
    }
}

impl PowerService {
    pub fn new(
        tasks: Arc<dyn TaskRepo>,
        activity: Arc<dyn ActivityRepo>,
        runtime: Arc<Runtime>,
        snapshot: Arc<SnapshotCache>,
        refresh: Arc<Notify>,
        read_only: bool,
        poll: Duration,
    ) -> Arc<Self> {
        Arc::new(Self {
            tasks,
            activity,
            runtime,
            snapshot,
            refresh,
            read_only,
            poll,
            in_flight: Mutex::new(HashSet::new()),
        })
    }

    fn api(&self) -> AppResult<Arc<dyn PowerApi>> {
        self.runtime.current().power.clone().ok_or_else(|| {
            AppError::new(
                ApiErrorCode::ConnectionFailed,
                "Proxmox is not configured, so no power action can be sent.",
            )
        })
    }

    /// `POST /instances/{type}/{vmid}/actions`. Returns the task in `pending`.
    pub async fn request(
        self: &Arc<Self>,
        user: &CurrentUser,
        kind: InstanceType,
        vmid: u32,
        body: PowerActionBody,
    ) -> AppResult<Task> {
        user.require(Role::Operator)?;
        if self.read_only {
            return Err(AppError::new(
                ApiErrorCode::PermissionDenied,
                "This deployment is read-only.",
            ));
        }
        let what = format!("{} {vmid}", label(kind));
        let data = self.snapshot.data()?;
        let guest = data
            .instance(kind, vmid)
            .ok_or_else(|| AppError::not_found(format!("{what} does not exist.")))?;
        if guest.node != body.node {
            return Err(AppError::new(
                ApiErrorCode::OperationFailed,
                format!(
                    "{what} is on {} now, not {}. Refresh and try again.",
                    guest.node, body.node
                ),
            ));
        }
        if data
            .node(&guest.node)
            .is_none_or(|n| n.status != NodeStatus::Online)
        {
            return Err(AppError::new(
                ApiErrorCode::ConnectionFailed,
                format!("Node {} is offline.", guest.node),
            ));
        }
        if guest.tags.iter().any(|t| t == "template") {
            return Err(AppError::new(
                ApiErrorCode::OperationFailed,
                format!("{what} is a template; templates cannot be powered on or off."),
            ));
        }
        let allowed = match body.action {
            PowerAction::Start => guest.status == InstanceStatus::Stopped,
            _ => guest.status == InstanceStatus::Running,
        };
        if !allowed {
            let state = serde_json::to_value(guest.status)
                .ok()
                .and_then(|v| v.as_str().map(str::to_owned))
                .unwrap_or_default();
            return Err(AppError::new(
                ApiErrorCode::OperationFailed,
                format!(
                    "Cannot {} {what} while it is {state}.",
                    body.action.as_str()
                ),
            ));
        }
        let key = (kind, vmid);
        let _guard = {
            let mut set = self
                .in_flight
                .lock()
                .map_err(|_| AppError::internal("power guard poisoned"))?;
            if !set.insert(key) {
                return Err(crate::store::repos::already_active(kind, vmid));
            }
            InFlight(self, key)
        };
        if self.tasks.active_for(kind, vmid).await?.is_some() {
            return Err(crate::store::repos::already_active(kind, vmid));
        }

        let name = guest.name.clone();
        let node = guest.node.clone();
        drop(data);
        let upid = self.api()?.power(&node, kind, vmid, body.action).await?;
        let task = Task {
            id: upid,
            action: body.action,
            target: TaskTarget {
                kind,
                vmid,
                node,
                name,
            },
            status: TaskStatus::Pending,
            started_at: Utc::now(),
            finished_at: None,
            error: None,
        };
        // The action is already running in Proxmox: if recording fails, still watch it, so
        // the outcome is logged.
        if let Err(e) = self.tasks.insert(&task, user.user_id).await {
            tracing::error!(error = %e, upid = %task.id, "task row not stored");
            return Err(e);
        }
        tracing::info!(upid = %task.id, action = task.action.as_str(), %what, user = user.username(), "power action requested");
        record_all(
            &*self.activity,
            vec![event(
                &task,
                user.username(),
                ActivityResult::Info,
                format!(
                    "{} requested for {what} on {}",
                    requested(task.action),
                    task.target.node
                ),
            )],
        )
        .await;
        tokio::spawn(self.clone().watch(task.clone(), user.username().to_owned()));
        Ok(task)
    }

    /// Follows a task to its end. Also used on startup for rows left unfinished.
    pub async fn watch(self: Arc<Self>, task: Task, actor: String) {
        let started = tokio::time::Instant::now();
        let mut outage_since: Option<tokio::time::Instant> = None;
        let mut marked_running = task.status == TaskStatus::Running;
        let what = format!("{} {}", label(task.target.kind), task.target.vmid);
        let (status, error) = loop {
            tokio::time::sleep(self.poll).await;
            if started.elapsed() > self.poll * MAX_POLLS {
                break (
                    TaskStatus::Failed,
                    Some(format!(
                        "Proxmox still reported the task running after {} minutes; check it in Proxmox.",
                        (self.poll * MAX_POLLS).as_secs() / 60
                    )),
                );
            }
            let reply = match self.api() {
                Ok(api) => api.task_status(&task.target.node, &task.id).await,
                Err(e) => Err(e),
            };
            match reply {
                Ok(ProxmoxTask::Running) => {
                    outage_since = None;
                    if !marked_running {
                        marked_running = self.tasks.set_running(&task.id).await.is_ok();
                    }
                }
                Ok(ProxmoxTask::Stopped { exitstatus }) if exitstatus == "OK" => {
                    break (TaskStatus::Success, None);
                }
                Ok(ProxmoxTask::Stopped { exitstatus }) => {
                    let tail = match self.api() {
                        Ok(api) => api
                            .task_log_tail(&task.target.node, &task.id, LOG_TAIL)
                            .await
                            .unwrap_or_default(),
                        Err(_) => Vec::new(),
                    };
                    let mut msg = exitstatus;
                    let extra: Vec<&String> = tail
                        .iter()
                        .filter(|l| !msg.contains(l.trim_start_matches("TASK ERROR: ")))
                        .collect();
                    if !extra.is_empty() {
                        msg.push('\n');
                        msg.push_str(
                            &extra
                                .iter()
                                .map(|s| s.as_str())
                                .collect::<Vec<_>>()
                                .join("\n"),
                        );
                    }
                    break (TaskStatus::Failed, Some(msg));
                }
                Err(e) => {
                    let last_error = e.client_message();
                    let since = *outage_since.get_or_insert_with(tokio::time::Instant::now);
                    let limit = self.poll * OUTAGE_POLLS;
                    if since.elapsed() >= limit {
                        break (
                            TaskStatus::Failed,
                            Some(format!(
                                "Lost contact with Proxmox for over {} seconds while the task was running ({last_error}). \
                                 Its outcome is unknown; check the task in Proxmox.",
                                limit.as_secs()
                            )),
                        );
                    }
                }
            }
        };
        let finished = match self.tasks.finish(&task.id, status, error.clone()).await {
            Ok(Some(t)) => t,
            Ok(None) => return, // already finished by someone else
            Err(e) => {
                tracing::error!(error = %e, upid = %task.id, "could not store the task result");
                return;
            }
        };
        let (result, message) = match status {
            TaskStatus::Success => (
                ActivityResult::Success,
                format!("{what} {} on {}", done(task.action), task.target.node),
            ),
            _ => (
                ActivityResult::Failed,
                error.unwrap_or_else(|| format!("{} of {what} failed", requested(task.action))),
            ),
        };
        tracing::info!(upid = %finished.id, status = ?status, "power action finished");
        record_all(
            &*self.activity,
            vec![event(&finished, &actor, result, message)],
        )
        .await;
        // Show the new state as soon as Proxmox has it; never earlier.
        self.refresh.notify_one();
    }

    /// Resumes watching tasks left unfinished by a restart.
    pub async fn resume(self: &Arc<Self>) -> AppResult<usize> {
        let open = self.tasks.unfinished().await?;
        let n = open.len();
        for t in open {
            tracing::info!(upid = %t.id, "resuming task watcher");
            tokio::spawn(self.clone().watch(t, "system".into()));
        }
        Ok(n)
    }
}
