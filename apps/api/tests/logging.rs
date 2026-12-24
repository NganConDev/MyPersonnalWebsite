//! Runs alone in its own binary: tracing caches callsite interest process-wide,
//! so a scoped subscriber must not race with other tests.
mod common;

use std::io;
use std::sync::{Arc, Mutex};

use api::config::LogFormat;
use api::core::error::ApiError;
use axum::body::Body;
use axum::http::Request;
use axum::{Router, routing};
use common::*;

#[derive(Clone, Default)]
struct Capture(Arc<Mutex<Vec<u8>>>);

impl io::Write for Capture {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// One test (one subscriber) covering three requests; see the module note on races.
#[tokio::test]
async fn logs_keep_correlation_but_never_bodies_credentials_paths_or_causes() {
    let capture = Capture::default();
    let writer = capture.clone();
    let subscriber =
        api::core::telemetry::subscriber(LogFormat::Json, "info", move || writer.clone());
    let _guard = tracing::subscriber::set_default(subscriber);

    // 1. Matched route: request id, route template and status are logged; credentials/body are not.
    let req = Request::get("/api/v1/health/live")
        .header("authorization", "Bearer top-secret-token")
        .body(Body::from("super-secret-body"))
        .unwrap();
    let res = send(api::build_app(common::state(unreachable_pool())), req).await;
    let live_id = res.headers()["x-request-id"].to_str().unwrap().to_owned();

    // 2. Unmatched route whose path carries personal data (H03).
    let res = send(
        api::build_app(common::state(unreachable_pool())),
        get("/api/v1/users/jane.doe@example.com/reset/tok-9f8e7d"),
    )
    .await;
    assert_eq!(res.status(), 404);
    let unmatched_id = res.headers()["x-request-id"].to_str().unwrap().to_owned();

    // 3. Forced internal error whose cause carries a secret (H03, T012 routed 500).
    let app = Router::new()
        .route(
            "/boom",
            routing::get(|| async {
                ApiError::internal(
                    "boom handler",
                    std::io::Error::other("connect postgres://u:hunter2@10.0.0.5/db"),
                )
            }),
        )
        .layer(api::core::telemetry::trace_layer())
        .layer(axum::middleware::from_fn(api::core::telemetry::request_id));
    let res = send(app, get("/boom")).await;
    assert_eq!(res.status(), 500);
    let boom_id = res.headers()["x-request-id"].to_str().unwrap().to_owned();
    let body = body_text(res).await;
    assert!(body.contains(&boom_id), "{body}");

    // 4. Feature 004 T028: identity headers. A session route reads the cookie and CSRF header
    // (its lookup fails here: no database), and a response sets a cookie. Extended as flows land.
    let identity = Router::new()
        .route(
            "/session",
            routing::post(
                |_: api::features::identity::extract::Session<
                    api::features::identity::extract::level::Full,
                >| async { "unreachable" },
            ),
        )
        .route(
            "/set",
            routing::get(|| async {
                (
                    [(
                        "set-cookie",
                        "nnk_session=set-cookie-secret-value; Path=/; HttpOnly",
                    )],
                    "ok",
                )
            }),
        )
        .with_state(common::state(unreachable_pool()))
        .layer(api::core::telemetry::trace_layer())
        .layer(axum::middleware::from_fn(api::core::telemetry::request_id));
    let identity = with_peer(identity, "203.0.113.9:4000");
    let req = Request::post("/session")
        .header("cookie", "nnk_session=cookie-secret-value")
        .header("x-csrf-token", "csrf-secret-value")
        .header("origin", "http://localhost:8080")
        .body(Body::from(
            r#"{"password":"password-secret-value","code":"492039"}"#,
        ))
        .unwrap();
    let res = send(identity.clone(), req).await;
    assert!(res.status().is_client_error() || res.status().is_server_error());
    let res = send(identity, get("/set")).await;
    assert_eq!(res.status(), 200);

    let logs = String::from_utf8(capture.0.lock().unwrap().clone()).unwrap();
    let line_for = |id: &str| {
        logs.lines()
            .find(|l| l.contains(id) && l.contains("\"status\""))
            .unwrap_or_else(|| panic!("no response line for {id}; logs: {logs}"))
            .to_owned()
    };
    let live = line_for(&live_id);
    assert!(live.contains("/api/v1/health/live"), "{live}");
    assert!(live.contains("\"status\":200"), "{live}");
    let unmatched = line_for(&unmatched_id);
    assert!(unmatched.contains("\"route\":\"unmatched\""), "{unmatched}");
    assert!(unmatched.contains("\"status\":404"), "{unmatched}");
    let error_line = logs
        .lines()
        .find(|l| l.contains(&boom_id) && l.contains("internal error"))
        .unwrap_or_else(|| panic!("no internal error line; logs: {logs}"));
    assert!(error_line.contains("boom handler"), "{error_line}");

    for secret in [
        "top-secret-token",
        "super-secret-body",
        "jane.doe@example.com",
        "tok-9f8e7d",
        "hunter2",
        "10.0.0.5",
        "postgres://",
        "cookie-secret-value",
        "set-cookie-secret-value",
        "csrf-secret-value",
        "password-secret-value",
        "492039",
    ] {
        assert!(!logs.contains(secret), "logs leaked {secret:?}: {logs}");
        assert!(!body.contains(secret), "500 body leaked {secret:?}: {body}");
    }
}
