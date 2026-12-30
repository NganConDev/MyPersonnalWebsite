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

/// The CSRF token of a session or challenge (research R7). It is derived from the cookie token,
/// so `GET /auth/session` can hand it to the form without the raw value being stored: the
/// database keeps only its SHA-256 hash (DM `sessions.csrf_hash`). Knowing it reveals nothing
/// about the cookie token, which never leaves the `HttpOnly` cookie.
pub fn csrf_token(raw_token: &str) -> String {
    base64url(&csrf_raw(raw_token))
}

/// SHA-256 of [`csrf_token`]'s bytes, as stored and as [`hash_presented`] computes it.
pub fn csrf_hash(raw_token: &str) -> [u8; 32] {
    Sha256::digest(csrf_raw(raw_token)).into()
}

fn csrf_raw(raw_token: &str) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(b"nnk-csrf-v1\0");
    h.update(raw_token.as_bytes());
    h.finalize().into()
}

/// DM `sessions.level`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, sqlx::Type, utoipa::ToSchema)]
#[sqlx(type_name = "session_level", rename_all = "snake_case")]
#[serde(rename_all = "snake_case")]
pub enum Level {
    Enrollment,
    Full,
}

/// DM `sessions.revoked_reason`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, sqlx::Type)]
#[sqlx(type_name = "session_end_reason", rename_all = "snake_case")]
pub enum EndReason {
    SignOut,
    Revoked,
    RevokeOthers,
    PasswordChanged,
    AuthenticatorReplaced,
    RecoveryUsed,
    OperatorReset,
    Rotated,
    /// The first authenticator was verified in another session.
    AuthenticatorEnrolled,
}

/// A live session as read by the validating update.
#[derive(Debug, Clone)]
pub struct Live {
    pub id: uuid::Uuid,
    pub level: Level,
    pub csrf_hash: Vec<u8>,
    pub created_at: time::OffsetDateTime,
    pub idle_expires_at: time::OffsetDateTime,
    pub absolute_expires_at: time::OffsetDateTime,
    pub reauthenticated_at: Option<time::OffsetDateTime>,
    /// The database's `now()` when the session was validated: the clock that wrote
    /// `reauthenticated_at`, so recency never compares two clocks.
    pub checked_at: time::OffsetDateTime,
    /// The sign-in used a recovery code (DM `sessions.recovery_sign_in`).
    pub recovery_sign_in: bool,
    /// The same for every session of one sign-in (DM `sessions.sign_in_id`).
    pub sign_in_id: uuid::Uuid,
}

fn interval(d: Duration) -> sqlx::postgres::types::PgInterval {
    sqlx::postgres::types::PgInterval {
        months: 0,
        days: 0,
        microseconds: i64::try_from(d.as_micros()).unwrap_or(i64::MAX),
    }
}

/// Validates and touches a session in one conditional statement (R3). No row means refused:
/// unknown, revoked, idle-expired or past its absolute expiry. `last_seen_at` and the idle expiry
/// move at most once a minute; nothing ever clears `revoked_at`.
pub async fn validate_and_touch(
    pool: &sqlx::PgPool,
    token_hash: &[u8; 32],
) -> Result<Option<Live>, sqlx::Error> {
    sqlx::query_as!(
        Live,
        r#"UPDATE sessions
           SET last_seen_at = CASE WHEN last_seen_at <= now() - interval '1 minute'
                                   THEN now() ELSE last_seen_at END,
               idle_expires_at = LEAST(absolute_expires_at,
                                   CASE WHEN last_seen_at <= now() - interval '1 minute'
                                        THEN now() + $2 ELSE idle_expires_at END)
           WHERE token_hash = $1 AND revoked_at IS NULL
             AND idle_expires_at > now() AND absolute_expires_at > now()
           RETURNING id, level AS "level: Level", csrf_hash, created_at, idle_expires_at,
                     absolute_expires_at, reauthenticated_at, now() AS "checked_at!",
                     recovery_sign_in, COALESCE(sign_in_id, id) AS "sign_in_id!""#,
        &token_hash[..],
        interval(IDLE),
    )
    .fetch_optional(pool)
    .await
}

/// A session presented after it expired, on its first use since (FR-028 "session expired on
/// use", security review F4). The row is removed in the same statement, so concurrent uses
/// cannot both report it, and the event is recorded in the same transaction. Removing it only
/// brings forward the cleanup job, which deletes it a day later anyway; events have no foreign
/// key to sessions. Revoked sessions are not "expired" and are left alone.
pub async fn take_expired(
    pool: &sqlx::PgPool,
    token_hash: &[u8; 32],
    source: &str,
    browser: &str,
) -> Result<Option<uuid::Uuid>, sqlx::Error> {
    let mut tx = pool.begin().await?;
    let id = sqlx::query_scalar!(
        r#"DELETE FROM sessions
           WHERE token_hash = $1 AND revoked_at IS NULL
             AND (idle_expires_at <= now() OR absolute_expires_at <= now())
           RETURNING id"#,
        &token_hash[..],
    )
    .fetch_optional(&mut *tx)
    .await?;
    if let Some(id) = id {
        let event = super::events::Event::new(
            super::events::EventType::SessionExpired,
            super::events::Outcome::Info,
        )
        .session(id)
        .client(source, browser);
        super::events::record(&mut *tx, &event).await?;
    }
    tx.commit().await?;
    Ok(id)
}

/// A newly issued session: the raw token goes only into the cookie.
#[derive(Debug)]
pub struct Issued {
    pub id: uuid::Uuid,
    pub token: NewToken,
}

/// Inserts a new session. `enrollment` sessions last [`ENROLLMENT`]; `full` sessions get the
/// idle and absolute limits. `source` and `browser` are already validated and summarized. Not
/// for a recovery-code sign-in: see [`create_from_recovery`].
pub async fn create<'e>(
    executor: impl sqlx::PgExecutor<'e>,
    owner_id: uuid::Uuid,
    level: Level,
    source: &str,
    browser: &str,
) -> Result<Issued, CreateError> {
    insert(executor, owner_id, level, false, source, browser).await
}

/// Inserts the `enrollment` session of a recovery-code sign-in, the only kind that may replace a
/// verified authenticator (FR-021, FR-024).
pub async fn create_from_recovery<'e>(
    executor: impl sqlx::PgExecutor<'e>,
    owner_id: uuid::Uuid,
    source: &str,
    browser: &str,
) -> Result<Issued, CreateError> {
    insert(executor, owner_id, Level::Enrollment, true, source, browser).await
}

async fn insert<'e>(
    executor: impl sqlx::PgExecutor<'e>,
    owner_id: uuid::Uuid,
    level: Level,
    recovery_sign_in: bool,
    source: &str,
    browser: &str,
) -> Result<Issued, CreateError> {
    let token = NewToken::generate()?;
    let id = uuid::Uuid::new_v4();
    let csrf = csrf_hash(token.expose());
    let (idle, absolute) = match level {
        Level::Enrollment => (ENROLLMENT, ENROLLMENT),
        Level::Full => (IDLE, ABSOLUTE),
    };
    sqlx::query!(
        r#"INSERT INTO sessions (id, token_hash, csrf_hash, level, created_at, last_seen_at,
                                 idle_expires_at, absolute_expires_at, browser, source, owner_id,
                                 recovery_sign_in, sign_in_id)
           VALUES ($1, $2, $3, $4, now(), now(), now() + $5, now() + $6, $7, $8, $9, $10, $1)"#,
        id,
        &token.hash[..],
        &csrf[..],
        level as Level,
        interval(idle),
        interval(absolute),
        truncate(browser),
        truncate(source),
        owner_id,
        recovery_sign_in,
    )
    .execute(executor)
    .await?;
    Ok(Issued { id, token })
}

/// Rotates a session's token (R3), in the caller's transaction: a new row copies `created_at`
/// and the sign-in it belongs to, and the old one is revoked as `rotated` only if still live. If
/// that revoke changes no row the rotation fails, so two concurrent rotations can never fork one
/// session into two.
/// `keep_absolute`: keep the old absolute expiry (reauthentication); otherwise the new level's
/// limit runs from the original `created_at` (enrollment completed: 12 hours from sign-in).
pub async fn rotate(
    tx: &mut sqlx::PgConnection,
    old: &Live,
    owner_id: uuid::Uuid,
    level: Level,
    keep_absolute: bool,
    source: &str,
    browser: &str,
) -> Result<Issued, CreateError> {
    let revoked = revoke(&mut *tx, old.id, EndReason::Rotated).await?;
    if !revoked {
        return Err(CreateError::Database(sqlx::Error::RowNotFound));
    }
    let token = NewToken::generate()?;
    let id = uuid::Uuid::new_v4();
    let absolute = if keep_absolute {
        old.absolute_expires_at
    } else {
        old.created_at + ABSOLUTE
    };
    sqlx::query!(
        r#"INSERT INTO sessions (id, token_hash, csrf_hash, level, created_at, last_seen_at,
                                 idle_expires_at, absolute_expires_at, reauthenticated_at,
                                 rotated_from, browser, source, owner_id, recovery_sign_in,
                                 sign_in_id)
           VALUES ($1, $2, $3, $4, $5, now(), LEAST(now() + $6, $7), $7, $8, $9, $10, $11, $12,
                   $13, $14)"#,
        id,
        &token.hash[..],
        &csrf_hash(token.expose())[..],
        level as Level,
        old.created_at,
        interval(IDLE),
        absolute,
        old.reauthenticated_at,
        old.id,
        truncate(browser),
        truncate(source),
        owner_id,
        old.recovery_sign_in,
        old.sign_in_id,
    )
    .execute(&mut *tx)
    .await?;
    Ok(Issued { id, token })
}

/// Marks a session as just reauthenticated (DM `sessions.reauthenticated_at`): level `recent`
/// for the next 5 minutes.
pub async fn mark_reauthenticated(
    tx: &mut sqlx::PgConnection,
    id: uuid::Uuid,
) -> Result<time::OffsetDateTime, sqlx::Error> {
    sqlx::query_scalar!(
        r#"UPDATE sessions SET reauthenticated_at = now() WHERE id = $1
           RETURNING reauthenticated_at AS "at!""#,
        id,
    )
    .fetch_one(&mut *tx)
    .await
}

/// Ends every other live session of the owner (FR-027). Returns how many. Under the identity
/// lock: otherwise it can miss a session that is rotating.
pub async fn revoke_others<'e>(
    executor: impl sqlx::PgExecutor<'e>,
    keep: uuid::Uuid,
    reason: EndReason,
) -> Result<u64, sqlx::Error> {
    let done = sqlx::query!(
        r#"UPDATE sessions SET revoked_at = now(), revoked_reason = $2
           WHERE id <> $1 AND revoked_at IS NULL"#,
        keep,
        reason as EndReason,
    )
    .execute(executor)
    .await?;
    Ok(done.rows_affected())
}

/// One live session as `GET /owner/sessions` lists it (contracts: `SessionSummary`).
#[derive(Debug, Clone)]
pub struct Summary {
    pub id: uuid::Uuid,
    pub browser: String,
    pub source: String,
    pub created_at: time::OffsetDateTime,
    pub last_seen_at: time::OffsetDateTime,
}

/// The owner's live sessions: not revoked and within both expiries, `current` first, then the
/// most recently seen. Rotation keeps `created_at`, so it is when the owner signed in.
pub async fn list(pool: &sqlx::PgPool, current: uuid::Uuid) -> Result<Vec<Summary>, sqlx::Error> {
    sqlx::query_as!(
        Summary,
        r#"SELECT id, browser, source, created_at, last_seen_at
           FROM sessions
           WHERE revoked_at IS NULL AND idle_expires_at > now() AND absolute_expires_at > now()
             AND owner_id = (SELECT owner_id FROM sessions WHERE id = $1)
           ORDER BY (id = $1) DESC, last_seen_at DESC, id"#,
        current,
    )
    .fetch_all(pool)
    .await
}

/// Ends one live session. Returns whether a row changed.
pub async fn revoke<'e>(
    executor: impl sqlx::PgExecutor<'e>,
    id: uuid::Uuid,
    reason: EndReason,
) -> Result<bool, sqlx::Error> {
    let done = sqlx::query!(
        r#"UPDATE sessions SET revoked_at = now(), revoked_reason = $2
           WHERE id = $1 AND revoked_at IS NULL"#,
        id,
        reason as EndReason,
    )
    .execute(executor)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// Ends the live session of the sign-in that session `id` belongs to (DM `sessions.sign_in_id`):
/// `id` itself, or the one its token has rotated to since. A sign-in has at most one, because
/// rotation never forks. Returns the session that ended.
pub async fn revoke_sign_in<'e>(
    executor: impl sqlx::PgExecutor<'e>,
    id: uuid::Uuid,
    reason: EndReason,
) -> Result<Option<uuid::Uuid>, sqlx::Error> {
    sqlx::query_scalar!(
        r#"UPDATE sessions SET revoked_at = now(), revoked_reason = $2
           WHERE revoked_at IS NULL
             AND COALESCE(sign_in_id, id) =
                 (SELECT COALESCE(s.sign_in_id, s.id) FROM sessions s WHERE s.id = $1)
           RETURNING id"#,
        id,
        reason as EndReason,
    )
    .fetch_optional(executor)
    .await
}

/// Whether the session has not ended. For a request that waited for the identity lock after its
/// session was validated.
pub async fn not_ended<'e>(
    executor: impl sqlx::PgExecutor<'e>,
    id: uuid::Uuid,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM sessions WHERE id = $1 AND revoked_at IS NULL) AS "e!""#,
        id
    )
    .fetch_one(executor)
    .await
}

#[derive(Debug, thiserror::Error)]
pub enum CreateError {
    #[error(transparent)]
    Random(#[from] RandomError),
    /// Not transparent: the cause stays in the source chain, where a lock timeout is found.
    #[error("database error")]
    Database(#[from] sqlx::Error),
}

/// The data-model limit for `source` and `browser`.
pub fn truncate(s: &str) -> String {
    s.chars().take(64).collect()
}

/// Cookie names (contracts/auth-api.md § Cookies): `__Host-` only over HTTPS.
pub fn cookie_name(kind: CookieKind, secure: bool) -> &'static str {
    match (kind, secure) {
        (CookieKind::Session, true) => "__Host-nnk_session",
        (CookieKind::Session, false) => "nnk_session",
        (CookieKind::Challenge, true) => "__Host-nnk_challenge",
        (CookieKind::Challenge, false) => "nnk_challenge",
        (CookieKind::Csrf, true) => "__Host-nnk_csrf",
        (CookieKind::Csrf, false) => "nnk_csrf",
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CookieKind {
    Session,
    Challenge,
    Csrf,
}

impl CookieKind {
    fn max_age(self) -> Option<u64> {
        match self {
            Self::Session => None,
            Self::Challenge => Some(300),
            Self::Csrf => Some(3600),
        }
    }
}

/// `Set-Cookie` for a value: `Path=/; HttpOnly; SameSite=Strict`, plus `Secure` over HTTPS.
pub fn set_cookie(kind: CookieKind, secure: bool, value: &str) -> String {
    let mut c = format!(
        "{}={value}; Path=/; HttpOnly; SameSite=Strict",
        cookie_name(kind, secure)
    );
    if secure {
        c.push_str("; Secure");
    }
    if let Some(age) = kind.max_age() {
        c.push_str(&format!("; Max-Age={age}"));
    }
    c
}

/// `Set-Cookie` that removes the cookie.
pub fn clear_cookie(kind: CookieKind, secure: bool) -> String {
    let mut c = format!(
        "{}=; Path=/; HttpOnly; SameSite=Strict; Max-Age=0",
        cookie_name(kind, secure)
    );
    if secure {
        c.push_str("; Secure");
    }
    c
}

/// The single value of a cookie in the request. Absent, or present more than once: `None`.
pub fn read_cookie<'a>(headers: &'a axum::http::HeaderMap, name: &str) -> Option<&'a str> {
    let mut found = None;
    for header in headers.get_all(axum::http::header::COOKIE) {
        let text = header.to_str().ok()?;
        for pair in text.split(';') {
            let Some((k, v)) = pair.trim().split_once('=') else {
                continue;
            };
            if k == name {
                if found.is_some() {
                    return None;
                }
                found = Some(v);
            }
        }
    }
    found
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

    #[test]
    fn csrf_token_is_derived_and_hashed_like_a_token() {
        let t = NewToken::generate().unwrap();
        let csrf = csrf_token(t.expose());
        assert_eq!(csrf, csrf_token(t.expose()));
        assert_ne!(csrf, t.expose());
        assert!(matches(&csrf_hash(t.expose()), &csrf));
        assert!(
            !matches(&csrf_hash(t.expose()), t.expose()),
            "the cookie token is not the CSRF token"
        );
        let other = NewToken::generate().unwrap();
        assert!(!matches(
            &csrf_hash(t.expose()),
            &csrf_token(other.expose())
        ));
    }

    #[test]
    fn cookies_follow_the_contract() {
        assert_eq!(
            set_cookie(CookieKind::Session, true, "v"),
            "__Host-nnk_session=v; Path=/; HttpOnly; SameSite=Strict; Secure"
        );
        assert_eq!(
            set_cookie(CookieKind::Challenge, false, "v"),
            "nnk_challenge=v; Path=/; HttpOnly; SameSite=Strict; Max-Age=300"
        );
        assert!(set_cookie(CookieKind::Csrf, true, "v").ends_with("; Secure; Max-Age=3600"));
        assert!(clear_cookie(CookieKind::Session, true).contains("Max-Age=0"));
    }

    #[test]
    fn a_duplicated_cookie_is_refused() {
        use axum::http::{HeaderMap, HeaderValue, header::COOKIE};
        let mut h = HeaderMap::new();
        h.insert(COOKIE, HeaderValue::from_static("a=1; nnk_session=x; b=2"));
        assert_eq!(read_cookie(&h, "nnk_session"), Some("x"));
        h.append(COOKIE, HeaderValue::from_static("nnk_session=y"));
        assert_eq!(read_cookie(&h, "nnk_session"), None);
        assert_eq!(read_cookie(&HeaderMap::new(), "nnk_session"), None);
    }
}
