//! Hourly media sweep (T019, research R7, FR-023).
//!
//! - `tmp/` entries older than an hour are removed: uploads interrupted by a crash.
//! - `objects/<id>/` directories with no `media_assets` row are removed. The directories are
//!   listed *before* the rows are queried: files are committed only after their row (see
//!   [`super::store`]), so a directory seen at listing time already had a committed row, and an
//!   upload finishing during the sweep cannot be mistaken for an orphan.
//!
//! - `trash/` entries (files of deleted assets) older than 48 hours are removed, so a backup
//!   taken around a delete still finds every file it references.
//!
//! A transaction-level advisory lock makes one instance do the work.

use std::sync::Arc;
use std::time::Duration;

use sqlx::PgPool;
use tokio::sync::watch;
use uuid::Uuid;

use super::store::{MediaStore, remove_orphans};
use crate::core::db::error_kind;

pub const FIRST_RUN_DELAY: Duration = Duration::from_secs(90);
pub const PERIOD: Duration = Duration::from_secs(60 * 60);
/// How long a `tmp/` entry may live: well above the request timeout.
pub const TMP_MAX_AGE: Duration = Duration::from_secs(60 * 60);
/// How long a deleted asset's files stay in `trash/`: longer than a backup run (T020, 010).
pub const TRASH_MAX_AGE: Duration = Duration::from_secs(48 * 60 * 60);
/// Advisory lock key: "nnk" + feature 005 + job 1.
pub const LOCK_KEY: i64 = 0x006e_6e6b_0005_0001;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Run {
    Skipped,
    Done {
        tmp_removed: usize,
        orphans_removed: usize,
        trash_removed: usize,
    },
}

#[derive(Debug, thiserror::Error)]
pub enum SweepError {
    #[error("database: {0}")]
    Db(#[from] sqlx::Error),
    #[error("file system: {0}")]
    Io(#[from] std::io::Error),
    #[error("blocking task failed")]
    Join,
}

async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> std::io::Result<T> + Send + 'static,
) -> Result<T, SweepError> {
    Ok(tokio::task::spawn_blocking(f)
        .await
        .map_err(|_| SweepError::Join)??)
}

/// One sweep. The ages are [`TMP_MAX_AGE`] and [`TRASH_MAX_AGE`] in production.
pub async fn run_once(
    pool: &PgPool,
    store: Arc<dyn MediaStore>,
    tmp_max_age: Duration,
    trash_max_age: Duration,
) -> Result<Run, SweepError> {
    let mut tx = pool.begin().await?;
    let locked = sqlx::query_scalar::<_, bool>("SELECT pg_try_advisory_xact_lock($1)")
        .bind(LOCK_KEY)
        .fetch_one(&mut *tx)
        .await?;
    if !locked {
        tx.rollback().await?;
        return Ok(Run::Skipped);
    }

    let s = store.clone();
    let tmp_removed = blocking(move || s.sweep_tmp(tmp_max_age)).await?.removed;
    let s = store.clone();
    let trash_removed = blocking(move || s.sweep_trash(trash_max_age))
        .await?
        .removed;

    let s = store.clone();
    let candidates = blocking(move || s.object_ids()).await?;
    let known: Vec<Uuid> = if candidates.is_empty() {
        Vec::new()
    } else {
        sqlx::query_scalar::<_, Uuid>("SELECT id FROM media_assets WHERE id = ANY($1)")
            .bind(&candidates[..])
            .fetch_all(&mut *tx)
            .await?
    };
    let s = store.clone();
    let orphans_removed = blocking(move || remove_orphans(&*s, &candidates, &known)).await?;
    tx.commit().await?;
    Ok(Run::Done {
        tmp_removed,
        orphans_removed,
        trash_removed,
    })
}

/// Runs the sweep until `shutdown` flips to true.
pub fn spawn(
    pool: PgPool,
    store: Arc<dyn MediaStore>,
    mut shutdown: watch::Receiver<bool>,
) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let mut wait = FIRST_RUN_DELAY;
        loop {
            tokio::select! {
                _ = tokio::time::sleep(wait) => {}
                _ = shutdown.wait_for(|stop| *stop) => return,
            }
            match run_once(&pool, store.clone(), TMP_MAX_AGE, TRASH_MAX_AGE).await {
                Ok(Run::Skipped) => tracing::info!("media sweep skipped: another instance runs it"),
                Ok(Run::Done {
                    tmp_removed,
                    orphans_removed,
                    trash_removed,
                }) => tracing::info!(
                    tmp_removed,
                    orphans_removed,
                    trash_removed,
                    "media sweep done"
                ),
                Err(SweepError::Db(e)) => {
                    tracing::error!(error = error_kind(&e), "media sweep failed")
                }
                Err(e) => tracing::error!(error = %e, "media sweep failed"),
            }
            wait = PERIOD;
        }
    })
}
