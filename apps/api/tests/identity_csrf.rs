//! Feature 004 US1, T045 [V:C] (FR-018, research R7): the pre-sign-in double-submit token and
//! the challenge token, with every case of T024.
mod common;

use axum::http::StatusCode;
use common::identity::*;
use common::*;
use serde_json::json;
use sqlx::PgPool;

fn creds() -> serde_json::Value {
    json!({ "username": USERNAME, "password": PASSWORD })
}

async fn expect_csrf(
    b: &mut Browser,
    path: &str,
    body: serde_json::Value,
    csrf: Option<&str>,
    site: Option<&str>,
) {
    let mut c = b.clone();
    let r = if let Some(s) = site {
        // Sec-Fetch-Site needs a raw request.
        use axum::body::Body;
        let mut req = axum::http::Request::post(format!("/api/v1{path}"))
            .header("content-type", "application/json")
            .header("origin", ORIGIN)
            .header("sec-fetch-site", s)
            .header(
                "cookie",
                c.jar
                    .iter()
                    .map(|(k, v)| format!("{k}={v}"))
                    .collect::<Vec<_>>()
                    .join("; "),
            );
        if let Some(t) = csrf {
            req = req.header("x-csrf-token", t);
        }
        let res = send(
            c.app.clone(),
            req.body(Body::from(body.to_string())).unwrap(),
        )
        .await;
        (res.status(), body_text(res).await)
    } else {
        let r = c.request("POST", path, Some(body), csrf).await;
        (r.status, r.text)
    };
    assert_eq!(
        r.0,
        StatusCode::FORBIDDEN,
        "{path} {csrf:?} {site:?}: {}",
        r.1
    );
    assert!(r.1.contains("about:blank#csrf"), "{}", r.1);
}

#[sqlx::test(migrations = false)]
async fn sign_in_requires_the_double_submit_token_and_origin(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    provision(&pool, true).await;
    let mut b = Browser::new(pool.clone(), "203.0.113.9:4000");
    let token = b.csrf().await;
    let other = Browser::new(pool.clone(), "203.0.113.9:4000").csrf().await;

    expect_csrf(&mut b, "/auth/sign-in", creds(), None, None).await;
    expect_csrf(&mut b, "/auth/sign-in", creds(), Some("wrong"), None).await;
    expect_csrf(&mut b, "/auth/sign-in", creds(), Some(&other), None).await;
    expect_csrf(
        &mut b,
        "/auth/sign-in",
        creds(),
        Some(&token),
        Some("cross-site"),
    )
    .await;
    let mut no_cookie = b.clone();
    no_cookie.jar.clear();
    expect_csrf(&mut no_cookie, "/auth/sign-in", creds(), Some(&token), None).await;
    let mut no_origin = b.clone();
    no_origin.origin = None;
    expect_csrf(&mut no_origin, "/auth/sign-in", creds(), Some(&token), None).await;
    let mut foreign = b.clone();
    foreign.origin = Some("https://evil.example".into());
    expect_csrf(&mut foreign, "/auth/sign-in", creds(), Some(&token), None).await;

    let n = sqlx::query_scalar!(
        r#"SELECT count(*) AS "n!" FROM security_events WHERE event_type = 'csrf_rejected'"#
    )
    .fetch_one(&admin)
    .await
    .unwrap();
    // Seven refusals from one source, one event per window (security review F1).
    assert_eq!(n, 1);
    // Refused before any credential work: nothing reserved (only the event cap is counted).
    let reserved = sqlx::query_scalar!(
        r#"SELECT count(*) AS "n!" FROM auth_throttle WHERE scope_key NOT LIKE 'src:evt:%'"#
    )
    .fetch_one(&admin)
    .await
    .unwrap();
    assert_eq!(reserved, 0);

    let r = b
        .request("POST", "/auth/sign-in", Some(creds()), Some(&token))
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
}

#[sqlx::test(migrations = false)]
async fn the_code_step_requires_the_challenges_own_token(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    provision(&pool, true).await;
    let mut b = Browser::new(pool.clone(), "203.0.113.9:4000");
    let r = b.sign_in(USERNAME, PASSWORD).await;
    let csrf = r.json()["csrfToken"].as_str().unwrap().to_owned();
    let mut other = Browser::new(pool.clone(), "203.0.113.10:4000");
    let other_csrf = other.sign_in(USERNAME, PASSWORD).await.json()["csrfToken"]
        .as_str()
        .unwrap()
        .to_owned();
    let pre = b.csrf().await;
    let body = || json!({ "code": code(0) });

    expect_csrf(&mut b, "/auth/second-factor", body(), None, None).await;
    expect_csrf(&mut b, "/auth/second-factor", body(), Some("wrong"), None).await;
    expect_csrf(
        &mut b,
        "/auth/second-factor",
        body(),
        Some(&other_csrf),
        None,
    )
    .await;
    expect_csrf(&mut b, "/auth/second-factor", body(), Some(&pre), None).await;
    expect_csrf(
        &mut b,
        "/auth/second-factor",
        body(),
        Some(&csrf),
        Some("same-site"),
    )
    .await;
    let mut no_origin = b.clone();
    no_origin.origin = None;
    expect_csrf(
        &mut no_origin,
        "/auth/second-factor",
        body(),
        Some(&csrf),
        None,
    )
    .await;
    let mut foreign = b.clone();
    foreign.origin = Some("https://evil.example".into());
    expect_csrf(
        &mut foreign,
        "/auth/second-factor",
        body(),
        Some(&csrf),
        None,
    )
    .await;

    let attempts = sqlx::query_scalar!("SELECT max(attempts) FROM auth_challenges")
        .fetch_one(&admin)
        .await
        .unwrap();
    assert_eq!(attempts, Some(0), "refusals spend no challenge attempt");
    assert_eq!(
        b.second_factor(&code(0), &csrf).await.status,
        StatusCode::OK
    );
}
