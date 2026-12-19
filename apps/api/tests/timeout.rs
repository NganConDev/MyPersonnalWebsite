//! Audit M05: the timeout middleware lives outside telemetry and still yields a Problem
//! carrying the request id of the timed-out request.
mod common;

use std::time::Duration;

use axum::{Router, routing};
use common::*;

#[tokio::test(start_paused = true)]
async fn slow_request_times_out_as_problem_with_request_id() {
    let app = Router::new()
        .route(
            "/slow",
            routing::get(|| async {
                tokio::time::sleep(api::REQUEST_TIMEOUT + Duration::from_secs(1)).await;
                "late"
            }),
        )
        .layer(axum::middleware::from_fn(api::core::timeout::timeout))
        .layer(api::core::telemetry::trace_layer())
        .layer(axum::middleware::from_fn(api::core::telemetry::request_id));
    let res = send(app, get("/slow")).await;
    assert_eq!(res.status(), 503);
    assert_eq!(res.headers()["content-type"], "application/problem+json");
    let id = res.headers()["x-request-id"].to_str().unwrap().to_owned();
    let body = body_json(res).await;
    assert_eq!(body["code"], "timeout");
    assert_eq!(body["request_id"], id);
}

/// Dependencies between core modules point one way: error -> telemetry, never back.
#[test]
fn telemetry_does_not_depend_on_error() {
    let src = include_str!("../src/core/telemetry.rs");
    assert!(
        !src.contains("core::error"),
        "telemetry imports error (cycle)"
    );
}
