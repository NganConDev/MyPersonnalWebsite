//! Owner previews (T027, T027b; contracts/cms-api.md § Owner, FR-005).
//!
//! - `GET /owner/projects/{id}/preview?locale=`: the public project shape ([`PublicProject`])
//!   for a project in any state.
//! - `GET /owner/profile/preview?locale=`: the public portfolio/home shape ([`PublicPortfolio`])
//!   with the profile and every item in any state.
//!
//! The workspace renders the pages as they will look once published.
//!
//! This is owner code, not a public module: it is deliberately absent from
//! `tests/public_queries_use_views.rs` `PUBLIC_MODULES` and reads the base tables
//! (the portfolio tables and `media_assets`), because a draft is
//! not in any `public_*` view. What keeps it private is the full owner session the handler
//! requires, `Cache-Control: no-store` (no shared cache keeps a draft) and
//! `X-Robots-Tag: noindex`. Media URLs point at the owner raw route, so draft images load too.
//! Shaping is shared with [`super::public`] ([`build_portfolio`], [`summary`],
//! [`build_case_study`]) so a preview and the public page cannot drift.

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
    ContactRow, EducationRow, ExperienceRow, GroupRow, LinkRow, LocaleQuery, MediaRow, PairRow,
    PortfolioRows, ProfileRow, ProjectRow, PublicLink, PublicMediaObject, PublicPortfolio,
    PublicProject, PublicSkill, ResumeRow, SkillRefRow, SkillRow, SocialRow, Urls,
    build_case_study, build_portfolio, case_study_media, db, media_object, owner_urls, summary,
};
use crate::AppState;
use crate::core::error::{ApiError, Problem};

const X_ROBOTS_TAG: HeaderName = HeaderName::from_static("x-robots-tag");

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(preview_project))
        .routes(routes!(preview_profile))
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
            owner_urls(&mut o);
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
           JOIN skill_groups g ON g.id = s.group_id
           WHERE ps.project_id = $1 ORDER BY g.position, g.id, s.position, s.name"#,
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
    Ok(private(Json(body).into_response()))
}

fn private(mut res: Response) -> Response {
    let h = res.headers_mut();
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    h.insert(X_ROBOTS_TAG, HeaderValue::from_static("noindex"));
    res
}

/// Every row in any state, from the base tables, in the public route's order.
async fn owner_rows(state: &AppState) -> Result<PortfolioRows, ApiError> {
    let pool = &state.pool;
    Ok(PortfolioRows {
        profile: sqlx::query_as!(
            ProfileRow,
            r#"SELECT name_en, name_vi, role_en, role_vi, positioning_en, positioning_vi,
                    bio_short_en, bio_short_vi, bio_long_en, bio_long_vi, location_en,
                    location_vi, availability_en, availability_vi, name_confirmed, portrait_id,
                    share_image_id, updated_at, omitted_locales,
                    COALESCE(import_key LIKE 'fixture:%', false) AS "is_sample!"
             FROM profile WHERE id = 1"#
        )
        .fetch_optional(pool)
        .await
        .map_err(db("preview profile"))?,
        contact: sqlx::query_as!(
            ContactRow,
            "SELECT address, response_time_en, response_time_vi, omitted_locales
             FROM contact_channel WHERE id = 1"
        )
        .fetch_optional(pool)
        .await
        .map_err(db("preview contact"))?,
        social: sqlx::query_as!(
            SocialRow,
            r#"SELECT id, platform::text AS "platform!", url, label_en, label_vi, omitted_locales
               FROM social_profiles ORDER BY position, id"#
        )
        .fetch_all(pool)
        .await
        .map_err(db("preview social"))?,
        projects: sqlx::query_as!(
            ProjectRow,
            "SELECT id, slug, title_en, title_vi, summary_en, summary_vi, role_en, role_vi,
                    start_month, end_month, featured, case_study, updated_at, omitted_locales
             FROM projects ORDER BY position, start_month DESC, slug"
        )
        .fetch_all(pool)
        .await
        .map_err(db("preview projects"))?,
        project_skills: sqlx::query_as!(
            SkillRefRow,
            "SELECT ps.project_id AS owner_id, s.id, s.name
             FROM project_skills ps JOIN skills s ON s.id = ps.skill_id
             JOIN skill_groups g ON g.id = s.group_id
             ORDER BY g.position, g.id, s.position, s.name"
        )
        .fetch_all(pool)
        .await
        .map_err(db("preview project skills"))?,
        // Every link, also unverified ones, as the project preview shows them.
        project_links: sqlx::query_as!(
            LinkRow,
            "SELECT project_id, url, label_en, label_vi FROM project_links ORDER BY position, id"
        )
        .fetch_all(pool)
        .await
        .map_err(db("preview project links"))?,
        experiences: sqlx::query_as!(
            ExperienceRow,
            r#"SELECT id, organization_en, organization_vi, title_en, title_vi,
                      kind::text AS "kind!", start_month, end_month, location_en, location_vi,
                      remote, contributions_en, contributions_vi, omitted_locales
               FROM experiences ORDER BY position, start_month DESC, id"#
        )
        .fetch_all(pool)
        .await
        .map_err(db("preview experiences"))?,
        experience_skills: sqlx::query_as!(
            SkillRefRow,
            "SELECT es.experience_id AS owner_id, s.id, s.name
             FROM experience_skills es JOIN skills s ON s.id = es.skill_id
             JOIN skill_groups g ON g.id = s.group_id
             ORDER BY g.position, g.id, s.position, s.name"
        )
        .fetch_all(pool)
        .await
        .map_err(db("preview experience skills"))?,
        experience_projects: sqlx::query_as!(
            PairRow,
            "SELECT experience_id, project_id FROM experience_projects"
        )
        .fetch_all(pool)
        .await
        .map_err(db("preview experience projects"))?,
        education: sqlx::query_as!(
            EducationRow,
            "SELECT id, institution_en, institution_vi, qualification_en, qualification_vi,
                    field_en, field_vi, start_month, end_month, notes_en, notes_vi,
                    omitted_locales
             FROM education ORDER BY position, start_month DESC, id"
        )
        .fetch_all(pool)
        .await
        .map_err(db("preview education"))?,
        skills: sqlx::query_as!(
            SkillRow,
            "SELECT id, group_id, name FROM skills ORDER BY position, name"
        )
        .fetch_all(pool)
        .await
        .map_err(db("preview skills"))?,
        groups: sqlx::query_as!(
            GroupRow,
            "SELECT id, area_en, area_vi, omitted_locales FROM skill_groups
             ORDER BY position, id"
        )
        .fetch_all(pool)
        .await
        .map_err(db("preview skill groups"))?,
        resumes: sqlx::query_as!(
            ResumeRow,
            "SELECT r.locale, r.filename, r.updated_on, r.media_id, m.sha256, m.bytes
             FROM resumes r JOIN media_assets m ON m.id = r.media_id ORDER BY r.locale"
        )
        .fetch_all(pool)
        .await
        .map_err(db("preview resumes"))?,
    })
}

/// The home page as it will look once published: the profile and every item, in any state.
#[utoipa::path(
    get,
    path = "/profile/preview",
    operation_id = "previewOwnerProfile",
    tag = "owner-portfolio",
    params(LocaleQuery),
    responses(
        (status = 200, description = "The public portfolio shape with every item in any state; media and résumé URLs are owner raw URLs. Cache-Control: no-store, X-Robots-Tag: noindex", body = PublicPortfolio),
        (status = 400, description = "Unknown locale", body = Problem, content_type = "application/problem+json"),
        (status = 401, description = "No valid session", body = Problem, content_type = "application/problem+json"),
        (status = 403, description = "Level check failed", body = Problem, content_type = "application/problem+json"),
        (status = "default", description = "Error", body = Problem, content_type = "application/problem+json"),
    )
)]
async fn preview_profile(
    State(state): State<AppState>,
    _owner: Owner,
    Query(q): Query<LocaleQuery>,
) -> Result<Response, ApiError> {
    let l = q.locale()?;
    let rows = owner_rows(&state).await?;
    let media = owner_media(&state, &rows.media_ids(), l).await?;
    Ok(private(
        Json(build_portfolio(rows, l, &media, Urls::Owner)).into_response(),
    ))
}
