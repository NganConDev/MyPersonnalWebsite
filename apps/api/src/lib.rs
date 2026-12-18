//! Personal Engineering Platform API (modular monolith).

pub mod config;
pub mod core;
pub mod features;

use std::time::Duration;

use axum::Router;
use sqlx::PgPool;
use tokio::net::TcpListener;
use tokio::sync::watch;
use tokio::task::JoinHandle;

use crate::core::db::MigrationStatus;
use crate::core::{error, telemetry};

/// Build version: short git SHA injected at build time, `dev` otherwise.
pub const VERSION: &str = match option_env!("GIT_SHA") {
    Some(v) => v,
    None => "dev",
};

/// Per-request timeout; long-running work must not run inside a request (Principle V).
pub const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    pub migrations: MigrationStatus,
}

impl AppState {
    /// State with migrations still `pending`.
    pub fn new(pool: PgPool) -> Self {
        Self::with_migrations(pool, MigrationStatus::new())
    }

    pub fn with_migrations(pool: PgPool, migrations: MigrationStatus) -> Self {
        Self { pool, migrations }
    }
}

/// Assembles the HTTP application. Layer order (outermost first):
/// request id → trace → timeout → routes.
pub fn build_app(state: AppState) -> Router {
    let api = Router::new().nest("/health", features::health::router());

    Router::new()
        .nest("/api/v1", api)
        .fallback(error::not_found)
        .method_not_allowed_fallback(error::method_not_allowed)
        .with_state(state)
        .layer(axum::middleware::from_fn(telemetry::timeout))
        .layer(telemetry::trace_layer())
        .layer(axum::middleware::from_fn(telemetry::request_id))
}

/// Serves until `shutdown` flips to true, then (research R15): drains in-flight requests,
/// waits for the migrator task to stop, and closes the pool. Callers bound this with a deadline.
pub async fn run(
    listener: TcpListener,
    app: Router,
    pool: PgPool,
    migrator: JoinHandle<()>,
    shutdown: watch::Receiver<bool>,
) -> std::io::Result<()> {
    let mut signal = shutdown.clone();
    let served = axum::serve(listener, app)
        .with_graceful_shutdown(async move {
            let _ = signal.wait_for(|stop| *stop).await;
        })
        .await;
    if let Err(err) = migrator.await {
        tracing::error!(error = %err, "migrator task ended abnormally");
    }
    pool.close().await;
    served
}
