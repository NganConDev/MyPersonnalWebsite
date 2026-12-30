//! Hourly media sweep (T019, research R7, FR-023; version 2 for security review N5).
//!
//! Files are placed *before* their row (see [`super::store`]), so the rules are by age:
//!
//! - `tmp/` entries older than an hour are removed: uploads interrupted by a crash.
//! - An `objects/<id>/` with no `media_assets` row goes to trash once it and everything in it
//!   are older than [`PLACE_GRACE`] (well above the upload timeout): an upload whose row is still
//!   being written is never taken for an orphan.
//! - For an id with a row, in its own short transaction that locks the row with
//!   `FOR UPDATE SKIP LOCKED` (a replace holding it makes the sweep leave that id for the next
//!   run): hash directories other than the row's and older than the grace period go to trash, and
//!   flat pre-N5 files are adopted into the row's hash directory or, once that exists, trashed.
//! - `trash/` entries older than 48 hours are removed, so a backup taken around a delete or a
//!   replace still finds every file it references.
//!
//! A transaction-level advisory lock makes one instance do the work.

use std::sync::Arc;
use std::time::Duration;

use sqlx::PgPool;
use tokio::sync::watch;
use uuid::Uuid;

use super::store::MediaStore;
use crate::core::db::error_kind;

pub const FIRST_RUN_DELAY: Duration = Duration::from_secs(90);
pub const PERIOD: Duration = Duration::from_secs(60 * 60);
/// How long a `tmp/` entry may live: well above the request timeout.
pub const TMP_MAX_AGE: Duration = Duration::from_secs(60 * 60);
/// How long a deleted asset's files stay in `trash/`: longer than a backup run (T020, 010).
pub const TRASH_MAX_AGE: Duration = Duration::from_secs(48 * 60 * 60);
/// How long a placed hash directory is never touched (N5): far above the 60 s upload timeout.
pub const PLACE_GRACE: Duration = Duration::from_secs(60 * 60);
/// Advisory lock key: "nnk" + feature 005 + job 1.
pub const LOCK_KEY: i64 = 0x006e_6e6b_0005_0001;

/// The ages a sweep uses; [`Ages::PRODUCTION`] outside tests.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ages {
    pub tmp: Duration,
    pub trash: Duration,
    pub grace: Duration,
}

impl Ages {
    pub const PRODUCTION: Self = Self {
        tmp: TMP_MAX_AGE,
        trash: TRASH_MAX_AGE,
        grace: PLACE_GRACE,
    };
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Report {
    pub tmp_removed: usize,
    /// Ids without a row, moved to trash.
    pub orphans_removed: usize,
    /// Hash directories no row names, moved to trash.
    pub stale_removed: usize,
    /// Pre-N5 assets adopted into a hash directory.
    pub adopted: usize,
    /// Pre-N5 assets whose flat files stay: no match with the row (logged, served as 404).
    pub legacy_left: usize,
    /// Ids whose row a replace held: left for the next run.
    pub skipped_locked: usize,
    pub trash_removed: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Run {
    Skipped,
    Done(Report),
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

/// One sweep.
pub async fn run_once(
    pool: &PgPool,
    store: Arc<dyn MediaStore>,
    ages: Ages,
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

    let mut report = Report::default();
    let s = store.clone();
    report.tmp_removed = blocking(move || s.sweep_tmp(ages.tmp)).await?.removed;
    let s = store.clone();
    report.trash_removed = blocking(move || s.sweep_trash(ages.trash)).await?.removed;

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
    for id in candidates {
        if !known.contains(&id) {
            let s = store.clone();
            if blocking(move || s.sweep_orphan(id, ages.grace)).await? {
                report.orphans_removed += 1;
            }
            continue;
        }
        // The row lock orders this with a replace placing a directory for this id: one that
        // is being reused cannot be trashed between this check and the replace's commit.
        let mut row = pool.begin().await?;
        let sha = sqlx::query_scalar::<_, Vec<u8>>(
            "SELECT sha256 FROM media_assets WHERE id = $1 FOR UPDATE SKIP LOCKED",
        )
        .bind(id)
        .fetch_optional(&mut *row)
        .await?;
        let Some(sha) = sha else {
            // Locked by a replace, or deleted since: the next run sees it again.
            row.rollback().await?;
            report.skipped_locked += 1;
            continue;
        };
        let s = store.clone();
        let done = blocking(move || s.sweep_asset(id, &sha, ages.grace)).await?;
        row.commit().await?;
        report.stale_removed += done.stale_trashed;
        report.adopted += usize::from(done.adopted);
        report.legacy_left += usize::from(done.legacy_left);
    }
    tx.commit().await?;
    Ok(Run::Done(report))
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
            match run_once(&pool, store.clone(), Ages::PRODUCTION).await {
                Ok(Run::Skipped) => tracing::info!("media sweep skipped: another instance runs it"),
                Ok(Run::Done(r)) => tracing::info!(
                    tmp_removed = r.tmp_removed,
                    orphans_removed = r.orphans_removed,
                    stale_removed = r.stale_removed,
                    adopted = r.adopted,
                    legacy_left = r.legacy_left,
                    skipped_locked = r.skipped_locked,
                    trash_removed = r.trash_removed,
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
