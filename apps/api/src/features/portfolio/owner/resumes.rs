//! Résumés (T027): one per locale; the download name is normalised with `pdf_download_name`.

use axum::Json;
use axum::extract::{Path, State};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;
use uuid::Uuid;

use super::{
    Meta, Owner, Spec, begin, commit, internal, read_all, read_one, select_sql, write_error,
};
use crate::AppState;
use crate::core::error::{ApiError, Problem, ensure_version_matched};
use crate::features::media::filename::pdf_download_name;
use crate::features::portfolio::usage;
use crate::features::publishing::registry::ContentKind;

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(list_resumes))
        .routes(routes!(put_resume))
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ResumeInput {
    /// `0` when the locale has no résumé yet.
    pub version: i32,
    /// A PDF document asset.
    #[schema(value_type = String)]
    pub media_id: Uuid,
    /// Download name; normalised to a safe name ending in `.pdf`.
    pub filename: String,
    #[schema(value_type = String, format = Date)]
    pub updated_on: String,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Resume {
    #[schema(value_type = String)]
    pub id: Uuid,
    pub locale: String,
    #[schema(value_type = String)]
    pub media_id: Uuid,
    pub filename: String,
    #[schema(value_type = String, format = Date)]
    pub updated_on: String,
    #[serde(flatten)]
    pub meta: Meta,
}

pub(crate) const RESUME: Spec = Spec {
    kind: ContentKind::Resume,
    table: "resumes",
    select: select_sql!("t.id, t.locale, t.media_id, t.filename, t.updated_on"),
    columns: "media_id, filename, updated_on",
    order: "locale",
};

#[utoipa::path(get, path = "/resumes", operation_id = "listResumes", tag = "owner-portfolio",
    responses(
        (status = 200, description = "The résumés that exist, by locale", body = Vec<Resume>),
        (status = 401, description = "No valid session", body = Problem, content_type = "application/problem+json"),
        (status = 403, description = "Level check failed", body = Problem, content_type = "application/problem+json"),
        (status = "default", description = "Error", body = Problem, content_type = "application/problem+json"),
    ))]
async fn list_resumes(
    State(state): State<AppState>,
    _s: Owner,
) -> Result<Json<Vec<Resume>>, ApiError> {
    let mut conn = state.pool.acquire().await.map_err(internal("acquire"))?;
    Ok(Json(read_all(&mut conn, &RESUME).await?))
}

#[utoipa::path(put, path = "/resumes/{locale}", operation_id = "updateResume", tag = "owner-portfolio",
    request_body = ResumeInput,
    params(
        ("locale" = String, Path, description = "`en` or `vi`"),
        ("x-csrf-token" = String, Header, description = "The session's token"),
    ),
    responses(
        (status = 200, description = "Saved (a new résumé starts as a private draft)", body = Resume),
        (status = 400, description = "Invalid input or not a PDF asset", body = Problem, content_type = "application/problem+json"),
        (status = 401, description = "No valid session", body = Problem, content_type = "application/problem+json"),
        (status = 403, description = "CSRF, Origin or level check failed", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "Unknown locale", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "Changed elsewhere (`currentVersion`)", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "The item is published or scheduled and the save would fail its publish checks (`publish-invalid`, `problems` as for publish)", body = Problem, content_type = "application/problem+json"),
        (status = "default", description = "Error", body = Problem, content_type = "application/problem+json"),
    ))]
async fn put_resume(
    State(state): State<AppState>,
    _s: Owner,
    Path(locale): Path<String>,
    body: Result<Json<ResumeInput>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<Resume>, ApiError> {
    if locale != "en" && locale != "vi" {
        return Err(ApiError::NotFound);
    }
    let Json(input) = body.map_err(|_| ApiError::BadRequest)?;
    let filename = pdf_download_name(&input.filename);
    let mut tx = begin(&state).await?;
    usage::require_kind(&mut tx, &[input.media_id], "document").await?;
    let current = sqlx::query!(
        "SELECT id, version FROM resumes WHERE locale = $1 FOR UPDATE",
        locale
    )
    .fetch_optional(&mut *tx)
    .await
    .map_err(internal("resume lock"))?;
    let id = match current {
        None if input.version == 0 => {
            let id = Uuid::new_v4();
            sqlx::query!(
                "INSERT INTO resumes (id, locale, media_id, filename, updated_on)
                 VALUES ($1, $2, $3, $4, $5::text::date)",
                id,
                locale,
                input.media_id,
                filename,
                input.updated_on
            )
            .execute(&mut *tx)
            .await
            .map_err(write_error("resume insert"))?;
            id
        }
        None => return Err(ApiError::ContentChangedElsewhere { current_version: 0 }),
        Some(r) => {
            ensure_version_matched(u64::from(r.version == input.version), Some(r.version))?;
            sqlx::query!(
                "UPDATE resumes SET media_id = $2, filename = $3, updated_on = $4::text::date,
                        version = version + 1, updated_at = now()
                 WHERE id = $1",
                r.id,
                input.media_id,
                filename,
                input.updated_on
            )
            .execute(&mut *tx)
            .await
            .map_err(write_error("resume update"))?;
            r.id
        }
    };
    usage::sync(
        &mut tx,
        ContentKind::Resume,
        id,
        &[(input.media_id, "media".into())],
    )
    .await?;
    super::refuse_if_live_invalid(&state, &mut tx, ContentKind::Resume, id).await?;
    let out = read_one(&mut tx, &RESUME, id)
        .await?
        .ok_or(ApiError::NotFound)?;
    commit(tx).await?;
    Ok(Json(out))
}
