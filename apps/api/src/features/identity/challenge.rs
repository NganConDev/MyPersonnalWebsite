//! The pre-authentication challenge (research R4, data-model.md § auth_challenges): created by a
//! correct password when a verified authenticator exists. It grants only the code step: 5
//! attempts, 5 minutes, single use. Its token is hashed like a session token, and its CSRF token
//! is derived the same way (R7).

use std::time::Duration;

use sqlx::PgPool;
use uuid::Uuid;

use super::events::{self, Event, EventType, Outcome};
use super::sessions::{self, NewToken, truncate};
use super::throttle::CHALLENGE_ATTEMPTS;
use crate::core::random::RandomError;

pub const LIFETIME: Duration = Duration::from_secs(5 * 60);

#[derive(Debug)]
pub struct Issued {
    pub id: Uuid,
    pub token: NewToken,
}

#[derive(Debug, thiserror::Error)]
pub enum CreateError {
    #[error(transparent)]
    Random(#[from] RandomError),
    /// Not transparent: the cause stays in the source chain, where a lock timeout is found.
    #[error("database error")]
    Database(#[from] sqlx::Error),
}

pub async fn create<'e>(
    executor: impl sqlx::PgExecutor<'e>,
    source: &str,
    browser: &str,
) -> Result<Issued, CreateError> {
    let token = NewToken::generate()?;
    let id = Uuid::new_v4();
    sqlx::query!(
        r#"INSERT INTO auth_challenges (id, token_hash, csrf_hash, expires_at, source, browser)
           VALUES ($1, $2, $3, now() + make_interval(secs => $4), $5, $6)"#,
        id,
        &token.hash[..],
        &sessions::csrf_hash(token.expose())[..],
        LIFETIME.as_secs_f64(),
        truncate(source),
        truncate(browser),
    )
    .execute(executor)
    .await?;
    Ok(Issued { id, token })
}

/// A presented challenge, whatever its state.
#[derive(Debug)]
pub struct Found {
    pub id: Uuid,
    pub csrf_hash: Vec<u8>,
    /// Unconsumed, unexpired and with attempts left.
    pub usable: bool,
    /// Expired, and neither used, cancelled nor recorded as expired.
    pub expired: bool,
}

pub async fn find(pool: &PgPool, token_hash: &[u8; 32]) -> Result<Option<Found>, sqlx::Error> {
    sqlx::query_as!(
        Found,
        r#"SELECT id, csrf_hash,
                  (consumed_at IS NULL AND expires_at > now() AND attempts < $2) AS "usable!",
                  (consumed_at IS NULL AND expires_at <= now()) AS "expired!"
           FROM auth_challenges WHERE token_hash = $1"#,
        &token_hash[..],
        CHALLENGE_ATTEMPTS,
    )
    .fetch_optional(pool)
    .await
}

/// Reserves one attempt (R6). `Some(n)`: the attempt number; `None`: burned, used or expired.
pub async fn reserve(pool: &PgPool, id: Uuid) -> Result<Option<i16>, sqlx::Error> {
    sqlx::query_scalar!(
        r#"UPDATE auth_challenges SET attempts = attempts + 1
           WHERE id = $1 AND attempts < $2 AND consumed_at IS NULL AND expires_at > now()
           RETURNING attempts"#,
        id,
        CHALLENGE_ATTEMPTS,
    )
    .fetch_optional(pool)
    .await
}

/// Single use: true only for the first caller.
pub async fn consume<'e>(
    executor: impl sqlx::PgExecutor<'e>,
    id: Uuid,
) -> Result<bool, sqlx::Error> {
    let done = sqlx::query!(
        "UPDATE auth_challenges SET consumed_at = now()
         WHERE id = $1 AND consumed_at IS NULL AND expires_at > now()",
        id
    )
    .execute(executor)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// A challenge presented after it expired, on its first use since: closed, and the
/// `challenge_expired` event recorded with it. Later and concurrent uses change nothing, so one
/// challenge writes at most one event.
pub async fn take_expired(
    pool: &PgPool,
    id: Uuid,
    source: &str,
    browser: &str,
) -> Result<(), sqlx::Error> {
    let mut tx = pool.begin().await?;
    let taken = sqlx::query!(
        "UPDATE auth_challenges SET consumed_at = now()
         WHERE id = $1 AND consumed_at IS NULL AND expires_at <= now()",
        id
    )
    .execute(&mut *tx)
    .await?;
    if taken.rows_affected() == 1 {
        let event =
            Event::new(EventType::ChallengeExpired, Outcome::Failure).client(source, browser);
        events::record(&mut *tx, &event).await?;
    }
    tx.commit().await
}

/// Cancels every outstanding challenge: after a password change or an authenticator
/// replacement, a challenge earned before it must not complete (FR-027, security review F6).
pub async fn cancel_all<'e>(executor: impl sqlx::PgExecutor<'e>) -> Result<u64, sqlx::Error> {
    let done =
        sqlx::query!("UPDATE auth_challenges SET consumed_at = now() WHERE consumed_at IS NULL")
            .execute(executor)
            .await?;
    Ok(done.rows_affected())
}
