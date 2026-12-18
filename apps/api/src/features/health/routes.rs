use axum::routing::get;
use axum::{Json, Router};

use super::model::{Liveness, LivenessStatus};
use crate::AppState;

pub fn router() -> Router<AppState> {
    Router::new().route("/live", get(live))
}

/// Process liveness. Never touches the database.
async fn live() -> Json<Liveness> {
    Json(Liveness {
        status: LivenessStatus::Alive,
        version: crate::VERSION,
    })
}
