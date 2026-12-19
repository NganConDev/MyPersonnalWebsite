//! FR-005, AT-03 (API part), AT-21.
mod common;

use api::AppState;
use api::core::db::{MigrationState, MigrationStatus};
use axum::http::StatusCode;
use common::*;
use sqlx::PgPool;

fn state(pool: PgPool, migrations: MigrationState) -> AppState {
    let status = MigrationStatus::new();
    status.set(migrations);
    AppState::with_migrations(pool, status)
}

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

#[sqlx::test(migrations = false)]
async fn ready_when_database_up_and_migrations_ok(pool: PgPool) {
    let (status, body, text) = ready(api::build_app(state(pool, MigrationState::Ok))).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["status"], "ready");
    assert_eq!(body["checks"]["database"], "ok");
    assert_eq!(body["checks"]["migrations"], "ok");
    assert!(body["version"].is_string());
    assert_no_internals(&text);
}

#[sqlx::test(migrations = false)]
async fn not_ready_while_migrations_pending_or_failed(pool: PgPool) {
    for (state_value, label) in [
        (MigrationState::Pending, "pending"),
        (MigrationState::Failed, "failed"),
    ] {
        let (status, body, text) = ready(api::build_app(state(pool.clone(), state_value))).await;
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(body["status"], "not_ready");
        assert_eq!(body["checks"]["database"], "ok");
        assert_eq!(body["checks"]["migrations"], label);
        assert_no_internals(&text);
    }
}

#[tokio::test]
async fn not_ready_when_database_unreachable_but_still_alive() {
    let app = api::build_app(state(unreachable_pool(), MigrationState::Ok));
    let (status, body, text) = ready(app.clone()).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(body["status"], "not_ready");
    assert_eq!(body["checks"]["database"], "unavailable");
    assert_no_internals(&text);

    let live = send(app, get("/api/v1/health/live")).await;
    assert_eq!(live.status(), StatusCode::OK);
}
