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

use sqlx::{PgConnection, PgPool, Postgres, Transaction};

/// Advisory lock key: "nnk" + feature 004 + lock 2.
const KEY: i64 = 0x006e_6e6b_0004_0002;

/// Begins a transaction that holds the lock until it ends.
pub async fn begin(pool: &PgPool) -> Result<Transaction<'static, Postgres>, sqlx::Error> {
    let mut tx = pool.begin().await?;
    acquire(&mut tx).await?;
    Ok(tx)
}

/// Takes the lock in a transaction that holds no row yet.
pub async fn acquire(tx: &mut PgConnection) -> Result<(), sqlx::Error> {
    sqlx::query!("SELECT pg_advisory_xact_lock($1)", KEY)
        .execute(tx)
        .await?;
    Ok(())
}
