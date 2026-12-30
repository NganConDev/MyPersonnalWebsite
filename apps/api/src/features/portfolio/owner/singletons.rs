//! The profile and contact singletons (T027): one row each (`id = 1`), created by the first save
//! (`version: 0`). Only publish and unpublish apply to them (see `transitions`).

use axum::Json;
use axum::extract::State;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::PgConnection;
use utoipa::ToSchema;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;
use uuid::Uuid;

use super::{
    Editable, Meta, Owner, begin, commit, decode, internal, refuse_if_live_invalid, row_of,
    select_sql, write_error,
};
use crate::AppState;
use crate::core::error::{ApiError, Problem, ensure_version_matched};
use crate::features::portfolio::usage;
use crate::features::portfolio::validation::SINGLETON_OWNER;
use crate::features::publishing::registry::{BoxFuture, ContentKind};

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(get_profile, put_profile))
        .routes(routes!(get_contact, put_contact))
}

pub(crate) struct Singleton {
    pub kind: ContentKind,
    pub table: &'static str,
    pub select: &'static str,
    pub columns: &'static str,
    /// The representation before the first save.
    pub empty: fn() -> Value,
}

async fn read<O: DeserializeOwned>(conn: &mut PgConnection, s: &Singleton) -> Result<O, ApiError> {
    let sql = format!(
        "SELECT to_jsonb(x) FROM (SELECT {} FROM {} t WHERE t.id = 1) x",
        s.select, s.table
    );
    let v: Option<Value> = sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
        .fetch_optional(conn)
        .await
        .map_err(internal("singleton read"))?;
    decode(v.unwrap_or_else(s.empty))
}

async fn save<I: Editable, O: DeserializeOwned>(
    state: &AppState,
    s: &Singleton,
    input: I,
) -> Result<O, ApiError> {
    let row = input.row()?;
    let mut tx = begin(state).await?;
    let lock = format!("SELECT version FROM {} WHERE id = 1 FOR UPDATE", s.table);
    let current: Option<i32> = sqlx::query_scalar(sqlx::AssertSqlSafe(lock))
        .fetch_optional(&mut *tx)
        .await
        .map_err(internal("singleton lock"))?;
    let old = match current {
        None if input.version() == 0 => {
            let sql = format!(
                "INSERT INTO {t} (id, {c}) SELECT 1, {c} FROM jsonb_populate_record(NULL::{t}, $1)",
                t = s.table,
                c = s.columns
            );
            sqlx::query(sqlx::AssertSqlSafe(sql))
                .bind(row)
                .execute(&mut *tx)
                .await
                .map_err(write_error("singleton insert"))?;
            None
        }
        None => return Err(ApiError::ContentChangedElsewhere { current_version: 0 }),
        Some(v) => {
            ensure_version_matched(u64::from(v == input.version()), Some(v))?;
            let sql = format!(
                "UPDATE {t} SET ({c}) = (SELECT {c} FROM jsonb_populate_record(NULL::{t}, $1)),
                        version = version + 1, updated_at = now()
                 WHERE id = 1",
                t = s.table,
                c = s.columns
            );
            sqlx::query(sqlx::AssertSqlSafe(sql))
                .bind(row)
                .execute(&mut *tx)
                .await
                .map_err(write_error("singleton update"))?;
            Some(Value::Null)
        }
    };
    input
        .after_save(&mut tx, SINGLETON_OWNER, old.as_ref())
        .await?;
    refuse_if_live_invalid(state, &mut tx, s.kind, SINGLETON_OWNER).await?;
    let out = read(&mut tx, s).await?;
    commit(tx).await?;
    Ok(out)
}

// --- Profile ---------------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProfileInput {
    /// `0` for the first save.
    pub version: i32,
    pub name_en: Option<String>,
    pub name_vi: Option<String>,
    pub role_en: Option<String>,
    pub role_vi: Option<String>,
    /// At most 160 characters.
    pub positioning_en: Option<String>,
    pub positioning_vi: Option<String>,
    pub bio_short_en: Option<String>,
    pub bio_short_vi: Option<String>,
    /// Up to 6 paragraphs of at most 1,200 characters.
    #[serde(default)]
    pub bio_long_en: Vec<String>,
    #[serde(default)]
    pub bio_long_vi: Vec<String>,
    pub location_en: Option<String>,
    pub location_vi: Option<String>,
    pub availability_en: Option<String>,
    pub availability_vi: Option<String>,
    #[serde(default)]
    pub name_confirmed: bool,
    /// An image asset.
    #[schema(value_type = Option<String>)]
    pub portrait_id: Option<Uuid>,
    /// An image asset for link previews.
    #[schema(value_type = Option<String>)]
    pub share_image_id: Option<Uuid>,
    #[serde(default)]
    pub omitted_locales: Vec<String>,
}

impl Editable for ProfileInput {
    fn version(&self) -> i32 {
        self.version
    }
    fn row(&self) -> Result<Value, ApiError> {
        row_of(self, &self.omitted_locales)
    }
    fn after_save<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        id: Uuid,
        _old: Option<&'a Value>,
    ) -> BoxFuture<'a, Result<(), ApiError>> {
        Box::pin(async move {
            let mut refs = Vec::new();
            if let Some(m) = self.portrait_id {
                refs.push((m, "portrait".to_owned()));
            }
            if let Some(m) = self.share_image_id {
                refs.push((m, "shareImage".to_owned()));
            }
            let ids: Vec<Uuid> = refs.iter().map(|r| r.0).collect();
            usage::require_kind(conn, &ids, "image").await?;
            usage::sync(conn, ContentKind::Profile, id, &refs).await
        })
    }
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    pub name_en: Option<String>,
    pub name_vi: Option<String>,
    pub role_en: Option<String>,
    pub role_vi: Option<String>,
    pub positioning_en: Option<String>,
    pub positioning_vi: Option<String>,
    pub bio_short_en: Option<String>,
    pub bio_short_vi: Option<String>,
    #[serde(default)]
    pub bio_long_en: Vec<String>,
    #[serde(default)]
    pub bio_long_vi: Vec<String>,
    pub location_en: Option<String>,
    pub location_vi: Option<String>,
    pub availability_en: Option<String>,
    pub availability_vi: Option<String>,
    #[serde(default)]
    pub name_confirmed: bool,
    #[schema(value_type = Option<String>)]
    pub portrait_id: Option<Uuid>,
    #[schema(value_type = Option<String>)]
    pub share_image_id: Option<Uuid>,
    #[serde(default)]
    pub omitted_locales: Vec<String>,
    #[serde(flatten)]
    pub meta: Meta,
}

fn empty() -> Value {
    json!({"state": "draft", "visibility": "private", "version": 0, "attention": []})
}

pub(crate) const PROFILE: Singleton = Singleton {
    kind: ContentKind::Profile,
    table: "profile",
    select: select_sql!(
        "t.name_en, t.name_vi, t.role_en, t.role_vi, t.positioning_en, t.positioning_vi, \
         t.bio_short_en, t.bio_short_vi, t.bio_long_en, t.bio_long_vi, t.location_en, \
         t.location_vi, t.availability_en, t.availability_vi, t.name_confirmed, t.portrait_id, \
         t.share_image_id, t.omitted_locales"
    ),
    columns: "name_en, name_vi, role_en, role_vi, positioning_en, positioning_vi, bio_short_en, \
              bio_short_vi, bio_long_en, bio_long_vi, location_en, location_vi, availability_en, \
              availability_vi, name_confirmed, portrait_id, share_image_id, omitted_locales",
    empty,
};

#[utoipa::path(get, path = "/profile", operation_id = "getProfile", tag = "owner-portfolio",
    responses(
        (status = 200, description = "The profile (`version` 0 before the first save)", body = Profile),
        (status = 401, description = "No valid session", body = Problem, content_type = "application/problem+json"),
        (status = 403, description = "Level check failed", body = Problem, content_type = "application/problem+json"),
        (status = "default", description = "Error", body = Problem, content_type = "application/problem+json"),
    ))]
async fn get_profile(State(state): State<AppState>, _s: Owner) -> Result<Json<Profile>, ApiError> {
    let mut conn = state.pool.acquire().await.map_err(internal("acquire"))?;
    Ok(Json(read(&mut conn, &PROFILE).await?))
}

#[utoipa::path(put, path = "/profile", operation_id = "updateProfile", tag = "owner-portfolio",
    request_body = ProfileInput,
    params(("x-csrf-token" = String, Header, description = "The session's token")),
    responses(
        (status = 200, description = "Saved", body = Profile),
        (status = 400, description = "Invalid input", body = Problem, content_type = "application/problem+json"),
        (status = 401, description = "No valid session", body = Problem, content_type = "application/problem+json"),
        (status = 403, description = "CSRF, Origin or level check failed", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "Changed elsewhere (`currentVersion`)", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "The item is published or scheduled and the save would fail its publish checks (`publish-invalid`, `problems` as for publish)", body = Problem, content_type = "application/problem+json"),
        (status = "default", description = "Error", body = Problem, content_type = "application/problem+json"),
    ))]
async fn put_profile(
    State(state): State<AppState>,
    _s: Owner,
    body: Result<Json<ProfileInput>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<Profile>, ApiError> {
    let Json(input) = body.map_err(|_| ApiError::BadRequest)?;
    Ok(Json(save(&state, &PROFILE, input).await?))
}

// --- Contact ---------------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ContactInput {
    /// `0` for the first save.
    pub version: i32,
    /// An email address, at most 254 characters.
    pub address: Option<String>,
    pub response_time_en: Option<String>,
    pub response_time_vi: Option<String>,
    #[serde(default)]
    pub omitted_locales: Vec<String>,
}

impl Editable for ContactInput {
    fn version(&self) -> i32 {
        self.version
    }
    fn row(&self) -> Result<Value, ApiError> {
        row_of(self, &self.omitted_locales)
    }
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Contact {
    pub address: Option<String>,
    pub response_time_en: Option<String>,
    pub response_time_vi: Option<String>,
    #[serde(default)]
    pub omitted_locales: Vec<String>,
    #[serde(flatten)]
    pub meta: Meta,
}

pub(crate) const CONTACT: Singleton = Singleton {
    kind: ContentKind::ContactChannel,
    table: "contact_channel",
    select: select_sql!("t.address, t.response_time_en, t.response_time_vi, t.omitted_locales"),
    columns: "address, response_time_en, response_time_vi, omitted_locales",
    empty,
};

#[utoipa::path(get, path = "/contact", operation_id = "getContact", tag = "owner-portfolio",
    responses(
        (status = 200, description = "The contact channel (`version` 0 before the first save)", body = Contact),
        (status = 401, description = "No valid session", body = Problem, content_type = "application/problem+json"),
        (status = 403, description = "Level check failed", body = Problem, content_type = "application/problem+json"),
        (status = "default", description = "Error", body = Problem, content_type = "application/problem+json"),
    ))]
async fn get_contact(State(state): State<AppState>, _s: Owner) -> Result<Json<Contact>, ApiError> {
    let mut conn = state.pool.acquire().await.map_err(internal("acquire"))?;
    Ok(Json(read(&mut conn, &CONTACT).await?))
}

#[utoipa::path(put, path = "/contact", operation_id = "updateContact", tag = "owner-portfolio",
    request_body = ContactInput,
    params(("x-csrf-token" = String, Header, description = "The session's token")),
    responses(
        (status = 200, description = "Saved", body = Contact),
        (status = 400, description = "Invalid input", body = Problem, content_type = "application/problem+json"),
        (status = 401, description = "No valid session", body = Problem, content_type = "application/problem+json"),
        (status = 403, description = "CSRF, Origin or level check failed", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "Changed elsewhere (`currentVersion`)", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "The item is published or scheduled and the save would fail its publish checks (`publish-invalid`, `problems` as for publish)", body = Problem, content_type = "application/problem+json"),
        (status = "default", description = "Error", body = Problem, content_type = "application/problem+json"),
    ))]
async fn put_contact(
    State(state): State<AppState>,
    _s: Owner,
    body: Result<Json<ContactInput>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<Contact>, ApiError> {
    let Json(input) = body.map_err(|_| ApiError::BadRequest)?;
    Ok(Json(save(&state, &CONTACT, input).await?))
}
