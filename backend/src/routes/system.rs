//! Activity log, settings, users and tasks.

use axum::{Json, extract::State, http::StatusCode};

use super::cluster::parse_guest_path;
use crate::{
    domain::*,
    error::{AppError, AppResult},
    extract::{Json as JsonBody, Path, Query},
    security::auth::CurrentUser,
    state::AppState,
    store::repos::SettingsRepo as _,
};

pub async fn activity(
    State(s): State<AppState>,
    Query(q): Query<ActivityQuery>,
) -> AppResult<Json<Vec<ActivityEvent>>> {
    if q.limit == Some(0) || q.limit.is_some_and(|l| l > ActivityQuery::MAX_LIMIT) {
        return Err(AppError::invalid(format!(
            "limit must be between 1 and {}.",
            ActivityQuery::MAX_LIMIT
        )));
    }
    Ok(Json(s.activity.list(&q).await?))
}

pub async fn settings(State(s): State<AppState>) -> AppResult<Json<AppSettings>> {
    Ok(Json(s.settings.get().await?))
}

/// Partial update (Administrator). The token secret is write-only: encrypted at rest, never
/// returned.
pub async fn update_settings(
    State(s): State<AppState>,
    user: CurrentUser,
    JsonBody(update): JsonBody<SettingsUpdate>,
) -> AppResult<Json<AppSettings>> {
    user.require(Role::Administrator)?;
    Ok(Json(s.settings.update(update, user.username()).await?))
}

pub async fn test_connection(
    State(s): State<AppState>,
    user: CurrentUser,
) -> AppResult<Json<ConnectionTestResult>> {
    user.require(Role::Administrator)?;
    Ok(Json(s.source.test_connection().await))
}

pub async fn users(
    State(s): State<AppState>,
    user: CurrentUser,
) -> AppResult<Json<Vec<UserAccount>>> {
    user.require(Role::Administrator)?;
    Ok(Json(s.users.list().await?))
}

pub async fn task(State(s): State<AppState>, Path(id): Path<String>) -> AppResult<Json<Task>> {
    s.power
        .tasks
        .get(&id)
        .await?
        .map(Json)
        .ok_or_else(|| AppError::not_found(format!("Task {id} does not exist.")))
}

/// Starts a power action. 202 with the task in `pending`; the outcome comes from `/tasks/{id}`.
pub async fn power_action(
    State(s): State<AppState>,
    user: CurrentUser,
    Path((kind, vmid)): Path<(String, String)>,
    JsonBody(body): JsonBody<PowerActionBody>,
) -> AppResult<(StatusCode, Json<Task>)> {
    let (kind, vmid) = parse_guest_path(&kind, &vmid)?;
    let task = s.power.request(&user, kind, vmid, body).await?;
    Ok((StatusCode::ACCEPTED, Json(task)))
}
