//! Feature 004 US1, T039 and T041 [V:B] (FR-003–FR-005, FR-013, research R4, R5).
mod common;

use axum::http::StatusCode;
use common::identity::*;
use common::*;
use serde_json::json;
use sqlx::PgPool;

const PEER: &str = "203.0.113.9:4000";

async fn browser(admin: &PgPool, with_totp: bool) -> (PgPool, Browser) {
    let pool = runtime_pool(admin).await;
    provision(&pool, with_totp).await;
    (pool.clone(), Browser::new(pool, PEER))
}

/// A challenge from a correct password; returns its CSRF token.
async fn challenge(b: &mut Browser) -> String {
    let r = b.sign_in(USERNAME, PASSWORD).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    assert_eq!(r.json()["next"], "second_factor");
    r.json()["csrfToken"].as_str().unwrap().to_owned()
}

#[sqlx::test(migrations = false)]
async fn every_failure_returns_the_same_401(admin: PgPool) {
    let (pool, mut b) = browser(&admin, true).await;
    let mut refusals = Vec::new();
    // This test compares bodies; the account gap (T043) would turn later attempts into 429s.
    let admin2 = admin.clone();
    let reset = move || {
        let admin = admin2.clone();
        async move {
            sqlx::query!("UPDATE owner SET failed_attempts = 0, next_attempt_at = NULL")
                .execute(&admin)
                .await
                .unwrap();
        }
    };

    refusals.push(("unknown user", b.sign_in("nobody", PASSWORD).await));
    reset().await;
    refusals.push((
        "wrong password",
        b.sign_in(USERNAME, "wrong-password-123").await,
    ));
    reset().await;
    refusals.push(("malformed user", b.sign_in("NO SPACES!", PASSWORD).await));
    reset().await;
    refusals.push((
        "over-long password",
        b.sign_in(USERNAME, &"p".repeat(200)).await,
    ));
    reset().await;

    let csrf = challenge(&mut b).await;
    refusals.push(("wrong code", b.second_factor(&wrong_code(), &csrf).await));
    reset().await;
    refusals.push(("earlier step", b.second_factor(&code(-2), &csrf).await));
    reset().await;

    // A used code cannot be replayed on a new challenge.
    let mut b2 = Browser::new(pool.clone(), "203.0.113.10:4000");
    let csrf2 = challenge(&mut b2).await;
    let now_code = code(0);
    assert_eq!(
        b2.second_factor(&now_code, &csrf2).await.status,
        StatusCode::OK
    );
    let mut b3 = Browser::new(pool.clone(), "203.0.113.11:4000");
    let csrf3 = challenge(&mut b3).await;
    refusals.push(("reused code", b3.second_factor(&now_code, &csrf3).await));

    // An expired challenge.
    let csrf4 = challenge(&mut b3).await;
    sqlx::query!("UPDATE auth_challenges SET expires_at = now() - interval '1 second' WHERE consumed_at IS NULL")
        .execute(&admin).await.unwrap();
    refusals.push((
        "expired challenge",
        b3.second_factor(&code(0), &csrf4).await,
    ));

    let expected = json!({
        "type": "about:blank#auth-failed", "title": "Authentication failed", "status": 401,
        "code": "auth_failed"
    });
    for (what, r) in refusals {
        assert_eq!(r.status, StatusCode::UNAUTHORIZED, "{what}: {}", r.text);
        assert_eq!(r.generic(), expected, "{what}");
        assert!(
            r.set_cookies().iter().all(|c| !c.contains("nnk_session=")),
            "{what}: no session"
        );
    }
}

#[sqlx::test(migrations = false)]
async fn password_and_code_give_a_full_session_and_consume_the_challenge(admin: PgPool) {
    let (_pool, mut b) = browser(&admin, true).await;
    let csrf = challenge(&mut b).await;
    let challenge_cookie = b.jar["nnk_challenge"].clone();

    let r = b.second_factor(&code(0), &csrf).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    assert_eq!(r.json(), json!({ "next": "workspace" }));
    assert!(
        !b.jar.contains_key("nnk_challenge"),
        "the challenge cookie is cleared"
    );
    let token = b.jar["nnk_session"].clone();
    assert_ne!(token, challenge_cookie, "a new token, not the challenge's");

    let s = b.request("GET", "/auth/session", None, None).await;
    assert_eq!(s.status, StatusCode::OK);
    assert_eq!(s.json()["level"], "full");
    assert_eq!(s.json()["username"], USERNAME);

    let consumed =
        sqlx::query_scalar!(r#"SELECT consumed_at IS NOT NULL AS "c!" FROM auth_challenges"#)
            .fetch_one(&admin)
            .await
            .unwrap();
    assert!(consumed);

    // The consumed challenge cannot be used again.
    b.jar.insert("nnk_challenge".into(), challenge_cookie);
    assert_eq!(
        b.second_factor(&code(1), &csrf).await.status,
        StatusCode::UNAUTHORIZED
    );

    let events = sqlx::query_scalar!(
        r#"SELECT count(*) AS "n!" FROM security_events WHERE event_type = 'sign_in_succeeded' AND source = '203.0.113.9'"#
    ).fetch_one(&admin).await.unwrap();
    assert_eq!(events, 1);
}

#[sqlx::test(migrations = false)]
async fn a_sixth_attempt_on_a_challenge_is_refused(admin: PgPool) {
    let (_pool, mut b) = browser(&admin, true).await;
    let csrf = challenge(&mut b).await;
    let wrong = wrong_code();
    for _ in 0..5 {
        assert_eq!(
            b.second_factor(&wrong, &csrf).await.status,
            StatusCode::UNAUTHORIZED
        );
        // Keep the account gap out of the way: this test is about the challenge.
        sqlx::query!("UPDATE owner SET next_attempt_at = NULL")
            .execute(&admin)
            .await
            .unwrap();
    }
    let r = b.second_factor(&code(0), &csrf).await;
    assert_eq!(
        r.status,
        StatusCode::UNAUTHORIZED,
        "burned after 5: {}",
        r.text
    );
    let exhausted = sqlx::query_scalar!(
        r#"SELECT count(*) AS "n!" FROM security_events WHERE event_type = 'challenge_exhausted'"#
    )
    .fetch_one(&admin)
    .await
    .unwrap();
    assert_eq!(exhausted, 1);
}

#[sqlx::test(migrations = false)]
async fn a_challenge_cookie_grants_nothing_else(admin: PgPool) {
    let (_pool, mut b) = browser(&admin, true).await;
    let csrf = challenge(&mut b).await;
    let challenge_value = b.jar["nnk_challenge"].clone();
    for (method, path) in [("GET", "/auth/session"), ("POST", "/auth/sign-out")] {
        let r = b.request(method, path, None, Some(&csrf)).await;
        assert_eq!(r.status, StatusCode::UNAUTHORIZED, "{method} {path}");
    }
    // Presented as a session cookie, it is not a session either.
    b.jar.insert("nnk_session".into(), challenge_value);
    let r = b.request("GET", "/auth/session", None, None).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test(migrations = false)]
async fn no_authenticator_means_an_enrollment_session_not_a_challenge(admin: PgPool) {
    let (_pool, mut b) = browser(&admin, false).await;
    let r = b.sign_in(USERNAME, PASSWORD).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    assert_eq!(r.json(), json!({ "next": "enroll" }));
    assert!(!b.jar.contains_key("nnk_challenge"));
    let s = b.request("GET", "/auth/session", None, None).await;
    assert_eq!(s.json()["level"], "enrollment");
}

// T041 [V:B]: replay. Two concurrent submissions of one code: at most one success.
#[sqlx::test(migrations = false)]
async fn concurrent_submissions_of_one_code_succeed_at_most_once(admin: PgPool) {
    let (pool, _) = browser(&admin, true).await;
    let mut a = Browser::new(pool.clone(), "203.0.113.20:4000");
    let mut c = Browser::new(pool.clone(), "203.0.113.21:4000");
    let csrf_a = challenge(&mut a).await;
    let csrf_c = challenge(&mut c).await;
    let shared = code(0);
    let (ra, rc) = tokio::join!(
        a.second_factor(&shared, &csrf_a),
        c.second_factor(&shared, &csrf_c)
    );
    let ok = [ra.status, rc.status]
        .iter()
        .filter(|s| **s == StatusCode::OK)
        .count();
    assert_eq!(ok, 1, "{} / {}", ra.text, rc.text);
    let step =
        sqlx::query_scalar!("SELECT last_used_step FROM owner_totp WHERE state = 'verified'")
            .fetch_one(&admin)
            .await
            .unwrap();
    assert!(step.is_some());
}

#[sqlx::test(migrations = false)]
async fn the_challenge_view_gives_its_token_only_while_usable(admin: PgPool) {
    let (_pool, mut b) = browser(&admin, true).await;
    assert_eq!(
        b.request("GET", "/auth/challenge", None, None).await.status,
        StatusCode::UNAUTHORIZED
    );
    let csrf = challenge(&mut b).await;
    let r = b.request("GET", "/auth/challenge", None, None).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.json(), json!({ "csrfToken": csrf }));
    assert_eq!(r.headers["cache-control"], "no-store");
    sqlx::query!("UPDATE auth_challenges SET attempts = 5")
        .execute(&admin)
        .await
        .unwrap();
    assert_eq!(
        b.request("GET", "/auth/challenge", None, None).await.status,
        StatusCode::UNAUTHORIZED
    );
}
