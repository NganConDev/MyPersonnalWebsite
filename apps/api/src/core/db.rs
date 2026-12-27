//! Database pool, the `api migrate` step and schema compatibility (research R5, Feature 004 R17).

use std::time::Duration;

use serde::Serialize;
use sqlx::migrate::{MigrateError, Migrator};
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use sqlx::{Connection, PgConnection, PgPool};

use crate::config::Secret;

/// Migrations embedded from `apps/api/migrations` at compile time.
pub static MIGRATOR: Migrator = sqlx::migrate!();

/// How long a request waits for a pooled connection before it fails.
pub const ACQUIRE_TIMEOUT: Duration = Duration::from_secs(2);

/// The server ends a runtime session left idle inside a transaction this long (Feature 004
/// R21), releasing its locks: three times the request timeout, so it never ends a transaction a
/// request still uses, and short enough that a leaked one cannot hold up the identity lock for
/// long.
pub const IDLE_IN_TRANSACTION: Duration = Duration::from_secs(30);

/// `Retry-After` for a request that gave up waiting for a lock (Feature 004 R21).
pub const LOCK_RETRY_AFTER_SECS: u64 = 2;

/// The pool settings of the API.
pub fn pool_options() -> PgPoolOptions {
    PgPoolOptions::new()
        .max_connections(10)
        .acquire_timeout(ACQUIRE_TIMEOUT)
        .idle_timeout(Duration::from_secs(300))
}

/// Session settings of every runtime connection, sent at connection start-up.
pub fn runtime_options(options: PgConnectOptions) -> PgConnectOptions {
    options.options([(
        "idle_in_transaction_session_timeout",
        format!("{}ms", IDLE_IN_TRANSACTION.as_millis()),
    )])
}

/// Creates a bounded pool without connecting, so the API starts while the database is down.
/// Broken connections are replaced on the next acquire, so recovery needs no restart.
pub fn connect_lazy(url: &Secret) -> Result<PgPool, sqlx::Error> {
    let options: PgConnectOptions = url.expose().parse()?;
    Ok(pool_options().connect_lazy_with(runtime_options(options)))
}

/// SQLSTATE 55P03 `lock_not_available`: a wait for a lock passed `lock_timeout`.
pub fn is_lock_timeout(err: &sqlx::Error) -> bool {
    matches!(err, sqlx::Error::Database(db) if db.code().as_deref() == Some("55P03"))
}

/// Schema compatibility reported by readiness (research R17).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum MigrationState {
    /// An embedded migration has not been applied yet (or the database cannot be checked).
    Pending,
    /// Every embedded migration is applied with a matching checksum, and nothing newer exists.
    Ok,
    /// A recorded migration did not complete successfully.
    Failed,
    /// A checksum differs, or the database holds a version this binary does not know.
    Incompatible,
}

/// Compares the embedded migrations (`version`, `checksum`) with the applied rows
/// (`version`, `checksum`, `success`).
pub fn compare(embedded: &[(i64, &[u8])], applied: &[(i64, Vec<u8>, bool)]) -> MigrationState {
    if applied.iter().any(|(_, _, success)| !success) {
        return MigrationState::Failed;
    }
    for (version, checksum, _) in applied {
        match embedded.iter().find(|(v, _)| v == version) {
            Some((_, expected)) if *expected == checksum.as_slice() => {}
            _ => return MigrationState::Incompatible,
        }
    }
    if embedded
        .iter()
        .all(|(v, _)| applied.iter().any(|(a, _, _)| a == v))
    {
        MigrationState::Ok
    } else {
        MigrationState::Pending
    }
}

/// Reads `_sqlx_migrations` (runtime role: SELECT only) and compares it with `migrator`.
/// A missing table means `migrate` has not run yet.
pub async fn schema_state(pool: &PgPool, migrator: &Migrator) -> MigrationState {
    // Not a macro: the table is created by the first `migrate`, so it may not exist at build time.
    let rows = sqlx::query_as::<_, (i64, Vec<u8>, bool)>(
        "SELECT version, checksum, success FROM _sqlx_migrations",
    )
    .fetch_all(pool)
    .await;
    match rows {
        Ok(applied) => {
            let embedded: Vec<_> = migrator
                .iter()
                .filter(|m| m.migration_type.is_up_migration())
                .map(|m| (m.version, m.checksum.as_ref()))
                .collect();
            compare(&embedded, &applied)
        }
        Err(sqlx::Error::Database(db)) if db.code().as_deref() == Some("42P01") => {
            MigrationState::Pending
        }
        Err(err) => {
            tracing::warn!(error = %err, "readiness: migration history unreadable");
            MigrationState::Pending
        }
    }
}

/// Exponential backoff while the database is unreachable.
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
pub fn is_transient(err: &sqlx::Error) -> bool {
    match err {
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

/// A fixed label for logging a database error: messages can carry values from the query.
pub fn error_kind(err: &sqlx::Error) -> &'static str {
    match err {
        sqlx::Error::PoolTimedOut => "pool_timed_out",
        sqlx::Error::PoolClosed => "pool_closed",
        sqlx::Error::Io(_) | sqlx::Error::Tls(_) | sqlx::Error::Protocol(_) => "connection",
        sqlx::Error::Database(_) => "database",
        _ => "other",
    }
}

/// Why `api migrate` stopped. Messages never include connection details.
#[derive(Debug, thiserror::Error)]
pub enum ApplyError {
    #[error("database roles are not upgraded: run `make db-roles` once on this volume")]
    RolesNotUpgraded,
    #[error("database unavailable: gave up waiting")]
    Unavailable,
    #[error("migration failed: {0}")]
    Migrate(#[source] MigrateError),
    #[error("database error while preparing migrations")]
    Database(#[source] sqlx::Error),
}

/// The group role that owns the schema (research R10).
pub const MIGRATOR_ROLE: &str = "app_migrator";

/// Applies `migrator` as [`MIGRATOR_ROLE`], so every object belongs to the group role and no
/// login user owns anything. Each migration runs in its own transaction.
pub async fn apply(conn: &mut PgConnection, migrator: &Migrator) -> Result<(), ApplyError> {
    apply_as(conn, migrator, MIGRATOR_ROLE).await
}

pub async fn apply_as(
    conn: &mut PgConnection,
    migrator: &Migrator,
    role: &str,
) -> Result<(), ApplyError> {
    let member = sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = $1)
              AND pg_has_role(current_user, (SELECT oid FROM pg_roles WHERE rolname = $1), 'MEMBER')
           AS "member!""#,
        role
    )
    .fetch_one(&mut *conn)
    .await
    .map_err(ApplyError::Database)?;
    if !member {
        return Err(ApplyError::RolesNotUpgraded);
    }
    // The role name is a fixed identifier checked above, never input.
    sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
        r#"SET ROLE "{}""#,
        role.replace('"', "")
    )))
    .execute(&mut *conn)
    .await
    .map_err(ApplyError::Database)?;
    let result = migrator.run(&mut *conn).await.map_err(ApplyError::Migrate);
    let _ = sqlx::raw_sql("RESET ROLE").execute(&mut *conn).await;
    result
}

/// `api migrate`: waits up to `deadline` for the database, then applies every migration.
pub async fn migrate(
    url: &Secret,
    migrator: &Migrator,
    policy: RetryPolicy,
    deadline: Duration,
) -> Result<(), ApplyError> {
    let started = tokio::time::Instant::now();
    let mut delay = policy.initial;
    loop {
        let attempt =
            tokio::time::timeout(Duration::from_secs(5), PgConnection::connect(url.expose())).await;
        match attempt {
            Ok(Ok(mut conn)) => {
                let result = apply(&mut conn, migrator).await;
                let _ = conn.close().await;
                return result;
            }
            Ok(Err(err)) if !is_transient(&err) => {
                tracing::error!("migrate: cannot connect (not retried)");
                return Err(ApplyError::Database(err));
            }
            _ => {}
        }
        if started.elapsed() + delay > deadline {
            return Err(ApplyError::Unavailable);
        }
        tracing::warn!(
            retry_in_ms = delay.as_millis() as u64,
            "migrate: database unavailable"
        );
        tokio::time::sleep(delay).await;
        delay = (delay * 2).min(policy.max);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: &[u8] = b"a";
    const B: &[u8] = b"b";

    fn row(v: i64, c: &[u8], ok: bool) -> (i64, Vec<u8>, bool) {
        (v, c.to_vec(), ok)
    }

    #[test]
    fn compares_schema_states() {
        let embedded = [(1, A), (2, B)];
        assert_eq!(
            compare(&embedded, &[row(1, A, true), row(2, B, true)]),
            MigrationState::Ok
        );
        assert_eq!(
            compare(&embedded, &[row(1, A, true)]),
            MigrationState::Pending
        );
        assert_eq!(compare(&embedded, &[]), MigrationState::Pending);
        assert_eq!(
            compare(&embedded, &[row(1, A, true), row(2, B, false)]),
            MigrationState::Failed
        );
        assert_eq!(
            compare(&embedded, &[row(1, B, true), row(2, B, true)]),
            MigrationState::Incompatible
        );
        assert_eq!(
            compare(
                &embedded,
                &[row(1, A, true), row(2, B, true), row(3, A, true)]
            ),
            MigrationState::Incompatible
        );
        assert_eq!(compare(&[], &[]), MigrationState::Ok);
    }

    #[test]
    fn classifies_errors() {
        assert!(is_transient(&sqlx::Error::PoolTimedOut));
        assert!(!is_transient(&sqlx::Error::RowNotFound));
    }

    #[tokio::test(start_paused = true)]
    async fn retries_with_capped_backoff_until_the_deadline() {
        let url = Secret::new("postgres://nobody:nothing@127.0.0.1:1/none");
        let started = tokio::time::Instant::now();
        let err = migrate(
            &url,
            &MIGRATOR,
            RetryPolicy::default(),
            Duration::from_secs(12),
        )
        .await
        .unwrap_err();
        assert!(matches!(err, ApplyError::Unavailable));
        // waits 1, 2, 4, then 5 would pass the deadline
        assert!(
            started.elapsed() <= Duration::from_secs(12),
            "{:?}",
            started.elapsed()
        );
    }
}
