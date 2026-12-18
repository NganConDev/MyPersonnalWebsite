mod common;

use api::AppState;
use axum::body::Body;
use axum::http::Request;
use common::*;

fn app() -> axum::Router {
    api::build_app(AppState::new(unreachable_pool()))
}

fn rid(res: &axum::response::Response) -> String {
    res.headers()["x-request-id"].to_str().unwrap().to_owned()
}

#[tokio::test]
async fn generates_a_uuid_request_id() {
    let res = send(app(), get("/api/v1/health/live")).await;
    assert!(uuid::Uuid::parse_str(&rid(&res)).is_ok());
}

#[tokio::test]
async fn propagates_a_valid_incoming_id() {
    let id = "0b6f1d2c-8a7e-4f61-9d6a-3f1e2b4c5d6e";
    let req = Request::get("/api/v1/health/live")
        .header("x-request-id", id)
        .body(Body::empty())
        .unwrap();
    assert_eq!(rid(&send(app(), req).await), id);
}

#[tokio::test]
async fn replaces_an_invalid_incoming_id() {
    let req = Request::get("/api/v1/health/live")
        .header("x-request-id", "evil\" injected=1")
        .body(Body::empty())
        .unwrap();
    let id = rid(&send(app(), req).await);
    assert!(uuid::Uuid::parse_str(&id).is_ok());
    assert!(!id.contains("evil"));
}
