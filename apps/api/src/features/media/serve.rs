//! Public media bytes (T021; research R8; FR-018, FR-019). Caddy routes `/media/*` and
//! `/files/*` here; they are not under `/api/v1` and not in the OpenAPI document.
//!
//! - `GET /media/{id}/{sha8}/original.{ext}` and `/media/{id}/{sha8}/{width}.webp`: images.
//! - `GET /files/{id}/{sha8}/{name}.pdf`: PDFs, as attachments, with `X-Robots-Tag: noindex`.
//! - `GET /files/{id}/{sha8}/view/{name}.pdf`: the same PDF inline, for the browser's viewer
//!   (résumé "view"; 003 parity). Its CSP is [`VIEW_CSP`]: no `sandbox`, which breaks Chromium's
//!   PDF viewer (007 R4), but `frame-ancestors 'none'` so no page can frame it.
//!
//! Only `public_*` views are read (R2, checked by `tests/public_queries_use_views.rs`). A file is
//! served only while a published + public item uses it (security review N2): the published
//! profile, a published résumé or a published project's case study. The asset is found by `id`
//! alone; the first 8 hex digits
//! of its SHA-256 must match, and the file is chosen from a fixed set (stored extension or a
//! produced variant width). A PDF's `{name}` segment must equal the stored file name of a
//! published résumé that uses it (security review N6), and only that stored name reaches the
//! header; it never reaches the file system. Anything else — unknown id,
//! a non-public asset, a wrong hash, a missing file — is the same `404`, with the same security
//! headers as a hit (F4/FR-003: indistinguishable).

use std::collections::{HashMap, HashSet};

use axum::Router;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, HeaderName, HeaderValue, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use uuid::Uuid;

use super::filename::{Disposition, content_disposition};
use super::store::{Ext, StoredFile};
use crate::AppState;
use crate::core::error::ApiError;

pub const CSP: &str = "default-src 'none'; sandbox";
/// The inline PDF view: nothing may load or frame it; no sandbox (see the module doc).
pub const VIEW_CSP: &str = "default-src 'none'; frame-ancestors 'none'";
pub const IMMUTABLE: &str = "public, max-age=31536000, immutable";
const DEFAULT_PDF_NAME: &str = "document.pdf";
const X_ROBOTS_TAG: HeaderName = HeaderName::from_static("x-robots-tag");

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/media/{id}/{sha8}/{file}", get(image))
        .route("/files/{id}/{sha8}/{name}", get(file))
        .route("/files/{id}/{sha8}/view/{name}", get(view_file))
}

/// Headers common to every media response, hit or miss.
fn security_headers(h: &mut HeaderMap) {
    h.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    h.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static(CSP),
    );
    h.insert(
        HeaderName::from_static("cross-origin-resource-policy"),
        HeaderValue::from_static("same-origin"),
    );
}

/// The R8 header set for served bytes, keyed by disposition so another route (007's inline PDF
/// view) can reuse it. `filename` is sanitized again by [`content_disposition`].
pub fn byte_headers(
    disposition: Disposition,
    content_type: &'static str,
    filename: Option<&str>,
) -> HeaderMap {
    let mut h = HeaderMap::new();
    security_headers(&mut h);
    h.insert(header::CONTENT_TYPE, HeaderValue::from_static(content_type));
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static(IMMUTABLE));
    let cd = match (disposition, filename) {
        (Disposition::Inline, None) => Some(HeaderValue::from_static("inline")),
        (d, name) => {
            HeaderValue::from_str(&content_disposition(d, name.unwrap_or(DEFAULT_PDF_NAME))).ok()
        }
    };
    if let Some(cd) = cd {
        h.insert(header::CONTENT_DISPOSITION, cd);
    }
    h
}

/// The one "not here" answer of the byte routes.
fn missing(noindex: bool) -> Response {
    let mut res = ApiError::NotFound.into_response();
    let h = res.headers_mut();
    security_headers(h);
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    if noindex {
        h.insert(X_ROBOTS_TAG, HeaderValue::from_static("noindex"));
    }
    res
}

pub(crate) fn sha8(sha: &[u8]) -> String {
    sha.iter().take(4).map(|b| format!("{b:02x}")).collect()
}

/// A canonical decimal width: digits only, no sign, no leading zero.
pub(crate) fn parse_width(s: &str) -> Option<u32> {
    if s.is_empty() || s.starts_with('0') || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse().ok()
}

struct PublicAsset {
    kind: String,
    content_type: String,
    sha256: Vec<u8>,
    variants: Vec<i32>,
}

/// Security review N2 (FR-005): the ids among `ids` whose files the public routes serve — public
/// assets that a published + public item uses (the published profile's portrait or share image, a
/// published résumé, or a published project's screenshots and architecture diagrams). The single
/// definition of the rule: the byte routes below and the owner's `publicUrl` both call it.
pub(crate) async fn served<'e, E: sqlx::PgExecutor<'e>>(
    conn: E,
    ids: &[Uuid],
) -> Result<HashSet<Uuid>, sqlx::Error> {
    let rows: Vec<Uuid> = sqlx::query_scalar!(
        r#"SELECT m.id AS "id!" FROM public_media m
           WHERE m.id = ANY($1)
             AND (EXISTS (SELECT 1 FROM public_resumes r WHERE r.media_id = m.id)
                  OR EXISTS (SELECT 1 FROM public_profile p
                             WHERE m.id IN (p.portrait_id, p.share_image_id))
                  OR EXISTS (SELECT 1 FROM public_projects p
                             WHERE p.case_study -> 'screenshots' @> to_jsonb(m.id::text)
                                OR p.case_study -> 'architecture' -> 'diagrams'
                                   @> to_jsonb(m.id::text)))"#,
        ids
    )
    .fetch_all(conn)
    .await?;
    Ok(rows.into_iter().collect())
}

/// The file names of the published + public résumés that use each of `ids`, by locale: the only
/// names under which `/files/{id}/{sha8}/…` serves (security review N6). The owner's `publicUrl`
/// for a document uses the first.
pub(crate) async fn resume_names<'e, E: sqlx::PgExecutor<'e>>(
    conn: E,
    ids: &[Uuid],
) -> Result<HashMap<Uuid, Vec<String>>, sqlx::Error> {
    let rows = sqlx::query!(
        r#"SELECT media_id AS "media_id!", filename AS "filename!" FROM public_resumes
           WHERE media_id = ANY($1) ORDER BY locale"#,
        ids
    )
    .fetch_all(conn)
    .await?;
    let mut out: HashMap<Uuid, Vec<String>> = HashMap::new();
    for r in rows {
        out.entry(r.media_id).or_default().push(r.filename);
    }
    Ok(out)
}

async fn lookup(state: &AppState, id: &str, hash: &str) -> Result<Option<PublicAsset>, ApiError> {
    let Ok(id) = Uuid::try_parse(id) else {
        return Ok(None);
    };
    let row = sqlx::query_as!(
        PublicAsset,
        r#"SELECT kind::text AS "kind!", content_type AS "content_type!",
                  sha256 AS "sha256!", variants AS "variants!"
           FROM public_media WHERE id = $1"#,
        id
    )
    .fetch_optional(&state.pool)
    .await
    .map_err(|e| ApiError::internal("media serve lookup", e))?;
    let Some(row) = row.filter(|a| sha8(&a.sha256) == hash) else {
        return Ok(None);
    };
    let used = served(&state.pool, &[id])
        .await
        .map_err(|e| ApiError::internal("media serve use", e))?;
    Ok(used.contains(&id).then_some(row))
}

/// The bytes of `file` of the hash the row names (N5): never another version's.
async fn read(
    state: &AppState,
    id: Uuid,
    sha256: &[u8],
    file: StoredFile,
) -> Result<Option<Vec<u8>>, ApiError> {
    let store = state.media.store.clone();
    let sha256 = sha256.to_vec();
    tokio::task::spawn_blocking(move || store.read(id, &sha256, file))
        .await
        .map_err(|e| ApiError::internal("media serve read task", e))?
        .map_err(|e| ApiError::internal("media serve read", e))
}

/// Which stored file an image URL segment names, if the asset has it.
fn image_file(segment: &str, asset: &PublicAsset) -> Option<(StoredFile, &'static str)> {
    if asset.kind != "image" {
        return None;
    }
    let ext = Ext::from_content_type(&asset.content_type)?;
    let (stem, suffix) = segment.rsplit_once('.')?;
    if stem == "original" && suffix == ext.as_str() {
        let ct = match ext {
            Ext::Jpg => "image/jpeg",
            Ext::Png => "image/png",
            Ext::Webp => "image/webp",
            Ext::Pdf => return None,
        };
        return Some((StoredFile::Original(ext), ct));
    }
    let width = parse_width(stem).filter(|_| suffix == "webp")?;
    asset
        .variants
        .iter()
        .any(|v| u32::try_from(*v).ok() == Some(width))
        .then_some((StoredFile::Variant(width), "image/webp"))
}

async fn image(
    State(state): State<AppState>,
    Path((id, hash, segment)): Path<(String, String, String)>,
) -> Result<Response, ApiError> {
    let Some(asset) = lookup(&state, &id, &hash).await? else {
        return Ok(missing(false));
    };
    let Some((file, content_type)) = image_file(&segment, &asset) else {
        return Ok(missing(false));
    };
    let Ok(uuid) = Uuid::try_parse(&id) else {
        return Ok(missing(false));
    };
    match read(&state, uuid, &asset.sha256, file).await? {
        Some(bytes) => {
            Ok((byte_headers(Disposition::Inline, content_type, None), bytes).into_response())
        }
        None => {
            tracing::warn!(media_id = %uuid, "public media row without its file");
            Ok(missing(false))
        }
    }
}

async fn file(
    State(state): State<AppState>,
    Path((id, hash, name)): Path<(String, String, String)>,
) -> Result<Response, ApiError> {
    pdf(&state, &id, &hash, &name, Disposition::Attachment).await
}

async fn view_file(
    State(state): State<AppState>,
    Path((id, hash, name)): Path<(String, String, String)>,
) -> Result<Response, ApiError> {
    pdf(&state, &id, &hash, &name, Disposition::Inline).await
}

/// One public PDF: the same lookup for download and view; only the disposition and CSP differ.
async fn pdf(
    state: &AppState,
    id: &str,
    hash: &str,
    name: &str,
    disposition: Disposition,
) -> Result<Response, ApiError> {
    if !name.ends_with(".pdf") {
        return Ok(missing(true));
    }
    let Some(asset) = lookup(state, id, hash).await? else {
        return Ok(missing(true));
    };
    let Ok(uuid) = Uuid::try_parse(id) else {
        return Ok(missing(true));
    };
    if asset.kind != "document" || asset.content_type != "application/pdf" {
        return Ok(missing(true));
    }
    // Security review N6: only the canonical name serves — the file name of a published résumé
    // that uses the file (either locale's) — so one file has no unlimited URL aliases.
    let names = resume_names(&state.pool, &[uuid])
        .await
        .map_err(|e| ApiError::internal("media serve resume name", e))?;
    let Some(filename) = names
        .get(&uuid)
        .and_then(|n| n.iter().find(|n| n.as_str() == name))
    else {
        return Ok(missing(true));
    };
    match read(state, uuid, &asset.sha256, StoredFile::Original(Ext::Pdf)).await? {
        Some(bytes) => {
            let mut h = byte_headers(disposition, "application/pdf", Some(filename));
            h.insert(X_ROBOTS_TAG, HeaderValue::from_static("noindex"));
            if disposition == Disposition::Inline {
                h.insert(
                    header::CONTENT_SECURITY_POLICY,
                    HeaderValue::from_static(VIEW_CSP),
                );
            }
            Ok((h, bytes).into_response())
        }
        None => {
            tracing::warn!(media_id = %uuid, "public document row without its file");
            Ok(missing(true))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asset(kind: &str, ct: &str, variants: Vec<i32>) -> PublicAsset {
        PublicAsset {
            kind: kind.to_owned(),
            content_type: ct.to_owned(),
            sha256: vec![0xab; 32],
            variants,
        }
    }

    #[test]
    fn header_sets_per_disposition() {
        let h = byte_headers(Disposition::Inline, "image/png", None);
        assert_eq!(h["content-type"], "image/png");
        assert_eq!(h["x-content-type-options"], "nosniff");
        assert_eq!(h["content-security-policy"], CSP);
        assert_eq!(h["cross-origin-resource-policy"], "same-origin");
        assert_eq!(h["content-disposition"], "inline");
        assert_eq!(h["cache-control"], IMMUTABLE);
        let h = byte_headers(
            Disposition::Attachment,
            "application/pdf",
            Some("cv\";x.pdf"),
        );
        assert_eq!(
            h["content-disposition"],
            "attachment; filename=\"cv__x.pdf\"; filename*=UTF-8''cv__x.pdf"
        );
        let h = byte_headers(Disposition::Attachment, "application/pdf", None);
        assert!(
            h["content-disposition"]
                .to_str()
                .unwrap()
                .contains("document.pdf")
        );
    }

    #[test]
    fn image_segments_map_to_a_fixed_set_of_files() {
        let a = asset("image", "image/png", vec![320, 640]);
        assert_eq!(
            image_file("original.png", &a).map(|f| f.0),
            Some(StoredFile::Original(Ext::Png))
        );
        assert_eq!(
            image_file("320.webp", &a).map(|f| f.0),
            Some(StoredFile::Variant(320))
        );
        for bad in [
            "original.jpg",
            "original.PNG",
            "960.webp",
            "0320.webp",
            "+320.webp",
            "320.png",
            "..",
            "original",
            "../original.png",
        ] {
            assert!(image_file(bad, &a).is_none(), "{bad}");
        }
        assert!(
            image_file(
                "original.pdf",
                &asset("document", "application/pdf", vec![])
            )
            .is_none()
        );
    }

    #[test]
    fn sha8_is_lowercase_hex_of_four_bytes() {
        assert_eq!(sha8(&[0xAB, 0x01, 0xff, 0x10, 0x99]), "ab01ff10");
    }
}
