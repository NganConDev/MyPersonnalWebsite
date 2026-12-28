//! Feature 004 US8, T034 (research R11, FR-011, FR-031): the daily cleanup.
mod common;

use api::features::identity::jobs::{self, LOCK_KEY, Run};
use common::roles::{require_matching_logins, retention_user};
use common::*;
use sqlx::PgPool;
use sqlx::postgres::PgConnectOptions;

fn retention_options(admin: &PgPool, password: &str) -> PgConnectOptions {
    admin
        .connect_options()
        .as_ref()
        .clone()
        .username(&retention_user())
        .password(password)
}

fn retention_password() -> String {
    std::env::var("RETENTION_DB_PASSWORD").expect("RETENTION_DB_PASSWORD (from .env or CI)")
}

/// A session whose end was `hours_ago`: revoked, idle-expired or past its absolute expiry.
async fn dead_session(admin: &PgPool, how: &str, hours_ago: i32) -> uuid::Uuid {
    let id = uuid::Uuid::new_v4();
    let token = api::features::identity::sessions::NewToken::generate().unwrap();
    sqlx::query!(
        r#"INSERT INTO sessions (id, token_hash, csrf_hash, level, created_at, last_seen_at,
                                 idle_expires_at, absolute_expires_at, browser, source,
                                 revoked_at, revoked_reason)
           SELECT $1, $2, $2, 'full', t - interval '1 hour', t - interval '1 hour',
                  CASE WHEN $3 IN ('idle', 'absolute') THEN t ELSE now() + interval '1 hour' END,
                  CASE WHEN $3 = 'absolute' THEN t ELSE now() + interval '2 hours' END,
                  'Firefox on Windows', '203.0.113.9',
                  CASE WHEN $3 = 'revoked' THEN t END,
                  CASE WHEN $3 = 'revoked' THEN 'sign_out'::session_end_reason END
           FROM (SELECT now() - make_interval(hours => $4) AS t) AS x"#,
        id,
        &token.hash[..],
        how,
        hours_ago,
    )
    .execute(admin)
    .await
    .unwrap();
    id
}

async fn exists(admin: &PgPool, id: uuid::Uuid) -> bool {
    sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM sessions WHERE id = $1) AS "e!""#,
        id
    )
    .fetch_one(admin)
    .await
    .unwrap()
}

#[sqlx::test(migrations = false)]
async fn deletes_only_sessions_dead_for_more_than_24_hours(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    let live = api::features::identity::sessions::create(
        &pool,
        common::identity::provision(&pool, false).await,
        api::features::identity::sessions::Level::Full,
        "203.0.113.9",
        "Firefox on Windows",
    )
    .await
    .unwrap()
    .id;
    let mut keep = vec![live];
    let mut gone = Vec::new();
    for how in ["revoked", "idle", "absolute"] {
        keep.push(dead_session(&admin, how, 23).await);
        gone.push(dead_session(&admin, how, 25).await);
    }

    let run = jobs::run_once(&pool, None).await.unwrap();
    assert_eq!(
        run,
        Run::Done {
            sessions_deleted: 3,
            events_purged: None
        }
    );
    for id in keep {
        assert!(exists(&admin, id).await, "kept {id}");
    }
    for id in gone {
        assert!(!exists(&admin, id).await, "deleted {id}");
    }
}

#[sqlx::test(migrations = false)]
async fn purge_runs_through_the_retention_login_and_is_recorded(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    sqlx::query!(
        "INSERT INTO security_events (occurred_at, event_type, outcome)
         SELECT now() - interval '181 days', 'signed_out', 'success' FROM generate_series(1, 3)"
    )
    .execute(&admin)
    .await
    .unwrap();
    sqlx::query!(
        "INSERT INTO security_events (event_type, outcome) VALUES ('signed_out', 'success')"
    )
    .execute(&admin)
    .await
    .unwrap();

    require_matching_logins(&admin, &[(retention_user(), "RETENTION_DB_PASSWORD")]).await;
    let options = retention_options(&admin, &retention_password());
    let run = jobs::run_once(&pool, Some(&options)).await.unwrap();
    assert_eq!(
        run,
        Run::Done {
            sessions_deleted: 0,
            events_purged: Some(3)
        }
    );
    let rows = sqlx::query!(
        r#"SELECT event_type::text AS "t!", outcome::text AS "o!", details->>'count' AS c
           FROM security_events ORDER BY id"#
    )
    .fetch_all(&admin)
    .await
    .unwrap();
    assert_eq!(
        rows.len(),
        2,
        "the recent event stays and the purge is recorded"
    );
    let last = rows.last().unwrap();
    assert_eq!(
        (last.t.as_str(), last.o.as_str(), last.c.as_deref()),
        ("retention_purge", "success", Some("3"))
    );
}

#[sqlx::test(migrations = false)]
async fn a_purge_failure_is_recorded_and_readiness_is_unaffected(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    // A login that fails under every authentication method: CI's server trusts any password, so
    // a wrong password alone would still connect.
    let wrong = retention_options(&admin, "not-the-password").username("platform_retention_absent");
    let run = jobs::run_once(&pool, Some(&wrong)).await.unwrap();
    assert_eq!(
        run,
        Run::Done {
            sessions_deleted: 0,
            events_purged: None
        }
    );
    let failed = sqlx::query_scalar!(
        r#"SELECT count(*) AS "n!" FROM security_events
           WHERE event_type = 'retention_purge' AND outcome = 'failure'"#
    )
    .fetch_one(&admin)
    .await
    .unwrap();
    assert_eq!(failed, 1);

    let res = send(api::build_app(state(pool)), get("/api/v1/health/ready")).await;
    assert_eq!(res.status(), 200);
}

#[sqlx::test(migrations = false)]
async fn the_advisory_lock_blocks_a_second_concurrent_run(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    let gone = dead_session(&admin, "revoked", 25).await;
    let mut other = admin.begin().await.unwrap();
    sqlx::query!("SELECT pg_advisory_xact_lock($1)", LOCK_KEY)
        .execute(&mut *other)
        .await
        .unwrap();
    assert_eq!(jobs::run_once(&pool, None).await.unwrap(), Run::Skipped);
    assert!(exists(&admin, gone).await);
    other.rollback().await.unwrap();
    assert!(matches!(
        jobs::run_once(&pool, None).await.unwrap(),
        Run::Done {
            sessions_deleted: 1,
            ..
        }
    ));
}

// Sign-ins and revocations wait for rows the cleanup holds, so it holds none during the purge,
// which connects to the database again and has no fixed length.
#[sqlx::test(migrations = false)]
async fn no_session_is_locked_while_events_are_purged(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    require_matching_logins(&admin, &[(retention_user(), "RETENTION_DB_PASSWORD")]).await;
    let dead = dead_session(&admin, "idle", 25).await;
    let mut hold = admin.begin().await.unwrap();
    sqlx::raw_sql("LOCK TABLE security_events IN SHARE MODE")
        .execute(&mut *hold)
        .await
        .unwrap();
    let options = retention_options(&admin, &retention_password());
    let run = tokio::spawn(async move { jobs::run_once(&pool, Some(&options)).await });
    for n in 0.. {
        let purging = sqlx::query_scalar!(
            r#"SELECT count(*) AS "n!" FROM pg_stat_activity
               WHERE datname = current_database() AND wait_event_type = 'Lock'"#
        )
        .fetch_one(&admin)
        .await
        .unwrap();
        if purging == 1 {
            break;
        }
        assert!(n < 500, "the purge never started");
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    let free = sqlx::query!(
        "SELECT id FROM sessions WHERE id = $1 FOR UPDATE NOWAIT",
        dead
    )
    .fetch_one(&admin)
    .await;
    assert!(free.is_ok(), "{free:?}");
    hold.rollback().await.unwrap();
    let run = run.await.unwrap().unwrap();
    assert_eq!(
        run,
        Run::Done {
            sessions_deleted: 1,
            events_purged: Some(0)
        }
    );
}
