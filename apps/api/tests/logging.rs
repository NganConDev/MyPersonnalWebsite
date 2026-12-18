//! Runs alone in its own binary: tracing caches callsite interest process-wide,
//! so a scoped subscriber must not race with other tests.
mod common;

use std::io;
use std::sync::{Arc, Mutex};

use api::AppState;
use api::config::LogFormat;
use axum::body::Body;
use axum::http::Request;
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

#[tokio::test]
async fn log_line_has_request_id_but_no_body_or_credentials() {
    let capture = Capture::default();
    let writer = capture.clone();
    let subscriber =
        api::core::telemetry::subscriber(LogFormat::Json, "info", move || writer.clone());
    let _guard = tracing::subscriber::set_default(subscriber);

    let req = Request::get("/api/v1/health/live")
        .header("authorization", "Bearer top-secret-token")
        .body(Body::from("super-secret-body"))
        .unwrap();
    let res = send(api::build_app(AppState::new(unreachable_pool())), req).await;
    let id = res.headers()["x-request-id"].to_str().unwrap().to_owned();

    let logs = String::from_utf8(capture.0.lock().unwrap().clone()).unwrap();
    let line = logs
        .lines()
        .find(|l| l.contains(&id))
        .unwrap_or_else(|| panic!("no log line with request id; logs: {logs}"));
    assert!(line.contains("/api/v1/health/live"), "{line}");
    assert!(line.contains("\"status\":200"), "{line}");
    assert!(!logs.contains("top-secret-token"));
    assert!(!logs.contains("super-secret-body"));
}
