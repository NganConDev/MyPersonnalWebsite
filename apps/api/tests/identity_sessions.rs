//! Feature 004 R3, R7 (T026, first part of T042): the `Session<Level>` extractor. Validation and
//! touch are one conditional update, so expired or revoked sessions are refused immediately and
//! never revived; unsafe methods need the Origin and the session's CSRF token.
mod common;

use api::features::identity::extract::{Session, level};
use api::features::identity::sessions::{self, EndReason, Level};
use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use axum::routing::get;
use common::*;
use sqlx::PgPool;

const ORIGIN: &str = "http://localhost:8080";

async fn probe_enrollment(s: Session<level::Enrollment>) -> String {
    format!("{:?}", s.live.level)
}
async fn probe_full(_: Session<level::Full>) -> &'static str {
    "full"
}
async fn probe_recent(_: Session<level::Recent>) -> &'static str {
    "recent"
}

fn app(pool: PgPool) -> Router {
    let routes = Router::new()
        .route("/enrollment", get(probe_enrollment).post(probe_enrollment))
        .route("/full", get(probe_full).post(probe_full))
        .route("/recent", get(probe_recent))
        .with_state(state(pool));
    with_peer(routes, "203.0.113.9:4000")
}

fn req(method: &str, uri: &str, cookie: Option<&str>) -> axum::http::request::Builder {
    let mut b = Request::builder().method(method).uri(uri);
    if let Some(token) = cookie {
        b = b.header("cookie", format!("nnk_session={token}"));
    }
    b
}

async fn status(app: &Router, r: Request<Body>) -> (StatusCode, String) {
    let res = send(app.clone(), r).await;
    let s = res.status();
    (s, body_text(res).await)
}

/// The owner, provisioned on first use.
async fn owner_id(pool: &PgPool) -> uuid::Uuid {
    match sqlx::query_scalar!("SELECT id FROM owner")
        .fetch_optional(pool)
        .await
        .unwrap()
    {
        Some(id) => id,
        None => common::identity::provision(pool, false).await,
    }
}

async fn issue(pool: &PgPool, level: Level) -> sessions::Issued {
    sessions::create(
        pool,
        owner_id(pool).await,
        level,
        "203.0.113.9",
        "Firefox on Windows",
    )
    .await
    .unwrap()
}

#[sqlx::test(migrations = false)]
async fn missing_malformed_or_unknown_cookies_are_unauthenticated(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    let app = app(pool.clone());
    let unknown = sessions::NewToken::generate().unwrap();
    for cookie in [None, Some("garbage"), Some(unknown.expose())] {
        let (s, body) = status(
            &app,
            req("GET", "/enrollment", cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await;
        assert_eq!(s, StatusCode::UNAUTHORIZED, "{cookie:?}");
        assert!(body.contains("about:blank#unauthenticated"), "{body}");
    }
}

#[sqlx::test(migrations = false)]
async fn levels_are_enforced(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    let app = app(pool.clone());
    let enroll = issue(&pool, Level::Enrollment).await;
    let full = issue(&pool, Level::Full).await;
    let get = |uri, t: &sessions::Issued| {
        req("GET", uri, Some(t.token.expose()))
            .body(Body::empty())
            .unwrap()
    };

    assert_eq!(
        status(&app, get("/enrollment", &enroll)).await.0,
        StatusCode::OK
    );
    let (s, body) = status(&app, get("/full", &enroll)).await;
    assert_eq!(s, StatusCode::FORBIDDEN);
    assert!(body.contains("#enrollment-required"), "{body}");

    assert_eq!(status(&app, get("/full", &full)).await.0, StatusCode::OK);
    let (s, body) = status(&app, get("/recent", &full)).await;
    assert_eq!(s, StatusCode::FORBIDDEN);
    assert!(body.contains("#reauthentication-required"), "{body}");

    sqlx::query!(
        "UPDATE sessions SET reauthenticated_at = now() - interval '4 minutes' WHERE id = $1",
        full.id
    )
    .execute(&admin)
    .await
    .unwrap();
    assert_eq!(status(&app, get("/recent", &full)).await.0, StatusCode::OK);
    sqlx::query!(
        "UPDATE sessions SET reauthenticated_at = now() - interval '6 minutes' WHERE id = $1",
        full.id
    )
    .execute(&admin)
    .await
    .unwrap();
    assert_eq!(
        status(&app, get("/recent", &full)).await.0,
        StatusCode::FORBIDDEN
    );
}

#[sqlx::test(migrations = false)]
async fn revoked_idle_and_absolute_expired_sessions_are_refused_and_not_revived(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    let app = app(pool.clone());
    let get = |t: &sessions::Issued| {
        req("GET", "/full", Some(t.token.expose()))
            .body(Body::empty())
            .unwrap()
    };

    let revoked = issue(&pool, Level::Full).await;
    assert!(
        sessions::revoke(&pool, revoked.id, EndReason::SignOut)
            .await
            .unwrap()
    );
    assert!(
        !sessions::revoke(&pool, revoked.id, EndReason::Revoked)
            .await
            .unwrap(),
        "revoked once"
    );
    assert_eq!(
        status(&app, get(&revoked)).await.0,
        StatusCode::UNAUTHORIZED
    );

    let idle = issue(&pool, Level::Full).await;
    sqlx::query!("UPDATE sessions SET last_seen_at = now() - interval '61 minutes', idle_expires_at = now() - interval '1 minute' WHERE id = $1", idle.id)
        .execute(&admin).await.unwrap();
    assert_eq!(status(&app, get(&idle)).await.0, StatusCode::UNAUTHORIZED);

    let old = issue(&pool, Level::Full).await;
    sqlx::query!("UPDATE sessions SET created_at = now() - interval '13 hours', last_seen_at = now() - interval '2 minutes', absolute_expires_at = now() - interval '1 second', idle_expires_at = now() - interval '1 second' WHERE id = $1", old.id)
        .execute(&admin).await.unwrap();
    assert_eq!(status(&app, get(&old)).await.0, StatusCode::UNAUTHORIZED);

    let row = sqlx::query!(r#"SELECT revoked_at IS NOT NULL AS "revoked!", idle_expires_at < now() AS "idle_past!" FROM sessions WHERE id = $1"#, revoked.id)
        .fetch_one(&admin).await.unwrap();
    assert!(row.revoked, "a refused request never clears revoked_at");
    // A refused request never extends an expired session: since security review F4 the first
    // use after expiry removes it (recording `session_expired`), so it cannot come back.
    for id in [idle.id, old.id] {
        let left = sqlx::query_scalar!(
            r#"SELECT count(*) AS "n!" FROM sessions
               WHERE id = $1 AND idle_expires_at > now() AND absolute_expires_at > now()"#,
            id
        )
        .fetch_one(&admin)
        .await
        .unwrap();
        assert_eq!(
            left, 0,
            "a refused request never extends an expired session"
        );
    }
    assert_eq!(
        status(&app, get(&idle)).await.0,
        StatusCode::UNAUTHORIZED,
        "and it stays refused"
    );
}

#[sqlx::test(migrations = false)]
async fn touch_moves_the_idle_expiry_at_most_once_a_minute_and_never_past_absolute(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    let app = app(pool.clone());
    let s = issue(&pool, Level::Full).await;
    let get = || {
        req("GET", "/full", Some(s.token.expose()))
            .body(Body::empty())
            .unwrap()
    };

    sqlx::query!("UPDATE sessions SET last_seen_at = now() - interval '30 seconds', idle_expires_at = now() + interval '30 minutes' WHERE id = $1", s.id)
        .execute(&admin).await.unwrap();
    assert_eq!(status(&app, get()).await.0, StatusCode::OK);
    let r = sqlx::query!(r#"SELECT idle_expires_at < now() + interval '31 minutes' AS "kept!" FROM sessions WHERE id = $1"#, s.id)
        .fetch_one(&admin).await.unwrap();
    assert!(r.kept, "touched within a minute: unchanged");

    sqlx::query!("UPDATE sessions SET last_seen_at = now() - interval '2 minutes', absolute_expires_at = now() + interval '10 minutes', idle_expires_at = now() + interval '5 minutes' WHERE id = $1", s.id)
        .execute(&admin).await.unwrap();
    assert_eq!(status(&app, get()).await.0, StatusCode::OK);
    let r = sqlx::query!(r#"SELECT idle_expires_at = absolute_expires_at AS "capped!", last_seen_at > now() - interval '5 seconds' AS "seen!" FROM sessions WHERE id = $1"#, s.id)
        .fetch_one(&admin).await.unwrap();
    assert!(r.capped && r.seen);
}

#[sqlx::test(migrations = false)]
async fn enrollment_sessions_last_ten_minutes(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    let s = issue(&pool, Level::Enrollment).await;
    let r = sqlx::query!(r#"SELECT absolute_expires_at - created_at = interval '10 minutes' AS "ten!", idle_expires_at = absolute_expires_at AS "same!" FROM sessions WHERE id = $1"#, s.id)
        .fetch_one(&admin).await.unwrap();
    assert!(r.ten && r.same);
}

#[sqlx::test(migrations = false)]
async fn unsafe_methods_need_origin_and_the_sessions_own_csrf_token(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    let app = app(pool.clone());
    let mine = issue(&pool, Level::Full).await;
    let other = issue(&pool, Level::Full).await;
    let my_csrf = sessions::csrf_token(mine.token.expose());
    let post = |origin: Option<&str>, csrf: Option<&str>, site: Option<&str>| {
        let mut b = req("POST", "/full", Some(mine.token.expose()));
        if let Some(o) = origin {
            b = b.header("origin", o);
        }
        if let Some(c) = csrf {
            b = b.header("x-csrf-token", c);
        }
        if let Some(s) = site {
            b = b.header("sec-fetch-site", s);
        }
        b.body(Body::empty()).unwrap()
    };
    let other_csrf = sessions::csrf_token(other.token.expose());
    let refused = [
        post(Some(ORIGIN), None, None),
        post(Some(ORIGIN), Some("wrong"), None),
        post(Some(ORIGIN), Some(&other_csrf), None),
        post(Some(ORIGIN), Some(mine.token.expose()), None),
        post(None, Some(&my_csrf), None),
        post(Some("https://evil.example"), Some(&my_csrf), None),
        post(Some(ORIGIN), Some(&my_csrf), Some("cross-site")),
        post(Some(ORIGIN), Some(&my_csrf), Some("same-site")),
    ];
    let n = refused.len() as i64;
    for r in refused {
        let (s, body) = status(&app, r).await;
        assert_eq!(s, StatusCode::FORBIDDEN, "{body}");
        assert!(body.contains("about:blank#csrf"), "{body}");
    }
    let events = sqlx::query_scalar!(r#"SELECT count(*) AS "n!" FROM security_events WHERE event_type = 'csrf_rejected' AND session_id = $1 AND source = '203.0.113.9'"#, mine.id)
        .fetch_one(&admin).await.unwrap();
    assert_eq!(events, n);

    assert_eq!(
        status(
            &app,
            post(Some(ORIGIN), Some(&my_csrf), Some("same-origin"))
        )
        .await
        .0,
        StatusCode::OK
    );
    assert_eq!(
        status(&app, post(Some(ORIGIN), Some(&my_csrf), None))
            .await
            .0,
        StatusCode::OK
    );
}

// --- T042 through the routes --------------------------------------------------------------------

mod flows {
    use super::common::identity::*;
    use super::common::runtime_pool;
    use axum::http::StatusCode;
    use sqlx::PgPool;

    #[sqlx::test(migrations = false)]
    async fn sign_out_ends_the_session_server_side(admin: PgPool) {
        let pool = runtime_pool(&admin).await;
        provision(&pool, true).await;
        let mut b = Browser::new(pool.clone(), "203.0.113.9:4000");
        let csrf = b.sign_in_fully().await;
        let old = b.jar["nnk_session"].clone();

        let r = b.request("POST", "/auth/sign-out", None, Some(&csrf)).await;
        assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.text);
        assert!(
            r.set_cookies()
                .iter()
                .any(|c| c.starts_with("nnk_session=;") && c.contains("Max-Age=0"))
        );

        // The old cookie, replayed, is refused: the row is revoked, not just the cookie cleared.
        b.jar.insert("nnk_session".into(), old);
        let r = b.request("GET", "/auth/session", None, None).await;
        assert_eq!(r.status, StatusCode::UNAUTHORIZED);
        let reason = sqlx::query_scalar!(r#"SELECT revoked_reason::text AS "r!" FROM sessions"#)
            .fetch_one(&admin)
            .await
            .unwrap();
        assert_eq!(reason, "sign_out");
    }

    #[sqlx::test(migrations = false)]
    async fn a_pre_sign_in_identifier_is_refused(admin: PgPool) {
        let pool = runtime_pool(&admin).await;
        provision(&pool, true).await;
        let mut b = Browser::new(pool.clone(), "203.0.113.9:4000");
        let pre = b.csrf().await;
        // Fixation: a value the attacker chose (the pre-sign-in token) is never a session.
        b.jar.insert("nnk_session".into(), pre.clone());
        assert_eq!(
            b.request("GET", "/auth/session", None, None).await.status,
            StatusCode::UNAUTHORIZED
        );
        // After signing in, the session token is new.
        b.jar.remove("nnk_session");
        b.sign_in_fully().await;
        assert_ne!(b.jar["nnk_session"], pre);
    }

    #[sqlx::test(migrations = false)]
    async fn a_request_racing_a_revocation_cannot_revive_it(admin: PgPool) {
        let pool = runtime_pool(&admin).await;
        provision(&pool, true).await;
        let mut b = Browser::new(pool.clone(), "203.0.113.9:4000");
        let csrf = b.sign_in_fully().await;
        let mut readers = Vec::new();
        for _ in 0..10 {
            let mut c = b.clone();
            readers.push(tokio::spawn(async move {
                c.request("GET", "/auth/session", None, None).await.status
            }));
        }
        let out = b.request("POST", "/auth/sign-out", None, Some(&csrf)).await;
        assert_eq!(out.status, StatusCode::NO_CONTENT);
        for r in readers {
            let s = r.await.unwrap();
            assert!(s == StatusCode::OK || s == StatusCode::UNAUTHORIZED, "{s}");
        }
        let revoked = sqlx::query_scalar!(r#"SELECT revoked_at IS NOT NULL AS "r!" FROM sessions"#)
            .fetch_one(&admin)
            .await
            .unwrap();
        assert!(revoked, "still revoked after every racing read");
    }
}

// --- T065 [V:B] (US4): GET /owner/sessions, DELETE /owner/sessions/{id}, revoke-others ------------

mod owner_routes {
    use super::common::identity::*;
    use super::common::runtime_pool;
    use api::features::identity::sessions::{self, Level};
    use axum::http::StatusCode;
    use sqlx::PgPool;

    /// A second full session of the owner, in another browser; returns it and its CSRF token.
    async fn another(
        pool: &PgPool,
        owner: uuid::Uuid,
        peer: &str,
    ) -> (Browser, String, uuid::Uuid) {
        let s = sessions::create(pool, owner, Level::Full, "198.51.100.7", "Firefox on Linux")
            .await
            .unwrap();
        let mut b = Browser::new(pool.clone(), peer);
        b.jar
            .insert("nnk_session".into(), s.token.expose().to_owned());
        (b, sessions::csrf_token(s.token.expose()), s.id)
    }

    async fn reason(admin: &PgPool, id: uuid::Uuid) -> Option<String> {
        sqlx::query_scalar!(
            r#"SELECT revoked_reason::text AS "r" FROM sessions WHERE id = $1"#,
            id
        )
        .fetch_one(admin)
        .await
        .unwrap()
    }

    #[sqlx::test(migrations = false)]
    async fn the_current_session_is_listed_first_with_no_secrets(admin: PgPool) {
        let pool = runtime_pool(&admin).await;
        let owner = provision(&pool, true).await;
        let (_other, _, other_id) = another(&pool, owner, "198.51.100.7:4000").await;
        let mut b = Browser::new(pool.clone(), "203.0.113.9:4000");
        b.sign_in_fully().await;

        let r = b.request("GET", "/owner/sessions", None, None).await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.text);
        let list = r.json();
        let list = list.as_array().unwrap();
        assert_eq!(list.len(), 2);
        assert_eq!(list[0]["current"], true);
        assert_eq!(list[1]["current"], false);
        assert_eq!(list[1]["id"], other_id.to_string());
        assert_eq!(list[1]["browser"], "Firefox on Linux");
        for s in list {
            let keys: Vec<_> = s.as_object().unwrap().keys().cloned().collect();
            assert_eq!(
                keys,
                [
                    "browser",
                    "createdAt",
                    "current",
                    "id",
                    "lastSeenAt",
                    "source"
                ]
            );
        }
        assert_eq!(r.headers["cache-control"], "no-store");
    }

    #[sqlx::test(migrations = false)]
    async fn a_revoked_session_is_refused_on_its_next_request(admin: PgPool) {
        let pool = runtime_pool(&admin).await;
        let owner = provision(&pool, true).await;
        let (mut other, _, other_id) = another(&pool, owner, "198.51.100.7:4000").await;
        let mut b = Browser::new(pool.clone(), "203.0.113.9:4000");
        let csrf = b.sign_in_fully().await;

        let r = b
            .request(
                "DELETE",
                &format!("/owner/sessions/{other_id}"),
                None,
                Some(&csrf),
            )
            .await;
        assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.text);
        // The revoker keeps its cookie; only the current session's revocation clears it.
        assert!(r.set_cookies().is_empty());
        assert_eq!(
            other
                .request("GET", "/auth/session", None, None)
                .await
                .status,
            StatusCode::UNAUTHORIZED
        );
        assert_eq!(reason(&admin, other_id).await.as_deref(), Some("revoked"));
        // Already ended: 404, and nothing changes.
        let again = b
            .request(
                "DELETE",
                &format!("/owner/sessions/{other_id}"),
                None,
                Some(&csrf),
            )
            .await;
        assert_eq!(again.status, StatusCode::NOT_FOUND);
    }

    #[sqlx::test(migrations = false)]
    async fn revoking_the_current_session_clears_its_cookie(admin: PgPool) {
        let pool = runtime_pool(&admin).await;
        provision(&pool, true).await;
        let mut b = Browser::new(pool.clone(), "203.0.113.9:4000");
        let csrf = b.sign_in_fully().await;
        let me = b.request("GET", "/owner/sessions", None, None).await.json()[0]["id"]
            .as_str()
            .unwrap()
            .to_owned();
        let r = b
            .request(
                "DELETE",
                &format!("/owner/sessions/{me}"),
                None,
                Some(&csrf),
            )
            .await;
        assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.text);
        assert!(
            r.set_cookies()
                .iter()
                .any(|c| c.starts_with("nnk_session=;") && c.contains("Max-Age=0"))
        );
        assert_eq!(
            b.request("GET", "/auth/session", None, None).await.status,
            StatusCode::UNAUTHORIZED
        );
    }

    #[sqlx::test(migrations = false)]
    async fn revoke_others_keeps_only_the_current_session(admin: PgPool) {
        let pool = runtime_pool(&admin).await;
        let owner = provision(&pool, true).await;
        let (_, _, a) = another(&pool, owner, "198.51.100.7:4000").await;
        let (_, _, c) = another(&pool, owner, "198.51.100.8:4000").await;
        let mut b = Browser::new(pool.clone(), "203.0.113.9:4000");
        let csrf = b.sign_in_fully().await;

        let r = b
            .request("POST", "/owner/sessions/revoke-others", None, Some(&csrf))
            .await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.text);
        assert_eq!(r.json()["revokedSessions"], 2);
        let list = b.request("GET", "/owner/sessions", None, None).await.json();
        assert_eq!(list.as_array().unwrap().len(), 1);
        assert_eq!(list[0]["current"], true);
        assert_eq!(reason(&admin, a).await.as_deref(), Some("revoke_others"));
        assert_eq!(reason(&admin, c).await.as_deref(), Some("revoke_others"));
        let events = sqlx::query_scalar!(
            r#"SELECT (details->>'count')::int AS "n" FROM security_events
               WHERE event_type = 'other_sessions_revoked'"#
        )
        .fetch_all(&admin)
        .await
        .unwrap();
        assert_eq!(events, [Some(2)]);
    }

    #[sqlx::test(migrations = false)]
    async fn unknown_or_malformed_ids_are_not_found(admin: PgPool) {
        let pool = runtime_pool(&admin).await;
        provision(&pool, true).await;
        let mut b = Browser::new(pool.clone(), "203.0.113.9:4000");
        let csrf = b.sign_in_fully().await;
        for id in [uuid::Uuid::new_v4().to_string(), "not-a-uuid".to_owned()] {
            let r = b
                .request(
                    "DELETE",
                    &format!("/owner/sessions/{id}"),
                    None,
                    Some(&csrf),
                )
                .await;
            assert_eq!(r.status, StatusCode::NOT_FOUND, "{id}: {}", r.text);
        }
    }

    #[sqlx::test(migrations = false)]
    async fn csrf_is_enforced_on_delete_and_post(admin: PgPool) {
        let pool = runtime_pool(&admin).await;
        let owner = provision(&pool, true).await;
        let (_, _, other_id) = another(&pool, owner, "198.51.100.7:4000").await;
        let mut b = Browser::new(pool.clone(), "203.0.113.9:4000");
        let csrf = b.sign_in_fully().await;
        let del = format!("/owner/sessions/{other_id}");

        for token in [None, Some("forged")] {
            assert_eq!(
                b.request("DELETE", &del, None, token).await.status,
                StatusCode::FORBIDDEN
            );
            let r = b
                .request("POST", "/owner/sessions/revoke-others", None, token)
                .await;
            assert_eq!(r.status, StatusCode::FORBIDDEN);
        }
        // A right token from a foreign Origin is refused too.
        b.origin = Some("https://evil.example".into());
        assert_eq!(
            b.request("DELETE", &del, None, Some(&csrf)).await.status,
            StatusCode::FORBIDDEN
        );
        assert_eq!(reason(&admin, other_id).await, None, "nothing was revoked");
    }
}
