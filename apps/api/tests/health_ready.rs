//! FR-005, AT-03 (API part), AT-21; Feature 004 R17: readiness is 200 only for a compatible
//! schema, and reports pending, failed and incompatible migration states.
mod common;

use api::AppState;
use api::core::db::apply;
use axum::http::StatusCode;
use common::*;
use sqlx::PgPool;
use sqlx::migrate::Migrator;

static OK: Migrator = sqlx::migrate!("tests/fixtures/migrations/ok");

async fn ready(app: axum::Router) -> (StatusCode, serde_json::Value, String) {
    let res = send(app, get("/api/v1/health/ready")).await;
    let status = res.status();
    let text = body_text(res).await;
    (status, serde_json::from_str(&text).unwrap(), text)
}

fn assert_no_internals(text: &str) {
    for leak in [
        "postgres",
        "127.0.0.1",
        "localhost",
        "error",
        "password",
        "timed out",
    ] {
        assert!(
            !text.to_lowercase().contains(leak),
            "leaked {leak:?}: {text}"
        );
    }
}

async fn migrated(pool: &PgPool) -> axum::Router {
    own_by_migrator(pool).await;
    let mut conn = pool.acquire().await.unwrap();
    apply(&mut conn, &OK).await.unwrap();
    api::build_app(AppState::new(pool.clone()).with_migrator(&OK))
}

async fn expect_not_ready(app: axum::Router, label: &str) {
    let (status, body, text) = ready(app).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{label}: {text}");
    assert_eq!(body["status"], "not_ready");
    assert_eq!(body["checks"]["database"], "ok");
    assert_eq!(body["checks"]["migrations"], label);
    assert_no_internals(&text);
}

#[sqlx::test(migrations = false)]
async fn ready_when_database_up_and_schema_compatible(pool: PgPool) {
    let (status, body, text) = ready(migrated(&pool).await).await;
    assert_eq!(status, StatusCode::OK, "{text}");
    assert_eq!(body["status"], "ready");
    assert_eq!(body["checks"]["database"], "ok");
    assert_eq!(body["checks"]["migrations"], "ok");
    assert!(body["version"].is_string());
    assert_no_internals(&text);
}

#[sqlx::test(migrations = false)]
async fn pending_before_migrate_has_run(pool: PgPool) {
    let app = api::build_app(AppState::new(pool.clone()).with_migrator(&OK));
    expect_not_ready(app, "pending").await;
}

#[sqlx::test(migrations = false)]
async fn pending_when_an_embedded_version_is_missing(pool: PgPool) {
    let app = migrated(&pool).await;
    sqlx::query!("DELETE FROM _sqlx_migrations WHERE version = 2")
        .execute(&pool)
        .await
        .unwrap();
    expect_not_ready(app, "pending").await;
}

#[sqlx::test(migrations = false)]
async fn failed_when_a_migration_is_marked_unsuccessful(pool: PgPool) {
    let app = migrated(&pool).await;
    sqlx::query!("UPDATE _sqlx_migrations SET success = false WHERE version = 2")
        .execute(&pool)
        .await
        .unwrap();
    expect_not_ready(app, "failed").await;
}

#[sqlx::test(migrations = false)]
async fn incompatible_when_a_checksum_differs(pool: PgPool) {
    let app = migrated(&pool).await;
    sqlx::query!("UPDATE _sqlx_migrations SET checksum = '\\x00'::bytea WHERE version = 1")
        .execute(&pool)
        .await
        .unwrap();
    expect_not_ready(app, "incompatible").await;
}

#[sqlx::test(migrations = false)]
async fn incompatible_when_the_database_is_newer_than_the_binary(pool: PgPool) {
    let app = migrated(&pool).await;
    sqlx::query!(
        "INSERT INTO _sqlx_migrations (version, description, success, checksum, execution_time)
         VALUES (99, 'from a newer release', true, '\\x01'::bytea, 0)"
    )
    .execute(&pool)
    .await
    .unwrap();
    expect_not_ready(app, "incompatible").await;
}

#[tokio::test]
async fn not_ready_when_database_unreachable_but_still_alive() {
    let app = api::build_app(AppState::new(unreachable_pool()).with_migrator(&OK));
    let (status, body, text) = ready(app.clone()).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(body["status"], "not_ready");
    assert_eq!(body["checks"]["database"], "unavailable");
    assert_no_internals(&text);

    let live = send(app, get("/api/v1/health/live")).await;
    assert_eq!(live.status(), StatusCode::OK);
}
