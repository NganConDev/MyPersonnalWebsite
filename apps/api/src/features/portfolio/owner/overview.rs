//! `GET /owner/portfolio` (T028; design C13): counts per type and state, the next scheduled item
//! and the items with `attention`.

use axum::Json;
use axum::extract::State;
use serde::Serialize;
use utoipa::ToSchema;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;
use uuid::Uuid;

use super::{Owner, internal, titled};
use crate::AppState;
use crate::core::error::{ApiError, Problem};

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new().routes(routes!(portfolio_overview))
}

/// `(type label, registry kind, table, id expression)`; singletons have no uuid.
const TABLES: [(&str, &str, &str, &str); 9] = [
    (
        "profile",
        "profile",
        "profile",
        "'00000000-0000-0000-0000-000000000000'::uuid",
    ),
    (
        "contact",
        "contact_channel",
        "contact_channel",
        "'00000000-0000-0000-0000-000000000000'::uuid",
    ),
    ("social-profiles", "social_profile", "social_profiles", "id"),
    ("experiences", "experience", "experiences", "id"),
    ("education", "education", "education", "id"),
    ("skill-groups", "skill_group", "skill_groups", "id"),
    ("projects", "project", "projects", "id"),
    ("resumes", "resume", "resumes", "id"),
    ("media", "media", "media_assets", "id"),
];

fn union(select: impl Fn(&str, &str, &str, &str) -> String) -> String {
    TABLES
        .iter()
        .map(|(label, kind, table, id)| select(label, kind, table, id))
        .collect::<Vec<_>>()
        .join(" UNION ALL ")
}

#[derive(Debug, Serialize, ToSchema)]
pub struct TypeCount {
    /// The type's path segment, e.g. `projects`.
    #[serde(rename = "type")]
    pub kind: String,
    pub draft: i64,
    pub scheduled: i64,
    pub published: i64,
    pub archived: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ItemRef {
    #[serde(rename = "type")]
    pub kind: String,
    #[schema(value_type = String)]
    pub id: Uuid,
    pub title: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ScheduledItem {
    #[serde(flatten)]
    pub item: ItemRef,
    #[serde(with = "time::serde::rfc3339")]
    #[schema(value_type = String, format = DateTime)]
    pub at: time::OffsetDateTime,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct AttentionItem {
    #[serde(flatten)]
    pub item: ItemRef,
    /// The stored problems (`field`, `locale?`, `code`, `message`).
    #[schema(value_type = Vec<Object>)]
    pub problems: serde_json::Value,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PortfolioOverview {
    pub counts: Vec<TypeCount>,
    pub next_scheduled: Option<ScheduledItem>,
    /// At most 50, oldest change first.
    pub attention: Vec<AttentionItem>,
}

#[utoipa::path(get, path = "/portfolio", operation_id = "getPortfolioOverview", tag = "owner-portfolio",
    responses(
        (status = 200, description = "Counts, next scheduled and attention items", body = PortfolioOverview),
        (status = 401, description = "No valid session", body = Problem, content_type = "application/problem+json"),
        (status = 403, description = "Level check failed", body = Problem, content_type = "application/problem+json"),
        (status = "default", description = "Error", body = Problem, content_type = "application/problem+json"),
    ))]
async fn portfolio_overview(
    State(state): State<AppState>,
    _s: Owner,
) -> Result<Json<PortfolioOverview>, ApiError> {
    let mut conn = state.pool.acquire().await.map_err(internal("acquire"))?;
    // Labels, kinds and tables are the constants above; nothing here is request input.
    let counts_sql = union(|label, _, table, _| {
        format!(
            "SELECT '{label}'::text AS label,
                    count(*) FILTER (WHERE state = 'draft') AS draft,
                    count(*) FILTER (WHERE state = 'scheduled') AS scheduled,
                    count(*) FILTER (WHERE state = 'published') AS published,
                    count(*) FILTER (WHERE state = 'archived') AS archived
             FROM {table}"
        )
    });
    let rows: Vec<(String, i64, i64, i64, i64)> = sqlx::query_as(sqlx::AssertSqlSafe(counts_sql))
        .fetch_all(&mut *conn)
        .await
        .map_err(internal("overview counts"))?;
    let counts = rows
        .into_iter()
        .map(|(kind, draft, scheduled, published, archived)| TypeCount {
            kind,
            draft,
            scheduled,
            published,
            archived,
        })
        .collect();

    let next_sql = format!(
        "SELECT label, kind, id, scheduled_at FROM ({}) s ORDER BY scheduled_at, id LIMIT 1",
        union(|label, kind, table, id| format!(
            "SELECT '{label}'::text AS label, '{kind}'::text AS kind, {id} AS id, scheduled_at
             FROM {table} WHERE state = 'scheduled'"
        ))
    );
    let next: Option<(String, String, Uuid, time::OffsetDateTime)> =
        sqlx::query_as(sqlx::AssertSqlSafe(next_sql))
            .fetch_optional(&mut *conn)
            .await
            .map_err(internal("overview next"))?;
    let next_scheduled = match next {
        Some((label, kind, id, at)) => {
            let title = titled(&mut conn, &state.registry, vec![(kind, id)])
                .await?
                .remove(0)
                .title;
            Some(ScheduledItem {
                item: ItemRef {
                    kind: label,
                    id,
                    title,
                },
                at,
            })
        }
        None => None,
    };

    let attention_sql = format!(
        "SELECT label, kind, id, attention FROM ({}) a ORDER BY updated_at, id LIMIT 50",
        union(|label, kind, table, id| {
            format!(
            "SELECT '{label}'::text AS label, '{kind}'::text AS kind, {id} AS id, attention, updated_at
             FROM {table} WHERE attention <> '[]'::jsonb"
        )
        })
    );
    let rows: Vec<(String, String, Uuid, serde_json::Value)> =
        sqlx::query_as(sqlx::AssertSqlSafe(attention_sql))
            .fetch_all(&mut *conn)
            .await
            .map_err(internal("overview attention"))?;
    let mut attention = Vec::with_capacity(rows.len());
    for (label, kind, id, problems) in rows {
        let title = titled(&mut conn, &state.registry, vec![(kind, id)])
            .await?
            .remove(0)
            .title;
        attention.push(AttentionItem {
            item: ItemRef {
                kind: label,
                id,
                title,
            },
            problems,
        });
    }
    Ok(Json(PortfolioOverview {
        counts,
        next_scheduled,
        attention,
    }))
}
