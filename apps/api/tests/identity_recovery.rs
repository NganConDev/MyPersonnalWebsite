//! Feature 004 US6, T075 [V:B]: recovery-code sign-in (FR-020–FR-023, FR-027, SC-004).
mod common;

use api::features::identity::{password, recovery, totp};
use axum::http::StatusCode;
use common::identity::*;
use common::*;
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

/// Test-only: a fresh batch for the owner, stored as the API stores it; returns the shown codes.
async fn batch(admin: &PgPool, owner: Uuid) -> Vec<String> {
    let codes = recovery::generate_batch().unwrap();
    let hashed: Vec<(String, String)> = codes
        .iter()
        .map(|c| (c.lookup.clone(), password::hash(c.secret()).unwrap()))
        .collect();
    let mut conn = admin.acquire().await.unwrap();
    recovery::replace_batch(&mut conn, owner, &hashed)
        .await
        .unwrap();
    codes.iter().map(recovery::NewCode::display).collect()
}

/// Test-only: lets the next code of the same step be accepted again (R5 refuses replays).
async fn forget_steps(admin: &PgPool) {
    sqlx::query!("UPDATE owner_totp SET last_used_step = NULL")
        .execute(admin)
        .await
        .unwrap();
}

async fn unthrottle(admin: &PgPool) {
    sqlx::query!(
        "UPDATE owner SET failed_attempts = 0, next_attempt_at = NULL, ceiling_until = NULL"
    )
    .execute(admin)
    .await
    .unwrap();
    sqlx::query!("DELETE FROM auth_throttle")
        .execute(admin)
        .await
        .unwrap();
}

/// Password step, then a recovery code.
async fn redeem(b: &mut Browser, code: &str) -> common::identity::Reply {
    let r = b.sign_in(USERNAME, PASSWORD).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    let csrf = r.json()["csrfToken"].as_str().unwrap().to_owned();
    b.request(
        "POST",
        "/auth/second-factor",
        Some(json!({ "recoveryCode": code })),
        Some(&csrf),
    )
    .await
}

#[sqlx::test(migrations = false)]
async fn a_recovery_code_needs_the_password_step_first(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    let owner = provision(&pool, true).await;
    let codes = batch(&admin, owner).await;
    // No challenge: nothing to answer.
    let mut b = Browser::new(pool.clone(), "203.0.113.9:4000");
    let r = b
        .request(
            "POST",
            "/auth/second-factor",
            Some(json!({ "recoveryCode": codes[0] })),
            Some("anything"),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    let unused =
        sqlx::query_scalar!(r#"SELECT count(*) AS "n!" FROM recovery_codes WHERE used_at IS NULL"#)
            .fetch_one(&admin)
            .await
            .unwrap();
    assert_eq!(unused, 10, "nothing redeemed");
    // A wrong password never reaches the code step.
    let r = b.sign_in(USERNAME, "not-the-password-1").await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    assert!(!b.jar.contains_key("nnk_challenge"));
}

#[sqlx::test(migrations = false)]
async fn a_recovery_code_gives_an_enrollment_session_and_ends_the_others(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    let owner = provision(&pool, true).await;
    let codes = batch(&admin, owner).await;
    let mut other = Browser::new(pool.clone(), "198.51.100.7:4000");
    other.sign_in_fully().await;

    let mut b = Browser::new(pool.clone(), "203.0.113.9:4000");
    let r = redeem(&mut b, &codes[3].to_lowercase().replace('-', " ")).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    assert_eq!(r.json(), json!({ "next": "enroll" }));
    let s = b.request("GET", "/auth/session", None, None).await.json();
    assert_eq!(s["level"], "enrollment");
    let r = b.request("GET", "/owner/sessions", None, None).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "enrollment only");
    assert_eq!(r.json()["type"], "about:blank#enrollment-required");
    assert_eq!(
        other
            .request("GET", "/auth/session", None, None)
            .await
            .status,
        StatusCode::UNAUTHORIZED
    );
    let reason = sqlx::query_scalar!(
        r#"SELECT revoked_reason::text AS "r!" FROM sessions WHERE source = '198.51.100.7'"#
    )
    .fetch_one(&admin)
    .await
    .unwrap();
    assert_eq!(reason, "recovery_used");
    let used = sqlx::query_scalar!(
        r#"SELECT count(*) AS "n!" FROM security_events WHERE event_type = 'recovery_code_used'
             AND (details->>'recoveryCodesRemaining')::int = 9"#
    )
    .fetch_one(&admin)
    .await
    .unwrap();
    assert_eq!(used, 1);

    // The old authenticator works until a new one is verified; then it no longer does.
    let csrf = b.session_csrf().await;
    let r = b
        .request("POST", "/auth/totp/enrollment", None, Some(&csrf))
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.text);
    let key: String = r.json()["setupKey"]
        .as_str()
        .unwrap()
        .chars()
        .filter(|c| *c != ' ')
        .collect();
    let secret = decode(&key);
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let r = b
        .request(
            "POST",
            "/auth/totp/enrollment/verify",
            Some(json!({ "code": totp::code_at(&secret, now).unwrap() })),
            Some(&csrf),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    assert_eq!(
        b.request("GET", "/auth/session", None, None).await.json()["level"],
        "full"
    );
    forget_steps(&admin).await;
    unthrottle(&admin).await;
    let mut fresh = Browser::new(pool.clone(), "192.0.2.4:4000");
    let r = fresh.sign_in(USERNAME, PASSWORD).await;
    let challenge = r.json()["csrfToken"].as_str().unwrap().to_owned();
    assert_eq!(
        fresh.second_factor(&code(0), &challenge).await.status,
        StatusCode::UNAUTHORIZED,
        "the old secret is gone"
    );
}

fn decode(key: &str) -> Vec<u8> {
    const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
    let (mut bits, mut n, mut out) = (0u32, 0, Vec::new());
    for c in key.bytes() {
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

#[sqlx::test(migrations = false)]
async fn a_used_code_is_refused_with_the_generic_answer(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    let owner = provision(&pool, true).await;
    let codes = batch(&admin, owner).await;
    let mut b = Browser::new(pool.clone(), "203.0.113.9:4000");
    assert_eq!(redeem(&mut b, &codes[0]).await.status, StatusCode::OK);
    unthrottle(&admin).await;
    let mut again = Browser::new(pool.clone(), "198.51.100.7:4000");
    let reused = redeem(&mut again, &codes[0]).await;
    assert_eq!(reused.status, StatusCode::UNAUTHORIZED);
    unthrottle(&admin).await;
    let mut wrong = Browser::new(pool.clone(), "192.0.2.4:4000");
    let bogus = redeem(&mut wrong, "0000-0000-0000-0000-0000").await;
    assert_eq!(
        reused.generic(),
        bogus.generic(),
        "one answer for used and unknown"
    );
    let failed = sqlx::query_scalar!(
        r#"SELECT count(*) AS "n!" FROM security_events
           WHERE event_type = 'password_verified_code_failed' AND details->>'step' = 'recovery_code'"#
    )
    .fetch_one(&admin)
    .await
    .unwrap();
    assert_eq!(failed, 2);
}

#[sqlx::test(migrations = false)]
async fn concurrent_redemptions_succeed_at_most_once_in_100_runs(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    let owner = provision(&pool, true).await;
    let mut codes = Vec::new();
    for run in 0..100u32 {
        if codes.is_empty() {
            codes = batch(&admin, owner).await;
        }
        let code = codes.pop().unwrap();
        unthrottle(&admin).await;
        let peer = |side: u32| format!("10.{}.{}.{side}:4000", run / 250, run % 250);
        let mut a = Browser::new(pool.clone(), &peer(1));
        let mut b = Browser::new(pool.clone(), &peer(2));
        let ca = a.sign_in(USERNAME, PASSWORD).await.json()["csrfToken"]
            .as_str()
            .unwrap()
            .to_owned();
        let cb = b.sign_in(USERNAME, PASSWORD).await.json()["csrfToken"]
            .as_str()
            .unwrap()
            .to_owned();
        let body = json!({ "recoveryCode": code });
        let (ra, rb) = tokio::join!(
            a.request("POST", "/auth/second-factor", Some(body.clone()), Some(&ca)),
            b.request("POST", "/auth/second-factor", Some(body.clone()), Some(&cb)),
        );
        let wins = [ra.status, rb.status]
            .iter()
            .filter(|s| **s == StatusCode::OK)
            .count();
        assert!(wins <= 1, "run {run}: {} and {}", ra.status, rb.status);
        assert_eq!(wins, 1, "run {run}: one of the two succeeds");
    }
}

#[sqlx::test(migrations = false)]
async fn exactly_one_of_code_and_recovery_code_is_accepted(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    let owner = provision(&pool, true).await;
    let codes = batch(&admin, owner).await;
    let mut b = Browser::new(pool.clone(), "203.0.113.9:4000");
    let csrf = b.sign_in(USERNAME, PASSWORD).await.json()["csrfToken"]
        .as_str()
        .unwrap()
        .to_owned();
    for body in [
        json!({}),
        json!({ "code": code(0), "recoveryCode": codes[0] }),
    ] {
        let r = b
            .request("POST", "/auth/second-factor", Some(body), Some(&csrf))
            .await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{}", r.text);
    }
    // The challenge is still usable: a malformed request costs no attempt.
    let r = b.second_factor(&code(0), &csrf).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
}
