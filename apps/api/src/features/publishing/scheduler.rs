//! Scheduled publishing (T014; R3, FR-004, FR-031).
//!
//! Every 20 s one instance (transaction-level advisory lock) walks the registered publishers and,
//! for each row whose `scheduled_at` has come, runs that table's publish validation inside the
//! same transaction:
//! - valid → `published` (`published_at = scheduled_at`, `attention` cleared) and a
//!   `content_published` event with `details.trigger = "schedule"`;
//! - invalid → `draft` with the problems in `attention` and a `content_schedule_failed` event.
//!
//! Each row is updated with `WHERE state = 'scheduled'`, so a row an owner cancelled or edited
//! meanwhile is left alone, and two runners can never both publish it (the lock already prevents
//! two runs; the row locks make it hold even without it).

use std::time::Duration;

use sqlx::PgPool;
use tokio::sync::watch;
use uuid::Uuid;

use super::registry::{Registry, Trigger};
use crate::core::db::error_kind;
use crate::features::identity::events::{self, Details, Event, EventType, Outcome};

pub const TICK: Duration = Duration::from_secs(20);
/// Advisory lock key: "nnk" + feature 005 + job 2.
pub const LOCK_KEY: i64 = 0x006e_6e6b_0005_0002;
/// Rows handled per table per tick; the rest wait for the next tick.
const BATCH: i64 = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Run {
    Skipped,
    Done { published: usize, failed: usize },
}

/// One pass over every publisher.
pub async fn run_once(pool: &PgPool, registry: &Registry) -> Result<Run, sqlx::Error> {
    let mut tx = pool.begin().await?;
    let locked: bool = sqlx::query_scalar("SELECT pg_try_advisory_xact_lock($1)")
        .bind(LOCK_KEY)
        .fetch_one(&mut *tx)
        .await?;
    if !locked {
        tx.rollback().await?;
        return Ok(Run::Skipped);
    }
    let (mut published, mut failed) = (0, 0);
    for p in registry.publishers() {
        // `table` is a registry constant, never input.
        let due: Vec<Uuid> = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
            "SELECT id FROM {} WHERE state = 'scheduled' AND scheduled_at <= now()
             ORDER BY scheduled_at, id LIMIT $1 FOR UPDATE SKIP LOCKED",
            p.table
        )))
        .bind(BATCH)
        .fetch_all(&mut *tx)
        .await?;
        for id in due {
            let problems = (p.validate)(&mut tx, id).await?;
            let details = Details {
                kind: Some(p.kind),
                id: Some(id),
                trigger: Some(Trigger::Schedule),
                ..Details::default()
            };
            if problems.is_empty() {
                let n = sqlx::query(sqlx::AssertSqlSafe(format!(
                    "UPDATE {} SET state = 'published', published_at = scheduled_at,
                       scheduled_at = NULL, attention = '[]', version = version + 1,
                       updated_at = now()
                     WHERE id = $1 AND state = 'scheduled'",
                    p.table
                )))
                .bind(id)
                .execute(&mut *tx)
                .await?
                .rows_affected();
                if n == 1 {
                    published += 1;
                    events::record(
                        &mut *tx,
                        &Event::new(EventType::ContentPublished, Outcome::Success).details(details),
                    )
                    .await?;
                }
            } else {
                let attention = serde_json::to_string(&problems).unwrap_or_else(|_| "[]".into());
                let n = sqlx::query(sqlx::AssertSqlSafe(format!(
                    "UPDATE {} SET state = 'draft', scheduled_at = NULL,
                       attention = ($2::text)::jsonb, version = version + 1, updated_at = now()
                     WHERE id = $1 AND state = 'scheduled'",
                    p.table
                )))
                .bind(id)
                .bind(attention)
                .execute(&mut *tx)
                .await?
                .rows_affected();
                if n == 1 {
                    failed += 1;
                    events::record(
                        &mut *tx,
                        &Event::new(EventType::ContentScheduleFailed, Outcome::Failure)
                            .details(details),
                    )
                    .await?;
                }
            }
        }
    }
    tx.commit().await?;
    Ok(Run::Done { published, failed })
}

/// Runs the scheduler every [`TICK`] until `shutdown` flips to true.
pub fn spawn(
    pool: PgPool,
    registry: Registry,
    mut shutdown: watch::Receiver<bool>,
) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        loop {
            tokio::select! {
                _ = tokio::time::sleep(TICK) => {}
                _ = shutdown.wait_for(|stop| *stop) => return,
            }
            match run_once(&pool, &registry).await {
                Ok(Run::Done { published, failed }) if published + failed > 0 => {
                    tracing::info!(published, failed, "scheduled publishing done")
                }
                Ok(_) => {}
                Err(e) => tracing::error!(error = error_kind(&e), "scheduled publishing failed"),
            }
        }
    })
}
