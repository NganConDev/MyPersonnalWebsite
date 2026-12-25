//! Personal Engineering Platform API (modular monolith).

pub mod config;
pub mod core;
pub mod features;
pub mod openapi;

use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use sqlx::PgPool;
use sqlx::migrate::Migrator;
use tokio::net::TcpListener;
use tokio::sync::watch;

use crate::core::db::MIGRATOR;
use crate::core::{error, telemetry, timeout};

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
    /// The migrations this binary expects; readiness compares them with the database (R17).
    pub migrator: &'static Migrator,
    /// Origin, cookie, proxy and key settings for the identity module (Feature 004).
    pub identity: Arc<features::identity::Settings>,
    /// Media byte store and ingest limiter (Feature 005 R7, R8).
    pub media: Arc<features::media::Media>,
    /// Publishers of every content module (Feature 005 R3): titles for `usedBy`, audit and the
    /// overview, so lower modules (media) never import content modules.
    pub registry: Arc<features::publishing::registry::Registry>,
    /// The environment the API runs in (main: from config). Tests default to development.
    pub app_env: config::AppEnv,
}

impl AppState {
    pub fn new(pool: PgPool, identity: features::identity::Settings) -> Self {
        Self {
            pool,
            migrator: &MIGRATOR,
            identity: Arc::new(identity),
            media: Arc::new(features::media::Media::on_disk(config::DEFAULT_MEDIA_ROOT)),
            registry: Arc::new(features::portfolio::registry()),
            app_env: config::AppEnv::Development,
        }
    }

    /// The environment from configuration (main only).
    pub fn with_app_env(mut self, app_env: config::AppEnv) -> Self {
        self.app_env = app_env;
        self
    }

    /// The publishing registry (main and tests: every content module's publishers).
    pub fn with_registry(mut self, registry: features::publishing::registry::Registry) -> Self {
        self.registry = Arc::new(registry);
        self
    }

    /// The media store and ingest limit to use (main: from config; tests: a temp directory).
    pub fn with_media(mut self, media: features::media::Media) -> Self {
        self.media = Arc::new(media);
        self
    }

    /// Readiness against another migration set (tests use fixture migrations).
    pub fn with_migrator(mut self, migrator: &'static Migrator) -> Self {
        self.migrator = migrator;
        self
    }
}

/// Assembles the HTTP application: the routes inside [`layers`].
pub fn build_app(state: AppState) -> Router {
    let (api, _) = openapi::split();

    layers(
        Router::new()
            .nest("/api/v1", api)
            // Public media bytes (Caddy routes /media/* and /files/* here; Feature 005 R8).
            .merge(features::media::serve::router())
            .fallback(error::not_found)
            .method_not_allowed_fallback(error::method_not_allowed)
            .with_state(state),
    )
}

/// The middleware around the routes. Layer order (outermost first):
/// request id → trace → no-store → timeout → routes. `no_store` sits outside `timeout`, so a
/// timeout `Problem` on `/auth` or `/owner` is `no-store` too (R19, security review F14).
pub fn layers(routes: Router) -> Router {
    routes
        .layer(axum::middleware::from_fn(timeout::timeout))
        .layer(axum::middleware::from_fn(
            features::identity::routes::no_store,
        ))
        .layer(telemetry::trace_layer())
        .layer(axum::middleware::from_fn(telemetry::request_id))
}

/// Serves until `shutdown` flips to true, then (research R15): drains in-flight requests and
/// closes the pool. Callers bound this with a deadline. Migrations are not run here: the
/// one-shot `api migrate` step owns them (Feature 004 R17).
pub async fn run(
    listener: TcpListener,
    app: Router,
    pool: PgPool,
    shutdown: watch::Receiver<bool>,
) -> std::io::Result<()> {
    let mut signal = shutdown.clone();
    // The connect info carries the TCP peer, from which the client address is resolved (R6).
    let served = axum::serve(
        listener,
        app.into_make_service_with_connect_info::<std::net::SocketAddr>(),
    )
    .with_graceful_shutdown(async move {
        let _ = signal.wait_for(|stop| *stop).await;
    })
    .await;
    pool.close().await;
    served
}
