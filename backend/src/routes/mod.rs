pub mod auth;
pub mod cluster;
pub mod health;
pub mod metrics;
pub mod system;
pub mod web;

use std::sync::Arc;

use axum::{
    Router,
    http::{HeaderName, HeaderValue, Method, Request, Uri, header},
    middleware,
    routing::{get, post},
};
use tower::ServiceBuilder;
use tower_http::{
    cors::CorsLayer,
    request_id::{MakeRequestUuid, PropagateRequestIdLayer, SetRequestIdLayer},
    trace::TraceLayer,
};

use crate::{error::AppError, state::AppState};

const REQUEST_ID: HeaderName = HeaderName::from_static("x-request-id");

/// The full HTTP app: probes at the root, the JSON API under `/api/v1`.
pub fn router(state: AppState) -> Router {
    let cors = state
        .config
        .app_env
        .is_development()
        .then(|| dev_cors(state.config.frontend_origin.as_deref()))
        .flatten();

    // Production: the SPA from STATIC_DIR, with a CSP pinned to its inline scripts.
    let static_dir = state.config.static_dir.clone();
    let csp = static_dir.as_ref().and_then(|dir| match std::fs::read_to_string(dir.join("index.html")) {
        Ok(html) => HeaderValue::from_str(&web::content_security_policy(&html)).ok().map(Arc::new),
        Err(e) => {
            tracing::warn!(dir = %dir.display(), error = %e, "STATIC_DIR has no readable index.html; not serving the SPA");
            None
        }
    });
    let app = Router::new()
        .route("/healthz", get(health::healthz))
        .route("/readyz", get(health::readyz))
        .nest("/api/v1", api(state.clone()));
    let app = match (&static_dir, &csp) {
        (Some(dir), Some(_)) => app.fallback_service(web::spa(dir)),
        _ => app.fallback(not_found),
    };

    app.with_state(state)
        .layer(middleware::from_fn(move |req, next| web::security_headers(csp.clone(), req, next)))
        .layer(middleware::from_fn(web::deadline))
        .layer(option_layer(cors))
        .layer(
            ServiceBuilder::new()
                // Outermost: every request gets an id (or keeps the caller's)...
                .layer(SetRequestIdLayer::new(REQUEST_ID, MakeRequestUuid))
                // ...which the trace span records, so every log line of a request carries it...
                .layer(TraceLayer::new_for_http().make_span_with(|req: &Request<_>| {
                    let id = req.headers().get(REQUEST_ID).and_then(|v| v.to_str().ok()).unwrap_or("-");
                    // Path only: query strings can hold search terms.
                    tracing::info_span!("request", request_id = %id, method = %req.method(), path = %req.uri().path())
                }))
                // ...and the response echoes, so a user can quote it in a bug report.
                .layer(PropagateRequestIdLayer::new(REQUEST_ID)),
        )
}

/// The JSON contract (`docs/contract/http-client.ts`).
fn api(state: AppState) -> Router<AppState> {
    let protected = Router::new()
        .route("/connection", get(cluster::connection))
        .route("/summary", get(cluster::summary))
        .route("/metrics/cluster", get(metrics::cluster))
        .route("/nodes", get(cluster::nodes))
        .route("/nodes/{node}", get(cluster::node))
        .route("/nodes/{node}/metrics", get(metrics::node))
        .route("/instances", get(cluster::instances))
        .route("/instances/{type}/{vmid}", get(cluster::instance))
        .route("/instances/{type}/{vmid}/metrics", get(metrics::instance))
        .route(
            "/instances/{type}/{vmid}/actions",
            post(system::power_action),
        )
        .route("/tasks/{id}", get(system::task))
        .route("/storage", get(cluster::storage))
        .route("/network/interfaces", get(cluster::network_interfaces))
        .route("/network/metrics", get(metrics::network))
        .route("/activity", get(system::activity))
        .route(
            "/settings",
            get(system::settings).patch(system::update_settings),
        )
        .route("/settings/connection/test", post(system::test_connection))
        .route("/users", get(system::users))
        .route("/auth/me", get(auth::me))
        .fallback(not_found)
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            crate::security::auth::require_session,
        ));
    Router::new()
        .route("/auth/login", post(auth::login))
        .route("/auth/logout", post(auth::logout))
        .merge(protected)
        .layer(middleware::from_fn_with_state(
            state,
            crate::security::auth::csrf,
        ))
}

async fn not_found(uri: Uri) -> AppError {
    AppError::not_found(format!("No API endpoint at {}.", uri.path()))
}

/// CORS exists only for the Vite dev server; production serves the SPA from the same origin.
fn dev_cors(origin: Option<&str>) -> Option<CorsLayer> {
    let origin = origin?;
    match HeaderValue::from_str(origin) {
        Ok(value) => Some(
            CorsLayer::new()
                .allow_origin(value)
                .allow_credentials(true)
                .allow_methods([Method::GET, Method::POST, Method::PATCH])
                .allow_headers([
                    header::CONTENT_TYPE,
                    HeaderName::from_static("x-requested-with"),
                ]),
        ),
        Err(_) => {
            tracing::warn!("FRONTEND_ORIGIN is not a valid header value; CORS disabled");
            None
        }
    }
}

fn option_layer<L>(layer: Option<L>) -> tower::util::Either<L, tower::layer::util::Identity> {
    match layer {
        Some(l) => tower::util::Either::Left(l),
        None => tower::util::Either::Right(tower::layer::util::Identity::new()),
    }
}
