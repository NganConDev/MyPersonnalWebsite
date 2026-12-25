//! Credentials and sessions changing at the same moment (research R21): what a password upgrade,
//! a password change, a token rotation and a revocation do to each other. Requests are ordered
//! with locks, not timing.
mod common;

use api::features::identity::password::{self, Verification};
use api::features::identity::sessions::{self, Level};
use axum::http::StatusCode;
use common::identity::*;
use common::*;
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

const NEW_PASSWORD: &str = "harbor-quartz-meadow-77";

async fn stored_hash(admin: &PgPool) -> String {
    sqlx::query_scalar!("SELECT password_hash FROM owner")
        .fetch_one(admin)
        .await
        .unwrap()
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

async fn change_password(b: &mut Browser, csrf: &str) -> Reply {
    let body = json!({ "newPassword": NEW_PASSWORD });
    b.request("PUT", "/owner/account/password", Some(body), Some(csrf))
        .await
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
    assert_eq!(
        password::verify(PASSWORD, &stored_hash(&admin).await),
        Verification::Match {
            needs_rehash: false
        }
    );
}
