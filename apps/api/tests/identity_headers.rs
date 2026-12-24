//! Feature 004 US1, T045 [V:C] (R19): every `/auth/*` response, errors included, is `no-store`.
mod common;

use axum::http::StatusCode;
use common::identity::*;
use common::*;
use sqlx::PgPool;

fn assert_no_store(what: &str, r: &Reply) {
    assert_eq!(
        r.headers.get("cache-control").map(|v| v.to_str().unwrap()),
        Some("no-store"),
        "{what}"
    );
    assert_eq!(
        r.headers.get("pragma").map(|v| v.to_str().unwrap()),
        Some("no-cache"),
        "{what}"
    );
}

#[sqlx::test(migrations = false)]
async fn every_auth_response_is_no_store(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    provision(&pool, true).await;
    let mut b = Browser::new(pool.clone(), "203.0.113.9:4000");
    let csrf = b.csrf().await;
    let mut seen = Vec::new();
    seen.push(("csrf 204", b.request("GET", "/auth/csrf", None, None).await));
    seen.push((
        "session 401",
        b.request("GET", "/auth/session", None, None).await,
    ));
    seen.push((
        "sign-in 403",
        b.request(
            "POST",
            "/auth/sign-in",
            Some(serde_json::json!({"username": USERNAME, "password": PASSWORD})),
            None,
        )
        .await,
    ));
    seen.push((
        "sign-in 400",
        b.request(
            "POST",
            "/auth/sign-in",
            Some(serde_json::json!({"x": 1})),
            Some(&csrf),
        )
        .await,
    ));
    seen.push((
        "sign-in 401",
        b.sign_in(USERNAME, "wrong-password-123").await,
    ));
    seen.push(("second-factor 401", b.second_factor("000000", "x").await));
    seen.push((
        "sign-out 401",
        b.request("POST", "/auth/sign-out", None, None).await,
    ));
    seen.push((
        "method 405",
        b.request("DELETE", "/auth/session", None, None).await,
    ));
    let r = b.sign_in(USERNAME, PASSWORD).await;
    assert_eq!(r.status, StatusCode::OK);
    seen.push(("sign-in 200", r));
    let r = b.request("GET", "/auth/session", None, None).await;
    seen.push(("session 401 with challenge", r));
    for (what, r) in &seen {
        assert_no_store(what, r);
    }
    let codes: Vec<_> = seen.iter().map(|(_, r)| r.status.as_u16()).collect();
    assert_eq!(codes, [204, 401, 403, 400, 401, 401, 401, 405, 200, 401]);
}
