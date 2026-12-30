//! Credentials and sessions changing at the same moment (research R21): what a password upgrade,
//! a password change, a token rotation and a revocation do to each other. Requests are ordered
//! with locks, not timing.
mod common;

use std::time::Duration;

use api::features::identity::password::{self, Hasher, Verification};
use api::features::identity::sessions::{self, Level};
use api::features::identity::{challenge, recovery};
use axum::http::StatusCode;
use common::identity::*;
use common::*;
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

const NEW_PASSWORD: &str = "harbor-quartz-meadow-77";
/// The key of the identity transaction lock (`identity::lock`).
const IDENTITY_LOCK: i64 = 0x006e_6e6b_0004_0002;

async fn events(admin: &PgPool, kind: &str) -> i64 {
    sqlx::query_scalar!(
        r#"SELECT count(*) AS "n!" FROM security_events WHERE event_type::text = $1"#,
        kind
    )
    .fetch_one(admin)
    .await
    .unwrap()
}

async fn open_challenges(admin: &PgPool) -> i64 {
    sqlx::query_scalar!(r#"SELECT count(*) AS "n!" FROM auth_challenges WHERE consumed_at IS NULL"#)
        .fetch_one(admin)
        .await
        .unwrap()
}

/// Sessions that have not ended.
async fn live(admin: &PgPool) -> Vec<Uuid> {
    sqlx::query_scalar!("SELECT id FROM sessions WHERE revoked_at IS NULL")
        .fetch_all(admin)
        .await
        .unwrap()
}

async fn stored_hash(admin: &PgPool) -> String {
    sqlx::query_scalar!("SELECT password_hash FROM owner")
        .fetch_one(admin)
        .await
        .unwrap()
}

/// Waits until `n` statements of this database wait for a lock.
async fn until_blocked(admin: &PgPool, n: i64) {
    until_blocked_or(admin, n, || false).await;
}

/// Like [`until_blocked`], or until `done`: a bounded wait may end before it is seen.
async fn until_blocked_or(admin: &PgPool, n: i64, done: impl Fn() -> bool) {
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

/// While this is open no event can be written, so a transaction stops just before it commits.
async fn hold_events(admin: &PgPool) -> sqlx::Transaction<'static, sqlx::Postgres> {
    let mut hold = admin.begin().await.unwrap();
    sqlx::raw_sql("LOCK TABLE security_events IN SHARE MODE")
        .execute(&mut *hold)
        .await
        .unwrap();
    hold
}

/// While this is open every identity transaction waits before its first statement, in the order
/// they came.
async fn hold_identity(admin: &PgPool) -> sqlx::Transaction<'static, sqlx::Postgres> {
    let mut hold = admin.begin().await.unwrap();
    sqlx::query!("SELECT pg_advisory_xact_lock($1)", IDENTITY_LOCK)
        .execute(&mut *hold)
        .await
        .unwrap();
    hold
}

/// A full session in another browser that reauthenticated just now, and its CSRF token.
async fn full(pool: &PgPool, admin: &PgPool, owner: Uuid, peer: &str) -> (Browser, String, Uuid) {
    let s = sessions::create(pool, owner, Level::Full, "198.51.100.7", "Test")
        .await
        .unwrap();
    sqlx::query!(
        "UPDATE sessions SET reauthenticated_at = now() WHERE id = $1",
        s.id
    )
    .execute(admin)
    .await
    .unwrap();
    let mut b = Browser::new(pool.clone(), peer);
    b.jar
        .insert("nnk_session".into(), s.token.expose().to_owned());
    (b, sessions::csrf_token(s.token.expose()), s.id)
}

async fn session_status(b: &mut Browser) -> StatusCode {
    b.request("GET", "/auth/session", None, None).await.status
}

async fn reauthenticate(b: &mut Browser, csrf: &str) -> Reply {
    let body = json!({ "password": PASSWORD, "code": code(0) });
    b.request("POST", "/auth/reauthenticate", Some(body), Some(csrf))
        .await
}

async fn change_password(b: &mut Browser, csrf: &str) -> Reply {
    let body = json!({ "newPassword": NEW_PASSWORD });
    b.request("PUT", "/owner/account/password", Some(body), Some(csrf))
        .await
}

async fn revoke_others(b: &mut Browser, csrf: &str) -> Reply {
    b.request("POST", "/owner/sessions/revoke-others", None, Some(csrf))
        .await
}

async fn revoke(b: &mut Browser, csrf: &str, id: Uuid) -> Reply {
    let path = format!("/owner/sessions/{id}");
    b.request("DELETE", &path, None, Some(csrf)).await
}

// --- The password upgrade (R2) and the password change ------------------------------------------

#[sqlx::test(migrations = false)]
async fn a_sign_in_upgrades_an_older_hash_and_keeps_the_password(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    provision(&pool, true).await;
    store_weak_hash(&admin).await;
    let changed = "SELECT password_changed_at FROM owner";
    let before: time::OffsetDateTime = sqlx::query_scalar(changed).fetch_one(&admin).await.unwrap();

    let mut b = Browser::new(pool.clone(), "203.0.113.9:4000");
    b.sign_in_fully().await;
    assert_eq!(
        password::verify(PASSWORD, &stored_hash(&admin).await),
        Verification::Match {
            needs_rehash: false
        }
    );
    let after: time::OffsetDateTime = sqlx::query_scalar(changed).fetch_one(&admin).await.unwrap();
    assert_eq!(after, before, "an upgrade is not a password change");
}

#[sqlx::test(migrations = false)]
async fn an_upgrade_never_replaces_a_password_changed_meanwhile(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    let owner = provision(&pool, true).await;
    let (mut b, csrf, _) = full(&pool, &admin, owner, "203.0.113.9:4000").await;
    store_weak_hash(&admin).await;

    let (hasher, release) = held_hasher().await;
    let mut late = Browser::with_hasher(pool.clone(), "198.51.100.7:4000", hasher);
    let sign_in = tokio::spawn(async move { late.sign_in(USERNAME, PASSWORD).await });
    until_reserved(&admin, None).await;
    let r = change_password(&mut b, &csrf).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    let new = stored_hash(&admin).await;
    drop(release);
    sign_in.await.unwrap();

    assert_eq!(stored_hash(&admin).await, new, "the new password stays");
    let mut b = Browser::new(pool.clone(), "203.0.113.10:4000");
    let r = b.sign_in(USERNAME, NEW_PASSWORD).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
}

#[sqlx::test(migrations = false)]
async fn concurrent_sign_ins_that_both_upgrade_the_hash_both_succeed(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    provision(&pool, true).await;
    store_weak_hash(&admin).await;

    let (hasher, release) = held_hasher().await;
    let mut seen = None;
    let mut tasks = Vec::new();
    for peer in ["203.0.113.9:4000", "198.51.100.7:4000"] {
        let mut b = Browser::with_hasher(pool.clone(), peer, hasher.clone());
        tasks.push(tokio::spawn(
            async move { b.sign_in(USERNAME, PASSWORD).await },
        ));
        seen = until_reserved(&admin, seen).await;
    }
    drop(release);
    for t in tasks {
        let r = t.await.unwrap();
        assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    }
    assert_eq!(open_challenges(&admin).await, 2);
    assert_eq!(
        password::verify(PASSWORD, &stored_hash(&admin).await),
        Verification::Match {
            needs_rehash: false
        }
    );
}

#[sqlx::test(migrations = false)]
async fn a_sign_in_with_a_password_changed_meanwhile_is_refused(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    let owner = provision(&pool, true).await;
    let (mut b, csrf, _) = full(&pool, &admin, owner, "203.0.113.9:4000").await;

    let (hasher, release) = held_hasher().await;
    let mut late = Browser::with_hasher(pool.clone(), "198.51.100.7:4000", hasher);
    let sign_in = tokio::spawn(async move {
        let r = late.sign_in(USERNAME, PASSWORD).await;
        (late, r)
    });
    until_reserved(&admin, None).await;
    let r = change_password(&mut b, &csrf).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    drop(release);

    let (late, r) = sign_in.await.unwrap();
    assert_eq!(r.status, StatusCode::UNAUTHORIZED, "{}", r.text);
    assert!(!late.jar.contains_key("nnk_challenge"));
    assert_eq!(open_challenges(&admin).await, 0);
    // The same answer and record as a sign-in that began after the change.
    let mut after = Browser::new(pool.clone(), "198.51.100.8:4000");
    let wrong = after.sign_in(USERNAME, PASSWORD).await;
    assert_eq!(r.generic(), wrong.generic());
    assert_eq!(events(&admin, "password_failed").await, 2);
}

// The code step had its proof checked when the password change began: the change completes, and
// the challenge from before it opens no session.
#[sqlx::test(migrations = false)]
async fn a_code_step_overlapping_a_password_change_does_not_complete(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    let owner = provision(&pool, true).await;
    let one = recovery::generate_batch().unwrap().remove(0);
    let hashed = [(one.lookup.clone(), password::hash(one.secret()).unwrap())];
    let mut conn = admin.acquire().await.unwrap();
    recovery::replace_batch(&mut conn, owner, &hashed)
        .await
        .unwrap();
    drop(conn);
    let (mut b, csrf, _) = full(&pool, &admin, owner, "203.0.113.9:4000").await;
    let (_, _, third) = full(&pool, &admin, owner, "198.51.100.8:4000").await;
    let mut late = Browser::new(pool.clone(), "198.51.100.7:4000");
    let r = late.sign_in(USERNAME, PASSWORD).await;
    let step = r.json()["csrfToken"].as_str().unwrap().to_owned();
    let seen = until_reserved(&admin, None).await;

    let (hasher, release) = held_hasher().await;
    let mut held = Browser::with_hasher(pool.clone(), "198.51.100.7:4000", hasher);
    held.jar = late.jar.clone();
    let code_step = tokio::spawn(async move {
        let body = json!({ "recoveryCode": one.display() });
        held.request("POST", "/auth/second-factor", Some(body), Some(&step))
            .await
    });
    until_reserved(&admin, seen).await;

    // The change stops at a third session it must end, having written the new password; then the
    // code step goes on until it waits too.
    let mut hold = admin.begin().await.unwrap();
    sqlx::query!(
        "SELECT 1 AS one FROM sessions WHERE id = $1 FOR UPDATE",
        third
    )
    .fetch_one(&mut *hold)
    .await
    .unwrap();
    let change = tokio::spawn(async move {
        let r = change_password(&mut b, &csrf).await;
        (b, r)
    });
    until_blocked(&admin, 1).await;
    drop(release);
    until_blocked(&admin, 2).await;
    hold.rollback().await.unwrap();

    let (mut b, r) = change.await.unwrap();
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    let r = code_step.await.unwrap();
    assert_eq!(r.status, StatusCode::UNAUTHORIZED, "{}", r.text);
    assert_eq!(live(&admin).await.len(), 1);
    assert_eq!(session_status(&mut b).await, StatusCode::OK);
}

// --- Rotation and revocation (R3) ----------------------------------------------------------------

#[sqlx::test(migrations = false)]
async fn signing_out_other_sessions_includes_one_that_is_rotating(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    let owner = provision(&pool, true).await;
    let (mut b, csrf, id) = full(&pool, &admin, owner, "203.0.113.9:4000").await;
    let (mut other, other_csrf, _) = full(&pool, &admin, owner, "198.51.100.7:4000").await;

    let hold = hold_events(&admin).await;
    let rotating = tokio::spawn(async move {
        let r = reauthenticate(&mut other, &other_csrf).await;
        (other, r)
    });
    until_blocked(&admin, 1).await;
    let revoking = tokio::spawn(async move { revoke_others(&mut b, &csrf).await });
    until_blocked(&admin, 2).await;
    hold.rollback().await.unwrap();

    let (mut other, r) = rotating.await.unwrap();
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    let r = revoking.await.unwrap();
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    assert_eq!(live(&admin).await, [id]);
    assert_eq!(r.json()["revokedSessions"], 1);
    assert_eq!(session_status(&mut other).await, StatusCode::UNAUTHORIZED);
}

#[sqlx::test(migrations = false)]
async fn a_password_change_ends_a_session_regenerating_its_recovery_codes(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    let owner = provision(&pool, true).await;
    let (mut b, csrf, _) = full(&pool, &admin, owner, "203.0.113.9:4000").await;
    let (mut other, other_csrf, _) = full(&pool, &admin, owner, "198.51.100.7:4000").await;

    let hold = hold_events(&admin).await;
    let regenerating = tokio::spawn(async move {
        let path = "/owner/account/recovery-codes";
        let r = other.request("POST", path, None, Some(&other_csrf)).await;
        (other, r)
    });
    until_blocked(&admin, 1).await;
    let change = tokio::spawn(async move {
        let r = change_password(&mut b, &csrf).await;
        (b, r)
    });
    until_blocked(&admin, 2).await;
    hold.rollback().await.unwrap();

    let (mut other, r) = regenerating.await.unwrap();
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.text);
    let (mut b, r) = change.await.unwrap();
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    assert_eq!(session_status(&mut other).await, StatusCode::UNAUTHORIZED);
    assert_eq!(session_status(&mut b).await, StatusCode::OK);
    assert_eq!(live(&admin).await.len(), 1);
}

#[sqlx::test(migrations = false)]
async fn revoking_a_session_from_an_older_list_ends_what_it_became(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    let owner = provision(&pool, true).await;
    let (mut b, csrf, id) = full(&pool, &admin, owner, "203.0.113.9:4000").await;
    let (mut other, other_csrf, listed) = full(&pool, &admin, owner, "198.51.100.7:4000").await;
    let (_, _, third) = full(&pool, &admin, owner, "198.51.100.8:4000").await;
    let r = reauthenticate(&mut other, &other_csrf).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    let became = sqlx::query_scalar!("SELECT id FROM sessions WHERE rotated_from = $1", listed)
        .fetch_one(&admin)
        .await
        .unwrap();

    let r = revoke(&mut b, &csrf, listed).await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.text);
    assert!(r.set_cookies().is_empty());
    assert_eq!(session_status(&mut other).await, StatusCode::UNAUTHORIZED);
    // Only that sign-in ended, and the event names the session that did.
    let mut left = live(&admin).await;
    left.sort();
    let mut expected = [id, third];
    expected.sort();
    assert_eq!(left, expected);
    let named = sqlx::query_scalar!(
        "SELECT session_id FROM security_events WHERE event_type = 'session_revoked'"
    )
    .fetch_one(&admin)
    .await
    .unwrap();
    assert_eq!(named, Some(became));
    // Nothing of it is live any more.
    let r = revoke(&mut b, &csrf, listed).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{}", r.text);
}

#[sqlx::test(migrations = false)]
async fn revoking_ones_own_earlier_session_id_clears_the_cookie(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    let owner = provision(&pool, true).await;
    let (mut b, csrf, listed) = full(&pool, &admin, owner, "203.0.113.9:4000").await;
    let r = reauthenticate(&mut b, &csrf).await;
    let csrf = r.json()["csrfToken"].as_str().unwrap().to_owned();

    let r = revoke(&mut b, &csrf, listed).await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.text);
    assert!(!b.jar.contains_key("nnk_session"), "cookie cleared");
    assert_eq!(live(&admin).await.len(), 0);
}

// Two requests of one session: the rotation goes first, and the sign-out still ends it.
#[sqlx::test(migrations = false)]
async fn a_sign_out_overtaken_by_a_rotation_ends_the_new_session(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    let owner = provision(&pool, true).await;
    let (b, csrf, _) = full(&pool, &admin, owner, "203.0.113.9:4000").await;

    let hold = hold_identity(&admin).await;
    let rotating = tokio::spawn({
        let (mut b, csrf) = (b.clone(), csrf.clone());
        async move { reauthenticate(&mut b, &csrf).await }
    });
    until_blocked(&admin, 1).await;
    let out = tokio::spawn({
        let (mut b, csrf) = (b.clone(), csrf.clone());
        async move { b.request("POST", "/auth/sign-out", None, Some(&csrf)).await }
    });
    until_blocked(&admin, 2).await;
    hold.rollback().await.unwrap();

    let r = rotating.await.unwrap();
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    let r = out.await.unwrap();
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.text);
    assert_eq!(live(&admin).await.len(), 0);
    assert_eq!(events(&admin, "signed_out").await, 1);
}

// A session ended while its own request waited has no say any more.
#[sqlx::test(migrations = false)]
async fn a_session_ended_meanwhile_cannot_end_others(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    let owner = provision(&pool, true).await;
    let (mut b, csrf, id) = full(&pool, &admin, owner, "203.0.113.9:4000").await;
    let (other, other_csrf, _) = full(&pool, &admin, owner, "198.51.100.7:4000").await;

    let hold = hold_identity(&admin).await;
    let first = tokio::spawn(async move {
        let r = revoke_others(&mut b, &csrf).await;
        (b, r)
    });
    until_blocked(&admin, 1).await;
    let bulk = tokio::spawn({
        let (mut other, csrf) = (other.clone(), other_csrf.clone());
        async move { revoke_others(&mut other, &csrf).await }
    });
    until_blocked(&admin, 2).await;
    let single = tokio::spawn({
        let (mut other, csrf) = (other.clone(), other_csrf.clone());
        async move { revoke(&mut other, &csrf, id).await }
    });
    until_blocked(&admin, 3).await;
    hold.rollback().await.unwrap();

    let (mut b, r) = first.await.unwrap();
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    for late in [bulk, single] {
        let r = late.await.unwrap();
        assert_eq!(r.status, StatusCode::UNAUTHORIZED, "{}", r.text);
    }
    assert_eq!(session_status(&mut b).await, StatusCode::OK);
}

// A wrong code changes no session, so it must not wait for the transactions that do.
#[sqlx::test(migrations = false)]
async fn a_wrong_code_does_not_wait_for_the_identity_lock(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    provision(&pool, true).await;
    let mut b = Browser::new(pool.clone(), "203.0.113.9:4000");
    let r = b.sign_in(USERNAME, PASSWORD).await;
    let step = r.json()["csrfToken"].as_str().unwrap().to_owned();

    let hold = hold_identity(&admin).await;
    let wait = Duration::from_secs(5);
    let r = tokio::time::timeout(wait, b.second_factor(&wrong_code(), &step))
        .await
        .expect("did not wait");
    assert_eq!(r.status, StatusCode::UNAUTHORIZED, "{}", r.text);
    let mut other = Browser::new(pool.clone(), "198.51.100.7:4000");
    let r = tokio::time::timeout(wait, other.sign_in(USERNAME, "not-the-password"))
        .await
        .expect("did not wait");
    assert_eq!(r.status, StatusCode::UNAUTHORIZED, "{}", r.text);
    hold.rollback().await.unwrap();
}

// Everything at once, with more requests than the pool has connections: no request fails for a
// deadlock or for want of a connection.
#[sqlx::test(migrations = false)]
async fn mixed_operations_never_deadlock(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    let owner = provision(&pool, true).await;
    let hasher = Hasher::new(2, Duration::from_secs(60));
    let mut tasks = Vec::new();
    for n in 0..12 {
        let (pool, admin, hasher) = (pool.clone(), admin.clone(), hasher.clone());
        tasks.push(tokio::spawn(async move {
            let mut statuses = Vec::new();
            for round in 0..4 {
                let peer = format!("192.0.2.{}:4000", 1 + n * 4 + round);
                let (session, csrf, id) = full(&pool, &admin, owner, &peer).await;
                let mut b = Browser::with_hasher(pool.clone(), &peer, hasher.clone());
                b.jar = session.jar;
                let r = match (n + round) % 6 {
                    0 => reauthenticate(&mut b, &csrf).await,
                    1 => {
                        let body = json!({ "newPassword": PASSWORD });
                        b.request("PUT", "/owner/account/password", Some(body), Some(&csrf))
                            .await
                    }
                    2 => {
                        b.request("POST", "/owner/account/recovery-codes", None, Some(&csrf))
                            .await
                    }
                    3 => revoke_others(&mut b, &csrf).await,
                    4 => revoke(&mut b, &csrf, id).await,
                    _ => {
                        b.jar.clear();
                        let r = b.sign_in(USERNAME, PASSWORD).await;
                        match r.json()["csrfToken"].as_str() {
                            Some(step) => b.second_factor(&code(0), step).await,
                            None => r,
                        }
                    }
                };
                statuses.push((r.status, r.text));
            }
            statuses
        }));
    }
    for t in tasks {
        for (status, text) in t.await.unwrap() {
            assert!(!status.is_server_error(), "{status} {text}");
        }
    }
}

// --- Expired challenges (R4) ----------------------------------------------------------------------

#[sqlx::test(migrations = false)]
async fn an_expired_challenge_is_recorded_once_however_often_it_is_used(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    provision(&pool, true).await;
    for (n, cancelled) in [false, true].into_iter().enumerate() {
        let mut b = Browser::new(pool.clone(), &format!("203.0.113.{}:4000", n + 1));
        let r = b.sign_in(USERNAME, PASSWORD).await;
        let step = r.json()["csrfToken"].as_str().unwrap().to_owned();
        if cancelled {
            challenge::cancel_all(&admin).await.unwrap();
        }
        sqlx::query!("UPDATE auth_challenges SET expires_at = now() - interval '1 second'")
            .execute(&admin)
            .await
            .unwrap();
        let mut tries = Vec::new();
        for _ in 0..8 {
            let (mut b, step) = (b.clone(), step.clone());
            tries.push(tokio::spawn(async move {
                b.second_factor("000000", &step).await
            }));
        }
        for t in tries {
            let r = t.await.unwrap();
            assert_eq!(r.status, StatusCode::UNAUTHORIZED, "{}", r.text);
            assert_eq!(r.json()["type"], "about:blank#auth-failed", "{}", r.text);
        }
        // Once for the first; the second was cancelled, so it did not end by expiring.
        assert_eq!(events(&admin, "challenge_expired").await, 1);
    }
}

// --- Bounded lock waits (R21, security review L1) ------------------------------------------------

/// A pool built like the API's (`core::db`): its acquire timeout and session settings, as the
/// runtime role, with `size` connections.
async fn api_pool(admin: &PgPool, size: u32) -> PgPool {
    api::core::db::pool_options()
        .max_connections(size)
        .after_connect(|conn, _| {
            Box::pin(async move {
                sqlx::raw_sql("SET ROLE app_runtime").execute(conn).await?;
                Ok(())
            })
        })
        .connect_with(api::core::db::runtime_options(
            admin.connect_options().as_ref().clone(),
        ))
        .await
        .unwrap()
}

/// A browser of the same session, in an app with the production lock wait (`lock::WAIT`).
fn bounded(pool: &PgPool, peer: &str, of: &Browser) -> Browser {
    let settings = api::features::identity::Settings {
        lock_wait: api::features::identity::lock::WAIT,
        ..identity()
    };
    let mut b = Browser::with_settings(pool.clone(), peer, settings);
    b.jar = of.jar.clone();
    b
}

/// What every request that gave up waiting for a lock answers.
fn assert_busy(r: &Reply) {
    assert_eq!(r.status, StatusCode::SERVICE_UNAVAILABLE, "{}", r.text);
    assert_eq!(r.json()["type"], "about:blank#busy", "{}", r.text);
    assert_eq!(r.json()["code"], "busy", "{}", r.text);
    assert_eq!(r.headers["retry-after"], "2");
}

/// Upper bound for a request that waits for a lock: the wait (1 s) plus generous slack for a
/// loaded host. Without the bound the request would wait as long as the holder.
const BOUNDED: Duration = Duration::from_secs(8);

// Something outside the API (a forgotten psql transaction) holds the identity lock. Every
// connection of the pool is then waiting for it; each gives up, and a request that only needs
// a connection is served meanwhile.
#[sqlx::test(migrations = false)]
async fn a_lock_held_outside_the_api_is_answered_busy_and_the_pool_stays_usable(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    let owner = provision(&pool, true).await;
    let api = api_pool(&admin, 4).await;
    let (b, csrf, _) = full(&api, &admin, owner, "203.0.113.9:4000").await;
    let b = bounded(&api, "203.0.113.9:4000", &b);

    let hold = hold_identity(&admin).await;
    let started = tokio::time::Instant::now();
    let waiting: Vec<_> = (0..4)
        .map(|_| {
            let (mut b, csrf) = (b.clone(), csrf.clone());
            tokio::spawn(async move {
                let r = b.request("POST", "/auth/sign-out", None, Some(&csrf));
                tokio::time::timeout(BOUNDED, r).await
            })
        })
        .collect::<Vec<_>>();
    // On a loaded host a waiter may give up before all four are seen waiting.
    until_blocked_or(&admin, 4, || waiting.iter().all(|w| w.is_finished())).await;

    // Every pooled connection waits for the lock now (or has just given up).
    let mut other = b.clone();
    let r = tokio::time::timeout(BOUNDED, session_status(&mut other))
        .await
        .expect("a request that needs no lock is served");
    assert_eq!(r, StatusCode::OK);
    for w in waiting {
        let r = w.await.unwrap().expect("the lock wait is bounded");
        assert_busy(&r);
    }
    assert!(started.elapsed() < BOUNDED, "{:?}", started.elapsed());
    // Nothing changed, and the lock is still held outside.
    assert_eq!(live(&admin).await.len(), 1);
    assert_eq!(events(&admin, "signed_out").await, 0);
    hold.rollback().await.unwrap();
    let mut b = b;
    let r = b.request("POST", "/auth/sign-out", None, Some(&csrf)).await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.text);
}

// A row lock held outside the API stops a holder of the identity lock part-way. Its wait is
// bounded too, so the identity lock is released and the request queued behind it goes on.
#[sqlx::test(migrations = false)]
async fn a_row_held_outside_the_api_bounds_the_holder_and_frees_the_identity_lock(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    let owner = provision(&pool, true).await;
    let api = api_pool(&admin, 4).await;
    let (_, _, held) = full(&api, &admin, owner, "203.0.113.9:4000").await;
    let (b, b_csrf, _) = full(&api, &admin, owner, "198.51.100.7:4000").await;
    let b = bounded(&api, "198.51.100.7:4000", &b);
    let (c, c_csrf, _) = full(&api, &admin, owner, "192.0.2.4:4000").await;

    let mut hold = admin.begin().await.unwrap();
    sqlx::query!("SELECT id FROM sessions WHERE id = $1 FOR UPDATE", held)
        .fetch_one(&mut *hold)
        .await
        .unwrap();
    let started = tokio::time::Instant::now();
    // Ends every other session, so it waits for the held row while it holds the identity lock.
    let bulk = tokio::spawn({
        let (mut b, csrf) = (b.clone(), b_csrf.clone());
        async move { tokio::time::timeout(BOUNDED, revoke_others(&mut b, &csrf)).await }
    });
    until_blocked_or(&admin, 1, || bulk.is_finished()).await;
    let out = tokio::spawn({
        let (mut c, csrf) = (c.clone(), c_csrf.clone());
        async move {
            let r = c.request("POST", "/auth/sign-out", None, Some(&csrf));
            tokio::time::timeout(BOUNDED, r).await
        }
    });

    let r = bulk.await.unwrap().expect("the row wait is bounded");
    assert_busy(&r);
    let r = out.await.unwrap().expect("the queued request goes on");
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.text);
    assert!(started.elapsed() < BOUNDED, "{:?}", started.elapsed());
    assert_eq!(events(&admin, "other_sessions_revoked").await, 0);
    assert_eq!(
        live(&admin).await.len(),
        2,
        "only the sign-out ended a session"
    );
    hold.rollback().await.unwrap();
}

// A transaction the API leaves open (a bug, a lost connection state) cannot hold its locks for
// long: the server ends a runtime session idle in a transaction.
#[sqlx::test(migrations = false)]
async fn the_api_pool_ends_a_transaction_left_idle(admin: PgPool) {
    roles::migrated(&admin).await;
    let url = std::env::var("DATABASE_URL").expect("DATABASE_URL");
    let api = api::core::db::connect_lazy(&api::config::Secret::new(url)).unwrap();
    let mut conn = api.acquire().await.unwrap();
    sqlx::raw_sql("SET ROLE app_runtime")
        .execute(&mut *conn)
        .await
        .unwrap();
    let timeout: String = sqlx::query_scalar("SHOW idle_in_transaction_session_timeout")
        .fetch_one(&mut *conn)
        .await
        .unwrap();
    assert_eq!(timeout, "30s");
}
