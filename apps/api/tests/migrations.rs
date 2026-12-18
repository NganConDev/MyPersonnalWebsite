//! AT-04, AT-20: ordered once-only application; permanent failure is terminal and atomic.
mod common;

use std::time::Duration;

use api::core::db::{MigrationState, MigrationStatus, RetryPolicy, run_migrations};
use sqlx::PgPool;
use sqlx::migrate::{Migrate, Migrator};
use tokio::sync::watch;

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

async fn table_exists(pool: &PgPool, name: &str) -> bool {
    sqlx::query_scalar!(r#"SELECT to_regclass($1)::text AS "t?""#, name)
        .fetch_one(pool)
        .await
        .unwrap()
        .is_some()
}

#[sqlx::test(migrations = false)]
async fn ok_set_applies_once_and_in_order(pool: PgPool) {
    let status = MigrationStatus::new();
    let (_tx, rx) = watch::channel(false);

    run_migrations(&OK, &pool, &status, rx.clone(), RetryPolicy::default()).await;
    assert_eq!(status.get(), MigrationState::Ok);
    assert_eq!(applied(&pool).await, vec![1, 2]);
    assert!(table_exists(&pool, "fixture_a").await);

    // Re-running is a no-op.
    run_migrations(&OK, &pool, &status, rx, RetryPolicy::default()).await;
    assert_eq!(status.get(), MigrationState::Ok);
    assert_eq!(applied(&pool).await, vec![1, 2]);
}

#[sqlx::test(migrations = false)]
async fn broken_migration_fails_terminally_and_rolls_back(pool: PgPool) {
    let status = MigrationStatus::new();
    let (_tx, rx) = watch::channel(false);

    // Must return promptly: permanent errors are not retried.
    tokio::time::timeout(
        Duration::from_secs(5),
        run_migrations(&BROKEN, &pool, &status, rx, RetryPolicy::default()),
    )
    .await
    .expect("permanent failure must not be retried");

    assert_eq!(status.get(), MigrationState::Failed);
    assert_eq!(
        applied(&pool).await,
        vec![1],
        "only the good migration is recorded"
    );
    assert!(table_exists(&pool, "fixture_a").await);
    assert!(
        !table_exists(&pool, "fixture_b").await,
        "the failed migration's transaction must be rolled back"
    );
}
