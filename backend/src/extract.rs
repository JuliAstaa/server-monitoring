//! Extractors that turn axum's plain-text rejections into the contract's error body:
//! a bad query string or JSON body is `400 invalid_request`; a path that does not parse
//! (`/instances/foo/abc`) names nothing that exists, so it is `404 not_found`.

use axum::{
    extract::{FromRequest, FromRequestParts, Request, rejection::*},
    http::request::Parts,
};
use serde::de::DeserializeOwned;

use crate::error::AppError;

pub struct Query<T>(pub T);

impl<T: DeserializeOwned, S: Send + Sync> FromRequestParts<S> for Query<T> {
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, AppError> {
        match axum::extract::Query::<T>::from_request_parts(parts, state).await {
            Ok(axum::extract::Query(v)) => Ok(Query(v)),
            Err(e) => Err(AppError::invalid(query_message(&e))),
        }
    }
}

fn query_message(e: &QueryRejection) -> String {
    // serde's message names the field and the accepted values, e.g.
    // "range: unknown variant `2h`, expected one of `1h`, `6h`, `24h`, `7d`".
    let detail = e.body_text();
    let detail = detail
        .strip_prefix("Failed to deserialize query string: ")
        .unwrap_or(&detail);
    format!("Invalid query parameter: {detail}")
}

pub struct Json<T>(pub T);

impl<T: DeserializeOwned, S: Send + Sync> FromRequest<S> for Json<T> {
    type Rejection = AppError;

    async fn from_request(req: Request, state: &S) -> Result<Self, AppError> {
        match axum::Json::<T>::from_request(req, state).await {
            Ok(axum::Json(v)) => Ok(Json(v)),
            Err(JsonRejection::MissingJsonContentType(_)) => Err(AppError::invalid(
                "Send the body as JSON (Content-Type: application/json).",
            )),
            Err(e) => {
                // Never echo the body itself: it may hold a secret (settings, login).
                let detail = e.body_text();
                let detail = detail
                    .strip_prefix("Failed to deserialize the JSON body into the target type: ")
                    .unwrap_or(&detail);
                Err(AppError::invalid(format!("Invalid request body: {detail}")))
            }
        }
    }
}

pub struct Path<T>(pub T);

impl<T: DeserializeOwned + Send, S: Send + Sync> FromRequestParts<S> for Path<T> {
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, AppError> {
        match axum::extract::Path::<T>::from_request_parts(parts, state).await {
            Ok(axum::extract::Path(v)) => Ok(Path(v)),
            Err(_) => Err(AppError::not_found(format!(
                "Nothing exists at {}.",
                parts.uri.path()
            ))),
        }
    }
}
