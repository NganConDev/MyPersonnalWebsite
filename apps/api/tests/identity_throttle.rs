//! Feature 004 US1, T043 and T044 [V:C] (FR-015, SC-007, research R6).
mod common;

use std::time::Duration;

use axum::http::StatusCode;
use common::identity::*;
use common::*;
use sqlx::PgPool;

/// `password::VERIFICATIONS` is process-wide, and the tests in this binary run in parallel. The
/// tests that measure it take this lock for writing; every other test takes it for reading, so no
/// sign-in of another test can land between their two readings.
static HASHING: tokio::sync::RwLock<()> = tokio::sync::RwLock::const_new(());

async fn count_events(admin: &PgPool, kind: &str) -> i64 {
    sqlx::query_scalar!(
        r#"SELECT count(*) AS "n!" FROM security_events WHERE event_type::text = $1"#,
        kind
    )
    .fetch_one(admin)
    .await
    .unwrap()
}

// T043: 50 parallel sign-ins from one source: at most 10 are evaluated.
#[sqlx::test(migrations = false)]
async fn one_source_gets_at_most_ten_evaluations_per_window(admin: PgPool) {
    let _hashing = HASHING.write().await;
    let pool = runtime_pool(&admin).await;
    provision(&pool, true).await;
    let before =
        api::features::identity::password::VERIFICATIONS.load(std::sync::atomic::Ordering::Relaxed);
    let mut tasks = Vec::new();
    for _ in 0..50 {
        let mut b = Browser::new(pool.clone(), "198.51.100.7:5000");
        tasks.push(tokio::spawn(async move {
            b.sign_in("nobody", "wrong-password-123").await
        }));
    }
    let mut limited = 0;
    for t in tasks {
        let r = t.await.unwrap();
        if r.status == StatusCode::TOO_MANY_REQUESTS {
            limited += 1;
            let secs: u64 = r.headers["retry-after"].to_str().unwrap().parse().unwrap();
            assert!((1..=900).contains(&secs), "{secs}");
            assert_eq!(r.json()["type"], "about:blank#rate-limited");
        }
    }
    assert!(limited >= 40, "at least 40 refused, got {limited}");
    let attempts = sqlx::query_scalar!(
        "SELECT attempts FROM auth_throttle WHERE scope_key = 'src:198.51.100.7'"
    )
    .fetch_one(&admin)
    .await
    .unwrap();
    assert_eq!(attempts, 50, "every attempt was reserved first");
    let after =
        api::features::identity::password::VERIFICATIONS.load(std::sync::atomic::Ordering::Relaxed);
    // HASHING keeps every other test of this binary out, so this counts this test alone.
    assert!(
        after - before <= 10,
        "at most 10 evaluated here: {}",
        after - before
    );
    // One source event per window. Refusals by the account gap the failures raised record
    // their own `scope: account` events, once per gap (security review F4).
    let source_events = sqlx::query_scalar!(
        r#"SELECT count(*) AS "n!" FROM security_events
           WHERE event_type = 'rate_limited' AND details->>'scope' = 'source'"#
    )
    .fetch_one(&admin)
    .await
    .unwrap();
    assert_eq!(source_events, 1, "one event per window");

    // Another source is still evaluated once the account gap (which the failures above raised,
    // as documented) has passed; the source block itself does not reach it.
    let gap = sqlx::query_scalar!(r#"SELECT next_attempt_at > now() AS "g!" FROM owner"#)
        .fetch_one(&admin)
        .await
        .unwrap();
    assert!(gap, "the failures raised the account gap");
    sqlx::query!("UPDATE owner SET next_attempt_at = now()")
        .execute(&admin)
        .await
        .unwrap();
    let mut other = Browser::new(pool.clone(), "198.51.100.8:5000");
    let r = other.sign_in(USERNAME, PASSWORD).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
}

#[sqlx::test(migrations = false)]
async fn the_account_gap_is_reserved_atomically_and_returns_retry_after(admin: PgPool) {
    let _hashing = HASHING.read().await;
    let pool = runtime_pool(&admin).await;
    provision(&pool, true).await;
    sqlx::query!("UPDATE owner SET failed_attempts = 8")
        .execute(&admin)
        .await
        .unwrap();
    // Gap after 8 failures: 8 s. Concurrent attempts from different sources: one goes ahead.
    let mut tasks = Vec::new();
    for i in 0..5 {
        let mut b = Browser::new(pool.clone(), &format!("198.51.100.{}:5000", 20 + i));
        tasks.push(tokio::spawn(async move {
            b.sign_in(USERNAME, "wrong-password-123").await
        }));
    }
    let mut statuses = Vec::new();
    for t in tasks {
        statuses.push(t.await.unwrap());
    }
    let evaluated = statuses
        .iter()
        .filter(|r| r.status == StatusCode::UNAUTHORIZED)
        .count();
    assert_eq!(
        evaluated,
        1,
        "{:?}",
        statuses.iter().map(|r| r.status).collect::<Vec<_>>()
    );
    for r in statuses
        .iter()
        .filter(|r| r.status == StatusCode::TOO_MANY_REQUESTS)
    {
        let secs: u64 = r.headers["retry-after"].to_str().unwrap().parse().unwrap();
        assert!((1..=60).contains(&secs), "{secs}");
    }
    // A delay is still possible for the owner, from any network: documented, not prevented.
    let mut owner = Browser::new(pool.clone(), "192.0.2.1:5000");
    assert_eq!(
        owner.sign_in(USERNAME, PASSWORD).await.status,
        StatusCode::TOO_MANY_REQUESTS
    );
}

#[sqlx::test(migrations = false)]
async fn the_ceiling_triggers_at_100_failures_and_is_recorded(admin: PgPool) {
    let _hashing = HASHING.read().await;
    let pool = runtime_pool(&admin).await;
    provision(&pool, true).await;
    sqlx::query!("UPDATE owner SET failed_attempts = 99")
        .execute(&admin)
        .await
        .unwrap();
    let mut b = Browser::new(pool.clone(), "198.51.100.30:5000");
    assert_eq!(
        b.sign_in(USERNAME, "wrong-password-123").await.status,
        StatusCode::UNAUTHORIZED
    );
    let row = sqlx::query!(
        r#"SELECT failed_attempts, ceiling_until > now() + interval '14 minutes' AS "paused!" FROM owner"#
    ).fetch_one(&admin).await.unwrap();
    assert!(row.paused);
    assert_eq!(
        row.failed_attempts,
        api::features::identity::throttle::AFTER_CEILING
    );
    assert_eq!(count_events(&admin, "rate_limited").await, 1);
    // During the pause even the right password is not evaluated.
    sqlx::query!("UPDATE owner SET next_attempt_at = NULL")
        .execute(&admin)
        .await
        .unwrap();
    let mut b = Browser::new(pool.clone(), "198.51.100.31:5000");
    let r = b.sign_in(USERNAME, PASSWORD).await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS);
    let secs: u64 = r.headers["retry-after"].to_str().unwrap().parse().unwrap();
    assert!(secs > 800, "{secs}");
}

#[sqlx::test(migrations = false)]
async fn a_completed_sign_in_clears_its_source(admin: PgPool) {
    let _hashing = HASHING.read().await;
    let pool = runtime_pool(&admin).await;
    provision(&pool, true).await;
    let mut b = Browser::new(pool.clone(), "198.51.100.40:5000");
    b.sign_in_fully().await;
    let left = sqlx::query_scalar!(r#"SELECT count(*) AS "n!" FROM auth_throttle"#)
        .fetch_one(&admin)
        .await
        .unwrap();
    assert_eq!(left, 0);
}

// T044: resource exhaustion.
#[sqlx::test(migrations = false)]
async fn hashing_never_holds_a_connection(admin: PgPool) {
    let _hashing = HASHING.read().await;
    roles::migrated(&admin).await;
    let one = sqlx::postgres::PgPoolOptions::new()
        .max_connections(1)
        .acquire_timeout(Duration::from_secs(2))
        .after_connect(|c, _| {
            Box::pin(async move {
                sqlx::raw_sql("SET ROLE app_runtime")
                    .execute(c)
                    .await
                    .map(|_| ())
            })
        })
        .connect_with(admin.connect_options().as_ref().clone())
        .await
        .unwrap();
    provision(&one, true).await;
    let mut b = Browser::new(one.clone(), "198.51.100.50:5000");
    let app = b.app.clone();
    let signing = tokio::spawn(async move { b.sign_in(USERNAME, "wrong-password-123").await });
    // While Argon2 runs, the single connection is free for readiness.
    tokio::time::sleep(Duration::from_millis(5)).await;
    let ready = send(app, get("/api/v1/health/ready")).await;
    assert_eq!(ready.status(), 200);
    assert_eq!(signing.await.unwrap().status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test(migrations = false)]
async fn a_saturated_hasher_returns_503_with_retry_after(admin: PgPool) {
    let _hashing = HASHING.read().await;
    let pool = runtime_pool(&admin).await;
    provision(&pool, true).await;
    let mut settings = identity();
    settings.hasher = api::features::identity::password::Hasher::new(1, Duration::from_millis(50));
    let hasher = settings.hasher.clone();
    let app = with_peer(
        api::build_app(api::AppState::new(pool.clone(), settings)),
        "198.51.100.60:5000",
    );
    // Hold the only permit.
    let (tx, rx) = std::sync::mpsc::channel::<()>();
    let held = tokio::spawn(async move {
        hasher
            .run(move || {
                let _ = rx.recv();
            })
            .await
    });
    tokio::time::sleep(Duration::from_millis(20)).await;
    let mut b = Browser {
        app,
        jar: Default::default(),
        origin: Some(ORIGIN.into()),
    };
    let r = b.sign_in(USERNAME, PASSWORD).await;
    assert_eq!(r.status, StatusCode::SERVICE_UNAVAILABLE, "{}", r.text);
    assert!(r.headers.contains_key("retry-after"));
    assert_eq!(count_events(&admin, "hash_capacity_exceeded").await, 1);
    tx.send(()).unwrap();
    held.await.unwrap().unwrap();
}

#[sqlx::test(migrations = false)]
async fn oversized_bodies_are_413_and_long_passwords_are_not_hashed(admin: PgPool) {
    let _hashing = HASHING.write().await;
    let pool = runtime_pool(&admin).await;
    provision(&pool, true).await;
    let mut b = Browser::new(pool.clone(), "198.51.100.70:5000");
    let before =
        api::features::identity::password::VERIFICATIONS.load(std::sync::atomic::Ordering::Relaxed);
    let token = b.csrf().await;
    let body = serde_json::json!({ "username": USERNAME, "password": "p".repeat(5 * 1024) });
    let r = b
        .request("POST", "/auth/sign-in", Some(body), Some(&token))
        .await;
    assert_eq!(r.status, StatusCode::PAYLOAD_TOO_LARGE);
    let body = serde_json::json!({ "username": USERNAME, "password": "p".repeat(10_000) });
    let r = b
        .request("POST", "/auth/sign-in", Some(body), Some(&token))
        .await;
    assert_eq!(r.status, StatusCode::PAYLOAD_TOO_LARGE);
    let after =
        api::features::identity::password::VERIFICATIONS.load(std::sync::atomic::Ordering::Relaxed);
    assert_eq!(after, before, "nothing was hashed");
}

/// qa T091: a reservation that waited on another one's row lock re-checks against that
/// transaction's later `next_attempt_at`. With no gap owed (≤ 4 failures) it must still go ahead;
/// comparing against `now()` (its own, earlier, transaction start) refused correct passwords.
#[sqlx::test(migrations = false)]
async fn concurrent_reservations_with_no_gap_owed_all_go_ahead(admin: PgPool) {
    let _hashing = HASHING.read().await;
    use api::features::identity::owner::{self, Reservation};
    let pool = runtime_pool(&admin).await;
    provision(&pool, true).await;
    // Another attempt holds the row and will commit a `next_attempt_at` later than the waiters'
    // transaction start, as a concurrent zero-gap reservation does.
    let mut holder = admin.begin().await.unwrap();
    sqlx::query!("SELECT id FROM owner FOR UPDATE")
        .fetch_one(&mut *holder)
        .await
        .unwrap();
    let mut waiters = Vec::new();
    for _ in 0..4 {
        let pool = pool.clone();
        waiters.push(tokio::spawn(async move { owner::reserve(&pool).await }));
    }
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    sqlx::query!("UPDATE owner SET next_attempt_at = clock_timestamp()")
        .execute(&mut *holder)
        .await
        .unwrap();
    holder.commit().await.unwrap();
    for w in waiters {
        let r = w.await.unwrap().unwrap();
        assert!(
            matches!(r, Reservation::Go(Some(_))),
            "a zero-gap reservation was refused"
        );
    }
}
