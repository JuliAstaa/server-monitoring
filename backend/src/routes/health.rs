//! Probes for process managers and load balancers. They sit outside `/api/v1` and need no login.

use axum::{
    Json,
    extract::State,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde_json::json;

use crate::{
    error::{ApiErrorCode, ErrorBody},
    state::AppState,
    store::{self, MigrationState},
};

/// The process is up. Never touches the database.
pub async fn healthz() -> Json<serde_json::Value> {
    Json(json!({ "status": "ok" }))
}

/// Ready to serve traffic: the database answers and every migration is applied.
pub async fn readyz(State(state): State<AppState>) -> Response {
    if let Err(e) = store::ping(&state.db).await {
        tracing::warn!(error = %e, "readiness: database unreachable");
        return not_ready(
            ApiErrorCode::ConnectionFailed,
            "The database is not reachable.",
        );
    }
    match store::migration_state(&state.db).await {
        Ok(MigrationState::UpToDate) => Json(json!({ "status": "ready" })).into_response(),
        Ok(MigrationState::Pending { applied, known }) => not_ready(
            ApiErrorCode::Unknown,
            format!("Database migrations are pending ({applied} of {known} applied)."),
        ),
        Err(e) => {
            tracing::warn!(error = %e, "readiness: could not read migration state");
            not_ready(
                ApiErrorCode::Unknown,
                "Could not read the database migration state.",
            )
        }
    }
}

/// Readiness failures are always 503, which is what probes expect, with the usual error body.
fn not_ready(code: ApiErrorCode, message: impl Into<String>) -> Response {
    (
        StatusCode::SERVICE_UNAVAILABLE,
        Json(ErrorBody {
            code,
            message: message.into(),
        }),
    )
        .into_response()
}
