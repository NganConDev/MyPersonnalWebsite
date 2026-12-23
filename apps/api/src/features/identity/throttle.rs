//! Rate limiting and account slow-down (research R6; FR-015, SC-007). Attempts are reserved in
//! PostgreSQL *before* credentials are checked, with short single statements; delays are `429`
//! with `Retry-After`, never sleeps. This module holds the arithmetic; the statements live with
//! the routes that reserve.
//!
//! Honest limit: this slows online guessing and keeps one source from blocking others. It does
//! not prevent an attacker with many addresses from keeping the account gap at its cap or
//! tripping the ceiling; the operator can clear it (`api owner reset --throttle`).

use std::time::Duration;

/// Source scope: attempts per window, any outcome (data-model.md `auth_throttle`).
pub const SOURCE_LIMIT: i32 = 10;
pub const SOURCE_WINDOW: Duration = Duration::from_secs(15 * 60);
/// Failures allowed before the account gap starts.
pub const FREE_FAILURES: i32 = 4;
pub const GAP_CAP: Duration = Duration::from_secs(60);
/// 800-63B §3.2.2: at most 100 consecutive failures.
pub const CEILING_FAILURES: i32 = 100;
pub const CEILING_WINDOW: Duration = Duration::from_secs(24 * 60 * 60);
pub const CEILING_PAUSE: Duration = Duration::from_secs(15 * 60);
/// After a ceiling pause the capped gap applies again (R6): the count restarts where the gap
/// first reaches 60 s, so the next ceiling needs another run of failures.
pub const AFTER_CEILING: i32 = 11;
/// Challenge scope (R4).
pub const CHALLENGE_ATTEMPTS: i16 = 5;

/// The minimum gap before the next attempt after `failures` consecutive failures:
/// 0 s for the first four, then 2^(n−5) s, capped at 60 s.
pub fn account_gap(failures: i32) -> Duration {
    if failures <= FREE_FAILURES {
        return Duration::ZERO;
    }
    let exponent = (failures - 5).clamp(0, 6) as u32;
    Duration::from_secs(1u64 << exponent).min(GAP_CAP)
}

/// Whether this failure trips the ceiling.
pub fn trips_ceiling(failures: i32) -> bool {
    failures >= CEILING_FAILURES
}

/// Seconds for `Retry-After`, rounded up, at least 1.
pub fn retry_after_secs(wait: Duration) -> u64 {
    wait.as_secs() + u64::from(wait.subsec_nanos() > 0)
}

fn micros(d: Duration) -> sqlx::postgres::types::PgInterval {
    sqlx::postgres::types::PgInterval {
        months: 0,
        days: 0,
        microseconds: i64::try_from(d.as_micros()).unwrap_or(i64::MAX),
    }
}

/// The source reservation (R6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Allowed,
    /// Over the limit; `first` is the first refusal in this window (one event per window).
    Limited {
        retry_after: Duration,
        first: bool,
    },
}

/// Reserves one attempt for `key` (`src:<address>`) in one upsert, before anything else is
/// checked, so concurrent requests cannot slip past the limit.
pub async fn reserve_source(pool: &sqlx::PgPool, key: &str) -> Result<Source, sqlx::Error> {
    let row = sqlx::query!(
        r#"INSERT INTO auth_throttle AS t (scope_key, window_start, attempts)
           VALUES ($1, now(), 1)
           ON CONFLICT (scope_key) DO UPDATE SET
             window_start = CASE WHEN t.window_start <= now() - $2::interval THEN now() ELSE t.window_start END,
             attempts = CASE WHEN t.window_start <= now() - $2::interval THEN 1 ELSE t.attempts + 1 END
           RETURNING attempts,
                     EXTRACT(EPOCH FROM window_start + $2::interval - now())::float8 AS "remaining!""#,
        key,
        micros(SOURCE_WINDOW),
    )
    .fetch_one(pool)
    .await?;
    if row.attempts <= SOURCE_LIMIT {
        return Ok(Source::Allowed);
    }
    sqlx::query!(
        "UPDATE auth_throttle SET blocked_until = window_start + $2::interval WHERE scope_key = $1",
        key,
        micros(SOURCE_WINDOW),
    )
    .execute(pool)
    .await?;
    Ok(Source::Limited {
        retry_after: Duration::from_secs_f64(row.remaining.max(1.0)),
        first: row.attempts == SOURCE_LIMIT + 1,
    })
}

/// Event caps (security review F1, F4) reuse `auth_throttle` rows under the `src:evt:` prefix,
/// so they share its single-statement upsert and its cleanup job, and need no new table. The
/// prefix never collides with a source key, which is `src:` followed by an address.
const EVENT_PREFIX: &str = "src:evt:";

/// The event-cap key for refusals of `kind` from the source behind `source_key`.
pub fn event_key(kind: &str, source_key: &str) -> String {
    let address = source_key.strip_prefix("src:").unwrap_or(source_key);
    format!("{EVENT_PREFIX}{kind}:{address}")
}

/// The event-cap key for the account (one owner).
pub const ACCOUNT_EVENT_KEY: &str = "src:evt:account";

/// Counts one refusal for `key` in a fixed window of `window`; true only for the first in the
/// window, so a flood of refusals writes at most one event per window. One atomic upsert:
/// concurrent refusals cannot both be first.
pub async fn first_in_window(
    pool: &sqlx::PgPool,
    key: &str,
    window: Duration,
) -> Result<bool, sqlx::Error> {
    let attempts = sqlx::query_scalar!(
        r#"INSERT INTO auth_throttle AS t (scope_key, window_start, attempts)
           VALUES ($1, now(), 1)
           ON CONFLICT (scope_key) DO UPDATE SET
             window_start = CASE WHEN t.window_start <= now() - $2::interval THEN now() ELSE t.window_start END,
             attempts = CASE WHEN t.window_start <= now() - $2::interval THEN 1
                             ELSE LEAST(t.attempts, 2147483646) + 1 END
           RETURNING attempts"#,
        key,
        micros(window),
    )
    .fetch_one(pool)
    .await?;
    Ok(attempts == 1)
}

/// Counts one refusal for `key` during the wait that ends at `until`; true only for the first
/// refusal of that wait (each new gap or pause has a new end, so it records again).
pub async fn first_for(
    pool: &sqlx::PgPool,
    key: &str,
    until: time::OffsetDateTime,
) -> Result<bool, sqlx::Error> {
    let attempts = sqlx::query_scalar!(
        r#"INSERT INTO auth_throttle AS t (scope_key, window_start, attempts)
           VALUES ($1, $2, 1)
           ON CONFLICT (scope_key) DO UPDATE SET
             window_start = $2,
             attempts = CASE WHEN t.window_start = $2 THEN LEAST(t.attempts, 2147483646) + 1
                             ELSE 1 END
           RETURNING attempts"#,
        key,
        until,
    )
    .fetch_one(pool)
    .await?;
    Ok(attempts == 1)
}

/// A completed sign-in clears its source.
pub async fn clear_source<'e>(
    executor: impl sqlx::PgExecutor<'e>,
    key: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query!("DELETE FROM auth_throttle WHERE scope_key = $1", key)
        .execute(executor)
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    // T038 [V:C]
    #[test]
    fn gap_sequence_starts_after_four_failures_and_doubles() {
        let gaps: Vec<u64> = (0..=12).map(|n| account_gap(n).as_secs()).collect();
        assert_eq!(gaps, [0, 0, 0, 0, 0, 1, 2, 4, 8, 16, 32, 60, 60]);
    }

    #[test]
    fn gap_is_capped_at_60_seconds() {
        for n in [11, 20, 99, 100, 10_000, i32::MAX] {
            assert_eq!(account_gap(n), GAP_CAP, "{n}");
        }
        assert_eq!(account_gap(-1), Duration::ZERO);
    }

    #[test]
    fn ceiling_is_100_failures_within_24_hours_then_15_minutes() {
        assert!(!trips_ceiling(99));
        assert!(trips_ceiling(100));
        assert_eq!(CEILING_WINDOW, Duration::from_secs(86_400));
        assert_eq!(CEILING_PAUSE, Duration::from_secs(900));
        assert_eq!(account_gap(AFTER_CEILING), GAP_CAP);
        assert!(account_gap(AFTER_CEILING - 1) < GAP_CAP);
    }

    #[test]
    fn source_window_is_10_attempts_per_15_minutes() {
        assert_eq!(SOURCE_LIMIT, 10);
        assert_eq!(SOURCE_WINDOW, Duration::from_secs(900));
        assert_eq!(CHALLENGE_ATTEMPTS, 5);
    }

    #[test]
    fn event_keys_fit_the_column_and_never_collide_with_a_source() {
        let k = event_key("csrf", "src:ffff:ffff:ffff:ffff::/64");
        assert_eq!(k, "src:evt:csrf:ffff:ffff:ffff:ffff::/64");
        assert!(k.chars().count() <= 64);
        assert!(event_key("csrf", "src:203.0.113.9").starts_with(EVENT_PREFIX));
        assert!(ACCOUNT_EVENT_KEY.starts_with(EVENT_PREFIX));
    }

    #[test]
    fn retry_after_rounds_up() {
        assert_eq!(retry_after_secs(Duration::from_millis(1)), 1);
        assert_eq!(retry_after_secs(Duration::from_secs(60)), 60);
        assert_eq!(retry_after_secs(Duration::from_millis(59_001)), 60);
    }
}
