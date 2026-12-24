//! Owner password (research R2; FR-019, 800-63B §3.1.1): 12–128 characters after NFC, no
//! composition rules, a common-password blocklist, Argon2id (m = 19 MiB, t = 2, p = 1).
//! Hashing runs in `spawn_blocking` behind a 2-permit semaphore, never holding a database
//! connection (R6).

use std::collections::HashSet;
use std::sync::LazyLock;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use argon2::password_hash::phc::PasswordHash;
use argon2::password_hash::{PasswordHasher, PasswordVerifier};
use argon2::{Algorithm, Argon2, Params, Version};
use serde::Serialize;
use tokio::sync::Semaphore;
use unicode_normalization::UnicodeNormalization;

use crate::core::random;

pub const MIN_CHARS: usize = 12;
pub const MAX_CHARS: usize = 128;
/// OWASP Password Storage CS minimum for Argon2id: 19 MiB, 2 iterations, 1 lane.
pub const M_COST_KIB: u32 = 19 * 1024;
pub const T_COST: u32 = 2;
pub const P_COST: u32 = 1;
/// Concurrent hashes (R6): bounds CPU and memory (2 × 19 MiB).
pub const PERMITS: usize = 2;
/// How long a request waits for a permit before `503` (R6).
pub const PERMIT_WAIT: Duration = Duration::from_secs(2);

/// Why a new password is refused (contracts/auth-api.md `PasswordPolicy`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Violation {
    TooShort,
    TooLong,
    Common,
}

static COMMON: LazyLock<HashSet<&'static str>> = LazyLock::new(|| {
    include_str!("data/common-passwords.txt")
        .lines()
        .filter(|l| !l.is_empty())
        .collect()
});

/// Length gate before any normalization or hashing: a candidate longer than 128 characters is
/// refused outright (a 10,000-character input costs nothing).
pub fn within_length(candidate: &str) -> bool {
    // 4 bytes is the longest UTF-8 character, so this bound needs no character count.
    candidate.len() <= MAX_CHARS * 4 && candidate.chars().count() <= MAX_CHARS
}

/// NFC normalization (800-63B §3.1.1.2), applied before hashing and before checks.
pub fn normalize(candidate: &str) -> String {
    candidate.nfc().collect()
}

/// The policy for a new password. Returns the normalized password to hash.
pub fn check_new(candidate: &str) -> Result<String, Vec<Violation>> {
    if !within_length(candidate) {
        return Err(vec![Violation::TooLong]);
    }
    let normalized = normalize(candidate);
    let chars = normalized.chars().count();
    let mut violations = Vec::new();
    if chars < MIN_CHARS {
        violations.push(Violation::TooShort);
    }
    if chars > MAX_CHARS {
        violations.push(Violation::TooLong);
    }
    if COMMON.contains(normalized.to_lowercase().as_str()) {
        violations.push(Violation::Common);
    }
    if violations.is_empty() {
        Ok(normalized)
    } else {
        Err(violations)
    }
}

fn params() -> Params {
    // Constant, valid parameters; the error branch is unreachable.
    Params::new(M_COST_KIB, T_COST, P_COST, None).unwrap_or_default()
}

fn argon2() -> Argon2<'static> {
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params())
}

#[derive(Debug, thiserror::Error)]
pub enum HashError {
    #[error("random source unavailable")]
    Random(#[from] random::RandomError),
    #[error("argon2 failed")]
    Argon2,
}

/// Argon2id PHC string for an already normalized password (data-model.md `owner.password_hash`).
pub fn hash(normalized: &str) -> Result<String, HashError> {
    let salt = random::bytes::<16>()?;
    argon2()
        .hash_password_with_salt(normalized.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|_| HashError::Argon2)
}

/// The result of checking a password against a stored hash.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verification {
    Match { needs_rehash: bool },
    Mismatch,
}

/// Counts Argon2 verifications; the timing test (T040) asserts one per attempt.
pub static VERIFICATIONS: AtomicU64 = AtomicU64::new(0);

/// Verifies `candidate` (normalized here) against `phc`. Over-long input never reaches Argon2.
/// An unparsable stored hash is a mismatch.
pub fn verify(candidate: &str, phc: &str) -> Verification {
    VERIFICATIONS.fetch_add(1, Ordering::Relaxed);
    let normalized = if within_length(candidate) {
        normalize(candidate)
    } else {
        // Same work as a real attempt, against the dummy hash, and always a mismatch.
        let _ = argon2().verify_password(b"", dummy_hash());
        return Verification::Mismatch;
    };
    let Ok(parsed) = PasswordHash::new(phc) else {
        return Verification::Mismatch;
    };
    match argon2().verify_password(normalized.as_bytes(), &parsed) {
        Ok(()) => Verification::Match {
            needs_rehash: needs_rehash(&parsed),
        },
        Err(_) => Verification::Mismatch,
    }
}

/// A hash made with other parameters is upgraded on the next successful sign-in.
fn needs_rehash(parsed: &PasswordHash) -> bool {
    let current = params();
    let same = parsed.algorithm.as_str() == "argon2id"
        && parsed.version == Some(Version::V0x13.into())
        && Params::try_from(parsed).is_ok_and(|p| {
            p.m_cost() == current.m_cost()
                && p.t_cost() == current.t_cost()
                && p.p_cost() == current.p_cost()
        });
    !same
}

/// A hash of a random password, made once per process, used for unknown usernames so every
/// attempt costs one Argon2 verification (FR-004, R2).
pub fn dummy_hash() -> &'static str {
    static DUMMY: LazyLock<String> = LazyLock::new(|| {
        let secret = random::bytes::<32>().unwrap_or([7u8; 32]);
        hash(&crate::core::encoding::base64url(&secret)).unwrap_or_else(|_| {
            // Unreachable with valid parameters; keep a well-formed Argon2id hash of nothing.
            "$argon2id$v=19$m=19456,t=2,p=1$AAAAAAAAAAAAAAAAAAAAAA$AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA".to_owned()
        })
    });
    &DUMMY
}

/// Saturation of the hashing capacity (R6): the caller answers `503` with `Retry-After`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("password hashing capacity exceeded")]
pub struct Saturated;

/// Runs Argon2 work off the async runtime, at most [`PERMITS`] at a time.
#[derive(Clone)]
pub struct Hasher {
    permits: std::sync::Arc<Semaphore>,
    wait: Duration,
}

impl Default for Hasher {
    fn default() -> Self {
        Self::new(PERMITS, PERMIT_WAIT)
    }
}

impl Hasher {
    pub fn new(permits: usize, wait: Duration) -> Self {
        Self {
            permits: std::sync::Arc::new(Semaphore::new(permits)),
            wait,
        }
    }

    /// Runs `work` on the blocking pool once a permit is free, or fails after the wait.
    pub async fn run<T: Send + 'static>(
        &self,
        work: impl FnOnce() -> T + Send + 'static,
    ) -> Result<T, Saturated> {
        let permit = tokio::time::timeout(self.wait, self.permits.clone().acquire_owned())
            .await
            .map_err(|_| Saturated)?
            .map_err(|_| Saturated)?;
        let result = tokio::task::spawn_blocking(move || {
            let _permit = permit;
            work()
        })
        .await
        .map_err(|_| Saturated)?;
        Ok(result)
    }

    /// [`verify`] on the blocking pool. `None` stored hash: the dummy hash, always a mismatch.
    pub async fn verify(
        &self,
        candidate: String,
        stored: Option<String>,
    ) -> Result<Verification, Saturated> {
        self.run(move || match stored {
            Some(phc) => verify(&candidate, &phc),
            None => {
                let _ = verify(&candidate, dummy_hash());
                Verification::Mismatch
            }
        })
        .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD: &str = "tide-lantern-orbit-42";

    // T036 [V:A]
    #[test]
    fn length_limits_are_12_to_128_characters() {
        assert_eq!(check_new(&"a".repeat(11)), Err(vec![Violation::TooShort]));
        assert!(check_new("abcdefghijk9").is_ok(), "12 characters");
        assert!(check_new(&"ab9".repeat(42).chars().take(128).collect::<String>()).is_ok());
        assert_eq!(check_new(&"x".repeat(129)), Err(vec![Violation::TooLong]));
        assert_eq!(
            check_new(&"x".repeat(10_000)),
            Err(vec![Violation::TooLong])
        );
        // Characters, not bytes: 12 Vietnamese characters pass.
        assert!(check_new("mậtkhẩurấtdài").is_ok());
    }

    #[test]
    fn common_passwords_are_refused_case_insensitively() {
        let common = COMMON.iter().next().copied().unwrap();
        assert!(common.chars().count() >= 12);
        assert_eq!(check_new(common), Err(vec![Violation::Common]));
        assert_eq!(
            check_new(&common.to_uppercase()),
            Err(vec![Violation::Common])
        );
        assert!(COMMON.len() > 1000, "the bundled list is loaded");
    }

    #[test]
    fn input_is_nfc_normalized() {
        let composed = "mật-khẩu-đủ-dài"; // precomposed
        let decomposed: String = composed.nfd().collect();
        assert_ne!(composed, decomposed);
        assert_eq!(normalize(&decomposed), composed);
        let phc = hash(&normalize(composed)).unwrap();
        assert!(matches!(
            verify(&decomposed, &phc),
            Verification::Match { .. }
        ));
    }

    #[test]
    fn argon2id_with_the_owasp_parameters() {
        let phc = hash(GOOD).unwrap();
        assert!(phc.starts_with("$argon2id$v=19$m=19456,t=2,p=1$"), "{phc}");
        assert_eq!(
            verify(GOOD, &phc),
            Verification::Match {
                needs_rehash: false
            }
        );
        assert_eq!(
            verify("tide-lantern-orbit-43", &phc),
            Verification::Mismatch
        );
        assert_ne!(hash(GOOD).unwrap(), phc, "random salt");
    }

    #[test]
    fn a_hash_with_other_parameters_is_upgraded() {
        let weak = Argon2::new(
            Algorithm::Argon2id,
            Version::V0x13,
            Params::new(8 * 1024, 1, 1, None).unwrap(),
        )
        .hash_password_with_salt(GOOD.as_bytes(), &[1u8; 16])
        .unwrap()
        .to_string();
        assert_eq!(
            verify(GOOD, &weak),
            Verification::Match { needs_rehash: true }
        );
        let argon2i = Argon2::new(Algorithm::Argon2i, Version::V0x13, params())
            .hash_password_with_salt(GOOD.as_bytes(), &[1u8; 16])
            .unwrap()
            .to_string();
        assert_eq!(
            verify(GOOD, &argon2i),
            Verification::Match { needs_rehash: true }
        );
    }

    #[test]
    fn over_long_or_garbage_input_never_matches() {
        let phc = hash(GOOD).unwrap();
        assert_eq!(verify(&"x".repeat(10_000), &phc), Verification::Mismatch);
        assert_eq!(verify(GOOD, "not a hash"), Verification::Mismatch);
        assert_eq!(verify(GOOD, dummy_hash()), Verification::Mismatch);
    }

    #[tokio::test]
    async fn a_saturated_hasher_refuses_instead_of_waiting_forever() {
        let hasher = Hasher::new(1, Duration::from_millis(50));
        let (tx, rx) = std::sync::mpsc::channel::<()>();
        let busy = {
            let h = hasher.clone();
            tokio::spawn(async move { h.run(move || rx.recv().ok()).await })
        };
        tokio::time::sleep(Duration::from_millis(20)).await;
        assert_eq!(hasher.run(|| ()).await, Err(Saturated));
        tx.send(()).unwrap();
        assert!(busy.await.unwrap().is_ok());
        assert_eq!(hasher.run(|| 1).await, Ok(1));
    }
}
