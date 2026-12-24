//! Feature 004 US2, T056 [V:B] (FR-002, FR-012, FR-020, R5, R8), and the rotation cases of T042.
mod common;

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

/// The base32 setup key back to bytes (RFC 4648, no padding).
fn decode_key(grouped: &str) -> Vec<u8> {
    const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
    let mut bits = 0u32;
    let mut n = 0;
    let mut out = Vec::new();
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

/// An owner with no authenticator, signed in to an enrollment session.
async fn enrolling(admin: &PgPool) -> (PgPool, Browser, String) {
    let pool = runtime_pool(admin).await;
    provision(&pool, false).await;
    let mut b = Browser::new(pool.clone(), "203.0.113.9:4000");
    let r = b.sign_in(USERNAME, PASSWORD).await;
    assert_eq!(r.json()["next"], "enroll");
    let csrf = b.session_csrf().await;
    (pool, b, csrf)
}

#[sqlx::test(migrations = false)]
async fn enrollment_issues_a_key_verifies_it_rotates_to_full_and_gives_ten_codes(admin: PgPool) {
    let (_pool, mut b, csrf) = enrolling(&admin).await;
    let r = b
        .request("POST", "/auth/totp/enrollment", None, Some(&csrf))
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.text);
    assert_eq!(r.headers["cache-control"], "no-store");
    let e = r.json();
    let key = e["setupKey"].as_str().unwrap().to_owned();
    let view = b.request("GET", "/auth/totp/enrollment", None, None).await;
    assert_eq!(view.status, StatusCode::OK);
    assert_eq!(
        view.json()["setupKey"],
        e["setupKey"],
        "the page can show it again after a redirect"
    );
    assert_eq!(view.headers["cache-control"], "no-store");
    assert!(
        e["otpauthUri"]
            .as_str()
            .unwrap()
            .starts_with("otpauth://totp/")
    );
    let size = e["qr"]["size"].as_u64().unwrap();
    assert_eq!(
        e["qr"]["modules"].as_str().unwrap().len() as u64,
        size * size
    );
    let stored = sqlx::query!(r#"SELECT secret_ciphertext, state::text AS "s!" FROM owner_totp"#)
        .fetch_one(&admin)
        .await
        .unwrap();
    assert_eq!(stored.s, "pending");
    let secret = decode_key(&key);
    assert!(
        !stored
            .secret_ciphertext
            .windows(secret.len())
            .any(|w| w == secret.as_slice()),
        "sealed at rest"
    );

    let old_token = b.jar["nnk_session"].clone();
    let wrong = b
        .request(
            "POST",
            "/auth/totp/enrollment/verify",
            Some(json!({ "code": wrong_code() })),
            Some(&csrf),
        )
        .await;
    assert_eq!(wrong.status, StatusCode::UNAUTHORIZED);

    let code = totp::code_at(&secret, now()).unwrap();
    let r = b
        .request(
            "POST",
            "/auth/totp/enrollment/verify",
            Some(json!({ "code": code })),
            Some(&csrf),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    assert_eq!(r.headers["cache-control"], "no-store");
    let codes = r.json()["recoveryCodes"].as_array().unwrap().clone();
    assert_eq!(codes.len(), 10);
    for c in &codes {
        assert!(
            api::features::identity::recovery::parse(c.as_str().unwrap()).is_some(),
            "{c}"
        );
    }
    assert_ne!(b.jar["nnk_session"], old_token, "the token rotated");
    let s = b.request("GET", "/auth/session", None, None).await;
    assert_eq!(s.json()["level"], "full");

    let rows = sqlx::query!(
        r#"SELECT count(*) AS "n!", count(DISTINCT batch_id) AS "b!" FROM recovery_codes"#
    )
    .fetch_one(&admin)
    .await
    .unwrap();
    assert_eq!((rows.n, rows.b), (10, 1));
    let plain = codes[0].as_str().unwrap().replace('-', "");
    let leaked = sqlx::query_scalar!(
        r#"SELECT count(*) AS "n!" FROM recovery_codes WHERE secret_hash LIKE '%' || $1 || '%'"#,
        &plain[4..]
    )
    .fetch_one(&admin)
    .await
    .unwrap();
    assert_eq!(leaked, 0, "only hashes are stored");
    let state = sqlx::query_scalar!(r#"SELECT state::text AS "s!" FROM owner_totp"#)
        .fetch_one(&admin)
        .await
        .unwrap();
    assert_eq!(state, "verified");
    let rotated = sqlx::query!(r#"SELECT count(*) FILTER (WHERE revoked_reason = 'rotated') AS "r!", count(*) FILTER (WHERE revoked_at IS NULL) AS "live!" FROM sessions"#)
        .fetch_one(&admin).await.unwrap();
    assert_eq!((rotated.r, rotated.live), (1, 1));

    // The old enrollment token is dead.
    b.jar.insert("nnk_session".into(), old_token);
    assert_eq!(
        b.request("GET", "/auth/session", None, None).await.status,
        StatusCode::UNAUTHORIZED
    );
}

#[sqlx::test(migrations = false)]
async fn a_pending_secret_expires_after_10_minutes(admin: PgPool) {
    let (_pool, mut b, csrf) = enrolling(&admin).await;
    let r = b
        .request("POST", "/auth/totp/enrollment", None, Some(&csrf))
        .await;
    let secret = decode_key(r.json()["setupKey"].as_str().unwrap());
    sqlx::query!("UPDATE owner_totp SET created_at = now() - interval '11 minutes'")
        .execute(&admin)
        .await
        .unwrap();
    assert_eq!(
        b.request("GET", "/auth/totp/enrollment", None, None)
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    let code = totp::code_at(&secret, now()).unwrap();
    let r = b
        .request(
            "POST",
            "/auth/totp/enrollment/verify",
            Some(json!({ "code": code })),
            Some(&csrf),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    // Restarting issues a new key.
    let r = b
        .request("POST", "/auth/totp/enrollment", None, Some(&csrf))
        .await;
    assert_eq!(r.status, StatusCode::CREATED);
    assert_ne!(decode_key(r.json()["setupKey"].as_str().unwrap()), secret);
}

#[sqlx::test(migrations = false)]
async fn an_enrollment_session_expires_after_10_minutes(admin: PgPool) {
    let (_pool, mut b, csrf) = enrolling(&admin).await;
    sqlx::query!("UPDATE sessions SET created_at = now() - interval '11 minutes', last_seen_at = now() - interval '11 minutes', idle_expires_at = now() - interval '1 minute', absolute_expires_at = now() - interval '1 minute'")
        .execute(&admin).await.unwrap();
    let r = b
        .request("POST", "/auth/totp/enrollment", None, Some(&csrf))
        .await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
}

// T042: rotation keeps the original sign-in time, and two concurrent rotations cannot both win.
#[sqlx::test(migrations = false)]
async fn rotation_keeps_created_at_and_concurrent_rotations_cannot_fork(admin: PgPool) {
    let (_pool, mut b, csrf) = enrolling(&admin).await;
    let created = sqlx::query_scalar!("SELECT created_at FROM sessions")
        .fetch_one(&admin)
        .await
        .unwrap();
    let r = b
        .request("POST", "/auth/totp/enrollment", None, Some(&csrf))
        .await;
    let secret = decode_key(r.json()["setupKey"].as_str().unwrap());
    let code = totp::code_at(&secret, now()).unwrap();
    let mut c = b.clone();
    let body = json!({ "code": code });
    let (x, y) = tokio::join!(
        b.request(
            "POST",
            "/auth/totp/enrollment/verify",
            Some(body.clone()),
            Some(&csrf)
        ),
        c.request(
            "POST",
            "/auth/totp/enrollment/verify",
            Some(body),
            Some(&csrf)
        ),
    );
    let ok = [x.status, y.status]
        .iter()
        .filter(|s| **s == StatusCode::OK)
        .count();
    assert_eq!(ok, 1, "{} / {}", x.text, y.text);
    let live = sqlx::query!(r#"SELECT created_at, absolute_expires_at - created_at = interval '12 hours' AS "twelve!" FROM sessions WHERE revoked_at IS NULL"#)
        .fetch_all(&admin).await.unwrap();
    assert_eq!(live.len(), 1, "one live session, never two");
    assert_eq!(live[0].created_at, created, "created_at is kept");
    assert!(
        live[0].twelve,
        "absolute expiry runs from the original sign-in"
    );
}

#[sqlx::test(migrations = false)]
async fn a_verified_owner_needs_a_recent_full_session_to_enroll_again(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    provision(&pool, true).await;
    let mut b = Browser::new(pool.clone(), "203.0.113.9:4000");
    let csrf = b.sign_in_fully().await;
    let r = b
        .request("POST", "/auth/totp/enrollment", None, Some(&csrf))
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    assert_eq!(r.json()["type"], "about:blank#reauthentication-required");
}
