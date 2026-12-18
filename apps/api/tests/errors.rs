mod common;

use api::AppState;
use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use common::*;

fn app() -> axum::Router {
    api::build_app(AppState::new(unreachable_pool()))
}

async fn assert_problem(res: axum::response::Response, status: StatusCode, code: &str) {
    assert_eq!(res.status(), status);
    assert_eq!(
        res.headers()[header::CONTENT_TYPE],
        "application/problem+json"
    );
    let rid = res.headers()["x-request-id"].to_str().unwrap().to_owned();
    let body = body_json(res).await;
    assert_eq!(body["status"], status.as_u16());
    assert_eq!(body["code"], code);
    assert_eq!(body["type"], "about:blank");
    assert!(body["title"].is_string());
    assert_eq!(body["request_id"], rid.as_str());
}

#[tokio::test]
async fn unknown_route_is_a_404_problem() {
    let res = send(app(), get("/api/v1/does-not-exist")).await;
    assert_problem(res, StatusCode::NOT_FOUND, "not_found").await;
}

#[tokio::test]
async fn wrong_method_is_a_405_problem() {
    let req = Request::post("/api/v1/health/live")
        .body(Body::empty())
        .unwrap();
    let res = send(app(), req).await;
    assert_problem(res, StatusCode::METHOD_NOT_ALLOWED, "method_not_allowed").await;
}
