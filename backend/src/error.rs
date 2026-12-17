//! The one error type handlers return. Every non-2xx response has the body
//! `{ "code": ApiErrorCode, "message": string }` (contract section 3).

use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde::Serialize;
use thiserror::Error;

/// Mirrors `ApiErrorCode` in `frontend/src/lib/api/errors.ts` (same order).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ApiErrorCode {
    ConnectionFailed,
    Timeout,
    PermissionDenied,
    NotFound,
    MetricsUnavailable,
    OperationFailed,
    /// A query or body value the server cannot accept. An invalid *path* is `NotFound`.
    InvalidRequest,
    /// No valid session: the client should send the user to the sign-in page.
    Unauthenticated,
    Unknown,
}

impl ApiErrorCode {
    pub fn status(self) -> StatusCode {
        match self {
            ApiErrorCode::ConnectionFailed => StatusCode::BAD_GATEWAY,
            ApiErrorCode::Timeout => StatusCode::GATEWAY_TIMEOUT,
            ApiErrorCode::PermissionDenied => StatusCode::FORBIDDEN,
            ApiErrorCode::NotFound => StatusCode::NOT_FOUND,
            ApiErrorCode::MetricsUnavailable => StatusCode::SERVICE_UNAVAILABLE,
            ApiErrorCode::OperationFailed => StatusCode::CONFLICT,
            ApiErrorCode::InvalidRequest => StatusCode::BAD_REQUEST,
            ApiErrorCode::Unauthenticated => StatusCode::UNAUTHORIZED,
            ApiErrorCode::Unknown => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct ErrorBody {
    pub code: ApiErrorCode,
    pub message: String,
}

#[derive(Debug, Error)]
pub enum AppError {
    /// An error whose message is safe to show the user.
    #[error("{code:?}: {message}")]
    Api { code: ApiErrorCode, message: String },

    /// Anything unexpected. The detail is logged, never sent to the client.
    #[error("internal error: {0}")]
    Internal(String),
}

impl AppError {
    pub fn new(code: ApiErrorCode, message: impl Into<String>) -> Self {
        AppError::Api {
            code,
            message: message.into(),
        }
    }

    pub fn not_found(message: impl Into<String>) -> Self {
        Self::new(ApiErrorCode::NotFound, message)
    }

    pub fn invalid(message: impl Into<String>) -> Self {
        Self::new(ApiErrorCode::InvalidRequest, message)
    }

    pub fn internal(detail: impl std::fmt::Display) -> Self {
        AppError::Internal(detail.to_string())
    }

    pub fn code(&self) -> ApiErrorCode {
        match self {
            AppError::Api { code, .. } => *code,
            AppError::Internal(_) => ApiErrorCode::Unknown,
        }
    }

    /// The text a client may see: internal details are never part of it.
    pub fn client_message(&self) -> String {
        match self {
            AppError::Api { message, .. } => message.clone(),
            AppError::Internal(_) => INTERNAL_MESSAGE.to_owned(),
        }
    }
}

const INTERNAL_MESSAGE: &str = "Something went wrong on the server. Check the server logs.";

impl From<sqlx::Error> for AppError {
    fn from(e: sqlx::Error) -> Self {
        AppError::internal(format_args!("database: {e}"))
    }
}

pub type AppResult<T> = Result<T, AppError>;

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (code, message) = match self {
            AppError::Api { code, message } => (code, message),
            AppError::Internal(detail) => {
                // Logged inside the request span, so the line carries the request id
                // that the client also receives in the `x-request-id` header.
                tracing::error!(%detail, "internal error");
                (ApiErrorCode::Unknown, INTERNAL_MESSAGE.to_owned())
            }
        };
        (code.status(), Json(ErrorBody { code, message })).into_response()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_serialize_as_the_contract_spells_them() {
        let json = serde_json::to_string(&[
            ApiErrorCode::ConnectionFailed,
            ApiErrorCode::MetricsUnavailable,
            ApiErrorCode::PermissionDenied,
        ])
        .unwrap();
        assert_eq!(
            json,
            r#"["connection_failed","metrics_unavailable","permission_denied"]"#
        );
    }

    #[test]
    fn statuses_match_the_contract_table() {
        use ApiErrorCode::*;
        let table = [
            (ConnectionFailed, 502),
            (Timeout, 504),
            (PermissionDenied, 403),
            (NotFound, 404),
            (MetricsUnavailable, 503),
            (OperationFailed, 409),
            (InvalidRequest, 400),
            (Unauthenticated, 401),
            (Unknown, 500),
        ];
        for (code, status) in table {
            assert_eq!(code.status().as_u16(), status, "{code:?}");
        }
    }

    #[tokio::test]
    async fn internal_errors_do_not_leak_details() {
        let res = AppError::internal("relation \"users\" password=hunter2").into_response();
        assert_eq!(res.status(), StatusCode::INTERNAL_SERVER_ERROR);
        let body = axum::body::to_bytes(res.into_body(), 4096).await.unwrap();
        let text = String::from_utf8(body.to_vec()).unwrap();
        assert!(text.contains(r#""code":"unknown""#), "{text}");
        assert!(
            !text.contains("hunter2") && !text.contains("relation"),
            "{text}"
        );
    }
}
