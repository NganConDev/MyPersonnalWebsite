//! Personal Engineering Platform API (modular monolith).

pub mod config;
pub mod core;
pub mod features;

use std::time::Duration;

use axum::Router;
use sqlx::PgPool;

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
}

impl AppState {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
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
