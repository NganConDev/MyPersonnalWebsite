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
    }

    #[test]
    fn source_window_is_10_attempts_per_15_minutes() {
        assert_eq!(SOURCE_LIMIT, 10);
        assert_eq!(SOURCE_WINDOW, Duration::from_secs(900));
        assert_eq!(CHALLENGE_ATTEMPTS, 5);
    }

    #[test]
    fn retry_after_rounds_up() {
        assert_eq!(retry_after_secs(Duration::from_millis(1)), 1);
        assert_eq!(retry_after_secs(Duration::from_secs(60)), 60);
        assert_eq!(retry_after_secs(Duration::from_millis(59_001)), 60);
    }
}
