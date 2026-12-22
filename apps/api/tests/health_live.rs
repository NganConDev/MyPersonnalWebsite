mod common;

use axum::http::StatusCode;
use common::*;

#[tokio::test]
async fn liveness_is_ok_without_a_database() {
    let app = api::build_app(common::state(unreachable_pool()));
    let res = send(app, get("/api/v1/health/live")).await;
    assert_eq!(res.status(), StatusCode::OK);
    let body = body_json(res).await;
    assert_eq!(body["status"], "alive");
    assert!(body["version"].as_str().is_some_and(|v| !v.is_empty()));
}
