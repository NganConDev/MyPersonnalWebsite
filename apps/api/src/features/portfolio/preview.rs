//! Owner preview of a project (T027; contracts/cms-api.md § Owner, FR-005).
//!
//! `GET /owner/projects/{id}/preview?locale=` answers with the public project shape
//! ([`PublicProject`]) for a project in any state, so the workspace renders the page as it will
//! look once published.
//!
//! This is owner code, not a public module: it is deliberately absent from
//! `tests/public_queries_use_views.rs` `PUBLIC_MODULES` and reads the base tables
//! (`projects`, `project_links`, `project_skills`, `skills`, `media_assets`), because a draft is
//! not in any `public_*` view. What keeps it private is the full owner session the handler
//! requires, `Cache-Control: no-store` (no shared cache keeps a draft) and
//! `X-Robots-Tag: noindex`. Media URLs point at the owner raw route, so draft images load too.
//! Shaping is shared with [`super::public`] so the two cannot drift.
//!
//! Profile and home previews are a later follow-up.

use std::collections::HashMap;

use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderName, HeaderValue, header};
use axum::response::{IntoResponse, Response};
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;
use uuid::Uuid;

use super::owner::{Owner, parse_id};
use super::public::{
    LocaleQuery, MediaRow, ProjectRow, PublicLink, PublicMediaObject, PublicProject, PublicSkill,
    build_case_study, case_study_media, db, media_object, summary,
};
use crate::AppState;
use crate::core::error::{ApiError, Problem};

const X_ROBOTS_TAG: HeaderName = HeaderName::from_static("x-robots-tag");

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new().routes(routes!(preview_project))
}

/// Media in any state, with owner raw URLs.
async fn owner_media(
    state: &AppState,
    ids: &[Uuid],
    l: super::public::Locale,
) -> Result<HashMap<Uuid, PublicMediaObject>, ApiError> {
    if ids.is_empty() {
        return Ok(HashMap::new());
    }
    let rows = sqlx::query_as!(
        MediaRow,
        r#"SELECT id, content_type, width, height, sha256, alt_en, alt_vi, decorative,
                  caption_en, caption_vi, variants
           FROM media_assets WHERE id = ANY($1)"#,
        ids
    )
    .fetch_all(&state.pool)
    .await
    .map_err(db("preview media"))?;
    Ok(rows
        .iter()
        .map(|m| {
            let mut o = media_object(m, l);
            let base = format!("/api/v1/owner/media/{}/raw", m.id);
            o.url = format!("{base}/original");
            for v in &mut o.variants {
                v.url = format!("{base}/{}", v.width);
            }
            (m.id, o)
        })
        .collect())
}

/// The project as its public page would show it, in any state (owner only).
#[utoipa::path(
    get,
    path = "/projects/{id}/preview",
    operation_id = "previewOwnerProject",
    tag = "owner-portfolio",
    params(("id" = String, Path, description = "The project id"), LocaleQuery),
    responses(
        (status = 200, description = "The public project shape; media URLs are owner raw URLs. Cache-Control: no-store, X-Robots-Tag: noindex", body = PublicProject),
        (status = 400, description = "Unknown locale", body = Problem, content_type = "application/problem+json"),
        (status = 401, description = "No valid session", body = Problem, content_type = "application/problem+json"),
        (status = 403, description = "Level check failed", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such project", body = Problem, content_type = "application/problem+json"),
        (status = "default", description = "Error", body = Problem, content_type = "application/problem+json"),
    )
)]
async fn preview_project(
    State(state): State<AppState>,
    _owner: Owner,
    Path(id): Path<String>,
    Query(q): Query<LocaleQuery>,
) -> Result<Response, ApiError> {
    let l = q.locale()?;
    let id = parse_id(&id)?;
    let p = sqlx::query_as!(
        ProjectRow,
        r#"SELECT id, slug, title_en, title_vi, summary_en, summary_vi, role_en, role_vi,
                  start_month, end_month, featured, case_study, updated_at, omitted_locales
           FROM projects WHERE id = $1"#,
        id
    )
    .fetch_optional(&state.pool)
    .await
    .map_err(db("preview project"))?
    .ok_or(ApiError::NotFound)?;
    let skills = sqlx::query!(
        r#"SELECT s.id, s.name FROM project_skills ps JOIN skills s ON s.id = ps.skill_id
           WHERE ps.project_id = $1 ORDER BY s.position, s.name"#,
        p.id
    )
    .fetch_all(&state.pool)
    .await
    .map_err(db("preview project skills"))?
    .into_iter()
    .map(|s| PublicSkill {
        id: s.id,
        name: s.name,
    })
    .collect();
    let links = sqlx::query!(
        r#"SELECT url, label_en, label_vi FROM project_links
           WHERE project_id = $1 ORDER BY position, id"#,
        p.id
    )
    .fetch_all(&state.pool)
    .await
    .map_err(db("preview project links"))?
    .into_iter()
    .map(|k| PublicLink {
        url: k.url,
        label: l.pick(k.label_en, k.label_vi),
    })
    .collect();
    let media = owner_media(&state, &case_study_media(p.case_study.as_ref()), l).await?;
    // A preview shows every link (also unverified ones), and the page even without a case study.
    let case_study = build_case_study(p.case_study.as_ref(), l, &media);
    let body = PublicProject {
        summary: summary(&p, l, skills, links, case_study.has_content()),
        case_study,
    };
    let mut res = Json(body).into_response();
    let h = res.headers_mut();
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    h.insert(X_ROBOTS_TAG, HeaderValue::from_static("noindex"));
    Ok(res)
}
