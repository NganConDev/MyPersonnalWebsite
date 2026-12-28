//! The single owner (data-model.md § owner): provisioning and the account slow-down (R6, R12).
//! Statements are short; no connection is held while a password is hashed.

use std::time::Duration;

use sqlx::PgPool;
use uuid::Uuid;

use super::events::{self, Event, EventType, Outcome};
use super::password::{self, Violation};
use super::throttle;

/// DM `owner.username`: 3–32 characters from `[a-z0-9._-]`, compared case-folded.
pub fn normalize_username(input: &str) -> Option<String> {
    let folded = input.trim().to_lowercase();
    let ok = (3..=32).contains(&folded.chars().count())
        && folded.bytes().all(|b| {
            b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'.' | b'_' | b'-')
        });
    ok.then_some(folded)
}

#[derive(Debug, thiserror::Error)]
pub enum CreateError {
    #[error("an owner already exists")]
    Exists,
    #[error("the username must be 3-32 characters from a-z, 0-9, '.', '_' and '-'")]
    Username,
    #[error("the password does not meet the policy")]
    Policy(Vec<Violation>),
    #[error("password hashing failed")]
    Hash,
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

/// Creates the owner, with no TOTP, in one transaction that also records `owner_provisioned`.
/// The singleton index makes a second or concurrent run fail with [`CreateError::Exists`].
pub async fn create(pool: &PgPool, username: &str, password: &str) -> Result<Uuid, CreateError> {
    let username = normalize_username(username).ok_or(CreateError::Username)?;
    let normalized = password::check_new(password).map_err(CreateError::Policy)?;
    let hash = tokio::task::spawn_blocking(move || password::hash(&normalized))
        .await
        .map_err(|_| CreateError::Hash)?
        .map_err(|_| CreateError::Hash)?;
    let id = Uuid::new_v4();
    let mut tx = pool.begin().await?;
    let created = sqlx::query_scalar!(
        r#"INSERT INTO owner (id, username, password_hash, password_changed_at, created_at)
           VALUES ($1, $2, $3, now(), now())
           ON CONFLICT (owner_singleton) DO NOTHING
           RETURNING id"#,
        id,
        username,
        hash,
    )
    .fetch_optional(&mut *tx)
    .await?;
    if created.is_none() {
        return Err(CreateError::Exists);
    }
    events::record(
        &mut *tx,
        &Event::new(EventType::OwnerProvisioned, Outcome::Info),
    )
    .await?;
    tx.commit().await?;
    Ok(id)
}

/// What a sign-in attempt checks the password against.
#[derive(Clone)]
pub struct Credentials {
    pub id: Uuid,
    pub username: String,
    pub password_hash: String,
    /// Moves with every password change and reset, and never with a rehash.
    pub password_changed_at: time::OffsetDateTime,
}

impl std::fmt::Debug for Credentials {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Credentials")
            .field("id", &self.id)
            .finish_non_exhaustive()
    }
}

/// The account reservation (R6).
#[derive(Debug)]
pub enum Reservation {
    /// The attempt may go ahead. `None`: no owner is provisioned.
    Go(Option<Credentials>),
    /// The gap or the ceiling is in force.
    Wait(Wait),
}

/// Why and how long an account attempt must wait.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Wait {
    pub duration: Duration,
    /// When the wait ends; identifies this gap or pause (one event per wait, F4). `None` only
    /// if the wait ended between the two statements.
    pub until: Option<time::OffsetDateTime>,
    /// The 15-minute ceiling pause, not the gap.
    pub ceiling: bool,
}

/// The gap expression mirrors `throttle::account_gap` (T038 tests both).
/// Reserves the next account attempt in one statement, before any credential is checked: at most
/// one attempt per gap, none during a ceiling pause. Failures older than 24 hours no longer
/// count (the ceiling window).
pub async fn reserve(pool: &PgPool) -> Result<Reservation, sqlx::Error> {
    // `clock_timestamp()`, not `now()`: a reservation that waited on another's row lock re-checks
    // this WHERE against the value that one committed, which is later than this transaction's
    // start. Against `now()` a zero-gap reservation lost and refused a correct password (qa T091).
    let reserved = sqlx::query_as!(
        Credentials,
        r#"UPDATE owner
           SET next_attempt_at = clock_timestamp() + make_interval(secs =>
                 CASE WHEN next_attempt_at < clock_timestamp() - interval '24 hours'
                           OR failed_attempts <= 4
                      THEN 0
                      ELSE LEAST(60, power(2, LEAST(failed_attempts - 5, 6))) END)
           WHERE (next_attempt_at IS NULL OR next_attempt_at <= clock_timestamp())
             AND (ceiling_until IS NULL OR ceiling_until <= clock_timestamp())
           RETURNING id, username, password_hash, password_changed_at"#
    )
    .fetch_optional(pool)
    .await?;
    if let Some(c) = reserved {
        return Ok(Reservation::Go(Some(c)));
    }
    let wait = sqlx::query!(
        r#"SELECT EXTRACT(EPOCH FROM GREATEST(next_attempt_at, ceiling_until) - clock_timestamp())::float8
                    AS "secs",
                  GREATEST(next_attempt_at, ceiling_until) AS "until",
                  COALESCE(ceiling_until > clock_timestamp(), false) AS "ceiling!"
           FROM owner"#
    )
    .fetch_optional(pool)
    .await?;
    Ok(match wait {
        None => Reservation::Go(None),
        // The row exists but the reservation lost: it is waiting, at least a second.
        Some(w) => Reservation::Wait(Wait {
            duration: Duration::from_secs_f64(w.secs.unwrap_or(1.0).max(1.0)),
            until: w.until,
            ceiling: w.ceiling,
        }),
    })
}

/// Records a failed attempt: the next gap, and the ceiling at 100 consecutive failures within
/// 24 hours. Returns whether the ceiling tripped.
pub async fn record_failure<'e>(executor: impl sqlx::PgExecutor<'e>) -> Result<bool, sqlx::Error> {
    let tripped = sqlx::query_scalar!(
        r#"WITH cur AS (
             SELECT id, (CASE WHEN next_attempt_at < now() - interval '24 hours' THEN 0
                              ELSE failed_attempts END) + 1 AS n
             FROM owner FOR UPDATE
           )
           UPDATE owner o
           SET failed_attempts = CASE WHEN cur.n >= $1 THEN $2 ELSE cur.n END,
               next_attempt_at = now() + make_interval(secs =>
                 CASE WHEN cur.n <= 4 THEN 0 ELSE LEAST(60, power(2, LEAST(cur.n - 5, 6))) END),
               ceiling_until = CASE WHEN cur.n >= $1 THEN now() + $3 ELSE o.ceiling_until END
           FROM cur WHERE o.id = cur.id
           RETURNING cur.n >= $1 AS "tripped!""#,
        throttle::CEILING_FAILURES,
        throttle::AFTER_CEILING,
        sqlx::postgres::types::PgInterval {
            months: 0,
            days: 0,
            microseconds: i64::try_from(throttle::CEILING_PAUSE.as_micros()).unwrap_or(i64::MAX),
        },
    )
    .fetch_optional(executor)
    .await?;
    Ok(tripped.unwrap_or(false))
}

/// A completed sign-in clears the account counters.
pub async fn record_success<'e>(executor: impl sqlx::PgExecutor<'e>) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "UPDATE owner SET failed_attempts = 0, next_attempt_at = NULL, ceiling_until = NULL"
    )
    .execute(executor)
    .await?;
    Ok(())
}

/// Stores a hash of the same password made with the current parameters (R2), if `verified` is
/// still the stored one. Otherwise the password was changed or already rehashed meanwhile, and
/// this changes nothing.
pub async fn update_hash(
    pool: &PgPool,
    id: Uuid,
    verified: &str,
    hash: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "UPDATE owner SET password_hash = $3 WHERE id = $1 AND password_hash = $2",
        id,
        verified,
        hash
    )
    .execute(pool)
    .await?;
    Ok(())
}

/// Whether the password `verified` was checked against is still the owner's (R21). It compares
/// `password_changed_at`, not the hash, so a rehash by another sign-in does not count.
pub async fn password_unchanged<'e>(
    executor: impl sqlx::PgExecutor<'e>,
    verified: &Credentials,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM owner WHERE id = $1 AND password_changed_at = $2)
           AS "e!""#,
        verified.id,
        verified.password_changed_at,
    )
    .fetch_one(executor)
    .await
}

/// A new password (FR-027), in the caller's transaction: DM `owner.password_hash` and
/// `owner.password_changed_at`.
pub async fn change_password<'e>(
    executor: impl sqlx::PgExecutor<'e>,
    id: Uuid,
    hash: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "UPDATE owner SET password_hash = $2, password_changed_at = now() WHERE id = $1",
        id,
        hash
    )
    .execute(executor)
    .await?;
    Ok(())
}

/// What the account page shows (contracts: `Account`). Nothing secret.
#[derive(Debug, Clone)]
pub struct Account {
    pub username: String,
    pub created_at: time::OffsetDateTime,
    pub password_changed_at: time::OffsetDateTime,
    pub totp_verified_at: Option<time::OffsetDateTime>,
    pub recovery_remaining: i64,
    pub recovery_total: i64,
}

pub async fn account(pool: &PgPool) -> Result<Option<Account>, sqlx::Error> {
    sqlx::query_as!(
        Account,
        r#"SELECT o.username, o.created_at, o.password_changed_at,
                  (SELECT verified_at FROM owner_totp t
                   WHERE t.owner_id = o.id AND t.state = 'verified') AS totp_verified_at,
                  (SELECT count(*) FROM recovery_codes r
                   WHERE r.owner_id = o.id AND r.used_at IS NULL) AS "recovery_remaining!",
                  (SELECT count(*) FROM recovery_codes r WHERE r.owner_id = o.id)
                   AS "recovery_total!"
           FROM owner o"#
    )
    .fetch_optional(pool)
    .await
}

pub async fn id(pool: &PgPool) -> Result<Option<Uuid>, sqlx::Error> {
    sqlx::query_scalar!("SELECT id FROM owner")
        .fetch_optional(pool)
        .await
}

pub async fn username(pool: &PgPool) -> Result<Option<String>, sqlx::Error> {
    sqlx::query_scalar!("SELECT username FROM owner")
        .fetch_optional(pool)
        .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usernames_follow_the_data_model_rule() {
        assert_eq!(normalize_username(" NNK.dev "), Some("nnk.dev".to_owned()));
        for bad in ["ab", &"a".repeat(33), "with space", "ünï", "a/b", ""] {
            assert_eq!(normalize_username(bad), None, "{bad}");
        }
        assert!(normalize_username(&"a".repeat(32)).is_some());
    }
}
