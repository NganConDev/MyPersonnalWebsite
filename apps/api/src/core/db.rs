//! Database pool and startup migrator (research R5).

use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use serde::Serialize;
use sqlx::PgPool;
use sqlx::migrate::{MigrateError, Migrator};
use sqlx::postgres::PgPoolOptions;
use tokio::sync::watch;
use tokio::task::JoinHandle;

use crate::config::Secret;

/// Migrations embedded from `apps/api/migrations` at compile time.
pub static MIGRATOR: Migrator = sqlx::migrate!();

/// Creates a bounded pool without connecting, so the API starts while the database is down.
/// Broken connections are replaced on the next acquire, so recovery needs no restart.
pub fn connect_lazy(url: &Secret) -> Result<PgPool, sqlx::Error> {
    PgPoolOptions::new()
        .max_connections(10)
        .acquire_timeout(Duration::from_secs(2))
        .idle_timeout(Duration::from_secs(300))
        .connect_lazy(url.expose())
}

/// State of the startup migrator.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum MigrationState {
    Pending,
    Ok,
    Failed,
}

/// Shared, cheaply clonable migrator state read by the readiness endpoint.
#[derive(Debug, Clone)]
pub struct MigrationStatus(Arc<watch::Sender<MigrationState>>);

impl MigrationStatus {
    pub fn new() -> Self {
        Self(Arc::new(watch::Sender::new(MigrationState::Pending)))
    }

    pub fn get(&self) -> MigrationState {
        *self.0.borrow()
    }

    pub fn set(&self, state: MigrationState) {
        self.0.send_replace(state);
    }
}

impl Default for MigrationStatus {
    fn default() -> Self {
        Self::new()
    }
}

/// Exponential backoff for transient failures. The 5 s cap keeps recovery after the database
/// returns within the 10 s readiness target (SC-005): worst case 5 s wait + 2 s acquire timeout.
#[derive(Debug, Clone, Copy)]
pub struct RetryPolicy {
    pub initial: Duration,
    pub max: Duration,
}

impl Default for RetryPolicy {
    fn default() -> Self {
        Self {
            initial: Duration::from_secs(1),
            max: Duration::from_secs(5),
        }
    }
}

/// Transient: the database is unreachable, starting up, or the connection dropped.
/// Postgres runs each migration in a transaction, so a dropped connection leaves no partial
/// migration. Everything else (SQL errors, checksum or version mismatches) is permanent.
pub fn is_transient(err: &MigrateError) -> bool {
    let sql = match err {
        MigrateError::Execute(e) | MigrateError::ExecuteMigration(e, _) => e,
        _ => return false,
    };
    match sql {
        sqlx::Error::Io(_)
        | sqlx::Error::Tls(_)
        | sqlx::Error::PoolTimedOut
        | sqlx::Error::PoolClosed
        | sqlx::Error::Protocol(_) => true,
        sqlx::Error::Database(db) => db
            .code()
            .is_some_and(|c| c.starts_with("08") || c == "57P03"),
        _ => false,
    }
}

/// Runs `attempt` until it succeeds, fails permanently, or shutdown is requested.
pub async fn run_with_retry<F, Fut>(
    mut attempt: F,
    status: &MigrationStatus,
    mut shutdown: watch::Receiver<bool>,
    policy: RetryPolicy,
) where
    F: FnMut() -> Fut,
    Fut: Future<Output = Result<(), MigrateError>>,
{
    let mut delay = policy.initial;
    loop {
        if *shutdown.borrow() {
            return;
        }
        match attempt().await {
            Ok(()) => {
                status.set(MigrationState::Ok);
                tracing::info!("migrations applied");
                return;
            }
            Err(err) if is_transient(&err) => {
                status.set(MigrationState::Pending);
                tracing::warn!(error = %err, retry_in_ms = delay.as_millis() as u64, "migrations pending: database unavailable");
                tokio::select! {
                    () = tokio::time::sleep(delay) => {}
                    _ = shutdown.wait_for(|stop| *stop) => return,
                }
                delay = (delay * 2).min(policy.max);
            }
            Err(err) => {
                status.set(MigrationState::Failed);
                tracing::error!(error = %err, "migrations failed permanently; fix the migration and redeploy");
                return;
            }
        }
    }
}

pub async fn run_migrations(
    migrator: &Migrator,
    pool: &PgPool,
    status: &MigrationStatus,
    shutdown: watch::Receiver<bool>,
    policy: RetryPolicy,
) {
    run_with_retry(|| migrator.run(pool), status, shutdown, policy).await;
}

/// Starts the embedded migrator in the background; it stops on shutdown.
pub fn spawn_migrator(
    pool: PgPool,
    status: MigrationStatus,
    shutdown: watch::Receiver<bool>,
) -> JoinHandle<()> {
    tokio::spawn(async move {
        run_migrations(&MIGRATOR, &pool, &status, shutdown, RetryPolicy::default()).await;
    })
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::collections::VecDeque;

    use tokio::time::Instant;

    use super::*;

    fn transient() -> MigrateError {
        MigrateError::Execute(sqlx::Error::PoolTimedOut)
    }

    /// Replays scripted results and records when each attempt started.
    async fn drive(
        results: Vec<Result<(), MigrateError>>,
        shutdown: watch::Receiver<bool>,
    ) -> (MigrationState, Vec<Duration>) {
        let start = Instant::now();
        let script = RefCell::new(VecDeque::from(results));
        let times = RefCell::new(Vec::new());
        let status = MigrationStatus::new();
        run_with_retry(
            || {
                times.borrow_mut().push(start.elapsed());
                let next = script.borrow_mut().pop_front().unwrap_or(Ok(()));
                async move { next }
            },
            &status,
            shutdown,
            RetryPolicy::default(),
        )
        .await;
        (status.get(), times.into_inner())
    }

    fn secs(v: &[u64]) -> Vec<Duration> {
        v.iter().map(|s| Duration::from_secs(*s)).collect()
    }

    #[tokio::test(start_paused = true)]
    async fn transient_errors_back_off_and_recover() {
        let (_tx, rx) = watch::channel(false);
        let (state, times) = drive(vec![Err(transient()), Err(transient()), Ok(())], rx).await;
        assert_eq!(state, MigrationState::Ok);
        assert_eq!(times, secs(&[0, 1, 3]));
    }

    #[tokio::test(start_paused = true)]
    async fn backoff_is_capped_at_five_seconds() {
        let (_tx, rx) = watch::channel(false);
        let failures = (0..6).map(|_| Err(transient())).collect();
        let (state, times) = drive(failures, rx).await;
        assert_eq!(state, MigrationState::Ok);
        // waits: 1, 2, 4, 5, 5, 5
        assert_eq!(times, secs(&[0, 1, 3, 7, 12, 17, 22]));
    }

    #[tokio::test(start_paused = true)]
    async fn permanent_error_is_terminal() {
        let (_tx, rx) = watch::channel(false);
        let (state, times) = drive(vec![Err(MigrateError::VersionMissing(1))], rx).await;
        assert_eq!(state, MigrationState::Failed);
        assert_eq!(times.len(), 1, "no retries after a permanent failure");
    }

    #[tokio::test(start_paused = true)]
    async fn shutdown_stops_the_retry_loop() {
        let (tx, rx) = watch::channel(false);
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(1500)).await;
            let _ = tx.send(true);
        });
        let failures = (0..100).map(|_| Err(transient())).collect();
        let (state, times) = drive(failures, rx).await;
        assert_eq!(state, MigrationState::Pending);
        assert_eq!(times, secs(&[0, 1]), "stops during the second wait");
    }

    #[test]
    fn classifies_errors() {
        assert!(is_transient(&transient()));
        assert!(!is_transient(&MigrateError::VersionMismatch(3)));
        assert!(!is_transient(&MigrateError::Dirty(3)));
    }
}
