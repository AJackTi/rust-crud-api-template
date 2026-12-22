//! Composition root of the CRUD API template.
//!
//! This is the only crate that knows every layer: it loads configuration,
//! connects SQLite, wires the concrete repository and health probe into the
//! application service, builds the Axum router and runs the HTTP server.

#![forbid(unsafe_code)]

use std::sync::Arc;

use anyhow::Context as _;
use axum::Router;
use crud_api::AppState;
use crud_application::TaskService;
use crud_infrastructure::{AppConfig, SqliteHealthProbe, SqliteTaskRepository, connect};
use tokio::net::TcpListener;

/// Builds the application state for a SQLite URL, applying embedded migrations.
///
/// # Errors
///
/// Returns an error when the database cannot be opened or a migration fails.
pub async fn build_state(database_url: &str) -> anyhow::Result<AppState> {
    let pool = connect(database_url)
        .await
        .context("connect to SQLite and run migrations")?;
    let repository = Arc::new(SqliteTaskRepository::new(pool.clone()));
    let tasks = Arc::new(TaskService::new(repository));
    let health = Arc::new(SqliteHealthProbe::new(pool));
    Ok(AppState::new(tasks, health))
}

/// Builds the complete Axum application for a SQLite URL.
///
/// # Errors
///
/// Returns an error when the database cannot be opened or a migration fails.
pub async fn build_app(database_url: &str) -> anyhow::Result<Router> {
    Ok(crud_api::app(build_state(database_url).await?))
}

/// Runs the HTTP server until `Ctrl+C` (or `SIGTERM` on Unix) is received.
///
/// # Errors
///
/// Returns an error when configuration is invalid, the port cannot be bound,
/// or the server stops unexpectedly.
pub async fn run() -> anyhow::Result<()> {
    init_tracing();

    let config = AppConfig::from_env().context("load configuration")?;
    let listener = TcpListener::bind(config.bind_address())
        .await
        .with_context(|| format!("bind {}", config.bind_address()))?;
    let address = listener.local_addr().context("read listener address")?;
    let app = build_app(&config.database_url).await?;

    tracing::info!(%address, "CRUD API listening (docs at /swagger-ui)");
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .context("serve HTTP")?;
    Ok(())
}

fn init_tracing() {
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info"));
    tracing_subscriber::fmt().with_env_filter(filter).init();
}

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };

    #[cfg(unix)]
    let terminate = async {
        if let Ok(mut signal) =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            signal.recv().await;
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        () = ctrl_c => {},
        () = terminate => {},
    }
    tracing::info!("shutdown signal received");
}
