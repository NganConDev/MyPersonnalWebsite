//! Enrollment belongs to the sign-in that started it (FR-002, FR-024, FR-026, FR-027; research
//! R20): who may enroll once an authenticator is verified, who can use a pending secret, what a
//! completed enrollment ends, and what it promotes under concurrency.
mod common;

use std::time::Duration;

use api::features::identity::sessions::{self, Level};
use api::features::identity::{challenge, password, recovery, totp};
use axum::http::StatusCode;
use common::identity::*;
use common::*;
use serde_json::json;
use sqlx::PgPool;

const ENROLLMENT: &str = "/auth/totp/enrollment";
const VERIFY: &str = "/auth/totp/enrollment/verify";

fn code_for(secret: &[u8]) -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    totp::code_at(secret, now).unwrap()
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

/// A password-only enrollment session and its CSRF token.
async fn password_only(pool: &PgPool, peer: &str) -> (Browser, String) {
    let mut b = Browser::new(pool.clone(), peer);
    let r = b.sign_in(USERNAME, PASSWORD).await;
    assert_eq!(r.json()["next"], "enroll", "{}", r.text);
    let csrf = b.session_csrf().await;
    (b, csrf)
}

async fn start(b: &mut Browser, csrf: &str) -> Vec<u8> {
    let r = b.request("POST", ENROLLMENT, None, Some(csrf)).await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.text);
    decode_key(r.json()["setupKey"].as_str().unwrap())
}

async fn verify(b: &mut Browser, csrf: &str, secret: &[u8]) -> Reply {
    let body = json!({ "code": code_for(secret) });
    b.request("POST", VERIFY, Some(body), Some(csrf)).await
}

/// The key the enrollment page would show again after a reload, or the refusal.
async fn shown(b: &mut Browser) -> Result<Vec<u8>, StatusCode> {
    let r = b.request("GET", ENROLLMENT, None, None).await;
    if r.status == StatusCode::OK {
        Ok(decode_key(r.json()["setupKey"].as_str().unwrap()))
    } else {
        Err(r.status)
    }
}

async fn session_status(b: &mut Browser) -> StatusCode {
    b.request("GET", "/auth/session", None, None).await.status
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

/// The secret of the verified authenticator, opened with the test key.
async fn verified_secret(admin: &PgPool) -> Option<Vec<u8>> {
    let row = sqlx::query!(
        "SELECT owner_id, secret_ciphertext, nonce, key_id FROM owner_totp WHERE state = 'verified'"
    )
    .fetch_optional(admin)
    .await
    .unwrap()?;
    let key = identity().totp_key;
    Some(
        totp::open(
            &key,
            row.owner_id,
            &row.secret_ciphertext,
            &row.nonce,
            &row.key_id,
        )
        .unwrap(),
    )
}

/// Waits until `n` statements of this database wait for a lock, or `done` says to stop.
async fn until_blocked(admin: &PgPool, n: i64, done: impl Fn() -> bool) {
    for _ in 0..500 {
        let waiting = sqlx::query_scalar!(
            r#"SELECT count(*) AS "n!" FROM pg_stat_activity
               WHERE datname = current_database() AND wait_event_type = 'Lock'"#
        )
        .fetch_one(admin)
        .await
        .unwrap();
        if waiting >= n || done() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("never reached {n} waiting statements");
}

/// Test-only: lets the code of the current step be accepted again (R5 refuses replays).
async fn forget_steps(admin: &PgPool) {
    sqlx::query!("UPDATE owner_totp SET last_used_step = NULL")
        .execute(admin)
        .await
        .unwrap();
}

async fn reauthenticated(b: &mut Browser, admin: &PgPool, csrf: &str) -> String {
    forget_steps(admin).await;
    let body = json!({ "password": PASSWORD, "code": code(0) });
    let r = b
        .request("POST", "/auth/reauthenticate", Some(body), Some(csrf))
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    r.json()["csrfToken"].as_str().unwrap().to_owned()
}

#[sqlx::test(migrations = false)]
async fn an_enrollment_session_of_unknown_origin_is_refused_once_verified(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    let owner = provision(&pool, true).await;
    // As a session from before the origin was recorded, or one from a password alone.
    let s = sessions::create(&pool, owner, Level::Enrollment, "192.0.2.1", "Test")
        .await
        .unwrap();
    let mut b = Browser::new(pool.clone(), "203.0.113.9:4000");
    b.jar
        .insert("nnk_session".into(), s.token.expose().to_owned());
    let csrf = sessions::csrf_token(s.token.expose());

    let body = json!({ "code": "000000" });
    for (method, path, body) in [
        ("GET", ENROLLMENT, None),
        ("POST", ENROLLMENT, None),
        ("POST", VERIFY, Some(body)),
    ] {
        let r = b.request(method, path, body, Some(&csrf)).await;
        assert_eq!(r.status, StatusCode::UNAUTHORIZED, "{method} {path}");
        assert_eq!(
            r.json()["type"],
            "about:blank#unauthenticated",
            "{method} {path}"
        );
    }
    let pending =
        sqlx::query_scalar!(r#"SELECT count(*) AS "n!" FROM owner_totp WHERE state = 'pending'"#)
            .fetch_one(&admin)
            .await
            .unwrap();
    assert_eq!(pending, 0);
    assert_eq!(verified_secret(&admin).await.as_deref(), Some(&SECRET[..]));
}

#[sqlx::test(migrations = false)]
async fn first_enrollment_ends_other_sessions_and_challenges(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    provision(&pool, false).await;
    let (mut other, other_csrf) = password_only(&pool, "198.51.100.7:4000").await;
    let (mut b, csrf) = password_only(&pool, "203.0.113.9:4000").await;
    challenge::create(&pool, "198.51.100.8", "Other")
        .await
        .unwrap();

    let secret = start(&mut b, &csrf).await;
    let r = verify(&mut b, &csrf, &secret).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    assert_eq!(session_status(&mut b).await, StatusCode::OK);

    let r = other
        .request("POST", ENROLLMENT, None, Some(&other_csrf))
        .await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED, "{}", r.text);
    assert_eq!(session_status(&mut other).await, StatusCode::UNAUTHORIZED);
    assert_eq!(verified_secret(&admin).await, Some(secret));
    let open = sqlx::query_scalar!(
        r#"SELECT count(*) AS "n!" FROM auth_challenges WHERE consumed_at IS NULL"#
    )
    .fetch_one(&admin)
    .await
    .unwrap();
    assert_eq!(open, 0, "challenges are cancelled");

    // Nothing was replaced, and neither the event nor the reason says so.
    let reason = sqlx::query_scalar!(
        r#"SELECT revoked_reason::text AS "r!" FROM sessions WHERE source = '198.51.100.7'"#
    )
    .fetch_one(&admin)
    .await
    .unwrap();
    assert_eq!(reason, "authenticator_enrolled");
    assert_eq!(events(&admin, "enrollment_completed").await, 1);
    assert_eq!(events(&admin, "authenticator_replaced").await, 0);
}

#[sqlx::test(migrations = false)]
async fn a_pending_secret_belongs_to_the_sign_in_that_started_it(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    provision(&pool, false).await;
    let (mut other, other_csrf) = password_only(&pool, "198.51.100.7:4000").await;
    let (mut b, csrf) = password_only(&pool, "203.0.113.9:4000").await;
    let secret = start(&mut b, &csrf).await;

    assert_eq!(shown(&mut other).await, Err(StatusCode::NOT_FOUND));
    let r = verify(&mut other, &other_csrf, &secret).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED, "{}", r.text);
    assert_eq!(verified_secret(&admin).await, None);

    // The session that started it is not disturbed: it reloads the page and finishes.
    assert_eq!(shown(&mut b).await, Ok(secret.clone()));
    let r = verify(&mut b, &csrf, &secret).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
}

#[sqlx::test(migrations = false)]
async fn a_start_from_another_sign_in_replaces_the_pending_secret_visibly(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    provision(&pool, false).await;
    let (mut b, csrf) = password_only(&pool, "203.0.113.9:4000").await;
    let (mut other, other_csrf) = password_only(&pool, "198.51.100.7:4000").await;
    let first = start(&mut b, &csrf).await;
    let theirs = start(&mut other, &other_csrf).await;

    // The first page never shows the other sign-in's key: it says that none is pending.
    assert_eq!(shown(&mut b).await, Err(StatusCode::NOT_FOUND));
    for secret in [&first, &theirs] {
        let r = verify(&mut b, &csrf, secret).await;
        assert_eq!(r.status, StatusCode::UNAUTHORIZED, "{}", r.text);
    }
    assert_eq!(verified_secret(&admin).await, None);
    assert_eq!(events(&admin, "enrollment_started").await, 2);

    // It starts again and finishes; the other sign-in ends.
    let again = start(&mut b, &csrf).await;
    let r = verify(&mut b, &csrf, &again).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    assert_eq!(verified_secret(&admin).await, Some(again));
    assert_eq!(session_status(&mut other).await, StatusCode::UNAUTHORIZED);
}

// FR-026: only the secret whose code was checked is promoted, even if enrollment restarts
// between the check and the transaction.
#[sqlx::test(migrations = false)]
async fn a_restart_during_verify_never_activates_the_unchecked_secret(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    let owner = provision(&pool, false).await;
    let (mut b, csrf) = password_only(&pool, "203.0.113.9:4000").await;
    let checked = start(&mut b, &csrf).await;

    // Hold the pending row, so verify checks the code and then waits to promote it.
    let mut restart = admin.begin().await.unwrap();
    sqlx::query!("SELECT 1 AS one FROM owner_totp WHERE state = 'pending' FOR UPDATE")
        .fetch_one(&mut *restart)
        .await
        .unwrap();
    let mut tab = b.clone();
    let task = tokio::spawn({
        let (csrf, secret) = (csrf.clone(), checked.clone());
        async move { verify(&mut tab, &csrf, &secret).await }
    });
    until_blocked(&admin, 1, || false).await;
    // What a restart from the same session stores.
    let unchecked = totp::new_secret().unwrap();
    let sealed = totp::seal(&identity().totp_key, owner, &unchecked).unwrap();
    sqlx::query!(
        r#"UPDATE owner_totp SET secret_ciphertext = $1, nonce = $2, last_used_step = NULL,
                  created_at = now() WHERE state = 'pending'"#,
        sealed.ciphertext,
        &sealed.nonce[..],
    )
    .execute(&mut *restart)
    .await
    .unwrap();
    restart.commit().await.unwrap();

    let r = task.await.unwrap();
    assert_eq!(verified_secret(&admin).await, None, "never checked");
    assert_eq!(r.status, StatusCode::UNAUTHORIZED, "{}", r.text);
    // The refusal changed nothing: the restarted enrollment completes.
    assert_eq!(shown(&mut b).await, Ok(unchecked.to_vec()));
    let r = verify(&mut b, &csrf, &unchecked).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    assert_eq!(verified_secret(&admin).await, Some(unchecked.to_vec()));
}

// A password sign-in that commits just before the enrollment does is ended by it.
#[sqlx::test(migrations = false)]
async fn a_sign_in_committing_before_the_enrollment_is_ended_by_it(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    provision(&pool, false).await;
    let (mut b, csrf) = password_only(&pool, "203.0.113.9:4000").await;
    let secret = start(&mut b, &csrf).await;

    // Events cannot be written for now: the sign-in stops with its session made, uncommitted.
    let mut hold = admin.begin().await.unwrap();
    sqlx::raw_sql("LOCK TABLE security_events IN SHARE MODE")
        .execute(&mut *hold)
        .await
        .unwrap();
    let mut late = Browser::new(pool.clone(), "198.51.100.7:4000");
    let sign_in = tokio::spawn(async move {
        let r = late.sign_in(USERNAME, PASSWORD).await;
        (late, r)
    });
    until_blocked(&admin, 1, || false).await;
    let verifying = tokio::spawn(async move { verify(&mut b, &csrf, &secret).await });
    until_blocked(&admin, 2, || false).await;
    hold.rollback().await.unwrap();

    let r = verifying.await.unwrap();
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    let (mut late, r) = sign_in.await.unwrap();
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    assert_eq!(session_status(&mut late).await, StatusCode::UNAUTHORIZED);
}

// A password sign-in that began before the enrollment committed gets the code step after it.
#[sqlx::test(migrations = false)]
async fn a_sign_in_overtaken_by_the_enrollment_gets_a_challenge(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    provision(&pool, false).await;
    let (mut b, csrf) = password_only(&pool, "203.0.113.9:4000").await;
    let secret = start(&mut b, &csrf).await;

    let mut hold = admin.begin().await.unwrap();
    sqlx::query!("SELECT 1 AS one FROM owner_totp WHERE state = 'pending' FOR UPDATE")
        .fetch_one(&mut *hold)
        .await
        .unwrap();
    let verifying = tokio::spawn(async move { verify(&mut b, &csrf, &secret).await });
    until_blocked(&admin, 1, || false).await;
    let mut late = Browser::new(pool.clone(), "198.51.100.7:4000");
    let sign_in = tokio::spawn(async move {
        let r = late.sign_in(USERNAME, PASSWORD).await;
        (late, r)
    });
    until_blocked(&admin, 2, || sign_in.is_finished()).await;
    hold.rollback().await.unwrap();

    let r = verifying.await.unwrap();
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    let (mut late, r) = sign_in.await.unwrap();
    assert_eq!(r.json()["next"], "second_factor", "{}", r.text);
    assert_eq!(session_status(&mut late).await, StatusCode::UNAUTHORIZED);
}

#[sqlx::test(migrations = false)]
async fn a_recovery_code_sign_in_still_replaces_the_authenticator(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    let owner = provision(&pool, true).await;
    let one = recovery::generate_batch().unwrap().remove(0);
    let hashed = [(one.lookup.clone(), password::hash(one.secret()).unwrap())];
    let mut conn = admin.acquire().await.unwrap();
    recovery::replace_batch(&mut conn, owner, &hashed)
        .await
        .unwrap();

    let mut b = Browser::new(pool.clone(), "203.0.113.9:4000");
    let r = b.sign_in(USERNAME, PASSWORD).await;
    let challenge = r.json()["csrfToken"].as_str().unwrap().to_owned();
    let body = json!({ "recoveryCode": one.display() });
    let r = b
        .request("POST", "/auth/second-factor", Some(body), Some(&challenge))
        .await;
    assert_eq!(r.json(), json!({ "next": "enroll" }), "{}", r.text);
    let csrf = b.session_csrf().await;
    let secret = start(&mut b, &csrf).await;
    assert_eq!(shown(&mut b).await, Ok(secret.clone()));
    let r = verify(&mut b, &csrf, &secret).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    assert_eq!(verified_secret(&admin).await, Some(secret));
    assert_eq!(events(&admin, "authenticator_replaced").await, 1);
    assert_eq!(events(&admin, "enrollment_completed").await, 0);

    // The rotated session still says how and in which sign-in it began.
    let kept = sqlx::query_scalar!(
        r#"SELECT s.recovery_sign_in AND s.sign_in_id = o.sign_in_id AS "kept!"
           FROM sessions s JOIN sessions o ON o.id = s.rotated_from WHERE s.revoked_at IS NULL"#
    )
    .fetch_one(&admin)
    .await
    .unwrap();
    assert!(kept);
}

// The replacement window is 5 minutes and the pending secret lives 10, so the owner may confirm
// again in between. That rotates the token and must not lose the pending secret.
#[sqlx::test(migrations = false)]
async fn a_full_session_needs_recent_reauthentication_and_keeps_its_secret_when_rotated(
    admin: PgPool,
) {
    let pool = runtime_pool(&admin).await;
    provision(&pool, true).await;
    let mut b = Browser::new(pool.clone(), "203.0.113.9:4000");
    let csrf = b.sign_in_fully().await;
    let r = b.request("POST", ENROLLMENT, None, Some(&csrf)).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    assert_eq!(r.json()["type"], "about:blank#reauthentication-required");

    let csrf = reauthenticated(&mut b, &admin, &csrf).await;
    let secret = start(&mut b, &csrf).await;
    sqlx::query!("UPDATE sessions SET reauthenticated_at = now() - interval '6 minutes'")
        .execute(&admin)
        .await
        .unwrap();
    assert_eq!(shown(&mut b).await, Err(StatusCode::FORBIDDEN));
    let r = verify(&mut b, &csrf, &secret).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.text);
    assert_eq!(r.json()["type"], "about:blank#reauthentication-required");

    let mut csrf = csrf;
    for _ in 0..2 {
        csrf = reauthenticated(&mut b, &admin, &csrf).await;
        assert_eq!(shown(&mut b).await, Ok(secret.clone()));
    }
    let r = verify(&mut b, &csrf, &secret).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    assert_eq!(verified_secret(&admin).await, Some(secret));
    assert_eq!(events(&admin, "authenticator_replaced").await, 1);
}
