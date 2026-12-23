//! Feature 004 security review (security-review.md F1, F4, F5, F6, F16): regression tests for
//! the confirmed findings. Each test failed before its fix.
mod common;

use api::features::identity::sessions::{self, Level};
use api::features::identity::totp;
use axum::http::StatusCode;
use common::identity::*;
use common::*;
use serde_json::json;
use sqlx::PgPool;

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

async fn count(admin: &PgPool, kind: &str) -> i64 {
    sqlx::query_scalar!(
        r#"SELECT count(*) AS "n!" FROM security_events WHERE event_type::text = $1"#,
        kind
    )
    .fetch_one(admin)
    .await
    .unwrap()
}

/// Test-only: lets the code of the current step be accepted again (R5 refuses replays).
async fn forget_steps(admin: &PgPool) {
    sqlx::query!("UPDATE owner_totp SET last_used_step = NULL")
        .execute(admin)
        .await
        .unwrap();
}

/// A full session that reauthenticated just now; returns the rotated session's CSRF token.
async fn reauthenticated(b: &mut Browser, admin: &PgPool, csrf: &str) -> String {
    forget_steps(admin).await;
    let body = json!({ "password": PASSWORD, "code": code(0) });
    let r = b
        .request("POST", "/auth/reauthenticate", Some(body), Some(csrf))
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    r.json()["csrfToken"].as_str().unwrap().to_owned()
}

/// The account is in its 60-second gap (as after 20 consecutive failures).
async fn hold_the_gap(admin: &PgPool) {
    sqlx::query!(
        "UPDATE owner SET failed_attempts = 20, next_attempt_at = now() + interval '60 seconds'"
    )
    .execute(admin)
    .await
    .unwrap();
}

/// The base32 setup key back to bytes (RFC 4648, no padding).
fn decode_key(grouped: &str) -> Vec<u8> {
    const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
    let (mut bits, mut n, mut out) = (0u32, 0, Vec::new());
    for c in grouped.bytes().filter(|c| *c != b' ') {
        bits = (bits << 5) | A.iter().position(|a| *a == c).unwrap() as u32;
        n += 5;
        if n >= 8 {
            n -= 8;
            out.push((bits >> n) as u8);
            bits &= (1 << n) - 1;
        }
    }
    out
}

// F1: CSRF refusals before any reservation write at most one event per source and window.
#[sqlx::test(migrations = false)]
async fn csrf_refusals_record_at_most_one_event_per_source_window(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    provision(&pool, true).await;
    let creds = json!({ "username": USERNAME, "password": PASSWORD });

    let mut b = Browser::new(pool.clone(), "198.51.100.50:5000");
    for _ in 0..25 {
        // No pre-sign-in token at all: refused every time.
        let r = b
            .request("POST", "/auth/sign-in", Some(creds.clone()), None)
            .await;
        assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.text);
        assert_eq!(r.json()["type"], "about:blank#csrf");
    }
    assert_eq!(count(&admin, "csrf_rejected").await, 1);

    // Another source gets its own single event.
    let mut other = Browser::new(pool.clone(), "198.51.100.51:5000");
    for _ in 0..3 {
        let r = other
            .request("POST", "/auth/sign-in", Some(creds.clone()), Some("forged"))
            .await;
        assert_eq!(r.status, StatusCode::FORBIDDEN);
    }
    assert_eq!(count(&admin, "csrf_rejected").await, 2);

    // Still refused before any credential work: no source attempt was reserved.
    let reserved = sqlx::query_scalar!(
        r#"SELECT count(*) AS "n!" FROM auth_throttle
           WHERE scope_key IN ('src:198.51.100.50', 'src:198.51.100.51')"#
    )
    .fetch_one(&admin)
    .await
    .unwrap();
    assert_eq!(reserved, 0);

    // A new window records again.
    sqlx::query!("UPDATE auth_throttle SET window_start = now() - interval '16 minutes'")
        .execute(&admin)
        .await
        .unwrap();
    let r = b
        .request("POST", "/auth/sign-in", Some(creds.clone()), None)
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    assert_eq!(count(&admin, "csrf_rejected").await, 3);

    // The source can still sign in properly.
    let r = b.sign_in(USERNAME, PASSWORD).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
}

// F4: a session that expired is recorded once, on its first use after expiry.
#[sqlx::test(migrations = false)]
async fn an_expired_session_records_session_expired_once(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    provision(&pool, true).await;
    let mut b = Browser::new(pool.clone(), "203.0.113.9:4000");
    b.sign_in_fully().await;
    let id = sqlx::query_scalar!("SELECT id FROM sessions WHERE revoked_at IS NULL")
        .fetch_one(&admin)
        .await
        .unwrap();
    sqlx::query!("UPDATE sessions SET idle_expires_at = now() - interval '1 second'")
        .execute(&admin)
        .await
        .unwrap();

    for _ in 0..3 {
        let r = b.request("GET", "/auth/session", None, None).await;
        assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    }
    assert_eq!(count(&admin, "session_expired").await, 1);
    let recorded = sqlx::query_scalar!(
        "SELECT session_id FROM security_events WHERE event_type = 'session_expired'"
    )
    .fetch_one(&admin)
    .await
    .unwrap();
    assert_eq!(recorded, Some(id));

    // A revoked session is not "expired", and an unknown token records nothing.
    let other = sessions::create(&pool, uuid(&admin).await, Level::Full, "198.51.100.7", "x")
        .await
        .unwrap();
    sqlx::query!(
        "UPDATE sessions SET revoked_at = now(), revoked_reason = 'revoked',
                idle_expires_at = now() - interval '1 second' WHERE id = $1",
        other.id
    )
    .execute(&admin)
    .await
    .unwrap();
    b.jar
        .insert("nnk_session".into(), other.token.expose().to_owned());
    assert_eq!(
        b.request("GET", "/auth/session", None, None).await.status,
        StatusCode::UNAUTHORIZED
    );
    b.jar.insert("nnk_session".into(), "A".repeat(43));
    assert_eq!(
        b.request("GET", "/auth/session", None, None).await.status,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(count(&admin, "session_expired").await, 1);
}

async fn uuid(admin: &PgPool) -> uuid::Uuid {
    sqlx::query_scalar!("SELECT id FROM owner")
        .fetch_one(admin)
        .await
        .unwrap()
}

// F4: refusals by the account gap record `rate_limited` (scope account) once per gap.
#[sqlx::test(migrations = false)]
async fn an_account_gap_refusal_records_rate_limited_once_per_gap(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    provision(&pool, true).await;
    hold_the_gap(&admin).await;
    for peer in ["198.51.100.60:1", "198.51.100.61:1", "198.51.100.62:1"] {
        let mut b = Browser::new(pool.clone(), peer);
        let r = b.sign_in(USERNAME, PASSWORD).await;
        assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS, "{}", r.text);
    }
    let details = sqlx::query_scalar!(
        r#"SELECT details::text AS "d!" FROM security_events WHERE event_type = 'rate_limited'"#
    )
    .fetch_all(&admin)
    .await
    .unwrap();
    assert_eq!(details.len(), 1, "{details:?}");
    let d: serde_json::Value = serde_json::from_str(&details[0]).unwrap();
    assert_eq!(d["scope"], "account");
    assert!(d["retryAfterSecs"].as_u64().unwrap() >= 1);

    // A new gap is a new event.
    hold_the_gap(&admin).await;
    sqlx::query!("UPDATE owner SET next_attempt_at = next_attempt_at + interval '1 second'")
        .execute(&admin)
        .await
        .unwrap();
    let mut b = Browser::new(pool.clone(), "198.51.100.63:1");
    assert_eq!(
        b.sign_in(USERNAME, PASSWORD).await.status,
        StatusCode::TOO_MANY_REQUESTS
    );
    assert_eq!(count(&admin, "rate_limited").await, 2);
}

// F16: a refusal by the account gap does not spend one of the challenge's five attempts.
#[sqlx::test(migrations = false)]
async fn an_account_gap_refusal_keeps_the_challenge_attempts(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    provision(&pool, true).await;
    let mut b = Browser::new(pool.clone(), "203.0.113.9:4000");
    let r = b.sign_in(USERNAME, PASSWORD).await;
    let csrf = r.json()["csrfToken"].as_str().unwrap().to_owned();
    hold_the_gap(&admin).await;
    for _ in 0..6 {
        let r = b.second_factor(&code(0), &csrf).await;
        assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS, "{}", r.text);
    }
    let attempts = sqlx::query_scalar!("SELECT attempts FROM auth_challenges")
        .fetch_one(&admin)
        .await
        .unwrap();
    assert_eq!(attempts, 0);
    // Once the gap is over the challenge still works.
    sqlx::query!("UPDATE owner SET next_attempt_at = now()")
        .execute(&admin)
        .await
        .unwrap();
    let r = b.second_factor(&code(0), &csrf).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
}

// F5: `session_revoked` names the session that was ended.
#[sqlx::test(migrations = false)]
async fn session_revoked_names_the_revoked_session(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    let owner = provision(&pool, true).await;
    let mut b = Browser::new(pool.clone(), "203.0.113.9:4000");
    let csrf = b.sign_in_fully().await;
    let other = sessions::create(&pool, owner, Level::Full, "198.51.100.7", "Other")
        .await
        .unwrap();
    let r = b
        .request(
            "DELETE",
            &format!("/owner/sessions/{}", other.id),
            None,
            Some(&csrf),
        )
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    let e = sqlx::query!(
        r#"SELECT session_id, source FROM security_events WHERE event_type = 'session_revoked'"#
    )
    .fetch_one(&admin)
    .await
    .unwrap();
    assert_eq!(e.session_id, Some(other.id));
    // The acting client is still the one recorded as the source.
    assert_eq!(e.source.as_deref(), Some("203.0.113.9"));
}

async fn open_challenges(admin: &PgPool) -> i64 {
    sqlx::query_scalar!(r#"SELECT count(*) AS "n!" FROM auth_challenges WHERE consumed_at IS NULL"#)
        .fetch_one(admin)
        .await
        .unwrap()
}

// F6: a password change cancels sign-in challenges started with the old password.
#[sqlx::test(migrations = false)]
async fn a_password_change_cancels_outstanding_challenges(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    provision(&pool, true).await;
    let mut attacker = Browser::new(pool.clone(), "198.51.100.70:4000");
    let r = attacker.sign_in(USERNAME, PASSWORD).await;
    assert_eq!(r.status, StatusCode::OK);
    let challenge = r.json()["csrfToken"].as_str().unwrap().to_owned();

    forget_steps(&admin).await;
    let mut b = Browser::new(pool.clone(), "203.0.113.9:4000");
    let csrf = b.sign_in_fully().await;
    let csrf = reauthenticated(&mut b, &admin, &csrf).await;
    let r = b
        .request(
            "PUT",
            "/owner/account/password",
            Some(json!({ "newPassword": "harbor-quartz-meadow-77" })),
            Some(&csrf),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    assert_eq!(open_challenges(&admin).await, 0);

    forget_steps(&admin).await;
    let r = attacker.second_factor(&code(0), &challenge).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED, "{}", r.text);
}

// F6: replacing the authenticator cancels outstanding challenges too.
#[sqlx::test(migrations = false)]
async fn replacing_the_authenticator_cancels_outstanding_challenges(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    provision(&pool, true).await;
    let mut attacker = Browser::new(pool.clone(), "198.51.100.71:4000");
    let r = attacker.sign_in(USERNAME, PASSWORD).await;
    assert_eq!(r.status, StatusCode::OK);

    forget_steps(&admin).await;
    let mut b = Browser::new(pool.clone(), "203.0.113.9:4000");
    let csrf = b.sign_in_fully().await;
    let csrf = reauthenticated(&mut b, &admin, &csrf).await;
    let r = b
        .request("POST", "/auth/totp/enrollment", None, Some(&csrf))
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.text);
    let secret = decode_key(r.json()["setupKey"].as_str().unwrap());
    let r = b
        .request(
            "POST",
            "/auth/totp/enrollment/verify",
            Some(json!({ "code": totp::code_at(&secret, now()).unwrap() })),
            Some(&csrf),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    assert_eq!(open_challenges(&admin).await, 0);
}
