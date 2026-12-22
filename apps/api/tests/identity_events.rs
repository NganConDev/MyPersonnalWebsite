//! Feature 004 US7, T082 [V:B,G]: security events are recorded once per trigger, page stably
//! over DM `security_events.occurred_at` and `security_events.id`, and never hold a secret.
mod common;

use std::collections::BTreeSet;

use api::features::identity::events::{self, Cursor, Event, EventType, Outcome};
use api::features::identity::sessions::{self, Level};
use axum::http::StatusCode;
use common::identity::*;
use common::*;
use sqlx::PgPool;

/// RFC 4648 base32 without padding, as the setup key shows the secret.
fn base32(bytes: &[u8]) -> String {
    const A: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
    let (mut out, mut buf, mut bits) = (String::new(), 0u32, 0u32);
    for &b in bytes {
        buf = (buf << 8) | u32::from(b);
        bits += 8;
        while bits >= 5 {
            out.push(A[((buf >> (bits - 5)) & 31) as usize] as char);
            bits -= 5;
        }
    }
    if bits > 0 {
        out.push(A[((buf << (5 - bits)) & 31) as usize] as char);
    }
    out
}

async fn count(admin: &PgPool, kind: &str) -> i64 {
    sqlx::query_scalar!(
        r#"SELECT count(*) AS "n!" FROM security_events WHERE event_type::text = $1"#,
        kind
    )
    .fetch_one(admin)
    .await
    .unwrap()
}

/// Walks every page with `limit`, older first, then back with `after`; returns both id lists.
async fn walk(b: &mut Browser, limit: u32) -> (Vec<String>, Vec<String>) {
    let mut down = Vec::new();
    let mut cursor: Option<String> = None;
    let last_page = loop {
        let q = match &cursor {
            None => format!("/owner/security-events?limit={limit}"),
            Some(c) => format!("/owner/security-events?limit={limit}&before={c}"),
        };
        let r = b.request("GET", &q, None, None).await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.text);
        let page = r.json();
        let items = page["items"].as_array().unwrap();
        assert!(items.len() <= limit as usize);
        down.extend(items.iter().map(|e| e["id"].as_str().unwrap().to_owned()));
        cursor = page["nextCursor"].as_str().map(str::to_owned);
        if cursor.is_none() {
            break page;
        }
    };
    // Back up from the oldest page with `after`.
    let mut up = Vec::new();
    let mut prev = last_page["prevCursor"].as_str().map(str::to_owned);
    let oldest: Vec<String> = last_page["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["id"].as_str().unwrap().to_owned())
        .collect();
    up.extend(oldest.into_iter().rev());
    while let Some(c) = prev {
        let r = b
            .request(
                "GET",
                &format!("/owner/security-events?limit={limit}&after={c}"),
                None,
                None,
            )
            .await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.text);
        let page = r.json();
        up.extend(
            page["items"]
                .as_array()
                .unwrap()
                .iter()
                .rev()
                .map(|e| e["id"].as_str().unwrap().to_owned()),
        );
        prev = page["prevCursor"].as_str().map(str::to_owned);
    }
    up.reverse();
    (down, up)
}

#[sqlx::test(migrations = false)]
async fn keyset_paging_is_stable_in_both_directions_even_with_equal_times(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    provision(&pool, true).await;
    // 60 events in one transaction share one `now()`: only the id orders them.
    let mut tx = pool.begin().await.unwrap();
    for _ in 0..60 {
        events::record(
            &mut *tx,
            &Event::new(EventType::ThrottleCleared, Outcome::Info),
        )
        .await
        .unwrap();
    }
    tx.commit().await.unwrap();
    let mut b = Browser::new(pool.clone(), "203.0.113.9:4000");
    b.sign_in_fully().await;
    let total = sqlx::query_scalar!(r#"SELECT count(*) AS "n!" FROM security_events"#)
        .fetch_one(&admin)
        .await
        .unwrap();

    for limit in [25, 7, 50] {
        let (down, up) = walk(&mut b, limit).await;
        assert_eq!(down.len() as i64, total, "limit {limit}: every event once");
        assert_eq!(
            down.iter().collect::<BTreeSet<_>>().len(),
            down.len(),
            "no duplicates"
        );
        assert_eq!(down, up, "limit {limit}: Newer retraces Older exactly");
        // Newest first: ids only decrease (one transaction, equal times).
        let ids: Vec<i64> = down.iter().map(|s| s.parse().unwrap()).collect();
        assert!(ids.windows(2).all(|w| w[0] > w[1]), "{ids:?}");
    }
    // The first page has no newer page.
    let first = b
        .request("GET", "/owner/security-events", None, None)
        .await
        .json();
    assert!(first.get("prevCursor").is_none());
    assert_eq!(first["items"].as_array().unwrap().len(), 25);
}

#[sqlx::test(migrations = false)]
async fn malformed_queries_are_refused(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    provision(&pool, true).await;
    let mut b = Browser::new(pool.clone(), "203.0.113.9:4000");
    b.sign_in_fully().await;
    let ok = Cursor {
        at: time::OffsetDateTime::now_utc(),
        id: 1,
    }
    .encode();
    for q in [
        "limit=51".to_owned(),
        "limit=0".to_owned(),
        "limit=-1".to_owned(),
        "limit=ten".to_owned(),
        "limit=25&limit=25".to_owned(),
        "before=abc".to_owned(),
        "before=1.2.3".to_owned(),
        "before=-5.1".to_owned(),
        format!("before={ok}&after={ok}"),
        "sort=asc".to_owned(),
        "before".to_owned(),
    ] {
        let r = b
            .request("GET", &format!("/owner/security-events?{q}"), None, None)
            .await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{q}: {}", r.text);
    }
    let r = b
        .request(
            "GET",
            &format!("/owner/security-events?limit=50&before={ok}"),
            None,
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
}

#[sqlx::test(migrations = false)]
async fn each_trigger_records_its_event_once(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    let owner = provision(&pool, true).await;
    let mut b = Browser::new(pool.clone(), "203.0.113.9:4000");

    // password_failed, then a successful sign-in.
    let r = b.sign_in(USERNAME, "wrong-password-123").await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    let r = b.sign_in(USERNAME, PASSWORD).await;
    let challenge = r.json()["csrfToken"].as_str().unwrap().to_owned();
    // code_failed (password right, code wrong), then sign_in_succeeded.
    let r = b.second_factor(&wrong_code(), &challenge).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    let r = b.second_factor(&code(0), &challenge).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    let csrf = b.session_csrf().await;

    // csrf_rejected, session_revoked, other_sessions_revoked, signed_out.
    assert_eq!(
        b.request(
            "POST",
            "/owner/sessions/revoke-others",
            None,
            Some("forged")
        )
        .await
        .status,
        StatusCode::FORBIDDEN
    );
    let other = sessions::create(&pool, owner, Level::Full, "198.51.100.7", "Other")
        .await
        .unwrap();
    let r = b
        .request(
            "DELETE",
            &format!("/owner/sessions/{}", other.id),
            None,
            Some(&csrf),
        )
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    sessions::create(&pool, owner, Level::Full, "198.51.100.8", "Other")
        .await
        .unwrap();
    let r = b
        .request("POST", "/owner/sessions/revoke-others", None, Some(&csrf))
        .await;
    assert_eq!(r.status, StatusCode::OK);
    let r = b.request("POST", "/auth/sign-out", None, Some(&csrf)).await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);

    for kind in [
        "password_failed",
        "password_verified_code_failed",
        "sign_in_succeeded",
        "csrf_rejected",
        "session_revoked",
        "other_sessions_revoked",
        "signed_out",
    ] {
        assert_eq!(count(&admin, kind).await, 1, "{kind}");
    }
}

#[sqlx::test(migrations = false)]
async fn events_never_hold_or_show_a_secret(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    provision(&pool, true).await;
    let mut b = Browser::new(pool.clone(), "203.0.113.9:4000");
    let r = b.sign_in(USERNAME, PASSWORD).await;
    let challenge = r.json()["csrfToken"].as_str().unwrap().to_owned();
    let used = code(0);
    b.second_factor(&used, &challenge).await;
    let csrf = b.session_csrf().await;
    let token = b.jar["nnk_session"].clone();
    b.request(
        "POST",
        "/owner/sessions/revoke-others",
        None,
        Some("forged"),
    )
    .await;

    let stored: Vec<String> = sqlx::query_scalar!(
        r#"SELECT concat_ws('|', event_type::text, outcome::text, source, browser, details::text) AS "row!"
           FROM security_events"#
    )
    .fetch_all(&admin)
    .await
    .unwrap();
    let served = b
        .request("GET", "/owner/security-events?limit=50", None, None)
        .await
        .text;
    let secret_b32 = base32(SECRET);
    for haystack in stored.iter().chain(std::iter::once(&served)) {
        for needle in [PASSWORD, &token, &csrf, &challenge, &secret_b32, "forged"] {
            assert!(
                !haystack.contains(needle),
                "a secret leaked into {haystack}"
            );
        }
    }
    // A used code is six digits: only the stored rows are checked, since served timestamps carry
    // fractional seconds that could match by chance.
    for row in &stored {
        assert!(!row.contains(&used), "the code leaked into {row}");
    }
}
