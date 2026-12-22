//! Server-side sessions (research R3): opaque random tokens in cookies, SHA-256 hashes in
//! PostgreSQL (data-model.md `sessions.token_hash`, `sessions.csrf_hash`).

use std::fmt;
use std::time::Duration;

use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

use crate::core::encoding::{base64url, from_base64url};
use crate::core::random::{self, RandomError};

/// Raw token length: 256 bits from the OS random source.
pub const TOKEN_BYTES: usize = 32;
/// Idle limit (FR-009, 800-63B AAL2).
pub const IDLE: Duration = Duration::from_secs(60 * 60);
/// Absolute limit; kept across rotation (FR-009, R3).
pub const ABSOLUTE: Duration = Duration::from_secs(12 * 60 * 60);
/// An `enrollment` session lasts 10 minutes from creation (data-model.md § sessions).
pub const ENROLLMENT: Duration = Duration::from_secs(10 * 60);
/// `recent`: reauthenticated within 5 minutes (FR-022).
pub const RECENT: Duration = Duration::from_secs(5 * 60);

/// A freshly generated token: the value goes to the client once; only `hash` is stored.
pub struct NewToken {
    value: String,
    pub hash: [u8; 32],
}

impl NewToken {
    pub fn generate() -> Result<Self, RandomError> {
        let raw = random::bytes::<TOKEN_BYTES>()?;
        Ok(Self {
            value: base64url(&raw),
            hash: Sha256::digest(raw).into(),
        })
    }

    /// The cookie or header value. Never log it.
    pub fn expose(&self) -> &str {
        &self.value
    }
}

impl fmt::Debug for NewToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("NewToken(***)")
    }
}

/// The stored hash for a presented value, or `None` if it is not a well-formed token.
pub fn hash_presented(value: &str) -> Option<[u8; 32]> {
    // 32 bytes are 43 base64url characters; anything else is refused before decoding.
    if value.len() != 43 {
        return None;
    }
    let raw = from_base64url(value)?;
    (raw.len() == TOKEN_BYTES).then(|| Sha256::digest(&raw).into())
}

/// Constant-time comparison of a presented token with a stored hash.
pub fn matches(stored_hash: &[u8], presented: &str) -> bool {
    match hash_presented(presented) {
        Some(hash) => bool::from(hash.ct_eq(stored_hash)),
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // T022 [V:A]
    #[test]
    fn tokens_are_32_random_bytes_and_only_the_hash_is_kept() {
        let a = NewToken::generate().unwrap();
        let b = NewToken::generate().unwrap();
        assert_ne!(a.expose(), b.expose());
        assert_eq!(from_base64url(a.expose()).unwrap().len(), 32);
        assert_eq!(a.hash, hash_presented(a.expose()).unwrap());
        // The hash is not the token, in any encoding.
        assert_ne!(&a.hash[..], from_base64url(a.expose()).unwrap().as_slice());
        assert!(!format!("{a:?}").contains(a.expose()));
    }

    #[test]
    fn matching_is_exact() {
        let t = NewToken::generate().unwrap();
        assert!(matches(&t.hash, t.expose()));
        let other = NewToken::generate().unwrap();
        assert!(!matches(&t.hash, other.expose()), "another token");
        assert!(!matches(&t.hash, ""), "empty");
        assert!(!matches(&t.hash, &t.expose()[..42]), "truncated");
        assert!(!matches(&t.hash, &format!("{}A", t.expose())), "extended");
        assert!(
            !matches(&t.hash, &format!("+{}", &t.expose()[1..])),
            "wrong alphabet"
        );
        let raw_hash_as_token = base64url(&t.hash);
        assert!(
            !matches(&t.hash, &raw_hash_as_token),
            "the stored hash is not a credential"
        );
    }

    #[test]
    fn rejects_malformed_values_without_decoding_them() {
        assert!(hash_presented(&"A".repeat(10_000)).is_none());
        assert!(hash_presented("!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!").is_none());
    }
}
