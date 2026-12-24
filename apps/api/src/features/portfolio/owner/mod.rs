//! Owner portfolio API (T026–T028; contracts/cms-api.md § Owner; FR-010–FR-013, FR-027).
//!
//! Every route needs a `full` session (CSRF on unsafe methods) and answers `no-store`.
//!
//! Rows are read as `to_jsonb` of a per-type column list and written with
//! `jsonb_populate_record(NULL::<table>, $json)` over a per-type column list. Table names and
//! column lists are code constants ([`Spec`]); request values only ever travel as bind
//! parameters. Typed request structs (`deny_unknown_fields`) give the OpenAPI schema and reject
//! unknown input; the database CHECKs enforce lengths and formats (a violation is `400`).

pub mod items;
pub mod overview;
pub mod projects;
pub mod resumes;
pub mod singletons;
pub mod skills;
pub mod transitions;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::PgConnection;
use utoipa::ToSchema;
use utoipa_axum::router::OpenApiRouter;
use uuid::Uuid;

use crate::AppState;
use crate::core::error::{ApiError, UsedBy, ensure_version_matched};
use crate::features::identity::events::{self, Details, Event, EventType, Outcome};
use crate::features::identity::extract::{Session, level};
use crate::features::publishing::registry::{BoxFuture, ContentKind, Trigger};
use crate::features::publishing::{Action, Kind, State, Visibility, transition};

pub type Owner = Session<level::Full>;

/// JSON body limit of these routes: a 64 KB case study plus the rest of a project.
pub const BODY_LIMIT: usize = 128 * 1024;

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .merge(singletons::router())
        .merge(items::router())
        .merge(skills::router())
        .merge(projects::router())
        .merge(resumes::router())
        .merge(transitions::router())
        .merge(overview::router())
        .merge(super::preview::router())
}

pub(crate) fn internal(context: &'static str) -> impl FnOnce(sqlx::Error) -> ApiError {
    move |e| ApiError::internal(context, e)
}

/// A write error: constraint and input violations are the client's (`400`); referenced rows on
/// delete are `in-use` (handled by the caller); anything else is internal.
pub(crate) fn write_error(context: &'static str) -> impl FnOnce(sqlx::Error) -> ApiError {
    move |e| match &e {
        sqlx::Error::Database(db)
            if db.code().is_some_and(|c| {
                // check, not-null, foreign key, invalid text/date/number representations
                matches!(
                    &*c,
                    "23514" | "23502" | "23503" | "22P02" | "22007" | "22008" | "22003" | "22001"
                )
            }) =>
        {
            ApiError::BadRequest
        }
        sqlx::Error::Database(db)
            if db.code().as_deref() == Some("23505")
                && db.constraint() == Some("projects_slug_key") =>
        {
            ApiError::InvalidInput {
                problems: vec![crate::core::error::FieldProblem {
                    field: "slug".into(),
                    locale: None,
                    code: "slug-taken",
                    message: "Another project uses this address.".into(),
                }],
            }
        }
        _ => ApiError::internal(context, e),
    }
}

pub(crate) fn sqlstate(e: &sqlx::Error) -> Option<String> {
    match e {
        sqlx::Error::Database(db) => db.code().map(|c| c.into_owned()),
        _ => None,
    }
}

// --- Shared representations ------------------------------------------------------------------

/// The publishable columns every owner item carries (data model § Publishable columns).
#[derive(Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Meta {
    pub state: State,
    pub visibility: Visibility,
    #[schema(value_type = Option<String>, format = DateTime)]
    pub scheduled_at: Option<String>,
    #[schema(value_type = Option<String>, format = DateTime)]
    pub published_at: Option<String>,
    /// Send back on the next save (R4). `0` for a singleton not created yet.
    pub version: i32,
    #[schema(value_type = Option<String>, format = DateTime)]
    pub created_at: Option<String>,
    #[schema(value_type = Option<String>, format = DateTime)]
    pub updated_at: Option<String>,
    /// Problems left by a failed schedule or the import (FR-031).
    #[schema(value_type = Vec<Object>)]
    pub attention: Value,
}

/// SQL for [`Meta`], over the alias `t`.
macro_rules! meta_sql {
    () => {
        "t.state, t.visibility, t.scheduled_at, t.published_at, t.version, t.created_at, \
         t.updated_at, t.attention"
    };
}
pub(crate) use meta_sql;

/// A type's column list (literal pieces) followed by the [`Meta`] columns.
macro_rules! select_sql {
    ($($piece:expr),+ $(,)?) => {
        concat!($($piece,)+ ", ", $crate::features::portfolio::owner::meta_sql!())
    };
}
pub(crate) use select_sql;

/// A calendar month, `YYYY-MM` in the API and the first of the month in the database.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Month {
    year: u16,
    month: u8,
}

impl<'de> Deserialize<'de> for Month {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        let bad = || serde::de::Error::custom("expected YYYY-MM");
        let (y, m) = s.split_once('-').ok_or_else(bad)?;
        if y.len() != 4 || m.len() != 2 || !(y.bytes().chain(m.bytes())).all(|b| b.is_ascii_digit())
        {
            return Err(bad());
        }
        let (year, month): (u16, u8) =
            (y.parse().map_err(|_| bad())?, m.parse().map_err(|_| bad())?);
        if !(1900..=2200).contains(&year) || !(1..=12).contains(&month) {
            return Err(bad());
        }
        Ok(Self { year, month })
    }
}

impl utoipa::PartialSchema for Month {
    fn schema() -> utoipa::openapi::RefOr<utoipa::openapi::schema::Schema> {
        utoipa::openapi::ObjectBuilder::new()
            .schema_type(utoipa::openapi::schema::Type::String)
            .pattern(Some("^[0-9]{4}-[0-9]{2}$"))
            .examples(["2024-03"])
            .into()
    }
}

impl utoipa::ToSchema for Month {}

impl Serialize for Month {
    /// The database form (`date`), used only when writing rows.
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&format!("{:04}-{:02}-01", self.year, self.month))
    }
}

/// SQL that renders a month column as `YYYY-MM`.
macro_rules! month_sql {
    ($col:literal) => {
        concat!("to_char(t.", $col, ", 'YYYY-MM') AS ", $col)
    };
}
pub(crate) use month_sql;

fn omitted_ok(locales: &[String]) -> bool {
    match locales {
        [] => true,
        [one] => one == "en" || one == "vi",
        _ => false,
    }
}

// --- Specs and the save trait ----------------------------------------------------------------

/// One owner table: its kind, columns read and columns written.
pub(crate) struct Spec {
    pub kind: ContentKind,
    pub table: &'static str,
    /// Column list over alias `t` producing the response (snake_case keys).
    pub select: &'static str,
    /// Columns a save writes, all present in the request's [`Editable::row`].
    pub columns: &'static str,
    pub order: &'static str,
}

/// A request body that saves one row.
pub(crate) trait Editable: DeserializeOwned + Send + Sync {
    fn version(&self) -> i32;
    /// The row's columns ([`Spec::columns`]) as snake_case JSON.
    fn row(&self) -> Result<Value, ApiError>;
    /// Children, join rows and media usages, in the save transaction after the row is written.
    /// `old` is the row before the save (`None` on create).
    fn after_save<'a>(
        &'a self,
        _conn: &'a mut PgConnection,
        _id: Uuid,
        _old: Option<&'a Value>,
    ) -> BoxFuture<'a, Result<(), ApiError>> {
        Box::pin(async { Ok(()) })
    }
}

/// The request as a row for `jsonb_populate_record`: camelCase keys become column names. Keys
/// that are not columns (`version`, child lists) are ignored there, because a save writes only
/// [`Spec::columns`].
pub(crate) fn row_of<T: Serialize>(input: &T, omitted: &[String]) -> Result<Value, ApiError> {
    if !omitted_ok(omitted) {
        return Err(ApiError::BadRequest);
    }
    match serde_json::to_value(input).map_err(|_| ApiError::BadRequest)? {
        Value::Object(map) => Ok(Value::Object(
            map.into_iter().map(|(k, v)| (snake(&k), v)).collect(),
        )),
        _ => Err(ApiError::BadRequest),
    }
}

/// `titleEn` → `title_en`.
pub(crate) fn snake(key: &str) -> String {
    let mut out = String::with_capacity(key.len() + 4);
    for c in key.chars() {
        if c.is_ascii_uppercase() {
            out.push('_');
            out.push(c.to_ascii_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

/// `title_en` → `titleEn`, for every object key at any depth (rows come from `to_jsonb`).
pub(crate) fn camel_keys(v: Value) -> Value {
    match v {
        Value::Object(map) => Value::Object(
            map.into_iter()
                .map(|(k, v)| {
                    let mut out = String::with_capacity(k.len());
                    let mut upper = false;
                    for c in k.chars() {
                        if c == '_' {
                            upper = true;
                        } else if upper {
                            out.push(c.to_ascii_uppercase());
                            upper = false;
                        } else {
                            out.push(c);
                        }
                    }
                    (out, camel_keys(v))
                })
                .collect(),
        ),
        Value::Array(items) => Value::Array(items.into_iter().map(camel_keys).collect()),
        other => other,
    }
}

pub(crate) async fn read_one<O: DeserializeOwned>(
    conn: &mut PgConnection,
    spec: &Spec,
    id: Uuid,
) -> Result<Option<O>, ApiError> {
    let sql = format!(
        "SELECT to_jsonb(x) FROM (SELECT {} FROM {} t WHERE t.id = $1) x",
        spec.select, spec.table
    );
    let v: Option<Value> = sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
        .bind(id)
        .fetch_optional(conn)
        .await
        .map_err(internal("owner read"))?;
    v.map(decode).transpose()
}

pub(crate) async fn read_all<O: DeserializeOwned>(
    conn: &mut PgConnection,
    spec: &Spec,
) -> Result<Vec<O>, ApiError> {
    let sql = format!(
        "SELECT to_jsonb(x) FROM (SELECT {} FROM {} t ORDER BY {}) x",
        spec.select, spec.table, spec.order
    );
    let rows: Vec<Value> = sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
        .fetch_all(conn)
        .await
        .map_err(internal("owner list"))?;
    rows.into_iter().map(decode).collect()
}

/// A database row (snake_case keys) as an API type (camelCase, as in the OpenAPI document).
pub(crate) fn decode<O: DeserializeOwned>(v: Value) -> Result<O, ApiError> {
    serde_json::from_value(camel_keys(v)).map_err(|e| ApiError::internal("owner decode", e))
}

/// Inserts a draft at the end of the order.
pub(crate) async fn insert(
    conn: &mut PgConnection,
    spec: &Spec,
    id: Uuid,
    row: Value,
) -> Result<(), ApiError> {
    let sql = format!(
        "INSERT INTO {t} (id, position, {c})
         SELECT $1, COALESCE((SELECT max(position) + 1 FROM {t}), 0), {c}
         FROM jsonb_populate_record(NULL::{t}, $2)",
        t = spec.table,
        c = spec.columns
    );
    sqlx::query(sqlx::AssertSqlSafe(sql))
        .bind(id)
        .bind(row)
        .execute(conn)
        .await
        .map_err(write_error("owner insert"))?;
    Ok(())
}

/// The row as stored, locked for this transaction; `None` if it does not exist.
pub(crate) async fn lock_row(
    conn: &mut PgConnection,
    table: &str,
    id: Uuid,
) -> Result<Option<Value>, ApiError> {
    let sql = format!("SELECT to_jsonb(t) FROM {table} t WHERE t.id = $1 FOR UPDATE");
    sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
        .bind(id)
        .fetch_optional(conn)
        .await
        .map_err(internal("owner lock"))
}

/// Full-replacement update with the optimistic lock (R4).
pub(crate) async fn update(
    conn: &mut PgConnection,
    spec: &Spec,
    id: Uuid,
    version: i32,
    row: Value,
) -> Result<(), ApiError> {
    let sql = format!(
        "UPDATE {t} SET ({c}) = (SELECT {c} FROM jsonb_populate_record(NULL::{t}, $3)),
                version = version + 1, updated_at = now()
         WHERE id = $1 AND version = $2",
        t = spec.table,
        c = spec.columns
    );
    let n = sqlx::query(sqlx::AssertSqlSafe(sql))
        .bind(id)
        .bind(version)
        .bind(row)
        .execute(&mut *conn)
        .await
        .map_err(write_error("owner update"))?
        .rows_affected();
    let current = if n == 0 {
        current_version(conn, spec.table, id).await?
    } else {
        None
    };
    ensure_version_matched(n, current)
}

pub(crate) async fn current_version(
    conn: &mut PgConnection,
    table: &str,
    id: Uuid,
) -> Result<Option<i32>, ApiError> {
    let sql = format!("SELECT version FROM {table} WHERE id = $1");
    sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
        .bind(id)
        .fetch_optional(conn)
        .await
        .map_err(internal("owner version"))
}

// --- Generic handlers' bodies ----------------------------------------------------------------

pub(crate) async fn begin(
    state: &AppState,
) -> Result<sqlx::Transaction<'static, sqlx::Postgres>, ApiError> {
    let mut tx = state.pool.begin().await.map_err(internal("begin"))?;
    // `projects_featured_key` is checked at commit, so featured swaps work (T027).
    sqlx::query("SET CONSTRAINTS ALL DEFERRED")
        .execute(&mut *tx)
        .await
        .map_err(internal("defer constraints"))?;
    Ok(tx)
}

pub(crate) async fn commit(tx: sqlx::Transaction<'static, sqlx::Postgres>) -> Result<(), ApiError> {
    tx.commit().await.map_err(write_error("commit"))
}

/// Security review N1 (FR-006): after a save, a live (published or scheduled) row must still pass
/// publish validation; otherwise the save is refused with the publish refusal (`422
/// publish-invalid`, the same `problems`) and the transaction rolls back.
pub(crate) async fn refuse_if_live_invalid(
    state: &AppState,
    conn: &mut PgConnection,
    kind: ContentKind,
    id: Uuid,
) -> Result<(), ApiError> {
    let problems = state
        .registry
        .live_problems(conn, kind, id)
        .await
        .map_err(internal("live validation"))?;
    if problems.is_empty() {
        Ok(())
    } else {
        Err(ApiError::PublishInvalid { problems })
    }
}

pub(crate) async fn create_item<I: Editable, O: DeserializeOwned>(
    state: &AppState,
    spec: &Spec,
    input: I,
) -> Result<O, ApiError> {
    let row = input.row()?;
    let id = Uuid::new_v4();
    let mut tx = begin(state).await?;
    insert(&mut tx, spec, id, row).await?;
    input.after_save(&mut tx, id, None).await?;
    let out = read_one(&mut tx, spec, id)
        .await?
        .ok_or(ApiError::NotFound)?;
    commit(tx).await?;
    Ok(out)
}

pub(crate) async fn update_item<I: Editable, O: DeserializeOwned>(
    state: &AppState,
    spec: &Spec,
    id: Uuid,
    input: I,
) -> Result<O, ApiError> {
    let row = input.row()?;
    let mut tx = begin(state).await?;
    let old = lock_row(&mut tx, spec.table, id)
        .await?
        .ok_or(ApiError::NotFound)?;
    update(&mut tx, spec, id, input.version(), row).await?;
    input.after_save(&mut tx, id, Some(&old)).await?;
    refuse_if_live_invalid(state, &mut tx, spec.kind, id).await?;
    let out = read_one(&mut tx, spec, id)
        .await?
        .ok_or(ApiError::NotFound)?;
    commit(tx).await?;
    Ok(out)
}

/// Deletes a draft or archived item (FR-013): its media usages and slug history go with it;
/// a reference from another item is `409 in-use`.
pub(crate) async fn delete_item(
    state: &AppState,
    session: &Owner,
    spec: &Spec,
    id: Uuid,
) -> Result<(), ApiError> {
    let mut tx = begin(state).await?;
    let old = lock_row(&mut tx, spec.table, id)
        .await?
        .ok_or(ApiError::NotFound)?;
    let from: State = old
        .get("state")
        .cloned()
        .map(decode)
        .transpose()?
        .ok_or(ApiError::NotFound)?;
    transition(Kind::Standard, from, Action::Delete)?;
    crate::features::portfolio::usage::clear(&mut tx, spec.kind, id).await?;
    if spec.kind == ContentKind::Project {
        sqlx::query!(
            "DELETE FROM slug_history WHERE kind = 'project' AND item_id = $1",
            id
        )
        .execute(&mut *tx)
        .await
        .map_err(internal("slug history delete"))?;
    }
    let sql = format!("DELETE FROM {} WHERE id = $1", spec.table);
    if let Err(e) = sqlx::query(sqlx::AssertSqlSafe(sql))
        .bind(id)
        .execute(&mut *tx)
        .await
    {
        if sqlstate(&e).as_deref() == Some("23001") {
            drop(tx);
            let mut conn = state.pool.acquire().await.map_err(internal("acquire"))?;
            let used_by = used_by(&mut conn, &state.registry, spec.kind, id).await?;
            return Err(ApiError::InUse { used_by });
        }
        return Err(ApiError::internal("owner delete", e));
    }
    record(
        &mut tx,
        session,
        EventType::ContentDeleted,
        spec.kind,
        Some(id),
    )
    .await?;
    commit(tx).await
}

/// Items that reference `id` and block its deletion.
pub(crate) async fn used_by(
    conn: &mut PgConnection,
    registry: &crate::features::publishing::registry::Registry,
    kind: ContentKind,
    id: Uuid,
) -> Result<Vec<UsedBy>, ApiError> {
    let refs: Vec<(String, Uuid)> = match kind {
        ContentKind::SkillGroup => sqlx::query_as(
            "SELECT DISTINCT 'project', ps.project_id FROM project_skills ps
               JOIN skills s ON s.id = ps.skill_id WHERE s.group_id = $1
             UNION SELECT DISTINCT 'experience', es.experience_id FROM experience_skills es
               JOIN skills s ON s.id = es.skill_id WHERE s.group_id = $1
             ORDER BY 1, 2",
        ),
        ContentKind::Project => sqlx::query_as(
            "SELECT DISTINCT 'experience', experience_id FROM experience_projects
             WHERE project_id = $1 ORDER BY 2",
        ),
        _ => return Ok(Vec::new()),
    }
    .bind(id)
    .fetch_all(&mut *conn)
    .await
    .map_err(internal("used by"))?;
    titled(conn, registry, refs).await
}

/// `{kind, id, title}` for each reference, titled through the publishing registry.
pub(crate) async fn titled(
    conn: &mut PgConnection,
    registry: &crate::features::publishing::registry::Registry,
    refs: Vec<(String, Uuid)>,
) -> Result<Vec<UsedBy>, ApiError> {
    let mut out = Vec::with_capacity(refs.len());
    for (kind, id) in refs {
        let title = match ContentKind::parse(&kind) {
            Some(k) => registry
                .describe(&mut *conn, k, Some(id))
                .await
                .map_err(internal("title"))?,
            None => None,
        };
        out.push(UsedBy {
            kind,
            id,
            title: title.unwrap_or_default(),
        });
    }
    Ok(out)
}

/// One content audit event (R11): `{kind, id, trigger: "owner"}`.
pub(crate) async fn record(
    conn: &mut PgConnection,
    session: &Owner,
    event: EventType,
    kind: ContentKind,
    id: Option<Uuid>,
) -> Result<(), ApiError> {
    let e = Event::new(event, Outcome::Success)
        .session(session.live.id)
        .client(&session.client.source, &session.client.browser)
        .details(Details {
            kind: Some(kind),
            id,
            trigger: Some(Trigger::Owner),
            ..Details::default()
        });
    events::record(conn, &e)
        .await
        .map_err(internal("content event"))
}

pub(crate) fn parse_id(id: &str) -> Result<Uuid, ApiError> {
    Uuid::try_parse(id).map_err(|_| ApiError::NotFound)
}

/// Typed CRUD routes for one list type: `GET|POST {path}`, `GET|PUT|DELETE {path}/{id}`.
macro_rules! crud {
    (
        $module:ident, $spec:path, $input:ty, $output:ty,
        $path:literal, $path_id:literal, $path_order:literal,
        $list:literal, $create:literal, $get:literal, $put:literal, $delete:literal,
        $order:literal
    ) => {
        pub mod $module {
            use axum::extract::{Path, State};
            use axum::http::StatusCode;
            use axum::Json;
            use $crate::AppState;
            use $crate::core::error::{ApiError, Problem};
            use $crate::features::portfolio::owner::{self as o, Owner};
            #[allow(unused_imports)]
            use super::*;

            #[utoipa::path(get, path = $path, operation_id = $list, tag = "owner-portfolio",
                responses(
                    (status = 200, description = "Every item, in order", body = Vec<$output>),
                    (status = 401, description = "No valid session", body = Problem, content_type = "application/problem+json"),
                    (status = 403, description = "Level check failed", body = Problem, content_type = "application/problem+json"),
                    (status = "default", description = "Error", body = Problem, content_type = "application/problem+json"),
                ))]
            pub async fn list(
                State(state): State<AppState>,
                _s: Owner,
            ) -> Result<Json<Vec<$output>>, ApiError> {
                let mut conn = state.pool.acquire().await.map_err(o::internal("acquire"))?;
                Ok(Json(o::read_all(&mut conn, &$spec).await?))
            }

            #[utoipa::path(post, path = $path, operation_id = $create, tag = "owner-portfolio",
                request_body = $input,
                params(("x-csrf-token" = String, Header, description = "The session's token")),
                responses(
                    (status = 201, description = "Created as a private draft", body = $output),
                    (status = 400, description = "Invalid input", body = Problem, content_type = "application/problem+json"),
                    (status = 401, description = "No valid session", body = Problem, content_type = "application/problem+json"),
                    (status = 403, description = "CSRF, Origin or level check failed", body = Problem, content_type = "application/problem+json"),
                    (status = 422, description = "Field problems (`invalid-input`, e.g. slug taken)", body = Problem, content_type = "application/problem+json"),
                    (status = "default", description = "Error", body = Problem, content_type = "application/problem+json"),
                ))]
            pub async fn create(
                State(state): State<AppState>,
                _s: Owner,
                body: Result<Json<$input>, axum::extract::rejection::JsonRejection>,
            ) -> Result<(StatusCode, Json<$output>), ApiError> {
                let Json(input) = body.map_err(|_| ApiError::BadRequest)?;
                let out = o::create_item(&state, &$spec, input).await?;
                Ok((StatusCode::CREATED, Json(out)))
            }

            #[utoipa::path(get, path = $path_id, operation_id = $get, tag = "owner-portfolio",
                params(("id" = String, Path, description = "The item id")),
                responses(
                    (status = 200, description = "The item", body = $output),
                    (status = 401, description = "No valid session", body = Problem, content_type = "application/problem+json"),
                    (status = 403, description = "Level check failed", body = Problem, content_type = "application/problem+json"),
                    (status = 404, description = "No such item", body = Problem, content_type = "application/problem+json"),
                    (status = "default", description = "Error", body = Problem, content_type = "application/problem+json"),
                ))]
            pub async fn get(
                State(state): State<AppState>,
                _s: Owner,
                Path(id): Path<String>,
            ) -> Result<Json<$output>, ApiError> {
                let id = o::parse_id(&id)?;
                let mut conn = state.pool.acquire().await.map_err(o::internal("acquire"))?;
                o::read_one(&mut conn, &$spec, id).await?.map(Json).ok_or(ApiError::NotFound)
            }

            #[utoipa::path(put, path = $path_id, operation_id = $put, tag = "owner-portfolio",
                request_body = $input,
                params(
                    ("id" = String, Path, description = "The item id"),
                    ("x-csrf-token" = String, Header, description = "The session's token"),
                ),
                responses(
                    (status = 200, description = "Saved", body = $output),
                    (status = 400, description = "Invalid input", body = Problem, content_type = "application/problem+json"),
                    (status = 401, description = "No valid session", body = Problem, content_type = "application/problem+json"),
                    (status = 403, description = "CSRF, Origin or level check failed", body = Problem, content_type = "application/problem+json"),
                    (status = 404, description = "No such item", body = Problem, content_type = "application/problem+json"),
                    (status = 409, description = "Changed elsewhere (`currentVersion`) or a removed child is in use", body = Problem, content_type = "application/problem+json"),
                    (status = 422, description = "Field problems: `invalid-input` (e.g. slug taken, a non-https evidence link), or `publish-invalid` when the item is published or scheduled and the save would fail its publish checks", body = Problem, content_type = "application/problem+json"),
                    (status = "default", description = "Error", body = Problem, content_type = "application/problem+json"),
                ))]
            pub async fn put(
                State(state): State<AppState>,
                _s: Owner,
                Path(id): Path<String>,
                body: Result<Json<$input>, axum::extract::rejection::JsonRejection>,
            ) -> Result<Json<$output>, ApiError> {
                let id = o::parse_id(&id)?;
                let Json(input) = body.map_err(|_| ApiError::BadRequest)?;
                Ok(Json(o::update_item(&state, &$spec, id, input).await?))
            }

            #[utoipa::path(delete, path = $path_id, operation_id = $delete, tag = "owner-portfolio",
                params(
                    ("id" = String, Path, description = "The item id"),
                    ("x-csrf-token" = String, Header, description = "The session's token"),
                ),
                responses(
                    (status = 204, description = "Deleted"),
                    (status = 401, description = "No valid session", body = Problem, content_type = "application/problem+json"),
                    (status = 403, description = "CSRF, Origin or level check failed", body = Problem, content_type = "application/problem+json"),
                    (status = 404, description = "No such item", body = Problem, content_type = "application/problem+json"),
                    (status = 409, description = "In use (`usedBy`), or not a draft or archived item (`invalid-transition`)", body = Problem, content_type = "application/problem+json"),
                    (status = "default", description = "Error", body = Problem, content_type = "application/problem+json"),
                ))]
            pub async fn delete(
                State(state): State<AppState>,
                s: Owner,
                Path(id): Path<String>,
            ) -> Result<StatusCode, ApiError> {
                let id = o::parse_id(&id)?;
                o::delete_item(&state, &s, &$spec, id).await?;
                Ok(StatusCode::NO_CONTENT)
            }

            #[utoipa::path(put, path = $path_order, operation_id = $order, tag = "owner-portfolio",
                request_body = o::transitions::OrderInput,
                params(("x-csrf-token" = String, Header, description = "The session's token")),
                responses(
                    (status = 204, description = "Saved"),
                    (status = 400, description = "Not exactly the items of the type", body = Problem, content_type = "application/problem+json"),
                    (status = 401, description = "No valid session", body = Problem, content_type = "application/problem+json"),
                    (status = 403, description = "CSRF, Origin or level check failed", body = Problem, content_type = "application/problem+json"),
                    (status = "default", description = "Error", body = Problem, content_type = "application/problem+json"),
                ))]
            pub async fn order(
                State(state): State<AppState>,
                _s: Owner,
                b: o::transitions::Body<o::transitions::OrderInput>,
            ) -> Result<StatusCode, ApiError> {
                o::transitions::set_order(&state, $spec.table, b).await
            }

            pub fn router() -> utoipa_axum::router::OpenApiRouter<AppState> {
                utoipa_axum::router::OpenApiRouter::new()
                    .routes(utoipa_axum::routes!(list, create))
                    .routes(utoipa_axum::routes!(get, put, delete))
                    .routes(utoipa_axum::routes!(order))
            }
        }
    };
}
pub(crate) use crud;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_convert_both_ways() {
        assert_eq!(snake("bioLongEn"), "bio_long_en");
        assert_eq!(snake("slug"), "slug");
        let v = camel_keys(serde_json::json!({"start_month": "2024-01",
            "links": [{"label_en": "x"}], "case_study": {"results": [{"evidence_url": "u"}]}}));
        assert_eq!(v["startMonth"], "2024-01");
        assert_eq!(v["links"][0]["labelEn"], "x");
        assert_eq!(v["caseStudy"]["results"][0]["evidenceUrl"], "u");
    }

    #[test]
    fn months_parse_strictly_and_store_as_dates() {
        let m: Month = serde_json::from_str("\"2024-03\"").unwrap();
        assert_eq!(serde_json::to_string(&m).unwrap(), "\"2024-03-01\"");
        for bad in [
            "\"2024-3\"",
            "\"2024-13\"",
            "\"24-03\"",
            "\"2024-03-01\"",
            "\"x\"",
        ] {
            assert!(serde_json::from_str::<Month>(bad).is_err(), "{bad}");
        }
        assert!(omitted_ok(&[]) && omitted_ok(&["vi".into()]));
        assert!(!omitted_ok(&["en".into(), "vi".into()]) && !omitted_ok(&["fr".into()]));
    }
}
