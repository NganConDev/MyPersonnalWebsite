//! Database pool (research R5).

use std::time::Duration;

use sqlx::PgPool;
use sqlx::postgres::PgPoolOptions;

use crate::config::Secret;

/// Creates a bounded pool without connecting, so the API starts while the database is down.
/// Broken connections are replaced on the next acquire, so recovery needs no restart.
pub fn connect_lazy(url: &Secret) -> Result<PgPool, sqlx::Error> {
    PgPoolOptions::new()
        .max_connections(10)
        .acquire_timeout(Duration::from_secs(2))
        .idle_timeout(Duration::from_secs(300))
        .connect_lazy(url.expose())
}
