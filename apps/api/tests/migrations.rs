//! AT-04, AT-20 (amended by Feature 004 R17): `api migrate` applies migrations once and in order
//! as `app_migrator`; a failure is terminal and atomic; un-upgraded roles stop it early.
mod common;

use std::time::{Duration, Instant};

use api::config::Secret;
use api::core::db::{ApplyError, RetryPolicy, apply, apply_as, migrate};
use common::own_by_migrator;
use sqlx::PgPool;
use sqlx::migrate::{Migrate, Migrator};

static OK: Migrator = sqlx::migrate!("tests/fixtures/migrations/ok");
static BROKEN: Migrator = sqlx::migrate!("tests/fixtures/migrations/broken");

async fn applied(pool: &PgPool) -> Vec<i64> {
    let mut conn = pool.acquire().await.unwrap();
    let mut versions: Vec<i64> = conn
        .list_applied_migrations(&OK.table_name)
        .await
        .unwrap()
        .into_iter()
        .map(|m| m.version)
        .collect();
    versions.sort_unstable();
    versions
}

async fn owner_of(pool: &PgPool, table: &str) -> Option<String> {
    sqlx::query_scalar!(
        "SELECT tableowner::text FROM pg_tables WHERE schemaname = 'public' AND tablename = $1",
        table
    )
    .fetch_optional(pool)
    .await
    .unwrap()
    .flatten()
}

#[sqlx::test(migrations = false)]
async fn ok_set_applies_once_in_order_and_is_owned_by_the_migrator(pool: PgPool) {
    own_by_migrator(&pool).await;
    let mut conn = pool.acquire().await.unwrap();
    apply(&mut conn, &OK).await.unwrap();
    assert_eq!(applied(&pool).await, vec![1, 2]);
    assert_eq!(
        owner_of(&pool, "fixture_a").await.as_deref(),
        Some("app_migrator")
    );
    assert_eq!(
        owner_of(&pool, "_sqlx_migrations").await.as_deref(),
        Some("app_migrator")
    );

    // Re-running is a no-op.
    apply(&mut conn, &OK).await.unwrap();
    assert_eq!(applied(&pool).await, vec![1, 2]);
}

#[sqlx::test(migrations = false)]
async fn broken_migration_fails_terminally_and_rolls_back(pool: PgPool) {
    own_by_migrator(&pool).await;
    let mut conn = pool.acquire().await.unwrap();
    let err = tokio::time::timeout(Duration::from_secs(5), apply(&mut conn, &BROKEN))
        .await
        .expect("a permanent failure must not be retried")
        .unwrap_err();
    assert!(matches!(err, ApplyError::Migrate(_)), "{err}");
    assert_eq!(
        applied(&pool).await,
        vec![1],
        "only the good migration is recorded"
    );
    assert!(owner_of(&pool, "fixture_a").await.is_some());
    assert!(
        owner_of(&pool, "fixture_b").await.is_none(),
        "the failed migration's transaction must be rolled back"
    );
}

#[sqlx::test(migrations = false)]
async fn missing_group_role_stops_before_anything_is_applied(pool: PgPool) {
    own_by_migrator(&pool).await;
    let mut conn = pool.acquire().await.unwrap();
    let err = apply_as(&mut conn, &OK, "app_role_that_does_not_exist")
        .await
        .unwrap_err();
    assert!(matches!(err, ApplyError::RolesNotUpgraded), "{err}");
    assert!(err.to_string().contains("make db-roles"), "{err}");
    assert!(owner_of(&pool, "fixture_a").await.is_none());
}

#[tokio::test]
async fn unreachable_database_gives_up_after_the_deadline() {
    let url = Secret::new("postgres://nobody:nothing@127.0.0.1:1/none");
    let policy = RetryPolicy {
        initial: Duration::from_millis(50),
        max: Duration::from_millis(100),
    };
    let started = Instant::now();
    let err = migrate(&url, &OK, policy, Duration::from_millis(600))
        .await
        .unwrap_err();
    assert!(matches!(err, ApplyError::Unavailable), "{err}");
    assert!(started.elapsed() < Duration::from_secs(5));
    assert!(
        !err.to_string().contains("nothing"),
        "no credential in the message: {err}"
    );
}

/// 005 database verification: the owner foreign keys are indexed.
#[sqlx::test(migrations = false)]
async fn owner_foreign_keys_are_indexed(pool: sqlx::PgPool) {
    common::roles::migrated(&pool).await;
    for (table, index) in [
        ("sessions", "sessions_owner_id_idx"),
        ("recovery_codes", "recovery_codes_owner_id_idx"),
    ] {
        let def = sqlx::query_scalar!(
            "SELECT indexdef FROM pg_indexes WHERE schemaname = 'public' AND tablename = $1 AND indexname = $2",
            table,
            index
        )
        .fetch_optional(&pool)
        .await
        .unwrap();
        let def = def.flatten().unwrap_or_default();
        assert!(def.contains("(owner_id)"), "{table}: {def:?}");
    }
}
