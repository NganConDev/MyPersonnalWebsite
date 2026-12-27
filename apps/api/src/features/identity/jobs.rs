//! Daily identity cleanup (research R11, Feature 004 US8).
//!
//! One Tokio task, started from `serve`, runs once a minute after startup and then every 24
//! hours. A transaction-level advisory lock makes one instance do the work, and is released by
//! commit or rollback, so a failure can never leave it held.
//! - With the runtime pool it deletes sessions dead for more than 24 hours (FR-011), and
//!   challenges and throttle rows a day after they end.
//! - With a retention pool of 1 connection, opened only for the call, it runs
//!   `purge_expired_security_events()` (FR-031) and records `retention_purge` with the count.
//!   A failure is logged and recorded, retried the next day, and never touches readiness.

use std::time::Duration;

use sqlx::PgPool;
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use tokio::sync::watch;

use super::events::{self, Details, Event, EventType, Outcome};
use super::lock;
use crate::core::db::error_kind;

pub const FIRST_RUN_DELAY: Duration = Duration::from_secs(60);
pub const PERIOD: Duration = Duration::from_secs(24 * 60 * 60);
/// Advisory lock key: "nnk" + feature 004 + job 1.
pub const LOCK_KEY: i64 = 0x006e_6e6b_0004_0001;
const RETENTION_CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

/// What one run did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Run {
    /// Another instance holds the lock.
    Skipped,
    Done {
        sessions_deleted: u64,
        /// `None`: no retention credentials configured (development only) or the purge failed.
        events_purged: Option<i64>,
    },
}

/// One cleanup run. Errors are database errors of the runtime part; purge errors are recorded
/// and reported as `events_purged: None`.
pub async fn run_once(
    runtime: &PgPool,
    retention: Option<&PgConnectOptions>,
) -> Result<Run, sqlx::Error> {
    let mut tx = runtime.begin().await?;
    let locked = sqlx::query_scalar!(
        r#"SELECT pg_try_advisory_xact_lock($1) AS "locked!""#,
        LOCK_KEY
    )
    .fetch_one(&mut *tx)
    .await?;
    if !locked {
        tx.rollback().await?;
        return Ok(Run::Skipped);
    }

    // The purge uses another connection and has no fixed length, so it comes before any row is
    // locked: sign-ins and revocations wait for those.
    let purged = match retention {
        None => None,
        Some(options) => Some(purge(options).await),
    };

    lock::acquire(&mut tx, lock::WAIT).await?;
    let sessions_deleted = sqlx::query!(
        r#"DELETE FROM sessions
           WHERE LEAST(COALESCE(revoked_at, 'infinity'), idle_expires_at, absolute_expires_at)
                 < now() - interval '24 hours'"#
    )
    .execute(&mut *tx)
    .await?
    .rows_affected();
    // Challenges live 5 minutes and throttle windows 15; both go a day later (T047).
    sqlx::query!(
        "DELETE FROM auth_challenges
         WHERE LEAST(COALESCE(consumed_at, 'infinity'), expires_at) < now() - interval '24 hours'"
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query!(
        "DELETE FROM auth_throttle
         WHERE GREATEST(window_start, COALESCE(blocked_until, '-infinity'))
               < now() - interval '24 hours'"
    )
    .execute(&mut *tx)
    .await?;

    let events_purged = match purged {
        None => None,
        Some(result) => {
            let (outcome, count) = match result {
                Ok(n) => (Outcome::Success, Some(n)),
                Err(err) => {
                    tracing::error!(error = error_kind(&err), "security event purge failed");
                    (Outcome::Failure, None)
                }
            };
            let event = Event::new(EventType::RetentionPurge, outcome).details(Details {
                count,
                ..Details::default()
            });
            events::record(&mut *tx, &event).await?;
            count
        }
    };

    tx.commit().await?;
    Ok(Run::Done {
        sessions_deleted,
        events_purged,
    })
}

/// Calls the purge function with the retention credentials: the only thing they can do (R10).
async fn purge(options: &PgConnectOptions) -> Result<i64, sqlx::Error> {
    let pool = PgPoolOptions::new()
        .max_connections(1)
        .min_connections(0)
        .acquire_timeout(RETENTION_CONNECT_TIMEOUT)
        .connect_lazy_with(options.clone());
    // Not a checked macro: the offline metadata is prepared as the runtime role, which by design
    // cannot execute this function (R10). The statement has no parameters.
    let purged = sqlx::query_scalar::<_, i64>("SELECT public.purge_expired_security_events()")
        .fetch_one(&pool)
        .await;
    pool.close().await;
    purged
}

/// Runs the cleanup until `shutdown` flips to true.
pub fn spawn(
    runtime: PgPool,
    retention: Option<PgConnectOptions>,
    mut shutdown: watch::Receiver<bool>,
) -> tokio::task::JoinHandle<()> {
    if retention.is_none() {
        tracing::warn!("RETENTION_DATABASE_URL not set: security events will not be purged");
    }
    tokio::spawn(async move {
        let mut wait = FIRST_RUN_DELAY;
        loop {
            tokio::select! {
                _ = tokio::time::sleep(wait) => {}
                _ = shutdown.wait_for(|stop| *stop) => return,
            }
            match run_once(&runtime, retention.as_ref()).await {
                Ok(Run::Skipped) => {
                    tracing::info!("identity cleanup skipped: another instance runs it")
                }
                Ok(Run::Done {
                    sessions_deleted,
                    events_purged,
                }) => tracing::info!(
                    sessions_deleted,
                    events_purged = events_purged.unwrap_or(-1),
                    "identity cleanup done"
                ),
                Err(err) => tracing::error!(error = error_kind(&err), "identity cleanup failed"),
            }
            wait = PERIOD;
        }
    })
}
