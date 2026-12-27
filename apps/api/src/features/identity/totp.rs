//! TOTP second factor (research R5, R18; FR-012–FR-014): RFC 6238 through `totp-rs` (SHA-1,
//! 6 digits, 30 s, ±1 step), secrets sealed with XChaCha20-Poly1305 under `TOTP_ENCRYPTION_KEY`
//! (data-model.md `owner_totp.secret_ciphertext`, `owner_totp.nonce`, `owner_totp.key_id`).
//! Replay protection is the conditional update of `owner_totp.last_used_step` in the routes.

use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use qrcode::{Color, EcLevel, QrCode};
use serde::Serialize;
use totp_rs::{Builder, Secret as TotpSecret};
use uuid::Uuid;

use crate::config::TotpKey;
use crate::core::random::{self, RandomError};

/// 160-bit secrets (RFC 4226 §4 recommendation).
pub const SECRET_BYTES: usize = 20;
pub const STEP_SECS: u64 = 30;
/// Shown to authenticator apps.
pub const ISSUER: &str = "NNK Workspace";
const AAD_LABEL: &[u8] = b"totp-v1";

/// A fresh secret. Never logged; it leaves the server only in the `no-store` enrollment body.
pub fn new_secret() -> Result<[u8; SECRET_BYTES], RandomError> {
    random::bytes::<SECRET_BYTES>()
}

/// The time step a valid `code` belongs to at `unix_time`, accepting ±1 step. Codes are exactly
/// six ASCII digits; spaces are ignored.
pub fn check(secret: &[u8], code: &str, unix_time: u64) -> Option<u64> {
    let digits: String = code.chars().filter(|c| *c != ' ').collect();
    if digits.len() != 6 || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let totp = Builder::new()
        .with_secret(TotpSecret::from(secret.to_vec()))
        .build()
        .ok()?;
    let accepted = totp.check(&digits, unix_time)?;
    Some(accepted)
}

/// The step containing `unix_time`.
pub fn step_at(unix_time: u64) -> u64 {
    unix_time / STEP_SECS
}

/// RFC 4648 base32 without padding.
fn base32(secret: &[u8]) -> String {
    TotpSecret::from(secret.to_vec())
        .to_base32()
        .trim_end_matches('=')
        .to_owned()
}

/// The key for manual entry, grouped in fours ("ABCD EFGH …").
pub fn setup_key(secret: &[u8]) -> String {
    base32(secret)
        .as_bytes()
        .chunks(4)
        .map(|c| String::from_utf8_lossy(c).into_owned())
        .collect::<Vec<_>>()
        .join(" ")
}

fn percent_encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                char::from(b).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// `otpauth://` URI for the QR code (Key Uri Format).
pub fn otpauth_uri(secret: &[u8], username: &str) -> String {
    format!(
        "otpauth://totp/{issuer}:{user}?secret={secret}&issuer={issuer}&algorithm=SHA1&digits=6&period={STEP_SECS}",
        issuer = percent_encode(ISSUER),
        user = percent_encode(username),
        secret = base32(secret),
    )
}

/// A QR code as a row-major string of `0` (light) and `1` (dark) modules (R5); the web draws it
/// as an inline SVG path, so the secret is never in a URL.
#[derive(Debug, Clone, Serialize, utoipa::ToSchema)]
pub struct Qr {
    pub size: u32,
    pub modules: String,
}

pub fn qr(uri: &str) -> Option<Qr> {
    let code = QrCode::with_error_correction_level(uri, EcLevel::M).ok()?;
    let modules = code
        .to_colors()
        .into_iter()
        .map(|c| if c == Color::Dark { '1' } else { '0' })
        .collect();
    Some(Qr {
        size: u32::try_from(code.width()).ok()?,
        modules,
    })
}

/// A sealed secret as stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sealed {
    pub ciphertext: Vec<u8>,
    pub nonce: [u8; 24],
    pub key_id: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum SealError {
    #[error("random source unavailable")]
    Random,
    #[error("encryption failed")]
    Encrypt,
}

/// Why a stored secret could not be opened. Each case fails closed (FR-014, R18).
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum OpenError {
    #[error("sealed under an unknown key id")]
    UnknownKey,
    #[error("malformed nonce")]
    Nonce,
    #[error("authentication failed")]
    Decrypt,
}

/// Associated data binds a ciphertext to its owner and key: `owner_id ‖ key_id ‖ "totp-v1"`.
fn aad(owner_id: Uuid, key_id: &str) -> Vec<u8> {
    let mut aad = Vec::with_capacity(16 + key_id.len() + AAD_LABEL.len());
    aad.extend_from_slice(owner_id.as_bytes());
    aad.extend_from_slice(key_id.as_bytes());
    aad.extend_from_slice(AAD_LABEL);
    aad
}

fn cipher(key: &TotpKey) -> XChaCha20Poly1305 {
    XChaCha20Poly1305::new(&(*key.bytes()).into())
}

pub fn seal(key: &TotpKey, owner_id: Uuid, secret: &[u8]) -> Result<Sealed, SealError> {
    let nonce = random::bytes::<24>().map_err(|_| SealError::Random)?;
    let ciphertext = cipher(key)
        .encrypt(
            &XNonce::from(nonce),
            Payload {
                msg: secret,
                aad: &aad(owner_id, key.id()),
            },
        )
        .map_err(|_| SealError::Encrypt)?;
    Ok(Sealed {
        ciphertext,
        nonce,
        key_id: key.id().to_owned(),
    })
}

pub fn open(
    key: &TotpKey,
    owner_id: Uuid,
    ciphertext: &[u8],
    nonce: &[u8],
    key_id: &str,
) -> Result<Vec<u8>, OpenError> {
    if key_id != key.id() {
        return Err(OpenError::UnknownKey);
    }
    let nonce: [u8; 24] = nonce.try_into().map_err(|_| OpenError::Nonce)?;
    cipher(key)
        .decrypt(
            &XNonce::from(nonce),
            Payload {
                msg: ciphertext,
                aad: &aad(owner_id, key_id),
            },
        )
        .map_err(|_| OpenError::Decrypt)
}

/// The code an authenticator shows at `unix_time` (for tests and the e2e seed; verifying uses
/// [`check`]).
pub fn code_at(secret: &[u8], unix_time: u64) -> Option<String> {
    Builder::new()
        .with_secret(TotpSecret::from(secret.to_vec()))
        .build()
        .ok()
        .map(|t| t.generate(unix_time).to_string())
}

// --- Storage (data-model.md § owner_totp) -------------------------------------------------------

/// Serializes the end of an enrollment with password sign-ins that would open an enrollment
/// session ("nnk" + feature 004 + lock 2), until the transaction ends. It must be the first lock
/// taken: nothing that holds another lock waits for it, so it adds no deadlock.
pub async fn lock_enrollment(tx: &mut sqlx::PgConnection) -> Result<(), sqlx::Error> {
    const KEY: i64 = 0x006e_6e6b_0004_0002;
    sqlx::query!("SELECT pg_advisory_xact_lock($1)", KEY)
        .execute(tx)
        .await?;
    Ok(())
}

/// A stored, still-encrypted secret.
pub struct Stored {
    pub secret_ciphertext: Vec<u8>,
    pub nonce: Vec<u8>,
    pub key_id: String,
}

impl std::fmt::Debug for Stored {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Stored({}, ***)", self.key_id)
    }
}

/// The verified secret.
pub async fn stored(pool: &sqlx::PgPool, owner_id: Uuid) -> Result<Option<Stored>, sqlx::Error> {
    sqlx::query_as!(
        Stored,
        r#"SELECT secret_ciphertext, nonce, key_id FROM owner_totp
           WHERE owner_id = $1 AND state = 'verified'"#,
        owner_id,
    )
    .fetch_optional(pool)
    .await
}

/// The pending secret `sign_in` started and when it expires (10 minutes after it was created).
/// A secret started by another sign-in is as good as none.
pub async fn pending(
    pool: &sqlx::PgPool,
    owner_id: Uuid,
    sign_in: Uuid,
) -> Result<Option<(Stored, time::OffsetDateTime)>, sqlx::Error> {
    let row = sqlx::query!(
        r#"SELECT secret_ciphertext, nonce, key_id, created_at + interval '10 minutes' AS "expires!"
           FROM owner_totp
           WHERE owner_id = $1 AND state = 'pending' AND sign_in_id = $2
             AND created_at > now() - interval '10 minutes'"#,
        owner_id,
        sign_in,
    )
    .fetch_optional(pool)
    .await?;
    Ok(row.map(|r| {
        (
            Stored {
                secret_ciphertext: r.secret_ciphertext,
                nonce: r.nonce,
                key_id: r.key_id,
            },
            r.expires,
        )
    }))
}

pub async fn has_verified<'e>(
    executor: impl sqlx::PgExecutor<'e>,
    owner_id: Uuid,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM owner_totp WHERE owner_id = $1 AND state = 'verified')
           AS "e!""#,
        owner_id
    )
    .fetch_one(executor)
    .await
}

/// Accepts a code's step once (R5): a conditional update, atomic under concurrency, that refuses
/// the same or an earlier step.
pub async fn use_step<'e>(
    executor: impl sqlx::PgExecutor<'e>,
    owner_id: Uuid,
    step: u64,
) -> Result<bool, sqlx::Error> {
    let step = i64::try_from(step).unwrap_or(i64::MAX);
    let done = sqlx::query!(
        r#"UPDATE owner_totp SET last_used_step = $2
           WHERE owner_id = $1 AND state = 'verified'
             AND (last_used_step IS NULL OR last_used_step < $2)"#,
        owner_id,
        step,
    )
    .execute(executor)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// Starts or restarts enrollment for `sign_in`: replaces any pending secret, whichever sign-in
/// started it, with a new one, sealed.
pub async fn store_pending<'e>(
    executor: impl sqlx::PgExecutor<'e>,
    owner_id: Uuid,
    sign_in: Uuid,
    sealed: &Sealed,
) -> Result<time::OffsetDateTime, sqlx::Error> {
    sqlx::query_scalar!(
        r#"INSERT INTO owner_totp (owner_id, state, secret_ciphertext, nonce, key_id, created_at,
                                   sign_in_id)
           VALUES ($1, 'pending', $2, $3, $4, now(), $5)
           ON CONFLICT (owner_id, state) DO UPDATE SET
             secret_ciphertext = EXCLUDED.secret_ciphertext, nonce = EXCLUDED.nonce,
             key_id = EXCLUDED.key_id, last_used_step = NULL, created_at = now(),
             sign_in_id = EXCLUDED.sign_in_id
           RETURNING created_at + interval '10 minutes'"#,
        owner_id,
        sealed.ciphertext,
        &sealed.nonce[..],
        sealed.key_id,
        sign_in,
    )
    .fetch_one(executor)
    .await
    .map(|t| t.unwrap_or_else(time::OffsetDateTime::now_utc))
}

/// Promotes `checked`, the pending secret a code of `step` was just checked against: the old
/// verified one is deleted and this one verified, in the caller's transaction. False if the
/// pending secret is no longer that one (enrollment was restarted or finished meanwhile) or has
/// expired; the caller then rolls back (FR-026).
pub async fn promote(
    tx: &mut sqlx::PgConnection,
    owner_id: Uuid,
    checked: &Stored,
    step: u64,
) -> Result<bool, sqlx::Error> {
    sqlx::query!(
        "DELETE FROM owner_totp WHERE owner_id = $1 AND state = 'verified'",
        owner_id
    )
    .execute(&mut *tx)
    .await?;
    let done = sqlx::query!(
        r#"UPDATE owner_totp SET state = 'verified', verified_at = now(), last_used_step = $4,
                  sign_in_id = NULL
           WHERE owner_id = $1 AND state = 'pending'
             AND secret_ciphertext = $2 AND nonce = $3
             AND created_at > now() - interval '10 minutes'"#,
        owner_id,
        checked.secret_ciphertext,
        checked.nonce,
        i64::try_from(step).unwrap_or(i64::MAX),
    )
    .execute(&mut *tx)
    .await?;
    Ok(done.rows_affected() == 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    // RFC 6238 Appendix B: SHA-1 secret "12345678901234567890", 8-digit codes. Six-digit codes
    // are the last six digits of the same HOTP value.
    const RFC_SECRET: &[u8] = b"12345678901234567890";

    fn key(id: &str, byte: u8) -> TotpKey {
        TotpKey::new(id, [byte; 32])
    }

    fn code_at(secret: &[u8], t: u64) -> String {
        Builder::new()
            .with_secret(TotpSecret::from(secret.to_vec()))
            .build()
            .unwrap()
            .generate(t)
            .to_string()
    }

    // T037 [V:A]
    #[test]
    fn matches_the_rfc_6238_vectors() {
        assert_eq!(code_at(RFC_SECRET, 59), "287082"); // 94287082
        assert_eq!(code_at(RFC_SECRET, 1_111_111_109), "081804"); // 07081804
        assert_eq!(code_at(RFC_SECRET, 2_000_000_000), "279037"); // 69279037
    }

    #[test]
    fn accepts_one_step_either_side_and_refuses_two() {
        let secret = new_secret().unwrap();
        let now = 1_900_000_015;
        for (offset, ok) in [(-2i64, false), (-1, true), (0, true), (1, true), (2, false)] {
            let t = (now as i64 + offset * STEP_SECS as i64) as u64;
            let code = code_at(&secret, t);
            let got = check(&secret, &code, now);
            if ok {
                assert_eq!(got, Some(step_at(t)), "offset {offset}");
            } else {
                // A ±2 code can collide with a neighbour by chance (1 in 10^6); compare steps.
                assert_ne!(got, Some(step_at(t)), "offset {offset}");
            }
        }
    }

    #[test]
    fn refuses_malformed_codes() {
        let secret = new_secret().unwrap();
        let now = 1_900_000_015;
        let code = code_at(&secret, now);
        assert!(check(&secret, &format!("{} {}", &code[..3], &code[3..]), now).is_some());
        for bad in [
            "",
            "12345",
            "1234567",
            "12a456",
            "１２３４５６",
            &format!("{code}0"),
        ] {
            assert_eq!(check(&secret, bad, now), None, "{bad}");
        }
    }

    #[test]
    fn aead_round_trips() {
        let k = key("k1", 1);
        let owner = Uuid::new_v4();
        let secret = new_secret().unwrap();
        let sealed = seal(&k, owner, &secret).unwrap();
        assert_ne!(sealed.ciphertext, secret);
        assert_eq!(sealed.key_id, "k1");
        let opened = open(&k, owner, &sealed.ciphertext, &sealed.nonce, &sealed.key_id).unwrap();
        assert_eq!(opened, secret);
        let again = seal(&k, owner, &secret).unwrap();
        assert_ne!(again.nonce, sealed.nonce, "a fresh nonce every time");
    }

    #[test]
    fn every_mismatch_fails_closed() {
        let k = key("k1", 1);
        let owner = Uuid::new_v4();
        let s = seal(&k, owner, &new_secret().unwrap()).unwrap();

        let mut tampered = s.ciphertext.clone();
        tampered[0] ^= 1;
        assert_eq!(
            open(&k, owner, &tampered, &s.nonce, &s.key_id),
            Err(OpenError::Decrypt)
        );
        assert_eq!(
            open(&key("k1", 2), owner, &s.ciphertext, &s.nonce, &s.key_id),
            Err(OpenError::Decrypt),
            "wrong key under the same id"
        );
        assert_eq!(
            open(&key("k2", 1), owner, &s.ciphertext, &s.nonce, &s.key_id),
            Err(OpenError::UnknownKey),
            "unknown key id"
        );
        assert_eq!(
            open(&k, Uuid::new_v4(), &s.ciphertext, &s.nonce, &s.key_id),
            Err(OpenError::Decrypt),
            "another owner in the associated data"
        );
        assert_eq!(
            open(&k, owner, &s.ciphertext, &s.nonce[..23], &s.key_id),
            Err(OpenError::Nonce)
        );
        let mut nonce = s.nonce;
        nonce[0] ^= 1;
        assert_eq!(
            open(&k, owner, &s.ciphertext, &nonce, &s.key_id),
            Err(OpenError::Decrypt)
        );
    }

    #[test]
    fn setup_key_uri_and_qr() {
        let secret = [0u8; SECRET_BYTES];
        assert_eq!(
            setup_key(&secret),
            "AAAA AAAA AAAA AAAA AAAA AAAA AAAA AAAA"
        );
        let uri = otpauth_uri(&secret, "owner.name");
        assert_eq!(
            uri,
            "otpauth://totp/NNK%20Workspace:owner.name?secret=AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA\
             &issuer=NNK%20Workspace&algorithm=SHA1&digits=6&period=30"
        );
        let qr = qr(&uri).unwrap();
        assert_eq!(qr.modules.len(), (qr.size * qr.size) as usize);
        assert!(qr.modules.bytes().all(|b| b == b'0' || b == b'1'));
        assert!(qr.size >= 21);
    }
}
