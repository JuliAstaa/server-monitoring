//! Production serving: the built SPA from `STATIC_DIR` (same origin as the API, so no CORS and
//! the session cookie just works), security headers, request deadlines.

use std::{path::Path, sync::Arc, time::Duration};

use axum::{
    extract::Request,
    http::{HeaderName, HeaderValue, header},
    middleware::Next,
    response::{IntoResponse, Response},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use sha2::{Digest, Sha256};
use tower_http::services::{ServeDir, ServeFile};

use crate::error::{ApiErrorCode, AppError};

/// No request may hold a connection longer than this (upstream calls have their own, shorter,
/// timeouts; this is the backstop).
pub const REQUEST_DEADLINE: Duration = Duration::from_secs(60);

pub async fn deadline(req: Request, next: Next) -> Response {
    match tokio::time::timeout(REQUEST_DEADLINE, next.run(req)).await {
        Ok(res) => res,
        Err(_) => AppError::new(ApiErrorCode::Timeout, "The server took too long to answer.")
            .into_response(),
    }
}

/// `script-src` hashes for the inline scripts of the SPA shell (SvelteKit's bootstrap and the
/// theme snippet), so the policy needs no `'unsafe-inline'` for scripts.
pub fn content_security_policy(index_html: &str) -> String {
    let mut hashes = Vec::new();
    let mut rest = index_html;
    while let Some(start) = rest.find("<script>") {
        let after = &rest[start + "<script>".len()..];
        let Some(end) = after.find("</script>") else {
            break;
        };
        let body = &after[..end];
        hashes.push(format!(
            "'sha256-{}'",
            STANDARD.encode(Sha256::digest(body.as_bytes()))
        ));
        rest = &after[end..];
    }
    format!(
        "default-src 'self'; script-src 'self' {}; style-src 'self' 'unsafe-inline'; img-src 'self' data:; \
         font-src 'self' data:; connect-src 'self'; object-src 'none'; base-uri 'self'; form-action 'self'; \
         frame-ancestors 'none'",
        hashes.join(" ")
    )
    .replace("'self' ;", "'self';")
}

/// The SPA: real files when they exist, `index.html` for every other path (client routing).
pub fn spa(dir: &Path) -> ServeDir<ServeFile> {
    ServeDir::new(dir).fallback(ServeFile::new(dir.join("index.html")))
}

/// Headers on every response. `csp` is `None` when no SPA is served (API-only).
pub async fn security_headers(csp: Option<Arc<HeaderValue>>, req: Request, next: Next) -> Response {
    let api = req.uri().path().starts_with("/api/");
    let immutable = req.uri().path().starts_with("/_app/immutable/");
    let mut res = next.run(req).await;
    let h = res.headers_mut();
    let set = |h: &mut axum::http::HeaderMap, name: HeaderName, value: &'static str| {
        h.entry(name).or_insert(HeaderValue::from_static(value));
    };
    set(h, header::X_CONTENT_TYPE_OPTIONS, "nosniff");
    set(h, header::REFERRER_POLICY, "same-origin");
    set(h, header::X_FRAME_OPTIONS, "DENY");
    set(
        h,
        HeaderName::from_static("permissions-policy"),
        "camera=(), microphone=(), geolocation=()",
    );
    // Cluster data and settings must not sit in shared or disk caches.
    let cache = if api {
        "no-store"
    } else if immutable {
        "public, max-age=31536000, immutable"
    } else {
        "no-cache"
    };
    set(h, header::CACHE_CONTROL, cache);
    if let Some(csp) = csp {
        h.entry(header::CONTENT_SECURITY_POLICY)
            .or_insert((*csp).clone());
    }
    res
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn csp_hashes_each_inline_script() {
        let html = "<head><script>a()</script><script type=module src=/x.js></script></head><body><script>b()</script></body>";
        let csp = content_security_policy(html);
        let ha = STANDARD.encode(Sha256::digest(b"a()"));
        let hb = STANDARD.encode(Sha256::digest(b"b()"));
        assert!(
            csp.contains(&format!("'sha256-{ha}'")) && csp.contains(&format!("'sha256-{hb}'")),
            "{csp}"
        );
        assert!(
            !csp.contains("unsafe-inline';") || csp.contains("style-src 'self' 'unsafe-inline'")
        );
        assert!(
            !csp.split("script-src")
                .nth(1)
                .unwrap()
                .split(';')
                .next()
                .unwrap()
                .contains("unsafe")
        );
        assert!(csp.contains("frame-ancestors 'none'"));
    }
}
