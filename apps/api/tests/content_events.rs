//! Feature 005 T040 (backend): `GET /owner/security-events?group=content` keeps the 13 content
//! and media event types (page and cursors), and content events carry `subject {kind, title?}`
//! named through the publishing registry when the page is read.
mod common;

use std::collections::BTreeSet;

use api::features::identity::events::{self, Details, Event, EventType, Outcome};
use api::features::publishing::registry::{ContentKind, Trigger};
use axum::http::StatusCode;
use common::identity::*;
use common::*;
use serde_json::Value;
use sqlx::PgPool;
use uuid::Uuid;

async fn content_event(pool: &PgPool, kind: EventType, about: ContentKind, id: Option<Uuid>) {
    let e = Event::new(kind, Outcome::Success).details(Details {
        kind: Some(about),
        id,
        trigger: Some(Trigger::Owner),
        ..Details::default()
    });
    events::record(pool, &e).await.unwrap();
}

async fn project(admin: &PgPool, title: &str) -> Uuid {
    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO projects (id, slug, title_en, start_month) VALUES ($1, $2, $3, '2025-01-01')",
    )
    .bind(id)
    .bind(format!("p-{}", &id.simple().to_string()[..8]))
    .bind(title)
    .execute(admin)
    .await
    .unwrap();
    id
}

async fn page(b: &mut Browser, q: &str) -> Value {
    let r = b
        .request("GET", &format!("/owner/security-events?{q}"), None, None)
        .await;
    assert_eq!(r.status, StatusCode::OK, "{q}: {}", r.text);
    r.json()
}

#[sqlx::test(migrations = false)]
async fn the_content_group_pages_only_content_events(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    provision(&pool, true).await;
    let mut b = Browser::new(pool.clone(), "203.0.113.40:4000");
    b.sign_in_fully().await; // writes identity events (sign-in) between the content ones
    let p = project(&admin, "Atlas").await;
    for i in 0..7 {
        content_event(
            &pool,
            EventType::ContentPublished,
            ContentKind::Project,
            Some(p),
        )
        .await;
        events::record(&pool, &Event::new(EventType::SignedOut, Outcome::Info))
            .await
            .unwrap();
        if i % 2 == 0 {
            content_event(
                &pool,
                EventType::MediaUploaded,
                ContentKind::Media,
                Some(Uuid::new_v4()),
            )
            .await;
        }
    }
    events::record(
        &pool,
        &Event::new(EventType::ContentImported, Outcome::Success).details(Details {
            count: Some(3),
            trigger: Some(Trigger::Import),
            ..Details::default()
        }),
    )
    .await
    .unwrap();
    let total: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM security_events WHERE event_type::text LIKE 'content_%'
            OR event_type::text LIKE 'media_%'",
    )
    .fetch_one(&admin)
    .await
    .unwrap();
    assert_eq!(total, 7 + 4 + 1);

    // Down with `before`, back up with `after`: only content types, each once, same order.
    let (mut down, mut cursor) = (Vec::new(), None::<String>);
    loop {
        let q = match &cursor {
            None => "group=content&limit=5".to_owned(),
            Some(c) => format!("group=content&limit=5&before={c}"),
        };
        let v = page(&mut b, &q).await;
        for e in v["items"].as_array().unwrap() {
            let t = e["type"].as_str().unwrap();
            assert!(t.starts_with("content_") || t.starts_with("media_"), "{t}");
            down.push(e["id"].as_str().unwrap().to_owned());
        }
        cursor = v["nextCursor"].as_str().map(str::to_owned);
        if cursor.is_none() {
            let mut up = Vec::new();
            let mut prev = v["prevCursor"].as_str().map(str::to_owned);
            up.extend(
                v["items"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .rev()
                    .map(|e| e["id"].as_str().unwrap().to_owned()),
            );
            while let Some(c) = prev {
                let v = page(&mut b, &format!("group=content&limit=5&after={c}")).await;
                up.extend(
                    v["items"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .rev()
                        .map(|e| e["id"].as_str().unwrap().to_owned()),
                );
                prev = v["prevCursor"].as_str().map(str::to_owned);
            }
            up.reverse();
            assert_eq!(up, down, "after retraces before");
            break;
        }
    }
    assert_eq!(down.len() as i64, total);
    assert_eq!(down.iter().collect::<BTreeSet<_>>().len(), down.len());

    // Without the group, identity events are there too.
    let all = page(&mut b, "limit=50").await;
    assert!(
        all["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["type"] == "signed_out")
    );

    for q in ["group=identity", "group=", "group=content&group=content"] {
        let r = b
            .request("GET", &format!("/owner/security-events?{q}"), None, None)
            .await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{q}");
    }
}

#[sqlx::test(migrations = false)]
async fn subjects_are_named_now_and_absent_when_gone(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    provision(&pool, true).await;
    let mut b = Browser::new(pool.clone(), "203.0.113.41:4000");
    b.sign_in_fully().await;
    let kept = project(&admin, "Atlas").await;
    let gone = project(&admin, "Gone").await;
    content_event(
        &pool,
        EventType::ContentPublished,
        ContentKind::Project,
        Some(kept),
    )
    .await;
    content_event(
        &pool,
        EventType::ContentDeleted,
        ContentKind::Project,
        Some(gone),
    )
    .await;
    content_event(
        &pool,
        EventType::ContentPublished,
        ContentKind::Profile,
        None,
    )
    .await;
    sqlx::query("DELETE FROM projects WHERE id = $1")
        .bind(gone)
        .execute(&admin)
        .await
        .unwrap();
    // A rename after the event shows the current title.
    sqlx::query("UPDATE projects SET title_en = 'Atlas renamed' WHERE id = $1")
        .bind(kept)
        .execute(&admin)
        .await
        .unwrap();

    let v = page(&mut b, "group=content").await;
    let items = v["items"].as_array().unwrap();
    let of = |id: Option<Uuid>, t: &str| {
        items
            .iter()
            .find(|e| {
                e["type"] == t
                    && e["details"]["id"].as_str().map(str::to_owned) == id.map(|u| u.to_string())
            })
            .unwrap()
            .clone()
    };
    let k = of(Some(kept), "content_published");
    assert_eq!(
        k["subject"],
        serde_json::json!({"kind": "project", "title": "Atlas renamed"})
    );
    assert_eq!(k["details"]["kind"], "project");
    assert_eq!(k["details"]["trigger"], "owner");
    let g = of(Some(gone), "content_deleted");
    assert_eq!(
        g["subject"],
        serde_json::json!({"kind": "project"}),
        "title absent when gone"
    );
    let p = of(None, "content_published");
    assert_eq!(p["subject"]["kind"], "profile");
    // Identity events carry no subject.
    let all = page(&mut b, "limit=50").await;
    let sign_in = all["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["type"] == "sign_in_succeeded")
        .unwrap();
    assert!(sign_in.get("subject").is_none());
}

#[test]
fn the_content_group_is_exactly_the_r11_types() {
    let names: Vec<String> = EventType::CONTENT.iter().map(|t| t.as_str()).collect();
    assert_eq!(names.len(), 13);
    assert!(
        names
            .iter()
            .all(|n| n.starts_with("content_") || n.starts_with("media_"))
    );
    let all: Vec<String> = EventType::ALL
        .iter()
        .filter(|t| t.is_content())
        .map(|t| t.as_str())
        .collect();
    assert_eq!(all, names);
    assert!(EventType::ALL.iter().filter(|t| !t.is_content()).all(|t| {
        let n = t.as_str();
        !n.starts_with("content_") && !n.starts_with("media_")
    }));
}
