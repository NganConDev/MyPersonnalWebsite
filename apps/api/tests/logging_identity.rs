//! Feature 004 T028 [V:G], extended by US1: a complete sign-in, second factor, session read and
//! sign-out, logged at debug level, leaks no cookie, CSRF token, password or code. Its own binary:
//! one subscriber, no other test racing for tracing's callsite cache.
mod common;

use std::io;
use std::sync::{Arc, Mutex};

use api::config::LogFormat;
use axum::http::StatusCode;
use common::identity::*;
use common::*;
use sqlx::PgPool;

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

#[sqlx::test(migrations = false)]
async fn a_full_sign_in_flow_logs_no_secret(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    provision(&pool, true).await;
    let capture = Capture::default();
    let writer = capture.clone();
    let subscriber =
        api::core::telemetry::subscriber(LogFormat::Json, "debug", move || writer.clone());
    let _guard = tracing::subscriber::set_default(subscriber);

    let mut b = Browser::new(pool.clone(), "203.0.113.9:4000");
    let pre = b.csrf().await;
    let wrong = b.sign_in(USERNAME, "wrong-password-xyz").await;
    assert_eq!(wrong.status, StatusCode::UNAUTHORIZED);
    sqlx::query!("UPDATE owner SET next_attempt_at = NULL")
        .execute(&admin)
        .await
        .unwrap();
    let r = b.sign_in(USERNAME, PASSWORD).await;
    let challenge_csrf = r.json()["csrfToken"].as_str().unwrap().to_owned();
    let challenge_cookie = b.jar["nnk_challenge"].clone();
    let used_code = code(0);
    assert_eq!(
        b.second_factor(&used_code, &challenge_csrf).await.status,
        StatusCode::OK
    );
    let session_cookie = b.jar["nnk_session"].clone();
    let csrf = b.session_csrf().await;
    assert_eq!(
        b.request("POST", "/auth/sign-out", None, Some(&csrf))
            .await
            .status,
        StatusCode::NO_CONTENT
    );

    let logs = String::from_utf8(capture.0.lock().unwrap().clone()).unwrap();
    assert!(
        logs.contains("/api/v1/auth/sign-in"),
        "requests are logged: {logs}"
    );
    for (what, secret) in [
        ("password", PASSWORD),
        ("wrong password", "wrong-password-xyz"),
        ("code", used_code.as_str()),
        ("pre-sign-in token", pre.as_str()),
        ("challenge cookie", challenge_cookie.as_str()),
        ("challenge csrf", challenge_csrf.as_str()),
        ("session cookie", session_cookie.as_str()),
        ("session csrf", csrf.as_str()),
    ] {
        assert!(!logs.contains(secret), "logs leaked the {what}");
    }
    for header in ["set-cookie", "x-csrf-token", "\"cookie\""] {
        assert!(
            !logs.to_lowercase().contains(header),
            "logs mention {header}"
        );
    }
}
