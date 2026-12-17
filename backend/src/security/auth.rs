//! Who is calling: session cookie → user, with the demo and development bypasses; CSRF and
//! origin checks for state-changing requests; role checks.

use std::{
    net::{IpAddr, SocketAddr},
    time::Duration,
};

use axum::{
    extract::{ConnectInfo, FromRequestParts, Request, State},
    http::{HeaderMap, Method, header, request::Parts},
    middleware::Next,
    response::{IntoResponse, Response},
};
use chrono::Utc;

use crate::{
    domain::{Realm, Role, UserAccount},
    error::{ApiErrorCode, AppError, AppResult},
    security::session,
    state::AppState,
};

/// The signed-in user, put into request extensions by [`require_session`].
#[derive(Debug, Clone)]
pub struct CurrentUser {
    pub account: UserAccount,
    /// Present for a real session (absent for the demo/dev bypass).
    pub session_hash: Option<Vec<u8>>,
    /// The `users` row, for a real session.
    pub user_id: Option<uuid::Uuid>,
}

impl CurrentUser {
    pub fn username(&self) -> &str {
        &self.account.id
    }

    pub fn require(&self, role: Role) -> AppResult<()> {
        if self.account.role >= role {
            return Ok(());
        }
        Err(AppError::new(
            ApiErrorCode::PermissionDenied,
            format!(
                "This needs the {} role; you are signed in as {}.",
                role.as_str(),
                self.account.role.as_str()
            ),
        ))
    }
}

impl<S: Send + Sync> FromRequestParts<S> for CurrentUser {
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self, AppError> {
        parts
            .extensions
            .get::<CurrentUser>()
            .cloned()
            .ok_or_else(unauthenticated)
    }
}

fn unauthenticated() -> AppError {
    AppError::new(ApiErrorCode::Unauthenticated, "Sign in to continue.")
}

/// Only refresh `last_seen_at` once a minute, not on every poll.
const TOUCH_EVERY: Duration = Duration::from_secs(60);

pub fn bypass_account(username: &str, name: &str) -> UserAccount {
    let realm = username
        .rsplit_once('@')
        .and_then(|(_, r)| Realm::parse(r))
        .unwrap_or(Realm::Pve);
    UserAccount {
        id: username.to_owned(),
        name: name.to_owned(),
        email: String::new(),
        realm,
        role: Role::Administrator,
        enabled: true,
        last_login: None,
    }
}

/// The session (if any) behind a request, or the bypass user. `None` → signed out.
pub async fn resolve(s: &AppState, headers: &HeaderMap) -> AppResult<Option<CurrentUser>> {
    if s.config.proxmox.fake {
        // Demo cluster: nothing real to protect; everyone is the demo administrator.
        let account = s.users.find("wira@pve").await?.map(|r| r.account);
        return Ok(Some(CurrentUser {
            account: account.unwrap_or_else(|| bypass_account("wira@pve", "Made Wira")),
            session_hash: None,
            user_id: None,
        }));
    }
    let token = headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .find_map(session::from_cookie_header);
    if let Some(token) = token {
        let hash = session::hash_token(token);
        if let Some(found) = s
            .sessions
            .find(&hash, session::IDLE.as_secs() as i64)
            .await?
        {
            let age = (Utc::now() - found.last_seen_at)
                .to_std()
                .unwrap_or_default();
            if age >= TOUCH_EVERY {
                s.sessions.touch(&hash).await?;
            }
            return Ok(Some(CurrentUser {
                account: found.account,
                session_hash: Some(hash),
                user_id: Some(found.user_id),
            }));
        }
    }
    if let Some(dev) = &s.config.dev_auth_user {
        // Only possible with APP_ENV=development (checked at startup).
        return Ok(Some(CurrentUser {
            account: bypass_account(dev, dev),
            session_hash: None,
            user_id: None,
        }));
    }
    Ok(None)
}

/// Middleware for every API route except sign-in: no session → 401 `unauthenticated`.
pub async fn require_session(State(s): State<AppState>, mut req: Request, next: Next) -> Response {
    match resolve(&s, req.headers()).await {
        Ok(Some(user)) => {
            req.extensions_mut().insert(user);
            next.run(req).await
        }
        Ok(None) => unauthenticated().into_response(),
        Err(e) => e.into_response(),
    }
}

/// CSRF guard for the whole API: state-changing requests must carry `X-Requested-With: calm`
/// (a cross-site form or image cannot set it) and, when the browser sends `Origin`, come from
/// this site or `FRONTEND_ORIGIN`.
pub async fn csrf(State(s): State<AppState>, req: Request, next: Next) -> Response {
    if matches!(*req.method(), Method::GET | Method::HEAD | Method::OPTIONS) {
        return next.run(req).await;
    }
    let h = req.headers();
    if h.get("x-requested-with").and_then(|v| v.to_str().ok()) != Some("calm") {
        return AppError::new(
            ApiErrorCode::PermissionDenied,
            "Missing X-Requested-With header (CSRF protection).",
        )
        .into_response();
    }
    if let Some(origin) = h.get(header::ORIGIN).and_then(|v| v.to_str().ok()) {
        let host = h
            .get(header::HOST)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("");
        let same_site = origin
            .split_once("://")
            .is_some_and(|(_, rest)| rest == host);
        let allowed = s.config.frontend_origin.as_deref() == Some(origin);
        if !same_site && !allowed {
            tracing::warn!(%origin, "cross-origin request rejected");
            return AppError::new(
                ApiErrorCode::PermissionDenied,
                "Cross-origin request rejected.",
            )
            .into_response();
        }
    }
    next.run(req).await
}

/// The caller's IP: the socket peer, or with `TRUST_PROXY=true` the last `X-Forwarded-For` hop.
pub fn client_ip(
    s: &AppState,
    parts_ext: &axum::http::Extensions,
    headers: &HeaderMap,
) -> Option<IpAddr> {
    if s.config.trust_proxy
        && let Some(ip) = headers
            .get("x-forwarded-for")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.rsplit(',').next())
            .and_then(|v| v.trim().parse().ok())
    {
        return Some(ip);
    }
    parts_ext.get::<ConnectInfo<SocketAddr>>().map(|c| c.0.ip())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roles_are_ordered() {
        let viewer = CurrentUser {
            account: UserAccount {
                role: Role::Viewer,
                ..bypass_account("v@pve", "V")
            },
            session_hash: None,
            user_id: None,
        };
        assert!(viewer.require(Role::Viewer).is_ok());
        let e = viewer.require(Role::Operator).unwrap_err();
        assert_eq!(e.code(), ApiErrorCode::PermissionDenied);
        assert!(e.client_message().contains("Operator"));
        let admin = CurrentUser {
            account: bypass_account("a@pam", "A"),
            session_hash: None,
            user_id: None,
        };
        assert!(admin.require(Role::Administrator).is_ok());
        assert_eq!(admin.account.realm, Realm::Pam);
    }
}
