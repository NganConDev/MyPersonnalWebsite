//! Request deadline (Principle V). Depends on `error`; `telemetry` stays a leaf.

use axum::extract::Request;
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};

use crate::core::error::ApiError;

/// Bounds every request by [`crate::REQUEST_TIMEOUT`]; a timeout becomes a Problem response.
pub async fn timeout(req: Request, next: Next) -> Response {
    match tokio::time::timeout(crate::REQUEST_TIMEOUT, next.run(req)).await {
        Ok(res) => res,
        Err(_) => ApiError::Timeout.into_response(),
    }
}
