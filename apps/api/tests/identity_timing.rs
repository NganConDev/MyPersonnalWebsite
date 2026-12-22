//! Feature 004 US1, T040 [V:B] (FR-004, research R2): evidence, not proof, that an unknown
//! username and a wrong password cost the same. Runs alone in its own binary so the Argon2
//! counter and the timings are not shared with other tests. A failure is a regression signal.
mod common;

use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use api::features::identity::password::VERIFICATIONS;
use axum::http::StatusCode;
use common::identity::*;
use common::*;
use sqlx::PgPool;

const RUNS: usize = 50;

fn median(mut v: Vec<Duration>) -> Duration {
    v.sort();
    v[v.len() / 2]
}

#[sqlx::test(migrations = false)]
async fn unknown_user_and_wrong_password_take_comparable_time(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    provision(&pool, true).await;
    let mut timings = [Vec::new(), Vec::new()];
    let mut bodies = [None, None];
    for i in 0..RUNS * 2 {
        let kind = i % 2;
        // A fresh source each time and no account gap: only the credential path is measured.
        sqlx::query!("UPDATE owner SET failed_attempts = 0, next_attempt_at = NULL")
            .execute(&admin)
            .await
            .unwrap();
        let mut b = Browser::new(pool.clone(), &format!("10.{}.{}.1:5000", i / 250, i % 250));
        let token = b.csrf().await;
        let username = if kind == 0 { "nobody.here" } else { USERNAME };
        let body = serde_json::json!({ "username": username, "password": "wrong-password-123" });
        let before = VERIFICATIONS.load(Ordering::SeqCst);
        let start = Instant::now();
        let r = b
            .request("POST", "/auth/sign-in", Some(body), Some(&token))
            .await;
        timings[kind].push(start.elapsed());
        assert_eq!(
            VERIFICATIONS.load(Ordering::SeqCst) - before,
            1,
            "exactly one Argon2 verification"
        );
        assert_eq!(r.status, StatusCode::UNAUTHORIZED);
        let generic = r.generic().to_string();
        match &bodies[kind] {
            None => bodies[kind] = Some(generic),
            Some(first) => assert_eq!(first, &generic),
        }
    }
    assert_eq!(
        bodies[0], bodies[1],
        "byte-identical bodies (without the request id)"
    );
    let unknown = median(std::mem::take(&mut timings[0]));
    let wrong = median(std::mem::take(&mut timings[1]));
    let (lo, hi) = if unknown < wrong {
        (unknown, wrong)
    } else {
        (wrong, unknown)
    };
    let ratio = hi.as_secs_f64() / lo.as_secs_f64();
    eprintln!("median unknown user {unknown:?}, wrong password {wrong:?}, ratio {ratio:.3}");
    assert!(
        ratio <= 1.20,
        "medians differ by more than 20%: {unknown:?} vs {wrong:?}"
    );
}
