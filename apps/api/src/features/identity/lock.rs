//! One lock for the transactions that change credentials or sessions (research R21).
//!
//! Every transaction that creates, rotates or ends a session, or changes the password, the
//! authenticator, the recovery codes or a challenge along with one, starts here: the route
//! handlers, `api owner reset` and the cleanup job. (`api owner create` does not: until it
//! commits there is nothing to race with.) The lock is always their first, so they run one after
//! another, each statement sees what the one before committed, and the order in which they then
//! lock rows does not matter. Everything else that writes these tables is a single statement on
//! one row, or one such statement and an event: while it waits for a lock it holds none that a
//! holder of this one waits for.
//!
//! The rules for a holder: never hash, call out, or use the pool again before the commit. Take
//! the lock only for a request whose credentials or session were already checked.
//!
//! Every lock wait of such a transaction, for this lock or a row after it, ends after [`WAIT`]
//! (requests: `Settings::lock_wait`)
//! with SQLSTATE 55P03, which a request answers with `503` and `Retry-After`. A holder works for
//! milliseconds, so only something outside the API (a forgotten `psql` transaction) holds a lock
//! that long; without the bound every waiter would keep a pooled connection until the pool ran
//! dry and every other request failed too.

use std::time::Duration;

use sqlx::{PgConnection, PgPool, Postgres, Transaction};

use crate::core::db;

/// Advisory lock key: "nnk" + feature 004 + lock 2.
const KEY: i64 = 0x006e_6e6b_0004_0002;

/// The longest wait for a lock in a transaction that holds this one. Shorter than the pool's
/// acquire timeout: when every connection waits for the lock, one is free again before a
/// request that only needs a connection gives up.
pub const WAIT: Duration = Duration::from_secs(1);
const _: () = assert!(WAIT.as_millis() < db::ACQUIRE_TIMEOUT.as_millis());

/// Begins a transaction that holds the lock until it ends; lock waits end after `wait`.
pub async fn begin(
    pool: &PgPool,
    wait: Duration,
) -> Result<Transaction<'static, Postgres>, sqlx::Error> {
    let mut tx = pool.begin().await?;
    acquire(&mut tx, wait).await?;
    Ok(tx)
}

/// Takes the lock in a transaction that holds no row yet, and bounds this and every later lock
/// wait of the transaction by `wait` (in production [`WAIT`]). `pg_advisory_xact_lock` waits in
/// the lock manager, so `lock_timeout` applies to it as to a row lock.
pub async fn acquire(tx: &mut PgConnection, wait: Duration) -> Result<(), sqlx::Error> {
    let bound = format!("SET LOCAL lock_timeout = '{}ms'", wait.as_millis().max(1));
    sqlx::raw_sql(sqlx::AssertSqlSafe(bound))
        .execute(&mut *tx)
        .await?;
    sqlx::query!("SELECT pg_advisory_xact_lock($1)", KEY)
        .execute(tx)
        .await?;
    Ok(())
}
