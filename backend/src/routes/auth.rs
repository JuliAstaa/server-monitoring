//! `POST /auth/login`, `POST /auth/logout`, `GET /auth/me`.

use std::time::{Duration, Instant};

use axum::{
    Json,
    extract::State,
    http::{HeaderMap, StatusCode, header, request::Parts},
    response::{AppendHeaders, IntoResponse, Response},
};
use chrono::Utc;
use serde::Deserialize;

use crate::{
    domain::{ActivityResult, ResourceType, UserAccount},
    error::{ApiErrorCode, AppError, AppResult},
    extract::Json as JsonBody,
    poller::record_all,
    security::{
        auth::{CurrentUser, client_ip, resolve},
        password,
        ratelimit::FailureLimiter,
        session,
    },
    state::AppState,
    store::repos::NewActivity,
};

/// Failed sign-ins allowed per 15 minutes: per client IP and per username.
pub struct LoginLimits {
    pub by_ip: FailureLimiter,
    pub by_user: FailureLimiter,
}

impl Default for LoginLimits {
    fn default() -> Self {
        let window = Duration::from_secs(15 * 60);
        Self {
            by_ip: FailureLimiter::new(20, window),
            by_user: FailureLimiter::new(5, window),
        }
    }
}

/// The body is never logged (it holds the password).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LoginBody {
    username: String,
    password: String,
}

fn secure_cookies(s: &AppState) -> bool {
    s.config.cookie_secure
}

fn login_event(username: &str, result: ActivityResult, message: String) -> NewActivity {
    // The username may be anything a stranger typed: keep it short.
    let name: String = username.chars().take(64).collect();
    NewActivity {
        actor: if result == ActivityResult::Success {
            name.clone()
        } else {
            "anonymous".into()
        },
        resource_type: ResourceType::System,
        resource_id: name.clone(),
        resource_name: name,
        action: if result == ActivityResult::Success {
            "login"
        } else {
            "login_failed"
        }
        .into(),
        result,
        message,
    }
}

pub async fn login(
    State(s): State<AppState>,
    parts: Parts,
    JsonBody(body): JsonBody<LoginBody>,
) -> AppResult<Response> {
    let username = body.username.trim().to_lowercase();
    if username.is_empty()
        || username.len() > 128
        || body.password.is_empty()
        || body.password.len() > 1024
    {
        return Err(AppError::invalid("Enter a username and password."));
    }
    if s.config.proxmox.fake {
        // Demo mode has no accounts to check; the demo administrator is always signed in.
        let me = resolve(&s, &parts.headers)
            .await?
            .ok_or_else(|| AppError::internal("demo user missing"))?;
        return Ok(Json(me.account).into_response());
    }
    let ip = client_ip(&s, &parts.extensions, &parts.headers);
    let ip_key = format!(
        "ip:{}",
        ip.map_or_else(|| "unknown".into(), |i| i.to_string())
    );
    let user_key = format!("user:{username}");
    let now = Instant::now();
    if let Some(wait) = s
        .login_limits
        .by_ip
        .blocked(&ip_key, now)
        .or_else(|| s.login_limits.by_user.blocked(&user_key, now))
    {
        return Err(AppError::new(
            ApiErrorCode::PermissionDenied,
            format!(
                "Too many failed sign-ins. Try again in {} minutes.",
                wait.as_secs().div_ceil(60).max(1)
            ),
        ));
    }

    let record = s.users.find(&username).await?;
    let hash = record.as_ref().and_then(|r| r.password_hash.clone());
    let password_ok = {
        let candidate = body.password;
        let phc = hash.unwrap_or_else(|| password::dummy_hash().to_owned());
        tokio::task::spawn_blocking(move || password::verify(&candidate, &phc))
            .await
            .map_err(|e| AppError::internal(format_args!("verify task: {e}")))?
    };
    let user = match record {
        Some(r) if password_ok && r.password_hash.is_some() && r.account.enabled => r,
        other => {
            s.login_limits.by_ip.fail(&ip_key, now);
            s.login_limits.by_user.fail(&user_key, now);
            let why = match &other {
                Some(r) if !r.account.enabled && password_ok => "account disabled",
                Some(_) => "wrong password",
                None => "unknown user",
            };
            tracing::info!(%username, reason = why, "sign-in failed");
            record_all(
                &*s.activity,
                vec![login_event(
                    &username,
                    ActivityResult::Warning,
                    format!("Failed sign-in for {username}"),
                )],
            )
            .await;
            // Same answer whatever the reason: no account enumeration.
            return Err(AppError::new(
                ApiErrorCode::Unauthenticated,
                "Wrong username or password.",
            ));
        }
    };
    s.login_limits.by_user.clear(&user_key);

    // Rotate: drop the session this browser had, then issue a fresh one.
    if let Ok(Some(old)) = resolve(&s, &parts.headers).await
        && let Some(h) = old.session_hash
    {
        s.sessions.delete(&h).await?;
    }
    let token = session::new_token();
    let expires = Utc::now()
        + chrono::TimeDelta::from_std(session::ABSOLUTE).unwrap_or(chrono::TimeDelta::days(7));
    let user_agent = parts
        .headers
        .get(header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .map(|v| v.chars().take(256).collect());
    s.sessions
        .create(
            &token.hash,
            user.id,
            expires,
            ip.map(|i| i.to_string()),
            user_agent,
        )
        .await?;
    s.users.record_login(user.id).await?;
    record_all(
        &*s.activity,
        vec![login_event(
            &username,
            ActivityResult::Success,
            format!("{username} signed in"),
        )],
    )
    .await;

    let mut account: UserAccount = user.account;
    account.last_login = Some(Utc::now());
    Ok((
        AppendHeaders([(
            header::SET_COOKIE,
            session::set_cookie(&token.token, secure_cookies(&s)),
        )]),
        Json(account),
    )
        .into_response())
}

pub async fn logout(State(s): State<AppState>, headers: HeaderMap) -> AppResult<Response> {
    if let Some(user) = resolve(&s, &headers).await?
        && let Some(h) = user.session_hash
    {
        s.sessions.delete(&h).await?;
    }
    Ok((
        StatusCode::NO_CONTENT,
        AppendHeaders([(
            header::SET_COOKIE,
            session::clear_cookie(secure_cookies(&s)),
        )]),
    )
        .into_response())
}

pub async fn me(user: CurrentUser) -> Json<UserAccount> {
    Json(user.account)
}
