//! Feature 004 US5, T069 and T070 [V:B]: reauthentication and the account operations, each with
//! its FR-027 session effects.
mod common;

use api::features::identity::totp;
use axum::http::StatusCode;
use common::identity::*;
use common::*;
use serde_json::json;
use sqlx::PgPool;

const NEW_PASSWORD: &str = "harbor-quartz-meadow-77";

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

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

/// Test-only: lets the next code of the same step be accepted again (R5 refuses replays).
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

async fn signed_in(admin: &PgPool, pool: &PgPool, peer: &str) -> (Browser, String) {
    forget_steps(admin).await;
    let mut b = Browser::new(pool.clone(), peer);
    let csrf = b.sign_in_fully().await;
    (b, csrf)
}

async fn events(admin: &PgPool, kind: &str) -> i64 {
    sqlx::query_scalar!(
        r#"SELECT count(*) AS "n!" FROM security_events WHERE event_type::text = $1"#,
        kind
    )
    .fetch_one(admin)
    .await
    .unwrap()
}

#[sqlx::test(migrations = false)]
async fn recent_routes_need_a_reauthentication_within_5_minutes(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    provision(&pool, true).await;
    let (mut b, csrf) = signed_in(&admin, &pool, "203.0.113.9:4000").await;
    let change = json!({ "newPassword": NEW_PASSWORD });
    for (method, path, body) in [
        ("PUT", "/owner/account/password", Some(change.clone())),
        ("POST", "/owner/account/recovery-codes", None),
    ] {
        let r = b.request(method, path, body, Some(&csrf)).await;
        assert_eq!(r.status, StatusCode::FORBIDDEN, "{path}");
        assert_eq!(r.json()["type"], "about:blank#reauthentication-required");
    }

    // Reauthentication rotates the token (DM `sessions.rotated_from`).
    let before = b.jar["nnk_session"].clone();
    let csrf = reauthenticated(&mut b, &admin, &csrf).await;
    assert_ne!(b.jar["nnk_session"], before, "the token is rotated");
    let chain = sqlx::query!(
        r#"SELECT n.rotated_from AS "from!", o.revoked_reason::text AS "reason!",
                  n.reauthenticated_at IS NOT NULL AS "recent!"
           FROM sessions n JOIN sessions o ON o.id = n.rotated_from
           WHERE n.revoked_at IS NULL"#
    )
    .fetch_one(&admin)
    .await
    .unwrap();
    assert_eq!(chain.reason, "rotated");
    assert!(chain.recent);
    assert_eq!(events(&admin, "reauth_succeeded").await, 1);
    // The old token is refused.
    let mut old = Browser::new(pool.clone(), "203.0.113.9:4000");
    old.jar.insert("nnk_session".into(), before);
    assert_eq!(
        old.request("GET", "/auth/session", None, None).await.status,
        StatusCode::UNAUTHORIZED
    );

    // Recent now; after 5 minutes it is not (DM `sessions.reauthenticated_at`).
    let r = b
        .request("POST", "/owner/account/recovery-codes", None, Some(&csrf))
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.text);
    let csrf = b.session_csrf().await;
    sqlx::query!(
        "UPDATE sessions SET reauthenticated_at = now() - interval '5 minutes 1 second'
         WHERE revoked_at IS NULL"
    )
    .execute(&admin)
    .await
    .unwrap();
    let r = b
        .request("PUT", "/owner/account/password", Some(change), Some(&csrf))
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    assert_eq!(r.json()["type"], "about:blank#reauthentication-required");
}

#[sqlx::test(migrations = false)]
async fn a_wrong_reauthentication_is_generic_and_counts_toward_the_throttle(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    provision(&pool, true).await;
    let (mut b, csrf) = signed_in(&admin, &pool, "203.0.113.9:4000").await;
    forget_steps(&admin).await;
    let mut bodies = Vec::new();
    for body in [
        json!({ "password": "not-the-password-1", "code": code(0) }),
        json!({ "password": PASSWORD, "code": wrong_code() }),
    ] {
        let r = b
            .request("POST", "/auth/reauthenticate", Some(body), Some(&csrf))
            .await;
        assert_eq!(r.status, StatusCode::UNAUTHORIZED, "{}", r.text);
        bodies.push(r.generic());
    }
    assert_eq!(
        bodies[0], bodies[1],
        "one generic answer for either mistake"
    );
    let failed = sqlx::query_scalar!("SELECT failed_attempts FROM owner")
        .fetch_one(&admin)
        .await
        .unwrap();
    assert_eq!(failed, 2);
    assert_eq!(events(&admin, "reauth_failed").await, 2);
    // The session is unchanged and still not recent.
    let s = b.request("GET", "/auth/session", None, None).await.json();
    assert!(s.get("reauthenticatedAt").is_none());
    // The CSRF check runs first: a forged token is 403 and records no attempt.
    let body = json!({ "password": PASSWORD, "code": code(0) });
    let r = b
        .request("POST", "/auth/reauthenticate", Some(body), Some("forged"))
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    assert_eq!(events(&admin, "reauth_failed").await, 2);
}

#[sqlx::test(migrations = false)]
async fn a_password_change_ends_other_sessions_and_refuses_the_old_password(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    provision(&pool, true).await;
    let (mut other, _) = signed_in(&admin, &pool, "198.51.100.7:4000").await;
    let (mut b, csrf) = signed_in(&admin, &pool, "203.0.113.9:4000").await;
    let csrf = reauthenticated(&mut b, &admin, &csrf).await;
    let changed_before = sqlx::query_scalar!("SELECT password_changed_at FROM owner")
        .fetch_one(&admin)
        .await
        .unwrap();
    let before = b.jar["nnk_session"].clone();

    let r = b
        .request(
            "PUT",
            "/owner/account/password",
            Some(json!({ "newPassword": NEW_PASSWORD })),
            Some(&csrf),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    assert_eq!(r.json(), json!({ "revokedSessions": 1 }));
    assert_ne!(b.jar["nnk_session"], before, "kept, with a new identifier");
    assert_eq!(
        b.request("GET", "/auth/session", None, None).await.status,
        StatusCode::OK
    );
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
    assert_eq!(reason, "password_changed");
    let changed_after = sqlx::query_scalar!("SELECT password_changed_at FROM owner")
        .fetch_one(&admin)
        .await
        .unwrap();
    assert!(
        changed_after > changed_before,
        "DM owner.password_changed_at"
    );
    assert_eq!(events(&admin, "password_changed").await, 1);

    let mut fresh = Browser::new(pool.clone(), "192.0.2.4:4000");
    assert_eq!(
        fresh.sign_in(USERNAME, PASSWORD).await.status,
        StatusCode::UNAUTHORIZED
    );
    sqlx::query!("UPDATE owner SET failed_attempts = 0, next_attempt_at = NULL")
        .execute(&admin)
        .await
        .unwrap();
    assert_eq!(
        fresh.sign_in(USERNAME, NEW_PASSWORD).await.status,
        StatusCode::OK
    );
}

#[sqlx::test(migrations = false)]
async fn a_policy_violation_is_422_and_changes_nothing(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    provision(&pool, true).await;
    let (mut other, _) = signed_in(&admin, &pool, "198.51.100.7:4000").await;
    let (mut b, csrf) = signed_in(&admin, &pool, "203.0.113.9:4000").await;
    let csrf = reauthenticated(&mut b, &admin, &csrf).await;
    let hash_before = sqlx::query_scalar!("SELECT password_hash FROM owner")
        .fetch_one(&admin)
        .await
        .unwrap();
    for (candidate, violation) in [
        ("tiny-pw1", "too_short"),
        ("password1234", "common"),
        (&*"x".repeat(129), "too_long"),
    ] {
        let r = b
            .request(
                "PUT",
                "/owner/account/password",
                Some(json!({ "newPassword": candidate })),
                Some(&csrf),
            )
            .await;
        assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{candidate}");
        assert_eq!(r.headers["content-type"], "application/problem+json");
        let p = r.json();
        assert_eq!(p["type"], "about:blank#password-policy");
        assert!(
            p["violations"]
                .as_array()
                .unwrap()
                .contains(&json!(violation)),
            "{p}"
        );
        assert!(!r.text.contains(candidate), "the candidate is never echoed");
    }
    let hash_after = sqlx::query_scalar!("SELECT password_hash FROM owner")
        .fetch_one(&admin)
        .await
        .unwrap();
    assert_eq!(hash_before, hash_after);
    assert_eq!(
        other
            .request("GET", "/auth/session", None, None)
            .await
            .status,
        StatusCode::OK
    );
    assert_eq!(events(&admin, "password_changed").await, 0);
}

#[sqlx::test(migrations = false)]
async fn regenerating_recovery_codes_replaces_the_batch_and_keeps_other_sessions(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    provision(&pool, true).await;
    let (mut other, _) = signed_in(&admin, &pool, "198.51.100.7:4000").await;
    let (mut b, csrf) = signed_in(&admin, &pool, "203.0.113.9:4000").await;
    let csrf = reauthenticated(&mut b, &admin, &csrf).await;

    let r = b
        .request("POST", "/owner/account/recovery-codes", None, Some(&csrf))
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.text);
    let first: Vec<String> = r.json()["recoveryCodes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c.as_str().unwrap().to_owned())
        .collect();
    assert_eq!(first.len(), 10);
    let first_rows: Vec<uuid::Uuid> = sqlx::query_scalar!("SELECT id FROM recovery_codes")
        .fetch_all(&admin)
        .await
        .unwrap();

    let before = b.jar["nnk_session"].clone();
    let csrf = b.session_csrf().await;
    let r = b
        .request("POST", "/owner/account/recovery-codes", None, Some(&csrf))
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.text);
    assert_ne!(b.jar["nnk_session"], before, "kept, with a new identifier");
    let second = r.json()["recoveryCodes"].as_array().unwrap().clone();
    assert!(
        second
            .iter()
            .all(|c| !first.contains(&c.as_str().unwrap().to_owned()))
    );
    let left = sqlx::query_scalar!(
        r#"SELECT count(*) AS "n!" FROM recovery_codes WHERE id = ANY($1)"#,
        &first_rows
    )
    .fetch_one(&admin)
    .await
    .unwrap();
    assert_eq!(left, 0, "every earlier code is gone");
    assert_eq!(
        other
            .request("GET", "/auth/session", None, None)
            .await
            .status,
        StatusCode::OK,
        "other sessions are kept"
    );
    assert_eq!(events(&admin, "recovery_codes_regenerated").await, 2);

    let account = b.request("GET", "/owner/account", None, None).await.json();
    assert_eq!(
        account["recoveryCodes"],
        json!({ "remaining": 10, "total": 10 })
    );
    assert_eq!(account["username"], USERNAME);
    assert!(account["totp"]["verifiedAt"].is_string());
    let mut keys: Vec<&str> = account
        .as_object()
        .unwrap()
        .keys()
        .map(|k| k.as_str())
        .collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        [
            "createdAt",
            "passwordChangedAt",
            "recoveryCodes",
            "totp",
            "username"
        ]
    );
}

#[sqlx::test(migrations = false)]
async fn replacing_the_authenticator_keeps_the_old_one_until_the_new_one_is_verified(
    admin: PgPool,
) {
    let pool = runtime_pool(&admin).await;
    provision(&pool, true).await;
    let (mut b, csrf) = signed_in(&admin, &pool, "203.0.113.9:4000").await;
    let csrf = reauthenticated(&mut b, &admin, &csrf).await;
    let r = b
        .request("POST", "/auth/totp/enrollment", None, Some(&csrf))
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.text);
    let new_secret = decode_key(r.json()["setupKey"].as_str().unwrap());

    // Until the new one is verified, the old authenticator still signs in.
    let (mut other, _) = signed_in(&admin, &pool, "198.51.100.7:4000").await;
    assert_eq!(
        other
            .request("GET", "/auth/session", None, None)
            .await
            .status,
        StatusCode::OK
    );

    let new_code = totp::code_at(&new_secret, now()).unwrap();
    let r = b
        .request(
            "POST",
            "/auth/totp/enrollment/verify",
            Some(json!({ "code": new_code })),
            Some(&csrf),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    assert_eq!(r.json()["recoveryCodes"].as_array().unwrap().len(), 10);
    assert_eq!(
        other
            .request("GET", "/auth/session", None, None)
            .await
            .status,
        StatusCode::UNAUTHORIZED,
        "other sessions end"
    );
    assert_eq!(events(&admin, "authenticator_replaced").await, 1);

    // The old secret no longer verifies.
    forget_steps(&admin).await;
    let mut fresh = Browser::new(pool.clone(), "192.0.2.4:4000");
    let r = fresh.sign_in(USERNAME, PASSWORD).await;
    let challenge = r.json()["csrfToken"].as_str().unwrap().to_owned();
    assert_eq!(
        fresh.second_factor(&code(0), &challenge).await.status,
        StatusCode::UNAUTHORIZED
    );
}
