//! Feature 005 T014 (R3, FR-004, FR-031): scheduled publishing against a real database.
mod common;

use api::features::portfolio;
use api::features::publishing::registry::ContentKind;
use api::features::publishing::scheduler::{Run, run_once};
use common::*;
use serde_json::Value;
use sqlx::PgPool;
use uuid::Uuid;

/// A scheduled skill group; `complete` decides whether both locales are filled.
async fn scheduled_group(admin: &PgPool, due: &str, complete: bool) -> Uuid {
    let id = Uuid::new_v4();
    sqlx::query(
        r#"INSERT INTO skill_groups (id, area_en, area_vi, state, scheduled_at)
           VALUES ($1, 'Backend', $2, 'scheduled', now() + $3::interval)"#,
    )
    .bind(id)
    .bind(complete.then_some("Phía máy chủ"))
    .bind(due)
    .execute(admin)
    .await
    .unwrap();
    id
}

async fn row(admin: &PgPool, id: Uuid) -> (String, Option<String>, Value, i32) {
    sqlx::query_as(
        r#"SELECT state::text, published_at::text, attention, version
           FROM skill_groups WHERE id = $1"#,
    )
    .bind(id)
    .fetch_one(admin)
    .await
    .unwrap()
}

async fn events(admin: &PgPool, kind: &str) -> Vec<Value> {
    sqlx::query_scalar(
        "SELECT details FROM security_events WHERE event_type = $1::security_event_type
         ORDER BY occurred_at",
    )
    .bind(kind)
    .fetch_all(admin)
    .await
    .unwrap()
}

#[sqlx::test(migrations = false)]
async fn due_rows_publish_once_with_a_schedule_trigger(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    let registry = portfolio::registry();
    let due = scheduled_group(&admin, "-1 second", true).await;
    let later = scheduled_group(&admin, "1 hour", true).await;

    assert_eq!(
        run_once(&pool, &registry).await.unwrap(),
        Run::Done {
            published: 1,
            failed: 0
        }
    );
    let (state, published_at, attention, version) = row(&admin, due).await;
    assert_eq!(state, "published");
    assert!(published_at.is_some());
    assert_eq!(attention, serde_json::json!([]));
    assert_eq!(version, 2);
    assert_eq!(row(&admin, later).await.0, "scheduled");

    let published = events(&admin, "content_published").await;
    assert_eq!(
        published,
        vec![
            serde_json::json!({"kind": "skill_group", "id": due.to_string(), "trigger": "schedule"})
        ]
    );

    // Nothing more is due: a second pass changes nothing and records nothing.
    assert_eq!(
        run_once(&pool, &registry).await.unwrap(),
        Run::Done {
            published: 0,
            failed: 0
        }
    );
    assert_eq!(events(&admin, "content_published").await.len(), 1);

    // The registry names the row for the audit view; a gone row is None.
    let mut conn = pool.acquire().await.unwrap();
    assert_eq!(
        registry
            .describe(&mut conn, ContentKind::SkillGroup, Some(due))
            .await
            .unwrap()
            .as_deref(),
        Some("Backend")
    );
    assert_eq!(
        registry
            .describe(&mut conn, ContentKind::SkillGroup, Some(Uuid::new_v4()))
            .await
            .unwrap(),
        None
    );
}

#[sqlx::test(migrations = false)]
async fn an_invalid_row_returns_to_draft_with_attention(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    let id = scheduled_group(&admin, "-1 minute", false).await;
    assert_eq!(
        run_once(&pool, &portfolio::registry()).await.unwrap(),
        Run::Done {
            published: 0,
            failed: 1
        }
    );
    let (state, published_at, attention, _) = row(&admin, id).await;
    assert_eq!(state, "draft");
    assert_eq!(published_at, None);
    assert_eq!(attention[0]["field"], "area");
    assert_eq!(attention[0]["locale"], "vi");
    assert_eq!(attention[0]["code"], "missing-locale");
    let failed = events(&admin, "content_schedule_failed").await;
    assert_eq!(failed.len(), 1);
    assert_eq!(failed[0]["trigger"], "schedule");
    assert!(events(&admin, "content_published").await.is_empty());
}

#[sqlx::test(migrations = false)]
async fn concurrent_runners_publish_each_row_once(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    let mut ids = Vec::new();
    for _ in 0..5 {
        ids.push(scheduled_group(&admin, "-1 second", true).await);
    }
    let registry = portfolio::registry();
    let (a, b) = tokio::join!(run_once(&pool, &registry), run_once(&pool, &registry));
    let total = [a.unwrap(), b.unwrap()]
        .iter()
        .map(|r| match r {
            Run::Done { published, .. } => *published,
            Run::Skipped => 0,
        })
        .sum::<usize>();
    assert_eq!(total, 5);
    assert_eq!(events(&admin, "content_published").await.len(), 5);
    for id in ids {
        assert_eq!(row(&admin, id).await.0, "published");
    }
}

#[sqlx::test(migrations = false)]
async fn a_cancelled_schedule_is_left_alone(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    let id = scheduled_group(&admin, "-1 second", true).await;
    sqlx::query("UPDATE skill_groups SET state = 'draft', scheduled_at = NULL WHERE id = $1")
        .bind(id)
        .execute(&admin)
        .await
        .unwrap();
    run_once(&pool, &portfolio::registry()).await.unwrap();
    assert_eq!(row(&admin, id).await.0, "draft");
}
