//! Publication transitions, visibility and order (T027; data model § State transitions).
//!
//! `POST /owner/{type}/{id}/{publish|unpublish|schedule|cancel-schedule|archive|restore}`,
//! `POST /owner/{profile|contact}/{publish|unpublish}`, `PUT /owner/{type}/{id}/visibility`,
//! and `PUT /owner/{profile|contact}/visibility`. Order routes are per type (see `crud!`). `{type}` is a path
//! segment mapped to a code-constant table; anything else is `404`.

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::PgConnection;
use time::OffsetDateTime;
use utoipa::ToSchema;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;
use uuid::Uuid;

use super::{Owner, begin, commit, decode, internal, parse_id, record};
use crate::AppState;
use crate::core::error::{ApiError, Problem};
use crate::features::identity::events::EventType;
use crate::features::portfolio::validation::{self, SINGLETON_OWNER};
use crate::features::publishing::model::Outcome as Moved;
use crate::features::publishing::registry::ContentKind;
use crate::features::publishing::{Action, Kind, State as PublishState, Visibility, transition};

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(publish))
        .routes(routes!(unpublish))
        .routes(routes!(schedule))
        .routes(routes!(cancel_schedule))
        .routes(routes!(archive))
        .routes(routes!(restore))
        .routes(routes!(publish_singleton))
        .routes(routes!(unpublish_singleton))
        .routes(routes!(set_visibility))
        .routes(routes!(set_singleton_visibility))
}

/// A list type's path segment → kind and table.
fn item_type(segment: &str) -> Option<(ContentKind, &'static str)> {
    Some(match segment {
        "social-profiles" => (ContentKind::SocialProfile, "social_profiles"),
        "experiences" => (ContentKind::Experience, "experiences"),
        "education" => (ContentKind::Education, "education"),
        "skill-groups" => (ContentKind::SkillGroup, "skill_groups"),
        "projects" => (ContentKind::Project, "projects"),
        "resumes" => (ContentKind::Resume, "resumes"),
        "media" => (ContentKind::Media, "media_assets"),
        _ => return None,
    })
}

fn singleton_type(segment: &str) -> Option<(ContentKind, &'static str)> {
    Some(match segment {
        "profile" => (ContentKind::Profile, "profile"),
        "contact" => (ContentKind::ContactChannel, "contact_channel"),
        _ => return None,
    })
}

/// Which row a transition targets. Singletons are `id = 1`; the uuid bind is unused for them.
#[derive(Clone, Copy)]
struct Target {
    kind: ContentKind,
    table: &'static str,
    id: Uuid,
    singleton: bool,
}

impl Target {
    fn item(segment: &str, id: &str) -> Result<Self, ApiError> {
        let (kind, table) = item_type(segment).ok_or(ApiError::NotFound)?;
        Ok(Self {
            kind,
            table,
            id: parse_id(id)?,
            singleton: false,
        })
    }
    fn singleton(segment: &str) -> Result<Self, ApiError> {
        let (kind, table) = singleton_type(segment).ok_or(ApiError::NotFound)?;
        Ok(Self {
            kind,
            table,
            id: SINGLETON_OWNER,
            singleton: true,
        })
    }
    fn filter(&self) -> &'static str {
        if self.singleton {
            "id = 1 AND $1::uuid IS NOT NULL"
        } else {
            "id = $1"
        }
    }
    fn event_id(&self) -> Option<Uuid> {
        (!self.singleton).then_some(self.id)
    }
}

/// Body of every transition.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TransitionInput {
    pub version: i32,
    /// Also set the visibility in the same step.
    pub visibility: Option<Visibility>,
    /// Publish: also publish (as public) the draft images the item uses. Default `true`.
    pub also_publish_media: Option<bool>,
    /// Schedule only: an RFC 3339 time in the future.
    pub at: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VisibilityInput {
    pub version: i32,
    pub visibility: Visibility,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct OrderInput {
    /// Every id of the type, in the new order.
    #[schema(value_type = Vec<String>)]
    pub ids: Vec<Uuid>,
}

/// The publication state after a change.
#[derive(Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all(serialize = "camelCase"))]
pub struct PublishStatus {
    pub state: PublishState,
    pub visibility: Visibility,
    pub version: i32,
    #[schema(value_type = Option<String>, format = DateTime)]
    pub published_at: Option<String>,
    #[schema(value_type = Option<String>, format = DateTime)]
    pub scheduled_at: Option<String>,
}

async fn status(conn: &mut PgConnection, t: &Target) -> Result<PublishStatus, ApiError> {
    let sql = format!(
        "SELECT to_jsonb(x) FROM (SELECT state, visibility, version, published_at, scheduled_at
                                  FROM {} WHERE {}) x",
        t.table,
        t.filter()
    );
    let v: Value = sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
        .bind(t.id)
        .fetch_optional(conn)
        .await
        .map_err(internal("status"))?
        .ok_or(ApiError::NotFound)?;
    decode(v)
}

/// The row's state and version, locked; `404` if absent, `409` if `version` is stale.
async fn lock(
    conn: &mut PgConnection,
    t: &Target,
    version: i32,
) -> Result<(PublishState, Visibility), ApiError> {
    let sql = format!(
        "SELECT state, visibility, version FROM {} WHERE {} FOR UPDATE",
        t.table,
        t.filter()
    );
    let (state, visibility, current): (PublishState, Visibility, i32) =
        sqlx::query_as(sqlx::AssertSqlSafe(sql))
            .bind(t.id)
            .fetch_optional(conn)
            .await
            .map_err(internal("transition lock"))?
            .ok_or(ApiError::NotFound)?;
    if current != version {
        return Err(ApiError::ContentChangedElsewhere {
            current_version: current,
        });
    }
    Ok((state, visibility))
}

/// Draft images an item uses (its `media_usages`).
async fn draft_media(conn: &mut PgConnection, t: &Target) -> Result<Vec<Uuid>, ApiError> {
    sqlx::query_scalar!(
        r#"SELECT DISTINCT m.id FROM media_usages u JOIN media_assets m ON m.id = u.media_id
           WHERE u.owner_kind = $1 AND u.owner_id = $2 AND m.state = 'draft'"#,
        t.kind.as_str(),
        t.id
    )
    .fetch_all(conn)
    .await
    .map_err(internal("draft media"))
}

async fn apply(
    state: &AppState,
    session: &Owner,
    t: Target,
    action: Action,
    input: TransitionInput,
) -> Result<PublishStatus, ApiError> {
    let at = match (action, input.at.as_deref()) {
        (Action::Schedule, Some(raw)) => {
            let at = OffsetDateTime::parse(raw, &time::format_description::well_known::Rfc3339)
                .map_err(|_| ApiError::BadRequest)?;
            if at <= OffsetDateTime::now_utc() {
                return Err(ApiError::BadRequest);
            }
            Some(at)
        }
        (Action::Schedule, None) => return Err(ApiError::BadRequest),
        (_, Some(_)) => return Err(ApiError::BadRequest),
        (_, None) => None,
    };
    let mut tx = begin(state).await?;
    let (from, visibility_before) = lock(&mut tx, &t, input.version).await?;
    let model = if t.singleton {
        Kind::Singleton
    } else {
        Kind::Standard
    };
    // TODO(lead): a dedicated `409 #invalid-transition` problem; core/error.rs has none yet.
    let Moved::State(to) = transition(model, from, action).map_err(|_| ApiError::BadRequest)?
    else {
        return Err(ApiError::BadRequest);
    };

    let mut media_to_publish = Vec::new();
    if matches!(action, Action::Publish | Action::Schedule) {
        let mut problems = validation::validate(&mut tx, t.kind, t.id)
            .await
            .map_err(internal("validate"))?;
        if action == Action::Publish
            && t.kind != ContentKind::Media
            && input.also_publish_media.unwrap_or(true)
        {
            media_to_publish = draft_media(&mut tx, &t).await?;
            for m in &media_to_publish {
                for mut p in validation::media(&mut tx, *m)
                    .await
                    .map_err(internal("validate media"))?
                {
                    p.field = format!("media[{m}].{}", p.field);
                    problems.push(p);
                }
            }
        }
        if !problems.is_empty() {
            return Err(ApiError::PublishInvalid { problems });
        }
    }

    let clear_featured = t.kind == ContentKind::Project && to == PublishState::Archived;
    let sql =
        format!(
        "UPDATE {table} SET state = $2, visibility = COALESCE($3, visibility), scheduled_at = $4,
                published_at = CASE WHEN $2 = 'published'::publish_state
                                    THEN COALESCE(published_at, now()) ELSE published_at END,
                attention = CASE WHEN $2 IN ('published'::publish_state, 'scheduled'::publish_state)
                                 THEN '[]'::jsonb ELSE attention END,
                version = version + 1, updated_at = now(){featured}
         WHERE {filter}",
        table = t.table,
        filter = t.filter(),
        featured = if clear_featured { ", featured = NULL" } else { "" },
    );
    sqlx::query(sqlx::AssertSqlSafe(sql))
        .bind(t.id)
        .bind(to)
        .bind(input.visibility)
        .bind(at)
        .execute(&mut *tx)
        .await
        .map_err(super::write_error("transition"))?;

    if !media_to_publish.is_empty() {
        sqlx::query!(
            "UPDATE media_assets SET state = 'published', visibility = 'public',
                    published_at = COALESCE(published_at, now()), version = version + 1,
                    updated_at = now()
             WHERE id = ANY($1) AND state = 'draft'",
            &media_to_publish
        )
        .execute(&mut *tx)
        .await
        .map_err(internal("publish media"))?;
        for m in &media_to_publish {
            record(
                &mut tx,
                session,
                EventType::ContentPublished,
                ContentKind::Media,
                Some(*m),
            )
            .await?;
        }
    }
    let event = match action {
        Action::Publish => Some(EventType::ContentPublished),
        Action::Unpublish => Some(EventType::ContentUnpublished),
        Action::Schedule => Some(EventType::ContentScheduled),
        Action::Archive => Some(EventType::ContentArchived),
        Action::Restore => Some(EventType::ContentRestored),
        _ => None,
    };
    if let Some(e) = event {
        record(&mut tx, session, e, t.kind, t.event_id()).await?;
    }
    if input.visibility.is_some_and(|v| v != visibility_before) {
        record(
            &mut tx,
            session,
            EventType::ContentVisibilityChanged,
            t.kind,
            t.event_id(),
        )
        .await?;
    }
    let out = status(&mut tx, &t).await?;
    commit(tx).await?;
    Ok(out)
}

async fn visibility(
    state: &AppState,
    session: &Owner,
    t: Target,
    input: VisibilityInput,
) -> Result<PublishStatus, ApiError> {
    let mut tx = begin(state).await?;
    let (_, before) = lock(&mut tx, &t, input.version).await?;
    let sql = format!(
        "UPDATE {} SET visibility = $2, version = version + 1, updated_at = now() WHERE {}",
        t.table,
        t.filter()
    );
    sqlx::query(sqlx::AssertSqlSafe(sql))
        .bind(t.id)
        .bind(input.visibility)
        .execute(&mut *tx)
        .await
        .map_err(internal("visibility"))?;
    if input.visibility != before {
        record(
            &mut tx,
            session,
            EventType::ContentVisibilityChanged,
            t.kind,
            t.event_id(),
        )
        .await?;
    }
    let out = status(&mut tx, &t).await?;
    commit(tx).await?;
    Ok(out)
}

pub(crate) type Body<T> = Result<Json<T>, axum::extract::rejection::JsonRejection>;

fn body<T>(b: Body<T>) -> Result<T, ApiError> {
    b.map(|Json(v)| v).map_err(|_| ApiError::BadRequest)
}

/// One transition route per action (same body, same answers).
macro_rules! item_action {
    ($name:ident, $path:literal, $op:literal, $action:expr, $what:literal) => {
        #[doc = $what]
        #[utoipa::path(post, path = $path, operation_id = $op, tag = "owner-portfolio",
            request_body = TransitionInput,
            params(
                ("type" = String, Path, description = "social-profiles, experiences, education, skill-groups, projects, resumes or media"),
                ("id" = String, Path, description = "The item id"),
                ("x-csrf-token" = String, Header, description = "The session's token"),
            ),
            responses(
                (status = 200, description = "Done", body = PublishStatus),
                (status = 400, description = "Not allowed from the current state, or a bad time", body = Problem, content_type = "application/problem+json"),
                (status = 401, description = "No valid session", body = Problem, content_type = "application/problem+json"),
                (status = 403, description = "CSRF, Origin or level check failed", body = Problem, content_type = "application/problem+json"),
                (status = 404, description = "No such type or item", body = Problem, content_type = "application/problem+json"),
                (status = 409, description = "Changed elsewhere (`currentVersion`)", body = Problem, content_type = "application/problem+json"),
                (status = 422, description = "Publish validation failed (`problems`)", body = Problem, content_type = "application/problem+json"),
                (status = "default", description = "Error", body = Problem, content_type = "application/problem+json"),
            ))]
        async fn $name(
            State(state): State<AppState>,
            s: Owner,
            Path((kind, id)): Path<(String, String)>,
            b: Body<TransitionInput>,
        ) -> Result<Json<PublishStatus>, ApiError> {
            let t = Target::item(&kind, &id)?;
            Ok(Json(apply(&state, &s, t, $action, body(b)?).await?))
        }
    };
}

item_action!(
    publish,
    "/{type}/{id}/publish",
    "publishItem",
    Action::Publish,
    "Publishes now (FR-006 validation first)."
);
item_action!(
    unpublish,
    "/{type}/{id}/unpublish",
    "unpublishItem",
    Action::Unpublish,
    "Back to draft; visibility kept."
);
item_action!(
    schedule,
    "/{type}/{id}/schedule",
    "scheduleItem",
    Action::Schedule,
    "Publishes at `at` (validated now and again at that time)."
);
item_action!(
    cancel_schedule,
    "/{type}/{id}/cancel-schedule",
    "cancelSchedule",
    Action::CancelSchedule,
    "Cancels a schedule; back to draft."
);
item_action!(
    archive,
    "/{type}/{id}/archive",
    "archiveItem",
    Action::Archive,
    "Archives (a project also loses its featured number)."
);
item_action!(
    restore,
    "/{type}/{id}/restore",
    "restoreItem",
    Action::Restore,
    "Restores an archived item to draft."
);

macro_rules! singleton_action {
    ($name:ident, $path:literal, $op:literal, $action:expr, $what:literal) => {
        #[doc = $what]
        #[utoipa::path(post, path = $path, operation_id = $op, tag = "owner-portfolio",
            request_body = TransitionInput,
            params(
                ("type" = String, Path, description = "profile or contact"),
                ("x-csrf-token" = String, Header, description = "The session's token"),
            ),
            responses(
                (status = 200, description = "Done", body = PublishStatus),
                (status = 400, description = "Not allowed from the current state", body = Problem, content_type = "application/problem+json"),
                (status = 401, description = "No valid session", body = Problem, content_type = "application/problem+json"),
                (status = 403, description = "CSRF, Origin or level check failed", body = Problem, content_type = "application/problem+json"),
                (status = 404, description = "Not a singleton, or not saved yet", body = Problem, content_type = "application/problem+json"),
                (status = 409, description = "Changed elsewhere (`currentVersion`)", body = Problem, content_type = "application/problem+json"),
                (status = 422, description = "Publish validation failed (`problems`)", body = Problem, content_type = "application/problem+json"),
                (status = "default", description = "Error", body = Problem, content_type = "application/problem+json"),
            ))]
        async fn $name(
            State(state): State<AppState>,
            s: Owner,
            Path(kind): Path<String>,
            b: Body<TransitionInput>,
        ) -> Result<Json<PublishStatus>, ApiError> {
            let t = Target::singleton(&kind)?;
            Ok(Json(apply(&state, &s, t, $action, body(b)?).await?))
        }
    };
}

singleton_action!(
    publish_singleton,
    "/{type}/publish",
    "publishSingleton",
    Action::Publish,
    "Publishes the profile or contact."
);
singleton_action!(
    unpublish_singleton,
    "/{type}/unpublish",
    "unpublishSingleton",
    Action::Unpublish,
    "Unpublishes the profile or contact."
);

/// Changes who can see an item; only `published` and `public` items are shown (FR-007).
#[utoipa::path(put, path = "/{type}/{id}/visibility", operation_id = "setItemVisibility", tag = "owner-portfolio",
    request_body = VisibilityInput,
    params(
        ("type" = String, Path, description = "social-profiles, experiences, education, skill-groups, projects, resumes or media"),
        ("id" = String, Path, description = "The item id"),
        ("x-csrf-token" = String, Header, description = "The session's token"),
    ),
    responses(
        (status = 200, description = "Saved", body = PublishStatus),
        (status = 401, description = "No valid session", body = Problem, content_type = "application/problem+json"),
        (status = 403, description = "CSRF, Origin or level check failed", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such type or item", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "Changed elsewhere (`currentVersion`)", body = Problem, content_type = "application/problem+json"),
        (status = "default", description = "Error", body = Problem, content_type = "application/problem+json"),
    ))]
async fn set_visibility(
    State(state): State<AppState>,
    s: Owner,
    Path((kind, id)): Path<(String, String)>,
    b: Body<VisibilityInput>,
) -> Result<Json<PublishStatus>, ApiError> {
    let t = Target::item(&kind, &id)?;
    Ok(Json(visibility(&state, &s, t, body(b)?).await?))
}

/// Changes who can see the profile or contact.
#[utoipa::path(put, path = "/{type}/visibility", operation_id = "setSingletonVisibility", tag = "owner-portfolio",
    request_body = VisibilityInput,
    params(
        ("type" = String, Path, description = "profile or contact"),
        ("x-csrf-token" = String, Header, description = "The session's token"),
    ),
    responses(
        (status = 200, description = "Saved", body = PublishStatus),
        (status = 401, description = "No valid session", body = Problem, content_type = "application/problem+json"),
        (status = 403, description = "CSRF, Origin or level check failed", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "Not a singleton, or not saved yet", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "Changed elsewhere (`currentVersion`)", body = Problem, content_type = "application/problem+json"),
        (status = "default", description = "Error", body = Problem, content_type = "application/problem+json"),
    ))]
async fn set_singleton_visibility(
    State(state): State<AppState>,
    s: Owner,
    Path(kind): Path<String>,
    b: Body<VisibilityInput>,
) -> Result<Json<PublishStatus>, ApiError> {
    let t = Target::singleton(&kind)?;
    Ok(Json(visibility(&state, &s, t, body(b)?).await?))
}

/// Sets the full order of a list table (`ids` must be exactly its rows).
pub(crate) async fn set_order(
    state: &AppState,
    table: &'static str,
    b: Body<OrderInput>,
) -> Result<StatusCode, ApiError> {
    let OrderInput { ids } = body(b)?;
    let mut tx = begin(state).await?;
    let mut all: Vec<Uuid> = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
        "SELECT id FROM {table} ORDER BY id FOR UPDATE"
    )))
    .fetch_all(&mut *tx)
    .await
    .map_err(internal("order ids"))?;
    let mut given = ids.clone();
    given.sort_unstable();
    all.sort_unstable();
    if given != all {
        return Err(ApiError::BadRequest);
    }
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "UPDATE {table} t SET position = (u.p - 1)::int
         FROM unnest($1::uuid[]) WITH ORDINALITY AS u(id, p) WHERE t.id = u.id"
    )))
    .bind(&ids)
    .execute(&mut *tx)
    .await
    .map_err(internal("order"))?;
    commit(tx).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_known_segments_map_to_tables() {
        assert_eq!(item_type("skill-groups").map(|t| t.1), Some("skill_groups"));
        assert_eq!(item_type("media").map(|t| t.1), Some("media_assets"));
        assert!(item_type("profile").is_none() && item_type("sessions").is_none());
        assert_eq!(
            singleton_type("contact").map(|t| t.1),
            Some("contact_channel")
        );
        assert!(singleton_type("projects").is_none());
    }
}
