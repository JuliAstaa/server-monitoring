use std::time::Duration;

use anyhow::Context;
use calm_backend::{
    app,
    config::{AppEnv, Config},
    routes, store,
};
use tokio::{net::TcpListener, sync::watch};
use tracing_subscriber::{EnvFilter, layer::SubscriberExt, util::SubscriberInitExt};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // `.env` is optional: production passes real environment variables.
    let dotenv = dotenvy::dotenv().ok();
    let config = Config::from_env().context("invalid configuration")?;
    // The `user` command line prints its own output; only warnings from the libraries.
    let cli = std::env::args().nth(1).is_some();
    init_tracing(config.app_env, cli);
    if let Some(path) = dotenv {
        tracing::debug!(path = %path.display(), "loaded .env");
    }

    let (db, target) = store::connect_lazy(&config.database_url).map_err(anyhow::Error::msg)?;

    // `calm-backend user …`: account administration, then exit.
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some((first, rest)) = args.split_first() {
        if first != "user" {
            anyhow::bail!("unknown command `{first}`\n{}", calm_backend::cli::USAGE);
        }
        store::MIGRATOR
            .run(&db)
            .await
            .context("cannot reach or migrate the database")?;
        let result = calm_backend::cli::run(rest, db.clone()).await;
        db.close().await;
        return result.map_err(anyhow::Error::msg);
    }
    tracing::info!(
        env = ?config.app_env,
        bind = %config.bind_addr,
        db_host = %target.host,
        db_port = target.port,
        db_name = target.database.as_deref().unwrap_or("(default)"),
        proxmox = if config.proxmox.fake {
            "(demo cluster)"
        } else {
            config.proxmox.api_url.as_deref().unwrap_or("(not set)")
        },
        proxmox_fake = config.proxmox.fake,
        verify_tls = config.proxmox.verify_tls,
        read_only = config.read_only,
        "starting calm-backend"
    );
    if !config.proxmox.verify_tls {
        tracing::warn!(
            "PROXMOX_VERIFY_TLS=false: Proxmox certificates are NOT verified; prefer PROXMOX_CA_CERT"
        );
    }
    if !config.read_only {
        tracing::warn!("READ_ONLY=false: power actions are enabled");
    }

    let (shutdown_tx, shutdown_rx) = watch::channel(false);
    let migrations = config.auto_migrate.then(|| {
        tokio::spawn(store::migrate_with_retry(
            db.clone(),
            Duration::from_secs(10),
            shutdown_rx.clone(),
        ))
    });

    let state = app::build_state(config.clone(), db.clone());
    let background = app::spawn_background(&state, shutdown_rx.clone(), migrations);

    let listener = TcpListener::bind(config.bind_addr)
        .await
        .with_context(|| format!("cannot bind {}", config.bind_addr))?;
    tracing::info!(addr = %config.bind_addr, "listening");

    axum::serve(
        listener,
        routes::router(state).into_make_service_with_connect_info::<std::net::SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown_signal())
    .await
    .context("server error")?;

    // In-flight requests are done; stop background work, then close the pool.
    tracing::info!("shutting down");
    let _ = shutdown_tx.send(true);
    let _ = tokio::time::timeout(app::SHUTDOWN_GRACE, futures_join(background)).await;
    db.close().await;
    tracing::info!("bye");
    Ok(())
}

async fn futures_join(tasks: Vec<tokio::task::JoinHandle<()>>) {
    for t in tasks {
        let _ = t.await;
    }
}

fn init_tracing(env: AppEnv, cli: bool) {
    let filter = if cli {
        EnvFilter::new("warn")
    } else {
        EnvFilter::try_from_default_env()
            .unwrap_or_else(|_| EnvFilter::new("info,calm_backend=debug,tower_http=info"))
    };
    let registry = tracing_subscriber::registry().with(filter);
    if env.is_development() {
        registry.with(tracing_subscriber::fmt::layer()).init();
    } else {
        registry
            .with(tracing_subscriber::fmt::layer().json().flatten_event(true))
            .init();
    }
}

/// Ctrl-C in a terminal, SIGTERM from systemd or a container runtime.
async fn shutdown_signal() {
    let ctrl_c = async {
        if let Err(e) = tokio::signal::ctrl_c().await {
            tracing::error!(error = %e, "cannot listen for Ctrl-C");
            std::future::pending::<()>().await;
        }
    };
    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut s) => {
                s.recv().await;
            }
            Err(e) => {
                tracing::error!(error = %e, "cannot listen for SIGTERM");
                std::future::pending::<()>().await;
            }
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
}
