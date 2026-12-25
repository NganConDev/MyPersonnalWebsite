//! What a completed enrollment promotes under concurrency (FR-026).
mod common;

use std::time::Duration;

use api::features::identity::totp;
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
