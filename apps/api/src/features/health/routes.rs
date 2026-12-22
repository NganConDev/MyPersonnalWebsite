use std::time::Duration;

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use super::model::{
    DatabaseCheck, Liveness, LivenessStatus, Readiness, ReadinessChecks, ReadinessStatus,
};
use crate::AppState;
use crate::core::db::{self, MigrationState};

const DB_CHECK_TIMEOUT: Duration = Duration::from_secs(1);

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(live))
        .routes(routes!(ready))
}

/// Process liveness. Never touches the database.
#[utoipa::path(
    get,
    path = "/live",
    operation_id = "getLiveness",
    tag = "health",
    responses(
        (status = 200, description = "Process is alive", body = Liveness,
            headers(("x-request-id" = String, description = "Correlation ID, also present in server logs"))),
        (status = "default", description = "Error", body = crate::core::error::Problem,
            content_type = "application/problem+json",
            headers(("x-request-id" = String, description = "Correlation ID, also present in server logs"))),
    )
)]
async fn live() -> Json<Liveness> {
    Json(Liveness {
        status: LivenessStatus::Alive,
        version: crate::VERSION,
    })
}

/// Ready only if the database answers within 1 s and migrations are applied.
/// The body carries enum states only; causes go to logs (research R5).
#[utoipa::path(
    get,
    path = "/ready",
    operation_id = "getReadiness",
    tag = "health",
    responses(
        (status = 200, description = "Ready", body = Readiness,
            headers(("x-request-id" = String, description = "Correlation ID, also present in server logs"))),
        (status = 503, description = "Not ready", body = Readiness,
            headers(("x-request-id" = String, description = "Correlation ID, also present in server logs"))),
        (status = "default", description = "Error", body = crate::core::error::Problem,
            content_type = "application/problem+json",
            headers(("x-request-id" = String, description = "Correlation ID, also present in server logs"))),
    )
)]
async fn ready(State(state): State<AppState>) -> (StatusCode, Json<Readiness>) {
    let probe = sqlx::query_scalar!(r#"SELECT 1 AS "one!""#).fetch_one(&state.pool);
    let database = match tokio::time::timeout(DB_CHECK_TIMEOUT, probe).await {
        Ok(Ok(_)) => DatabaseCheck::Ok,
        Ok(Err(err)) => {
            tracing::warn!(error = %err, "readiness: database check failed");
            DatabaseCheck::Unavailable
        }
        Err(_) => {
            tracing::warn!("readiness: database check timed out");
            DatabaseCheck::Unavailable
        }
    };
    let migrations = if database == DatabaseCheck::Ok {
        db::schema_state(&state.pool, state.migrator).await
    } else {
        // Unknown while the database is down; readiness already fails on `database`.
        MigrationState::Pending
    };
    let ready = database == DatabaseCheck::Ok && migrations == MigrationState::Ok;
    let (code, status) = if ready {
        (StatusCode::OK, ReadinessStatus::Ready)
    } else {
        (StatusCode::SERVICE_UNAVAILABLE, ReadinessStatus::NotReady)
    };
    (
        code,
        Json(Readiness {
            status,
            checks: ReadinessChecks {
                database,
                migrations,
            },
            version: crate::VERSION,
        }),
    )
}
