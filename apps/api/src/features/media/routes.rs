//! Owner media API (T020; contracts/cms-api.md § Owner, R12, R15; FR-013, FR-016–FR-020).
//!
//! Every route needs a `full` session (and CSRF on unsafe methods) and answers `no-store` (the
//! `/api/v1/owner` layer). Uploads, in this order, so a refused or abusive request costs little:
//! 1. session and CSRF (extractor);
//! 2. the `media_upload` throttle: 60 per 10 min per session, reserved in PostgreSQL. Refusal
//!    events are written only after this reservation; a throttled session writes at most one per
//!    window (004 review F1);
//! 3. an [`IngestPermit`](super::pool::IngestPermit), or `503 #busy`, before the body is read;
//! 4. the body, streamed through a 10 MB [`SizeCap`];
//! 5. ingest (sniff, decode, re-encode) on the blocking pool;
//! 6. files staged in `tmp/`, the row inserted, then the files moved into place (R7).

use axum::extract::multipart::{Field, MultipartError, MultipartRejection};
use axum::extract::{Multipart, Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use serde::{Deserialize, Serialize};
use sqlx::PgConnection;
use time::OffsetDateTime;
use utoipa::ToSchema;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;
use uuid::Uuid;

use super::filename::{Disposition, path_segment, pdf_download_name, sanitize_name};
use super::ingest::{Ingested, Kind as IngestKind, MAX_BYTES, SizeCap};
use super::serve::{byte_headers, parse_width, sha8};
use super::store::{Ext, StoredFile};
use crate::AppState;
use crate::core::error::{ApiError, MediaRefusal, Problem, UsedBy, ensure_version_matched};
use crate::features::identity::events::{self, Details, Event, EventType, Outcome, ThrottleScope};
use crate::features::identity::extract::{Session, level};
use crate::features::publishing::registry::{ContentKind, Registry};
use crate::features::publishing::{State as PublishState, Visibility};

/// Body limit of the media routes: one 10 MB file plus the small text fields.
pub const BODY_LIMIT: usize = MAX_BYTES + 64 * 1024;
/// R12: uploads (and replacements) per session per window.
pub const UPLOAD_LIMIT: i32 = 60;
pub const UPLOAD_WINDOW: std::time::Duration = std::time::Duration::from_secs(10 * 60);
/// R15: owner media list page size.
pub const PAGE: i64 = 50;
/// Longest text field accepted in a multipart form.
const TEXT_FIELD_MAX: usize = 2 * 1024;
const ALT_MAX: usize = 300;
const RIGHTS_MAX: usize = 200;
const QUERY_MAX: usize = 100;

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(list_media, upload_media))
        .routes(routes!(get_media, update_media, delete_media))
        .routes(routes!(replace_media))
        .routes(routes!(raw_media))
        .layer(axum::extract::DefaultBodyLimit::max(BODY_LIMIT))
}

fn internal(context: &'static str) -> impl FnOnce(sqlx::Error) -> ApiError {
    move |e| ApiError::internal(context, e)
}

// --- Representations -------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum MediaKind {
    Image,
    Document,
}

impl MediaKind {
    fn parse(s: &str) -> Option<Self> {
        match s {
            "image" => Some(Self::Image),
            "document" => Some(Self::Document),
            _ => None,
        }
    }
    fn as_str(self) -> &'static str {
        match self {
            Self::Image => "image",
            Self::Document => "document",
        }
    }
}

/// A media asset as the owner sees it.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct OwnerMedia {
    #[schema(value_type = String)]
    pub id: Uuid,
    pub kind: MediaKind,
    pub content_type: String,
    pub bytes: i64,
    pub width: Option<i32>,
    pub height: Option<i32>,
    /// The sanitized upload name (owner only; never public).
    pub original_name: String,
    pub alt_en: Option<String>,
    pub alt_vi: Option<String>,
    pub decorative: bool,
    pub caption_en: Option<String>,
    pub caption_vi: Option<String>,
    pub rights: String,
    pub omitted_locales: Vec<String>,
    /// WebP widths produced for an image.
    pub variants: Vec<i32>,
    pub state: PublishState,
    pub visibility: Visibility,
    #[serde(with = "time::serde::rfc3339::option")]
    #[schema(value_type = Option<String>, format = DateTime)]
    pub scheduled_at: Option<OffsetDateTime>,
    #[serde(with = "time::serde::rfc3339::option")]
    #[schema(value_type = Option<String>, format = DateTime)]
    pub published_at: Option<OffsetDateTime>,
    pub version: i32,
    #[serde(with = "time::serde::rfc3339")]
    #[schema(value_type = String, format = DateTime)]
    pub created_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    #[schema(value_type = String, format = DateTime)]
    pub updated_at: OffsetDateTime,
    /// Problems left by a failed schedule or the import (FR-031); empty otherwise.
    #[schema(value_type = Vec<Object>)]
    pub attention: serde_json::Value,
    /// Owner-only preview of the stored master.
    pub raw_url: String,
    /// Owner-only preview of the smallest variant (images).
    pub thumbnail_url: Option<String>,
    /// The public address; null when no published public item uses the file (it is then not
    /// served, security review N2).
    pub public_url: Option<String>,
}

/// One asset with the items that use it (FR-020).
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct OwnerMediaDetail {
    #[serde(flatten)]
    pub media: OwnerMedia,
    pub used_by: Vec<UsedBy>,
}

/// One page of the media library, newest first (R15).
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct OwnerMediaPage {
    pub items: Vec<OwnerMedia>,
    /// Pass as `cursor` for the next page; absent on the last page.
    pub next_cursor: Option<String>,
}

/// `multipart/form-data` of `POST /owner/media` (documentation only).
#[allow(dead_code)]
#[derive(ToSchema)]
#[serde(rename_all = "camelCase")]
struct UploadForm {
    /// JPEG, PNG, WebP or PDF, at most 10 MB.
    #[schema(value_type = String, format = Binary)]
    file: Vec<u8>,
    /// Who holds the rights (1–200 characters).
    rights: String,
    alt_en: Option<String>,
    alt_vi: Option<String>,
    caption_en: Option<String>,
    caption_vi: Option<String>,
    /// `true` for a purely decorative image (no alt text needed).
    decorative: Option<bool>,
}

/// `multipart/form-data` of `POST /owner/media/{id}/replace` (documentation only).
#[allow(dead_code)]
#[derive(ToSchema)]
struct ReplaceForm {
    /// A file of the same kind (image for an image, PDF for a document).
    #[schema(value_type = String, format = Binary)]
    file: Vec<u8>,
    /// The version the owner edited.
    version: i32,
}

/// `PUT /owner/media/{id}`: the descriptive metadata.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MediaMetadata {
    pub version: i32,
    pub alt_en: Option<String>,
    pub alt_vi: Option<String>,
    pub caption_en: Option<String>,
    pub caption_vi: Option<String>,
    #[serde(default)]
    pub decorative: bool,
    pub rights: String,
    #[serde(default)]
    pub omitted_locales: Vec<String>,
}

// --- Rows ------------------------------------------------------------------------------------

struct Row {
    id: Uuid,
    kind: String,
    content_type: String,
    bytes: i64,
    width: Option<i32>,
    height: Option<i32>,
    sha256: Vec<u8>,
    original_name: String,
    alt_en: Option<String>,
    alt_vi: Option<String>,
    decorative: bool,
    caption_en: Option<String>,
    caption_vi: Option<String>,
    rights: String,
    omitted_locales: Vec<String>,
    variants: Vec<i32>,
    state: PublishState,
    visibility: Visibility,
    scheduled_at: Option<OffsetDateTime>,
    published_at: Option<OffsetDateTime>,
    version: i32,
    created_at: OffsetDateTime,
    updated_at: OffsetDateTime,
    attention: serde_json::Value,
}

impl Row {
    /// `served`: whether the public routes serve the file ([`super::serve::served`]);
    /// `pdf_name`: for a document, the published résumé file name it serves under
    /// ([`super::serve::resume_names`], security review N6).
    fn into_owner(self, served: bool, pdf_name: Option<&str>) -> OwnerMedia {
        let kind = MediaKind::parse(&self.kind).unwrap_or(MediaKind::Image);
        let base = format!("/api/v1/owner/media/{}/raw", self.id);
        let h = sha8(&self.sha256);
        let public_url = served
            .then(|| match kind {
                MediaKind::Image => Ext::from_content_type(&self.content_type)
                    .map(|e| format!("/media/{}/{h}/original.{}", self.id, e.as_str())),
                MediaKind::Document => {
                    pdf_name.map(|n| format!("/files/{}/{h}/{}", self.id, path_segment(n)))
                }
            })
            .flatten();
        OwnerMedia {
            id: self.id,
            kind,
            content_type: self.content_type,
            bytes: self.bytes,
            width: self.width,
            height: self.height,
            original_name: self.original_name,
            alt_en: self.alt_en,
            alt_vi: self.alt_vi,
            decorative: self.decorative,
            caption_en: self.caption_en,
            caption_vi: self.caption_vi,
            rights: self.rights,
            omitted_locales: self.omitted_locales,
            thumbnail_url: self.variants.iter().min().map(|w| format!("{base}/{w}")),
            variants: self.variants,
            state: self.state,
            visibility: self.visibility,
            scheduled_at: self.scheduled_at,
            published_at: self.published_at,
            version: self.version,
            created_at: self.created_at,
            updated_at: self.updated_at,
            attention: self.attention,
            raw_url: format!("{base}/original"),
            public_url,
        }
    }
}

async fn fetch(conn: &mut PgConnection, id: Uuid) -> Result<Option<OwnerMedia>, ApiError> {
    let row = sqlx::query_as!(
        Row,
        r#"SELECT id, kind::text AS "kind!", content_type, bytes, width, height, sha256,
                  original_name, alt_en, alt_vi, decorative, caption_en, caption_vi, rights,
                  omitted_locales, variants, state AS "state: PublishState",
                  visibility AS "visibility: Visibility", scheduled_at, published_at, version,
                  created_at, updated_at, attention
           FROM media_assets WHERE id = $1"#,
        id
    )
    .fetch_optional(&mut *conn)
    .await
    .map_err(internal("media fetch"))?;
    let Some(row) = row else {
        return Ok(None);
    };
    let used = super::serve::served(&mut *conn, &[id])
        .await
        .map_err(internal("media served"))?;
    let names = super::serve::resume_names(conn, &[id])
        .await
        .map_err(internal("media resume names"))?;
    let pdf_name = names.get(&id).and_then(|n| n.first()).map(String::as_str);
    Ok(Some(row.into_owner(used.contains(&id), pdf_name)))
}

/// The items that use an asset: `media_usages` plus the direct references (profile images,
/// résumés), each named through the publishing registry in `AppState` (media never imports the
/// content modules).
async fn used_by(
    conn: &mut PgConnection,
    registry: &Registry,
    id: Uuid,
) -> Result<Vec<UsedBy>, ApiError> {
    let rows = sqlx::query!(
        r#"SELECT owner_kind AS "kind!", owner_id AS "id!" FROM media_usages WHERE media_id = $1
           UNION SELECT 'profile', '00000000-0000-0000-0000-000000000000'::uuid FROM profile
                 WHERE portrait_id = $1 OR share_image_id = $1
           UNION SELECT 'resume', id FROM resumes WHERE media_id = $1
           ORDER BY 1, 2"#,
        id
    )
    .fetch_all(&mut *conn)
    .await
    .map_err(internal("media used by"))?;
    let mut out = Vec::with_capacity(rows.len());
    for r in rows {
        let title = match ContentKind::parse(&r.kind) {
            Some(kind) => registry
                .describe(&mut *conn, kind, Some(r.id))
                .await
                .map_err(internal("media used by title"))?,
            None => None,
        };
        out.push(UsedBy {
            kind: r.kind,
            id: r.id,
            title: title.unwrap_or_default(),
        });
    }
    Ok(out)
}

// --- Audit -----------------------------------------------------------------------------------

fn event(
    kind: EventType,
    outcome: Outcome,
    session: &Session<level::Full>,
    details: Details,
) -> Event {
    Event::new(kind, outcome)
        .session(session.live.id)
        .client(&session.client.source, &session.client.browser)
        .details(details)
}

fn about(id: Option<Uuid>) -> Details {
    Details {
        kind: Some(ContentKind::Media),
        id,
        ..Details::default()
    }
}

/// A refused upload, after the throttle reservation (the caller's order guarantees it).
async fn refused(state: &AppState, session: &Session<level::Full>, id: Option<Uuid>) {
    let e = event(
        EventType::MediaUploadRefused,
        Outcome::Failure,
        session,
        about(id),
    );
    events::record_or_log(&state.pool, &e).await;
}

// --- Upload throttle (R12) -------------------------------------------------------------------

fn interval(d: std::time::Duration) -> sqlx::postgres::types::PgInterval {
    sqlx::postgres::types::PgInterval {
        months: 0,
        days: 0,
        microseconds: i64::try_from(d.as_micros()).unwrap_or(i64::MAX),
    }
}

/// Reserves one upload for the session in one upsert (`auth_throttle`, key `media:<session>`),
/// before the body is read. Over the limit: `429` with `Retry-After`, and a refusal event only for
/// the first refusal of the window.
async fn reserve_upload(state: &AppState, session: &Session<level::Full>) -> Result<(), ApiError> {
    let key = format!("media:{}", session.live.id);
    let row = sqlx::query!(
        r#"INSERT INTO auth_throttle AS t (scope_key, window_start, attempts)
           VALUES ($1, now(), 1)
           ON CONFLICT (scope_key) DO UPDATE SET
             window_start = CASE WHEN t.window_start <= now() - $2::interval THEN now() ELSE t.window_start END,
             attempts = CASE WHEN t.window_start <= now() - $2::interval THEN 1
                             ELSE LEAST(t.attempts, 2147483646) + 1 END
           RETURNING attempts,
                     EXTRACT(EPOCH FROM window_start + $2::interval - now())::float8 AS "remaining!""#,
        key,
        interval(UPLOAD_WINDOW),
    )
    .fetch_one(&state.pool)
    .await
    .map_err(internal("media throttle"))?;
    if row.attempts <= UPLOAD_LIMIT {
        return Ok(());
    }
    let retry_after_secs = row.remaining.max(1.0).ceil() as u64;
    if row.attempts == UPLOAD_LIMIT + 1 {
        let e = event(
            EventType::MediaUploadRefused,
            Outcome::Failure,
            session,
            Details {
                scope: Some(ThrottleScope::MediaUpload),
                retry_after_secs: Some(retry_after_secs),
                kind: Some(ContentKind::Media),
                ..Details::default()
            },
        );
        events::record_or_log(&state.pool, &e).await;
    }
    Err(ApiError::RateLimited { retry_after_secs })
}

// --- Multipart -------------------------------------------------------------------------------

#[derive(Default)]
struct Form {
    file: Option<(Vec<u8>, String)>,
    text: std::collections::BTreeMap<&'static str, String>,
}

impl Form {
    fn take(&mut self, name: &str) -> Option<String> {
        self.text.remove(name)
    }
}

fn multipart_error(e: MultipartError) -> ApiError {
    if e.status() == StatusCode::PAYLOAD_TOO_LARGE {
        ApiError::MediaRefused {
            reason: MediaRefusal::Size,
        }
    } else {
        ApiError::BadRequest
    }
}

async fn read_text(mut field: Field<'_>) -> Result<String, ApiError> {
    let mut buf = Vec::new();
    while let Some(chunk) = field.chunk().await.map_err(multipart_error)? {
        if buf.len() + chunk.len() > TEXT_FIELD_MAX {
            return Err(ApiError::BadRequest);
        }
        buf.extend_from_slice(&chunk);
    }
    String::from_utf8(buf).map_err(|_| ApiError::BadRequest)
}

/// Reads the form: one `file` (through the 10 MB cap) and the `allowed` text fields, each once.
async fn read_form(mut mp: Multipart, allowed: &[&'static str]) -> Result<Form, ApiError> {
    let mut form = Form::default();
    while let Some(mut field) = mp.next_field().await.map_err(multipart_error)? {
        let name = field.name().unwrap_or_default().to_owned();
        if name == "file" {
            if form.file.is_some() {
                return Err(ApiError::BadRequest);
            }
            let original = sanitize_name(field.file_name().unwrap_or_default());
            let mut cap = SizeCap::standard();
            let mut bytes = Vec::new();
            while let Some(chunk) = field.chunk().await.map_err(multipart_error)? {
                cap.admit(chunk.len())
                    .map_err(|reason| ApiError::MediaRefused { reason })?;
                bytes.extend_from_slice(&chunk);
            }
            form.file = Some((bytes, original));
        } else if let Some(key) = allowed.iter().find(|k| **k == name) {
            if form.text.contains_key(key) {
                return Err(ApiError::BadRequest);
            }
            let value = read_text(field).await?;
            form.text.insert(key, value);
        } else {
            return Err(ApiError::BadRequest);
        }
    }
    Ok(form)
}

/// Optional text: trimmed, empty is absent, at most `max` characters.
fn optional(value: Option<String>, max: usize) -> Result<Option<String>, ApiError> {
    match value.map(|v| v.trim().to_owned()) {
        None => Ok(None),
        Some(v) if v.is_empty() => Ok(None),
        Some(v) if v.chars().count() > max || v.chars().any(char::is_control) => {
            Err(ApiError::BadRequest)
        }
        Some(v) => Ok(Some(v)),
    }
}

fn required(value: Option<String>, max: usize) -> Result<String, ApiError> {
    optional(value, max)?.ok_or(ApiError::BadRequest)
}

fn omitted(locales: Vec<String>) -> Result<Vec<String>, ApiError> {
    match locales.as_slice() {
        [] => Ok(locales),
        [one] if one == "en" || one == "vi" => Ok(locales),
        _ => Err(ApiError::BadRequest),
    }
}

// --- Staging ---------------------------------------------------------------------------------

/// Stages the ingested files for `id` (blocking I/O off the runtime).
async fn stage(
    state: &AppState,
    id: Uuid,
    ingested: std::sync::Arc<Ingested>,
) -> Result<super::store::Staged, ApiError> {
    let store = state.media.store.clone();
    tokio::task::spawn_blocking(move || store.stage(id, &ingested))
        .await
        .map_err(|e| ApiError::internal("media stage task", e))?
        .map_err(|e| ApiError::internal("media stage", e))
}

/// Places staged files in their hash directory *before* any row names that hash (N5): the row
/// never points at files that are not all there. A failure answers `500` and changes no row.
async fn place_files(state: &AppState, staged: super::store::Staged) -> Result<(), ApiError> {
    let store = state.media.store.clone();
    tokio::task::spawn_blocking(move || store.place(staged))
        .await
        .map_err(|e| ApiError::internal("media place task", e))?
        .map_err(|e| ApiError::internal("media place", e))
}

/// How long a replace waits for its row (N5 design §7): a stuck operator session cannot hold a
/// replace, or a pooled connection, indefinitely.
const ROW_LOCK_WAIT: &str = "SET LOCAL lock_timeout = '3s'";

/// SQLSTATE 55P03 (`lock_timeout`) is `503 #busy`; anything else is internal.
fn locked(context: &'static str) -> impl FnOnce(sqlx::Error) -> ApiError {
    move |e| match &e {
        sqlx::Error::Database(db) if db.code().as_deref() == Some("55P03") => {
            tracing::warn!(context, "media row lock wait timed out");
            ApiError::Busy {
                retry_after_secs: 2,
            }
        }
        _ => ApiError::internal(context, e),
    }
}

/// The owner-supplied metadata of a new asset; `original_name` is already sanitised.
pub(crate) struct NewAsset<'a> {
    pub original_name: &'a str,
    pub alt_en: Option<&'a str>,
    pub alt_vi: Option<&'a str>,
    pub decorative: bool,
    pub caption_en: Option<&'a str>,
    pub caption_vi: Option<&'a str>,
    pub rights: &'a str,
    /// Set by the portfolio import (T037) only.
    pub import_key: Option<&'a str>,
}

/// The asset row for an ingested file (draft, private). The one insert both the upload route and
/// the portfolio import use, so imports get no other path into `media_assets`.
pub(crate) async fn insert_asset(
    conn: &mut PgConnection,
    id: Uuid,
    ingested: &Ingested,
    meta: &NewAsset<'_>,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        r#"INSERT INTO media_assets (id, kind, content_type, bytes, width, height, sha256,
                                     original_name, alt_en, alt_vi, decorative, caption_en,
                                     caption_vi, rights, variants, import_key)
           VALUES ($1, $2::text::media_kind, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14,
                   $15, $16)"#,
        id,
        kind_of(ingested).as_str(),
        ingested.content_type,
        i64::try_from(ingested.master.len()).unwrap_or(i64::MAX),
        dim(ingested.width),
        dim(ingested.height),
        &ingested.sha256[..],
        meta.original_name,
        meta.alt_en,
        meta.alt_vi,
        meta.decorative,
        meta.caption_en,
        meta.caption_vi,
        meta.rights,
        &widths(ingested),
        meta.import_key,
    )
    .execute(conn)
    .await
    .map(|_| ())
}

pub(crate) fn kind_of(i: &Ingested) -> MediaKind {
    match i.kind {
        IngestKind::Image => MediaKind::Image,
        IngestKind::Document => MediaKind::Document,
    }
}

fn widths(i: &Ingested) -> Vec<i32> {
    i.variants
        .iter()
        .filter_map(|v| i32::try_from(v.width).ok())
        .collect()
}

fn dim(v: Option<u32>) -> Option<i32> {
    v.and_then(|v| i32::try_from(v).ok())
}

// --- GET /owner/media ------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
struct ListQuery {
    cursor: Option<String>,
    kind: Option<String>,
    q: Option<String>,
}

/// `<unix micros>.<uuid>` of the last item of a page.
fn encode_cursor(at: OffsetDateTime, id: Uuid) -> String {
    format!("{}.{id}", at.unix_timestamp_nanos() / 1_000)
}

fn decode_cursor(raw: &str) -> Option<(OffsetDateTime, Uuid)> {
    let (micros, id) = raw.split_once('.')?;
    if micros.is_empty() || micros.len() > 19 || !micros.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let micros: i128 = micros.parse().ok()?;
    let at = OffsetDateTime::from_unix_timestamp_nanos(micros * 1_000).ok()?;
    Some((at, Uuid::try_parse(id).ok()?))
}

/// `%`, `_` and `\` matched literally in `ILIKE … ESCAPE '\'`.
fn like_pattern(q: &str) -> String {
    let mut out = String::with_capacity(q.len() + 2);
    out.push('%');
    for c in q.chars() {
        if matches!(c, '%' | '_' | '\\') {
            out.push('\\');
        }
        out.push(c);
    }
    out.push('%');
    out
}

/// The media library, newest first, 50 per page (R15). `q` matches the name and alt text.
#[utoipa::path(
    get,
    path = "/media",
    operation_id = "listOwnerMedia",
    tag = "owner-media",
    params(
        ("cursor" = Option<String>, Query, description = "`nextCursor` of the previous page"),
        ("kind" = Option<MediaKind>, Query, description = "Only images or only documents"),
        ("q" = Option<String>, Query, description = "Text in the name or alt text (max 100)"),
    ),
    responses(
        (status = 200, description = "One page, newest first", body = OwnerMediaPage),
        (status = 400, description = "Malformed cursor, kind or query", body = Problem, content_type = "application/problem+json"),
        (status = 401, description = "No valid session", body = Problem, content_type = "application/problem+json"),
        (status = 403, description = "Level check failed", body = Problem, content_type = "application/problem+json"),
        (status = "default", description = "Error", body = Problem, content_type = "application/problem+json"),
    )
)]
async fn list_media(
    State(state): State<AppState>,
    _session: Session<level::Full>,
    query: Result<Query<ListQuery>, axum::extract::rejection::QueryRejection>,
) -> Result<axum::Json<OwnerMediaPage>, ApiError> {
    let Query(query) = query.map_err(|_| ApiError::BadRequest)?;
    let cursor = match query.cursor.as_deref() {
        None | Some("") => None,
        Some(raw) => Some(decode_cursor(raw).ok_or(ApiError::BadRequest)?),
    };
    let kind = match query.kind.as_deref() {
        None | Some("") => None,
        Some(k) => Some(MediaKind::parse(k).ok_or(ApiError::BadRequest)?),
    };
    let q = optional(query.q, QUERY_MAX)?.map(|q| like_pattern(&q));
    let mut rows = sqlx::query_as!(
        Row,
        r#"SELECT id, kind::text AS "kind!", content_type, bytes, width, height, sha256,
                  original_name, alt_en, alt_vi, decorative, caption_en, caption_vi, rights,
                  omitted_locales, variants, state AS "state: PublishState",
                  visibility AS "visibility: Visibility", scheduled_at, published_at, version,
                  created_at, updated_at, attention
           FROM media_assets
           WHERE ($1::timestamptz IS NULL OR (created_at, id) < ($1, $2::uuid))
             AND ($3::text IS NULL OR kind::text = $3)
             AND ($4::text IS NULL OR original_name ILIKE $4 ESCAPE '\'
                  OR alt_en ILIKE $4 ESCAPE '\' OR alt_vi ILIKE $4 ESCAPE '\')
           ORDER BY created_at DESC, id DESC
           LIMIT $5"#,
        cursor.map(|c| c.0),
        cursor.map(|c| c.1),
        kind.map(MediaKind::as_str),
        q,
        PAGE + 1,
    )
    .fetch_all(&state.pool)
    .await
    .map_err(internal("media list"))?;
    let more = rows.len() as i64 > PAGE;
    rows.truncate(PAGE as usize);
    let next_cursor = more
        .then(|| rows.last().map(|r| encode_cursor(r.created_at, r.id)))
        .flatten();
    let ids: Vec<Uuid> = rows.iter().map(|r| r.id).collect();
    let used = super::serve::served(&state.pool, &ids)
        .await
        .map_err(internal("media served"))?;
    let names = super::serve::resume_names(&state.pool, &ids)
        .await
        .map_err(internal("media resume names"))?;
    Ok(axum::Json(OwnerMediaPage {
        items: rows
            .into_iter()
            .map(|r| {
                let served = used.contains(&r.id);
                let pdf_name = names.get(&r.id).and_then(|n| n.first()).cloned();
                r.into_owner(served, pdf_name.as_deref())
            })
            .collect(),
        next_cursor,
    }))
}

// --- POST /owner/media -----------------------------------------------------------------------

/// Uploads an image or PDF (R7, R12). It starts as a private draft.
#[utoipa::path(
    post,
    path = "/media",
    operation_id = "uploadMedia",
    tag = "owner-media",
    request_body(content = UploadForm, content_type = "multipart/form-data"),
    params(("x-csrf-token" = String, Header, description = "The session's token")),
    responses(
        (status = 201, description = "Stored", body = OwnerMedia),
        (status = 400, description = "Malformed form", body = Problem, content_type = "application/problem+json"),
        (status = 401, description = "No valid session", body = Problem, content_type = "application/problem+json"),
        (status = 403, description = "CSRF, Origin or level check failed", body = Problem, content_type = "application/problem+json"),
        (status = 413, description = "Refused: size or dimensions (`reason`)", body = Problem, content_type = "application/problem+json"),
        (status = 415, description = "Refused: type, unsafe PDF or corrupt (`reason`)", body = Problem, content_type = "application/problem+json"),
        (status = 429, description = "Upload limit reached; see Retry-After", body = Problem, content_type = "application/problem+json"),
        (status = 503, description = "Ingest capacity busy; see Retry-After", body = Problem, content_type = "application/problem+json"),
        (status = "default", description = "Error", body = Problem, content_type = "application/problem+json"),
    )
)]
async fn upload_media(
    State(state): State<AppState>,
    session: Session<level::Full>,
    multipart: Result<Multipart, MultipartRejection>,
) -> Result<Response, ApiError> {
    let multipart = multipart.map_err(|_| ApiError::BadRequest)?;
    reserve_upload(&state, &session).await?;
    let permit = state.media.ingest.try_acquire()?;
    let mut form = match read_form(
        multipart,
        &[
            "rights",
            "altEn",
            "altVi",
            "captionEn",
            "captionVi",
            "decorative",
        ],
    )
    .await
    {
        Ok(form) => form,
        Err(e) => {
            if matches!(e, ApiError::MediaRefused { .. }) {
                refused(&state, &session, None).await;
            }
            return Err(e);
        }
    };
    let rights = required(form.take("rights"), RIGHTS_MAX)?;
    let alt_en = optional(form.take("altEn"), ALT_MAX)?;
    let alt_vi = optional(form.take("altVi"), ALT_MAX)?;
    let caption_en = optional(form.take("captionEn"), ALT_MAX)?;
    let caption_vi = optional(form.take("captionVi"), ALT_MAX)?;
    let decorative = match form.take("decorative").as_deref().map(str::trim) {
        None | Some("") | Some("false") => false,
        Some("true") => true,
        Some(_) => return Err(ApiError::BadRequest),
    };
    let (bytes, original_name) = form.file.take().ok_or(ApiError::BadRequest)?;
    let ingested = match permit.ingest(bytes).await {
        Ok(i) => std::sync::Arc::new(i),
        Err(reason) => {
            refused(&state, &session, None).await;
            return Err(ApiError::MediaRefused { reason });
        }
    };
    let kind = kind_of(&ingested);
    if kind == MediaKind::Document && decorative {
        return Err(ApiError::BadRequest);
    }
    let original_name = if kind == MediaKind::Document {
        pdf_download_name(&original_name)
    } else {
        original_name
    };

    let id = Uuid::new_v4();
    let staged = stage(&state, id, ingested.clone()).await?;
    // Files first: if the row is never written, the sweep trashes them after its grace period.
    place_files(&state, staged).await?;
    let mut tx = state.pool.begin().await.map_err(internal("begin"))?;
    insert_asset(
        &mut tx,
        id,
        &ingested,
        &NewAsset {
            original_name: &original_name,
            alt_en: alt_en.as_deref(),
            alt_vi: alt_vi.as_deref(),
            decorative,
            caption_en: caption_en.as_deref(),
            caption_vi: caption_vi.as_deref(),
            rights: &rights,
            import_key: None,
        },
    )
    .await
    .map_err(internal("media insert"))?;
    events::record(
        &mut *tx,
        &event(
            EventType::MediaUploaded,
            Outcome::Success,
            &session,
            about(Some(id)),
        ),
    )
    .await
    .map_err(internal("media event"))?;
    let row = fetch(&mut tx, id).await?.ok_or(ApiError::NotFound)?;
    tx.commit().await.map_err(internal("commit"))?;
    Ok((StatusCode::CREATED, axum::Json(row)).into_response())
}

// --- GET /owner/media/{id} -------------------------------------------------------------------

fn parse_id(id: &str) -> Result<Uuid, ApiError> {
    Uuid::try_parse(id).map_err(|_| ApiError::NotFound)
}

/// One asset with `usedBy`.
#[utoipa::path(
    get,
    path = "/media/{id}",
    operation_id = "getOwnerMedia",
    tag = "owner-media",
    params(("id" = String, Path, description = "The asset id")),
    responses(
        (status = 200, description = "The asset", body = OwnerMediaDetail),
        (status = 401, description = "No valid session", body = Problem, content_type = "application/problem+json"),
        (status = 403, description = "Level check failed", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such asset", body = Problem, content_type = "application/problem+json"),
        (status = "default", description = "Error", body = Problem, content_type = "application/problem+json"),
    )
)]
async fn get_media(
    State(state): State<AppState>,
    _session: Session<level::Full>,
    Path(id): Path<String>,
) -> Result<axum::Json<OwnerMediaDetail>, ApiError> {
    let id = parse_id(&id)?;
    let mut conn = state.pool.acquire().await.map_err(internal("acquire"))?;
    let row = fetch(&mut conn, id).await?.ok_or(ApiError::NotFound)?;
    let used_by = used_by(&mut conn, &state.registry, id).await?;
    Ok(axum::Json(OwnerMediaDetail {
        media: row,
        used_by,
    }))
}

// --- PUT /owner/media/{id} -------------------------------------------------------------------

/// Saves alt text, captions, rights and omitted locale (R4: `version` must match).
#[utoipa::path(
    put,
    path = "/media/{id}",
    operation_id = "updateOwnerMedia",
    tag = "owner-media",
    request_body = MediaMetadata,
    params(
        ("id" = String, Path, description = "The asset id"),
        ("x-csrf-token" = String, Header, description = "The session's token"),
    ),
    responses(
        (status = 200, description = "Saved", body = OwnerMedia),
        (status = 400, description = "Invalid metadata", body = Problem, content_type = "application/problem+json"),
        (status = 401, description = "No valid session", body = Problem, content_type = "application/problem+json"),
        (status = 403, description = "CSRF, Origin or level check failed", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such asset", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "Changed elsewhere (`currentVersion`)", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "The asset is published or scheduled and the edit would fail its publish checks, or would break a live item that uses it (fields `<kind>[<id>].…`) (`publish-invalid`, `problems` as for publish)", body = Problem, content_type = "application/problem+json"),
        (status = "default", description = "Error", body = Problem, content_type = "application/problem+json"),
    )
)]
async fn update_media(
    State(state): State<AppState>,
    _session: Session<level::Full>,
    Path(id): Path<String>,
    body: Result<axum::Json<MediaMetadata>, axum::extract::rejection::JsonRejection>,
) -> Result<axum::Json<OwnerMedia>, ApiError> {
    let id = parse_id(&id)?;
    let axum::Json(m) = body.map_err(|_| ApiError::BadRequest)?;
    let alt_en = optional(m.alt_en, ALT_MAX)?;
    let alt_vi = optional(m.alt_vi, ALT_MAX)?;
    let caption_en = optional(m.caption_en, ALT_MAX)?;
    let caption_vi = optional(m.caption_vi, ALT_MAX)?;
    let rights = required(Some(m.rights), RIGHTS_MAX)?;
    let omitted_locales = omitted(m.omitted_locales)?;
    let mut tx = state.pool.begin().await.map_err(internal("begin"))?;
    let n = sqlx::query!(
        r#"UPDATE media_assets SET alt_en = $3, alt_vi = $4, caption_en = $5, caption_vi = $6,
                  decorative = $7 AND kind = 'image', rights = $8, omitted_locales = $9,
                  version = version + 1, updated_at = now()
           WHERE id = $1 AND version = $2"#,
        id,
        m.version,
        alt_en,
        alt_vi,
        caption_en,
        caption_vi,
        m.decorative,
        rights,
        &omitted_locales,
    )
    .execute(&mut *tx)
    .await
    .map_err(internal("media update"))?
    .rows_affected();
    let current = if n == 0 {
        sqlx::query_scalar!("SELECT version FROM media_assets WHERE id = $1", id)
            .fetch_optional(&mut *tx)
            .await
            .map_err(internal("media version"))?
    } else {
        None
    };
    ensure_version_matched(n, current)?;
    // Security review N1 (FR-006): a live medium must still pass its own publish checks, and the
    // live items that use it must too (alt text on the fields where they use it); otherwise the
    // edit is refused with the publish refusal and rolled back.
    let mut problems = state
        .registry
        .live_problems(&mut tx, ContentKind::Media, id)
        .await
        .map_err(internal("live validation"))?;
    problems.extend(
        state
            .registry
            .live_users_problems(&mut tx, id)
            .await
            .map_err(internal("live users validation"))?,
    );
    if !problems.is_empty() {
        return Err(ApiError::PublishInvalid { problems });
    }
    let row = fetch(&mut tx, id).await?.ok_or(ApiError::NotFound)?;
    tx.commit().await.map_err(internal("commit"))?;
    Ok(axum::Json(row))
}

// --- POST /owner/media/{id}/replace ----------------------------------------------------------

/// Replaces the file, keeping the id and every usage; the hash and public URLs change.
#[utoipa::path(
    post,
    path = "/media/{id}/replace",
    operation_id = "replaceMedia",
    tag = "owner-media",
    request_body(content = ReplaceForm, content_type = "multipart/form-data"),
    params(
        ("id" = String, Path, description = "The asset id"),
        ("x-csrf-token" = String, Header, description = "The session's token"),
    ),
    responses(
        (status = 200, description = "Replaced", body = OwnerMedia),
        (status = 400, description = "Malformed form", body = Problem, content_type = "application/problem+json"),
        (status = 401, description = "No valid session", body = Problem, content_type = "application/problem+json"),
        (status = 403, description = "CSRF, Origin or level check failed", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such asset", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "Changed elsewhere (`currentVersion`)", body = Problem, content_type = "application/problem+json"),
        (status = 413, description = "Refused: size or dimensions (`reason`)", body = Problem, content_type = "application/problem+json"),
        (status = 415, description = "Refused: type (incl. another kind), unsafe PDF or corrupt", body = Problem, content_type = "application/problem+json"),
        (status = 429, description = "Upload limit reached; see Retry-After", body = Problem, content_type = "application/problem+json"),
        (status = 503, description = "Ingest capacity busy, or the asset was held too long by another change; see Retry-After", body = Problem, content_type = "application/problem+json"),
        (status = "default", description = "Error", body = Problem, content_type = "application/problem+json"),
    )
)]
async fn replace_media(
    State(state): State<AppState>,
    session: Session<level::Full>,
    Path(id): Path<String>,
    multipart: Result<Multipart, MultipartRejection>,
) -> Result<axum::Json<OwnerMedia>, ApiError> {
    let id = parse_id(&id)?;
    let multipart = multipart.map_err(|_| ApiError::BadRequest)?;
    let existing = sqlx::query!(
        r#"SELECT kind::text AS "kind!", original_name FROM media_assets WHERE id = $1"#,
        id
    )
    .fetch_optional(&state.pool)
    .await
    .map_err(internal("media replace lookup"))?
    .ok_or(ApiError::NotFound)?;
    reserve_upload(&state, &session).await?;
    let permit = state.media.ingest.try_acquire()?;
    let mut form = match read_form(multipart, &["version"]).await {
        Ok(form) => form,
        Err(e) => {
            if matches!(e, ApiError::MediaRefused { .. }) {
                refused(&state, &session, Some(id)).await;
            }
            return Err(e);
        }
    };
    let version: i32 = required(form.take("version"), 12)?
        .parse()
        .map_err(|_| ApiError::BadRequest)?;
    let (bytes, _) = form.file.take().ok_or(ApiError::BadRequest)?;
    let ingested = match permit.ingest(bytes).await {
        Ok(i) if kind_of(&i).as_str() == existing.kind => std::sync::Arc::new(i),
        Ok(_) => {
            refused(&state, &session, Some(id)).await;
            return Err(ApiError::MediaRefused {
                reason: MediaRefusal::Type,
            });
        }
        Err(reason) => {
            refused(&state, &session, Some(id)).await;
            return Err(ApiError::MediaRefused { reason });
        }
    };
    // Ingest and staging hold no lock. Then, under the row lock: the version check, one rename
    // into the new hash directory, the update (N5 design §2). The old hash directory stays for
    // requests that already read it; the sweep trashes it after its grace period.
    let staged = stage(&state, id, ingested.clone()).await?;
    let mut tx = state.pool.begin().await.map_err(internal("begin"))?;
    sqlx::raw_sql(ROW_LOCK_WAIT)
        .execute(&mut *tx)
        .await
        .map_err(internal("media replace lock wait"))?;
    let current = sqlx::query_scalar!(
        "SELECT version FROM media_assets WHERE id = $1 FOR UPDATE",
        id
    )
    .fetch_optional(&mut *tx)
    .await
    .map_err(locked("media replace lock"))?
    .ok_or(ApiError::NotFound)?;
    if current != version {
        ensure_version_matched(0, Some(current))?;
    }
    place_files(&state, staged).await?;
    let n = sqlx::query!(
        r#"UPDATE media_assets SET content_type = $3, bytes = $4, width = $5, height = $6,
                  sha256 = $7, variants = $8, version = version + 1, updated_at = now()
           WHERE id = $1 AND version = $2"#,
        id,
        version,
        ingested.content_type,
        i64::try_from(ingested.master.len()).unwrap_or(i64::MAX),
        dim(ingested.width),
        dim(ingested.height),
        &ingested.sha256[..],
        &widths(&ingested),
    )
    .execute(&mut *tx)
    .await
    .map_err(internal("media replace"))?
    .rows_affected();
    let current = if n == 0 {
        sqlx::query_scalar!("SELECT version FROM media_assets WHERE id = $1", id)
            .fetch_optional(&mut *tx)
            .await
            .map_err(internal("media version"))?
    } else {
        None
    };
    ensure_version_matched(n, current)?;
    events::record(
        &mut *tx,
        &event(
            EventType::MediaReplaced,
            Outcome::Success,
            &session,
            about(Some(id)),
        ),
    )
    .await
    .map_err(internal("media event"))?;
    let row = fetch(&mut tx, id).await?.ok_or(ApiError::NotFound)?;
    tx.commit().await.map_err(internal("commit"))?;
    Ok(axum::Json(row))
}

// --- DELETE /owner/media/{id} ----------------------------------------------------------------

/// Deletes an unused draft or archived asset; its files go to trash for 48 h (FR-013).
#[utoipa::path(
    delete,
    path = "/media/{id}",
    operation_id = "deleteOwnerMedia",
    tag = "owner-media",
    params(
        ("id" = String, Path, description = "The asset id"),
        ("x-csrf-token" = String, Header, description = "The session's token"),
    ),
    responses(
        (status = 204, description = "Deleted"),
        (status = 401, description = "No valid session", body = Problem, content_type = "application/problem+json"),
        (status = 403, description = "CSRF, Origin or level check failed", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such asset", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "In use (`usedBy`), or published or scheduled (`invalid-transition`: unpublish first)", body = Problem, content_type = "application/problem+json"),
        (status = "default", description = "Error", body = Problem, content_type = "application/problem+json"),
    )
)]
async fn delete_media(
    State(state): State<AppState>,
    session: Session<level::Full>,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiError> {
    use crate::features::publishing::{Action, Kind, transition};
    let id = parse_id(&id)?;
    let mut tx = state.pool.begin().await.map_err(internal("begin"))?;
    let current = sqlx::query_scalar!(
        r#"SELECT state AS "state: PublishState" FROM media_assets WHERE id = $1 FOR UPDATE"#,
        id
    )
    .fetch_optional(&mut *tx)
    .await
    .map_err(internal("media delete lookup"))?
    .ok_or(ApiError::NotFound)?;
    transition(Kind::Standard, current, Action::Delete)?;
    let deleted = sqlx::query!("DELETE FROM media_assets WHERE id = $1", id)
        .execute(&mut *tx)
        .await;
    match deleted {
        Ok(_) => {}
        // ON DELETE RESTRICT (data model): referenced.
        Err(sqlx::Error::Database(db)) if db.code().as_deref() == Some("23001") => {
            drop(tx);
            let mut conn = state.pool.acquire().await.map_err(internal("acquire"))?;
            let used_by = used_by(&mut conn, &state.registry, id).await?;
            return Err(ApiError::InUse { used_by });
        }
        Err(e) => return Err(ApiError::internal("media delete", e)),
    }
    events::record(
        &mut *tx,
        &event(
            EventType::MediaDeleted,
            Outcome::Success,
            &session,
            about(Some(id)),
        ),
    )
    .await
    .map_err(internal("media event"))?;
    tx.commit().await.map_err(internal("commit"))?;
    // Files after the row, into `trash/` (the sweep removes them after 48 h), so a backup taken
    // during the delete never references a missing file. A failure leaves an orphan in
    // `objects/`, which the sweep also removes.
    let store = state.media.store.clone();
    match tokio::task::spawn_blocking(move || store.trash(id)).await {
        Ok(Ok(())) => {}
        Ok(Err(e)) => tracing::warn!(error = %e.kind(), "media files not trashed; sweep will"),
        Err(e) => tracing::warn!(error = %e, "media trash task failed; sweep will"),
    }
    Ok(StatusCode::NO_CONTENT)
}

// --- GET /owner/media/{id}/raw/{variant} -----------------------------------------------------

/// Owner-only bytes for previews: `original` or a variant width. Any asset state.
#[utoipa::path(
    get,
    path = "/media/{id}/raw/{variant}",
    operation_id = "getOwnerMediaRaw",
    tag = "owner-media",
    params(
        ("id" = String, Path, description = "The asset id"),
        ("variant" = String, Path, description = "`original` or a WebP variant width"),
    ),
    responses(
        (status = 200, description = "The bytes (image or PDF)", body = Vec<u8>, content_type = "application/octet-stream"),
        (status = 401, description = "No valid session", body = Problem, content_type = "application/problem+json"),
        (status = 403, description = "Level check failed", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such asset or variant", body = Problem, content_type = "application/problem+json"),
        (status = "default", description = "Error", body = Problem, content_type = "application/problem+json"),
    )
)]
async fn raw_media(
    State(state): State<AppState>,
    _session: Session<level::Full>,
    Path((id, variant)): Path<(String, String)>,
) -> Result<Response, ApiError> {
    let id = parse_id(&id)?;
    let a = sqlx::query!(
        r#"SELECT kind::text AS "kind!", content_type, variants, original_name, sha256
           FROM media_assets WHERE id = $1"#,
        id
    )
    .fetch_optional(&state.pool)
    .await
    .map_err(internal("media raw lookup"))?
    .ok_or(ApiError::NotFound)?;
    let ext = Ext::from_content_type(&a.content_type).ok_or(ApiError::NotFound)?;
    let (file, content_type) = if variant == "original" {
        (StoredFile::Original(ext), ext.content_type())
    } else {
        let w = parse_width(&variant).ok_or(ApiError::NotFound)?;
        if !a.variants.iter().any(|v| u32::try_from(*v).ok() == Some(w)) {
            return Err(ApiError::NotFound);
        }
        (StoredFile::Variant(w), "image/webp")
    };
    let store = state.media.store.clone();
    let sha256 = a.sha256.clone();
    let bytes = tokio::task::spawn_blocking(move || store.read(id, &sha256, file))
        .await
        .map_err(|e| ApiError::internal("media raw task", e))?
        .map_err(|e| ApiError::internal("media raw read", e))?
        .ok_or(ApiError::NotFound)?;
    // `no-store` replaces the public cache header in the `/owner` layer.
    let headers: HeaderMap = if a.kind == "document" {
        byte_headers(
            Disposition::Attachment,
            content_type,
            Some(&pdf_download_name(&a.original_name)),
        )
    } else {
        byte_headers(Disposition::Inline, content_type, None)
    };
    Ok((headers, bytes).into_response())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cursor_round_trips_and_rejects_junk() {
        let at = OffsetDateTime::from_unix_timestamp_nanos(1_766_000_000_123_456_000).unwrap();
        let id = Uuid::new_v4();
        assert_eq!(decode_cursor(&encode_cursor(at, id)), Some((at, id)));
        for bad in [
            "",
            ".",
            "12",
            "-1.x",
            "1.not-a-uuid",
            "99999999999999999999.x",
        ] {
            assert_eq!(decode_cursor(bad), None, "{bad}");
        }
    }

    #[test]
    fn like_pattern_escapes_wildcards() {
        assert_eq!(like_pattern("50%_a\\b"), "%50\\%\\_a\\\\b%");
    }

    #[test]
    fn optional_text_is_trimmed_bounded_and_plain() {
        assert_eq!(
            optional(Some("  hi ".into()), 5).unwrap().as_deref(),
            Some("hi")
        );
        assert_eq!(optional(Some("   ".into()), 5).unwrap(), None);
        assert!(optional(Some("toolong".into()), 5).is_err());
        assert!(optional(Some("a\u{7}b".into()), 5).is_err());
        assert!(omitted(vec!["en".into(), "vi".into()]).is_err());
        assert!(omitted(vec!["fr".into()]).is_err());
    }
}
