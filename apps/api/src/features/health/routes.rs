use std::time::Duration;

use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::get;
use axum::{Json, Router};

use super::model::{
    DatabaseCheck, Liveness, LivenessStatus, Readiness, ReadinessChecks, ReadinessStatus,
};
use crate::AppState;
use crate::core::db::MigrationState;

const DB_CHECK_TIMEOUT: Duration = Duration::from_secs(1);

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/live", get(live))
        .route("/ready", get(ready))
}

/// Process liveness. Never touches the database.
async fn live() -> Json<Liveness> {
    Json(Liveness {
        status: LivenessStatus::Alive,
        version: crate::VERSION,
    })
}

/// Ready only if the database answers within 1 s and migrations are applied.
/// The body carries enum states only; causes go to logs (research R5).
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
    let migrations = state.migrations.get();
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
