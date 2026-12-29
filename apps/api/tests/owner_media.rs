//! Feature 005 T020 (R7, R12, R15; FR-013, FR-016–FR-020, FR-027, FR-029, FR-030): the owner
//! media API against a real database and a temporary media root.
mod common;

use std::path::PathBuf;

use api::features::identity::sessions::{self, Level};
use api::features::media::Media;
use api::features::media::pool::IngestPool;
use api::features::media::store::{DiskStore, MediaStore};
use axum::body::Body;
use axum::http::{Request, StatusCode};
use common::identity::*;
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

fn fixture(rel: &str) -> Vec<u8> {
    std::fs::read(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/media")
            .join(rel),
    )
    .unwrap()
}

struct Owner {
    browser: Browser,
    csrf: String,
    session: Uuid,
    root: PathBuf,
    admin: PgPool,
}

struct Multipart {
    parts: Vec<(String, Option<String>, Vec<u8>)>,
}

impl Multipart {
    fn new() -> Self {
        Self { parts: Vec::new() }
    }
    fn file(mut self, name: &str, bytes: Vec<u8>) -> Self {
        self.parts.push(("file".into(), Some(name.into()), bytes));
        self
    }
    fn text(mut self, name: &str, value: &str) -> Self {
        self.parts
            .push((name.into(), None, value.as_bytes().to_vec()));
        self
    }
    fn body(self) -> (String, Vec<u8>) {
        let boundary = "nnk-test-boundary-7f3a";
        let mut out = Vec::new();
        for (name, file, bytes) in self.parts {
            out.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
            match file {
                Some(f) => out.extend_from_slice(
                    format!(
                        "Content-Disposition: form-data; name=\"{name}\"; filename=\"{f}\"\r\n\
                         Content-Type: application/octet-stream\r\n\r\n"
                    )
                    .as_bytes(),
                ),
                None => out.extend_from_slice(
                    format!("Content-Disposition: form-data; name=\"{name}\"\r\n\r\n").as_bytes(),
                ),
            }
            out.extend_from_slice(&bytes);
            out.extend_from_slice(b"\r\n");
        }
        out.extend_from_slice(format!("--{boundary}--\r\n").as_bytes());
        (format!("multipart/form-data; boundary={boundary}"), out)
    }
}

impl Owner {
    async fn new(admin: &PgPool) -> Self {
        Self::with_pool(admin, IngestPool::default()).await
    }

    async fn with_pool(admin: &PgPool, ingest: IngestPool) -> Self {
        let root = std::env::temp_dir().join(format!("nnk-owner-media-test-{}", Uuid::new_v4()));
        let store = std::sync::Arc::new(DiskStore::new(&root));
        Self::with_store(admin, root, store, ingest).await
    }

    /// An owner whose media files go through `store` (rooted at `root`).
    async fn with_store(
        admin: &PgPool,
        root: PathBuf,
        store: std::sync::Arc<dyn MediaStore>,
        ingest: IngestPool,
    ) -> Self {
        let pool = runtime_pool(admin).await;
        let owner = provision(&pool, true).await;
        let s = sessions::create(&pool, owner, Level::Full, "192.0.2.1", "Test")
            .await
            .unwrap();
        let media = Media::new(store, ingest);
        let mut browser = Browser::new(pool.clone(), "192.0.2.70:4000");
        browser.app = with_peer(
            api::build_app(state(pool).with_media(media)),
            "192.0.2.70:4000",
        );
        browser
            .jar
            .insert("nnk_session".into(), s.token.expose().to_owned());
        Self {
            browser,
            csrf: sessions::csrf_token(s.token.expose()),
            session: s.id,
            root,
            admin: admin.clone(),
        }
    }

    async fn json(&mut self, method: &str, path: &str, body: Option<Value>) -> Reply {
        let csrf = self.csrf.clone();
        self.browser.request(method, path, body, Some(&csrf)).await
    }

    async fn multipart(&mut self, path: &str, form: Multipart, csrf: Option<&str>) -> Reply {
        let (content_type, body) = form.body();
        let cookie = self
            .browser
            .jar
            .iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect::<Vec<_>>()
            .join("; ");
        let mut b = Request::builder()
            .method("POST")
            .uri(format!("/api/v1{path}"))
            .header("content-type", content_type)
            .header("origin", ORIGIN);
        if !cookie.is_empty() {
            b = b.header("cookie", cookie);
        }
        if let Some(c) = csrf {
            b = b.header("x-csrf-token", c);
        }
        let res = send(self.browser.app.clone(), b.body(Body::from(body)).unwrap()).await;
        let status = res.status();
        let headers = res.headers().clone();
        Reply {
            status,
            headers,
            text: body_text(res).await,
        }
    }

    async fn upload(&mut self, name: &str, bytes: Vec<u8>) -> Reply {
        let csrf = self.csrf.clone();
        let form = Multipart::new()
            .file(name, bytes)
            .text("rights", "© Nguyen Nam Khanh")
            .text("altEn", "A test image")
            .text("altVi", "Ảnh thử");
        self.multipart("/owner/media", form, Some(&csrf)).await
    }

    async fn raw(&mut self, path: &str) -> (StatusCode, axum::http::HeaderMap, Vec<u8>) {
        let cookie = format!("nnk_session={}", self.browser.jar["nnk_session"]);
        let res = send(
            self.browser.app.clone(),
            Request::builder()
                .uri(format!("/api/v1{path}"))
                .header("cookie", cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await;
        let status = res.status();
        let headers = res.headers().clone();
        let bytes = axum::body::to_bytes(res.into_body(), usize::MAX)
            .await
            .unwrap()
            .to_vec();
        (status, headers, bytes)
    }

    async fn events(&self, kind: &str) -> Vec<Value> {
        sqlx::query_scalar(
            "SELECT details FROM security_events WHERE event_type = $1::security_event_type
             ORDER BY occurred_at, id",
        )
        .bind(kind)
        .fetch_all(&self.admin)
        .await
        .unwrap()
    }

    fn objects(&self) -> Vec<String> {
        std::fs::read_dir(self.root.join("objects"))
            .map(|d| {
                d.map(|e| e.unwrap().file_name().into_string().unwrap())
                    .collect()
            })
            .unwrap_or_default()
    }
}

impl Drop for Owner {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

#[sqlx::test(migrations = false)]
async fn upload_read_edit_list_and_delete(admin: PgPool) {
    let mut o = Owner::new(&admin).await;
    let r = o
        .upload("../evil\u{202e}gnp.png", fixture("accepted/text-chunk.png"))
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.text);
    assert_eq!(r.headers["cache-control"], "no-store");
    let m = r.json();
    let id = m["id"].as_str().unwrap().to_owned();
    assert_eq!(m["kind"], "image");
    assert_eq!(m["state"], "draft");
    assert_eq!(m["visibility"], "private");
    assert_eq!(m["version"], 1);
    assert_eq!(m["publicUrl"], Value::Null);
    let name = m["originalName"].as_str().unwrap();
    assert!(!name.contains('/') && !name.contains('\u{202e}'), "{name}");
    assert_eq!(o.objects(), vec![id.clone()]);
    assert_eq!(
        o.events("media_uploaded").await,
        vec![json!({"kind": "media", "id": id})]
    );

    // Owner-only bytes: the master and the thumbnail, never cacheable.
    let (status, h, bytes) = o.raw(&format!("/owner/media/{id}/raw/original")).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(h["content-type"], "image/png");
    assert_eq!(h["cache-control"], "no-store");
    assert_eq!(h["x-content-type-options"], "nosniff");
    assert!(!bytes.is_empty());
    let thumb = m["thumbnailUrl"]
        .as_str()
        .unwrap()
        .trim_start_matches("/api/v1");
    let (status, h, _) = o.raw(thumb).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(h["content-type"], "image/webp");
    for bad in ["7", "0320", "original.png", "..%2Fx"] {
        let (status, _, _) = o.raw(&format!("/owner/media/{id}/raw/{bad}")).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{bad}");
    }

    // Metadata with optimistic locking (R4).
    let edit = |version: i32| {
        json!({"version": version, "altEn": "Diagram", "altVi": "Sơ đồ", "rights": "CC BY 4.0",
               "captionEn": "  ", "omittedLocales": []})
    };
    let r = o
        .json("PUT", &format!("/owner/media/{id}"), Some(edit(7)))
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.text);
    assert_eq!(r.json()["currentVersion"], 1);
    let r = o
        .json("PUT", &format!("/owner/media/{id}"), Some(edit(1)))
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    assert_eq!(r.json()["version"], 2);
    assert_eq!(r.json()["altEn"], "Diagram");
    assert_eq!(r.json()["captionEn"], Value::Null);
    let r = o
        .json(
            "PUT",
            &format!("/owner/media/{id}"),
            Some(json!({"version": 2, "rights": "", "x": 1})),
        )
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);

    // List and filters.
    let r = o.json("GET", "/owner/media", None).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.json()["items"][0]["id"], id.as_str());
    assert_eq!(r.json()["nextCursor"], Value::Null);
    let r = o.json("GET", "/owner/media?kind=document", None).await;
    assert_eq!(r.json()["items"], json!([]));
    let r = o.json("GET", "/owner/media?q=diag", None).await;
    assert_eq!(r.json()["items"].as_array().unwrap().len(), 1);
    let r = o.json("GET", "/owner/media?q=%25", None).await;
    assert_eq!(r.json()["items"], json!([]), "% is literal");
    for bad in ["kind=video", "cursor=abc"] {
        let r = o.json("GET", &format!("/owner/media?{bad}"), None).await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{bad}");
    }

    // Delete: in use → 409 with usedBy; unused → 204 and the files go.
    let project = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO projects (id, slug, title_en, start_month) VALUES ($1, 'p-one', 'Atlas', '2024-01-01')",
    )
    .bind(project)
    .execute(&admin)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO media_usages (media_id, owner_kind, owner_id, field) VALUES ($1::uuid, 'project', $2, 'cover')",
    )
    .bind(&id)
    .bind(project)
    .execute(&admin)
    .await
    .unwrap();
    let r = o.json("GET", &format!("/owner/media/{id}"), None).await;
    assert_eq!(
        r.json()["usedBy"],
        json!([{"kind": "project", "id": project.to_string(), "title": "Atlas"}])
    );
    let r = o.json("DELETE", &format!("/owner/media/{id}"), None).await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.text);
    assert_eq!(r.json()["type"], "about:blank#in-use");
    assert_eq!(r.json()["usedBy"][0]["title"], "Atlas");
    sqlx::query("DELETE FROM media_usages")
        .execute(&admin)
        .await
        .unwrap();
    let r = o.json("DELETE", &format!("/owner/media/{id}"), None).await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.text);
    assert!(o.objects().is_empty());
    // Deferred deletion: the files wait in trash/<id>.<secs>.<random>/ for the sweep.
    let trashed: Vec<String> = std::fs::read_dir(o.root.join("trash"))
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    assert_eq!(trashed.len(), 1);
    assert!(trashed[0].starts_with(&format!("{id}.")), "{trashed:?}");
    assert_eq!(o.events("media_deleted").await.len(), 1);
    let r = o.json("GET", &format!("/owner/media/{id}"), None).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
}

#[sqlx::test(migrations = false)]
async fn refused_uploads_store_nothing_and_are_recorded(admin: PgPool) {
    let mut o = Owner::new(&admin).await;
    for (file, status, reason) in [
        ("refused/polyglot-html-jpeg.jpg", 415, "type"),
        ("refused/js.pdf", 415, "pdf-unsafe"),
        ("refused/edge-8001.png", 413, "dimensions"),
    ] {
        let r = o.upload("x.bin", fixture(file)).await;
        assert_eq!(r.status.as_u16(), status, "{file}: {}", r.text);
        assert_eq!(r.json()["reason"], reason, "{file}");
    }
    // Over 10 MB is refused while streaming.
    let r = o.upload("big.png", vec![0u8; 10 * 1024 * 1024 + 1]).await;
    assert_eq!(r.status, StatusCode::PAYLOAD_TOO_LARGE, "{}", r.text);
    assert_eq!(r.json()["reason"], "size");

    let rows: i64 = sqlx::query_scalar("SELECT count(*) FROM media_assets")
        .fetch_one(&admin)
        .await
        .unwrap();
    assert_eq!(rows, 0);
    assert!(o.objects().is_empty());
    assert_eq!(o.events("media_upload_refused").await.len(), 4);

    // A malformed form is a 400, not a refusal event.
    let csrf = o.csrf.clone();
    let r = o
        .multipart(
            "/owner/media",
            Multipart::new().file("a.png", fixture("accepted/text-chunk.png")),
            Some(&csrf),
        )
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "no rights: {}", r.text);
    let r = o
        .multipart(
            "/owner/media",
            Multipart::new().text("rights", "x").text("evil", "1"),
            Some(&csrf),
        )
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    assert_eq!(o.events("media_upload_refused").await.len(), 4);
}

#[sqlx::test(migrations = false)]
async fn replace_keeps_identity_and_changes_the_hash(admin: PgPool) {
    let mut o = Owner::new(&admin).await;
    let r = o.upload("a.png", fixture("accepted/text-chunk.png")).await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.text);
    let before = r.json();
    let id = before["id"].as_str().unwrap().to_owned();
    sqlx::query("UPDATE media_assets SET state = 'published', visibility = 'public', published_at = now() WHERE id = $1::uuid")
        .bind(&id)
        .execute(&admin)
        .await
        .unwrap();
    // A published project shows it (security review N2: only used files are served).
    sqlx::query(
        "INSERT INTO projects (id, slug, title_en, start_month, case_study, state, visibility,
                               published_at)
         VALUES (gen_random_uuid(), 'shows-it', 'Atlas', '2024-01-01',
                 jsonb_build_object('screenshots', jsonb_build_array($1::text)),
                 'published', 'public', now())",
    )
    .bind(&id)
    .execute(&admin)
    .await
    .unwrap();
    let csrf = o.csrf.clone();

    // Another kind is refused; a stale version is a conflict.
    let r = o
        .multipart(
            &format!("/owner/media/{id}/replace"),
            Multipart::new()
                .text("version", "1")
                .file("cv.pdf", fixture("accepted/metadata.pdf")),
            Some(&csrf),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNSUPPORTED_MEDIA_TYPE, "{}", r.text);
    let r = o
        .multipart(
            &format!("/owner/media/{id}/replace"),
            Multipart::new()
                .text("version", "9")
                .file("b.webp", fixture("accepted/pixel.webp")),
            Some(&csrf),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.text);

    let r = o
        .multipart(
            &format!("/owner/media/{id}/replace"),
            Multipart::new()
                .text("version", "1")
                .file("b.webp", fixture("accepted/pixel.webp")),
            Some(&csrf),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    let after = r.json();
    assert_eq!(after["id"], before["id"]);
    assert_eq!(after["version"], 2);
    assert_eq!(after["contentType"], "image/webp");
    assert_ne!(after["publicUrl"], Value::Null);
    let url = after["publicUrl"].as_str().unwrap();
    assert!(url.ends_with("/original.webp"), "{url}");
    assert_eq!(o.events("media_replaced").await.len(), 1);
    // The public route serves the new file under the new hash.
    let res = send(o.browser.app.clone(), get(url)).await;
    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(res.headers()["content-type"], "image/webp");
    assert_eq!(o.objects(), vec![id.clone()]);

    // A published asset cannot be deleted: unpublish first.
    let r = o.json("DELETE", &format!("/owner/media/{id}"), None).await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.text);
    assert_eq!(r.json()["type"], "about:blank#invalid-transition");
    assert_eq!(r.json()["state"], "published");
    assert_eq!(o.objects(), vec![id]);
}

#[sqlx::test(migrations = false)]
async fn uploads_are_throttled_per_session_with_one_event_per_window(admin: PgPool) {
    let mut o = Owner::new(&admin).await;
    sqlx::query(
        "INSERT INTO auth_throttle (scope_key, window_start, attempts) VALUES ($1, now(), 60)",
    )
    .bind(format!("media:{}", o.session))
    .execute(&admin)
    .await
    .unwrap();
    for _ in 0..3 {
        let r = o.upload("a.png", fixture("accepted/text-chunk.png")).await;
        assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS, "{}", r.text);
        let after: u64 = r.headers["retry-after"].to_str().unwrap().parse().unwrap();
        assert!((1..=600).contains(&after), "{after}");
    }
    let refused = o.events("media_upload_refused").await;
    assert_eq!(refused.len(), 1, "{refused:?}");
    assert_eq!(refused[0]["scope"], "media_upload");
}

#[sqlx::test(migrations = false)]
async fn a_full_ingest_pool_answers_busy_before_reading(admin: PgPool) {
    let mut o = Owner::with_pool(&admin, IngestPool::new(0)).await;
    let r = o.upload("a.png", fixture("accepted/text-chunk.png")).await;
    assert_eq!(r.status, StatusCode::SERVICE_UNAVAILABLE, "{}", r.text);
    assert!(r.headers.contains_key("retry-after"));
}

#[sqlx::test(migrations = false)]
async fn owner_media_refuses_anonymous_and_cross_site_requests(admin: PgPool) {
    let mut o = Owner::new(&admin).await;
    // No CSRF token on an unsafe method.
    let r = o
        .multipart(
            "/owner/media",
            Multipart::new().file("a.png", fixture("accepted/text-chunk.png")),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    assert_eq!(r.json()["type"], "about:blank#csrf");
    // No session at all.
    o.browser.jar.clear();
    for (m, p) in [
        ("GET", "/owner/media".to_owned()),
        ("GET", format!("/owner/media/{}", Uuid::new_v4())),
        (
            "GET",
            format!("/owner/media/{}/raw/original", Uuid::new_v4()),
        ),
    ] {
        let r = o.browser.request(m, &p, None, None).await;
        assert_eq!(r.status, StatusCode::UNAUTHORIZED, "{m} {p}");
        assert_eq!(r.headers["cache-control"], "no-store");
    }
    let rows: i64 = sqlx::query_scalar("SELECT count(*) FROM media_assets")
        .fetch_one(&admin)
        .await
        .unwrap();
    assert_eq!(rows, 0);
}

/// Security review N2: `publicUrl` is set only while the public routes serve the file — a
/// published public item uses it (the same rule as the byte routes), in the detail and the list.
#[sqlx::test(migrations = false)]
async fn the_public_url_is_set_only_while_the_file_is_served(admin: PgPool) {
    let mut o = Owner::new(&admin).await;
    let r = o.upload("a.png", fixture("accepted/text-chunk.png")).await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.text);
    let id = r.json()["id"].as_str().unwrap().to_owned();
    sqlx::query("UPDATE media_assets SET state = 'published', visibility = 'public', published_at = now() WHERE id = $1::uuid")
        .bind(&id)
        .execute(&admin)
        .await
        .unwrap();
    // Published but unused: not served, so no public URL.
    assert_eq!(public_urls(&mut o, &id).await, Value::Null);

    // A live project shows it: the URL, and it serves.
    let project = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO projects (id, slug, title_en, start_month, case_study, state, visibility,
                               published_at)
         VALUES ($1, 'shows-it', 'Atlas', '2024-01-01',
                 jsonb_build_object('screenshots', jsonb_build_array($2::text)),
                 'published', 'public', now())",
    )
    .bind(project)
    .bind(&id)
    .execute(&admin)
    .await
    .unwrap();
    let url = public_urls(&mut o, &id).await;
    let url = url.as_str().expect("a public URL while used").to_owned();
    assert!(url.starts_with(&format!("/media/{id}/")), "{url}");
    let res = send(o.browser.app.clone(), get(&url)).await;
    assert_eq!(res.status(), StatusCode::OK);

    // The project is unpublished: no URL, and the address no longer serves.
    sqlx::query("UPDATE projects SET state = 'draft' WHERE id = $1")
        .bind(project)
        .execute(&admin)
        .await
        .unwrap();
    assert_eq!(public_urls(&mut o, &id).await, Value::Null);
    let res = send(o.browser.app.clone(), get(&url)).await;
    assert_eq!(res.status(), StatusCode::NOT_FOUND);
}

/// The asset's `publicUrl` from the detail and the list (which must agree).
async fn public_urls(o: &mut Owner, id: &str) -> Value {
    let detail = o
        .json("GET", &format!("/owner/media/{id}"), None)
        .await
        .json();
    let list = o.json("GET", "/owner/media", None).await.json();
    let listed = list["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["id"] == id)
        .unwrap()["publicUrl"]
        .clone();
    assert_eq!(detail["publicUrl"], listed, "detail and list agree");
    listed
}

/// Security review N6: a document's `publicUrl` is its published résumé's file name, encoded —
/// the only name the public route serves it under.
#[sqlx::test(migrations = false)]
async fn a_documents_public_url_is_its_resume_name(admin: PgPool) {
    let mut o = Owner::new(&admin).await;
    let r = o
        .upload("upload name.pdf", fixture("accepted/metadata.pdf"))
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.text);
    let id = r.json()["id"].as_str().unwrap().to_owned();
    sqlx::query("UPDATE media_assets SET state = 'published', visibility = 'public', published_at = now() WHERE id = $1::uuid")
        .bind(&id)
        .execute(&admin)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO resumes (id, locale, media_id, updated_on, filename, state, visibility,
                              published_at)
         VALUES (gen_random_uuid(), 'vi', $1::uuid, '2026-12-01', 'Lý lịch #1.pdf', 'published',
                 'public', now())",
    )
    .bind(&id)
    .execute(&admin)
    .await
    .unwrap();
    let url = public_urls(&mut o, &id).await;
    let url = url
        .as_str()
        .expect("a public URL while the résumé is live")
        .to_owned();
    assert!(url.ends_with("/L%C3%BD%20l%E1%BB%8Bch%20%231.pdf"), "{url}");
    let res = send(o.browser.app.clone(), get(&url)).await;
    assert_eq!(res.status(), StatusCode::OK);
    let base = url.rsplit_once('/').unwrap().0;
    for wrong in ["upload%20name.pdf", "document.pdf"] {
        let res = send(o.browser.app.clone(), get(&format!("{base}/{wrong}"))).await;
        assert_eq!(res.status(), StatusCode::NOT_FOUND, "{wrong}");
    }
}

// --- Security review N5: content-addressed files, placed before the row --------------------------

mod n5 {
    use super::*;
    use api::features::media::ingest::{Ingested, ingest};
    use api::features::media::store::{AssetSweep, Staged, StoredFile, TmpSweep, hex};
    use api::features::media::sweep::{Ages, TRASH_MAX_AGE, run_once};
    use std::io;
    use std::time::Duration;

    const PNG: &str = "accepted/text-chunk.png";
    const WEBP: &str = "accepted/pixel.webp";

    fn ingested(rel: &str) -> Ingested {
        ingest(&fixture(rel)).unwrap()
    }

    fn sha8(i: &Ingested) -> String {
        hex(&i.sha256)[..8].to_owned()
    }

    fn url(id: &str, i: &Ingested, ext: &str) -> String {
        format!("/media/{id}/{}/original.{ext}", sha8(i))
    }

    /// Uploads `rel` as a published asset that a live project shows; returns its id.
    async fn published(o: &mut Owner, admin: &PgPool, rel: &str) -> String {
        let r = o.upload("a.png", fixture(rel)).await;
        assert_eq!(r.status, StatusCode::CREATED, "{}", r.text);
        let id = r.json()["id"].as_str().unwrap().to_owned();
        sqlx::query("UPDATE media_assets SET state = 'published', visibility = 'public', published_at = now() WHERE id = $1::uuid")
            .bind(&id)
            .execute(admin)
            .await
            .unwrap();
        sqlx::query(
            "INSERT INTO projects (id, slug, title_en, start_month, case_study, state, visibility,
                                   published_at)
             VALUES (gen_random_uuid(), 'shows-it', 'Atlas', '2024-01-01',
                     jsonb_build_object('screenshots', jsonb_build_array($1::text)),
                     'published', 'public', now())",
        )
        .bind(&id)
        .execute(admin)
        .await
        .unwrap();
        id
    }

    async fn replace(o: &mut Owner, id: &str, version: &str, rel: &str) -> Reply {
        let csrf = o.csrf.clone();
        let name = if rel.ends_with(".webp") {
            "b.webp"
        } else {
            "a.png"
        };
        o.multipart(
            &format!("/owner/media/{id}/replace"),
            Multipart::new()
                .text("version", version)
                .file(name, fixture(rel)),
            Some(&csrf),
        )
        .await
    }

    /// Status and body of a public URL.
    async fn fetch(o: &Owner, url: &str) -> (StatusCode, Vec<u8>) {
        let res = send(o.browser.app.clone(), get(url)).await;
        let status = res.status();
        let bytes = axum::body::to_bytes(res.into_body(), usize::MAX)
            .await
            .unwrap()
            .to_vec();
        (status, bytes)
    }

    async fn row_sha(admin: &PgPool, id: &str) -> (i32, Vec<u8>) {
        sqlx::query_as("SELECT version, sha256 FROM media_assets WHERE id = $1::uuid")
            .bind(id)
            .fetch_one(admin)
            .await
            .unwrap()
    }

    fn hash_dirs(o: &Owner, id: &str) -> Vec<String> {
        let mut v: Vec<String> = std::fs::read_dir(o.root.join("objects").join(id))
            .map(|d| {
                d.map(|e| e.unwrap().file_name().into_string().unwrap())
                    .collect()
            })
            .unwrap_or_default();
        v.sort();
        v
    }

    async fn until_waiting(admin: &PgPool) {
        for _ in 0..500 {
            let n: i64 = sqlx::query_scalar(
                "SELECT count(*) FROM pg_stat_activity
                 WHERE datname = current_database() AND wait_event_type = 'Lock'",
            )
            .fetch_one(admin)
            .await
            .unwrap();
            if n >= 1 {
                return;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        panic!("the replace never waited");
    }

    // N5 failure 1: between the row change and the files, the new URL served the old bytes.
    // Now the files are placed first, and each URL serves the bytes of its own hash.
    #[sqlx::test(migrations = false)]
    async fn a_replace_never_serves_old_bytes_under_the_new_url(admin: PgPool) {
        let mut o = Owner::new(&admin).await;
        let id = published(&mut o, &admin, PNG).await;
        let (a, b) = (ingested(PNG), ingested(WEBP));
        let (old_url, new_url) = (url(&id, &a, "png"), url(&id, &b, "webp"));
        assert_eq!(
            fetch(&o, &old_url).await,
            (StatusCode::OK, a.master.clone())
        );

        // The replace stops just before its commit: its event cannot be written yet.
        let mut hold = admin.begin().await.unwrap();
        sqlx::raw_sql("LOCK TABLE security_events IN SHARE MODE")
            .execute(&mut *hold)
            .await
            .unwrap();
        let replacing = tokio::spawn({
            let (o2_browser, csrf) = (o.browser.clone(), o.csrf.clone());
            let id = id.clone();
            async move {
                let (content_type, body) = Multipart::new()
                    .text("version", "1")
                    .file("b.webp", fixture(WEBP))
                    .body();
                let cookie = format!("nnk_session={}", o2_browser.jar["nnk_session"]);
                let req = Request::builder()
                    .method("POST")
                    .uri(format!("/api/v1/owner/media/{id}/replace"))
                    .header("content-type", content_type)
                    .header("origin", ORIGIN)
                    .header("cookie", cookie)
                    .header("x-csrf-token", csrf)
                    .body(Body::from(body))
                    .unwrap();
                send(o2_browser.app.clone(), req).await.status()
            }
        });
        until_waiting(&admin).await;
        // Files are placed, the row is not changed yet.
        assert!(
            hash_dirs(&o, &id).contains(&hex(&b.sha256)),
            "placed before the row"
        );
        assert_eq!(row_sha(&admin, &id).await.1, a.sha256.to_vec());
        assert_eq!(fetch(&o, &new_url).await.0, StatusCode::NOT_FOUND);
        assert_eq!(
            fetch(&o, &old_url).await,
            (StatusCode::OK, a.master.clone())
        );

        hold.rollback().await.unwrap();
        assert_eq!(replacing.await.unwrap(), StatusCode::OK);
        assert_eq!(
            fetch(&o, &new_url).await,
            (StatusCode::OK, b.master.clone())
        );
        assert_eq!(fetch(&o, &old_url).await.0, StatusCode::NOT_FOUND);
    }

    #[sqlx::test(migrations = false)]
    async fn a_version_conflict_changes_nothing(admin: PgPool) {
        let mut o = Owner::new(&admin).await;
        let id = published(&mut o, &admin, PNG).await;
        let a = ingested(PNG);
        let r = replace(&mut o, &id, "9", WEBP).await;
        assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.text);
        assert_eq!(r.json()["currentVersion"], 1);
        assert_eq!(row_sha(&admin, &id).await, (1, a.sha256.to_vec()));
        assert_eq!(
            fetch(&o, &url(&id, &a, "png")).await,
            (StatusCode::OK, a.master)
        );
        // Checked under the row lock before placing: nothing placed, nothing staged left.
        assert_eq!(hash_dirs(&o, &id), vec![hex(&a.sha256)]);
        let tmp = std::fs::read_dir(o.root.join("tmp")).unwrap().count();
        assert_eq!(tmp, 0);
    }

    // A replace whose row another session holds gives up (N5 design §7) instead of holding a
    // pooled connection for as long as that session lasts.
    #[sqlx::test(migrations = false)]
    async fn a_replace_waits_for_its_row_at_most_a_few_seconds(admin: PgPool) {
        let mut o = Owner::new(&admin).await;
        let id = published(&mut o, &admin, PNG).await;
        let mut hold = admin.begin().await.unwrap();
        sqlx::query("SELECT 1 AS one FROM media_assets WHERE id = $1::uuid FOR UPDATE")
            .bind(&id)
            .execute(&mut *hold)
            .await
            .unwrap();
        let started = std::time::Instant::now();
        let r = tokio::time::timeout(Duration::from_secs(20), replace(&mut o, &id, "1", WEBP))
            .await
            .expect("the row wait is bounded");
        assert_eq!(r.status, StatusCode::SERVICE_UNAVAILABLE, "{}", r.text);
        assert_eq!(r.json()["code"], "busy");
        assert_eq!(r.headers["retry-after"], "2");
        assert!(started.elapsed() < Duration::from_secs(20));
        hold.rollback().await.unwrap();
        assert_eq!(row_sha(&admin, &id).await.0, 1);
        assert_eq!(std::fs::read_dir(o.root.join("tmp")).unwrap().count(), 0);
    }

    /// A disk store whose placements fail once `failing` is set: an I/O error at the worst
    /// moment.
    struct FailingPlace(DiskStore, std::sync::atomic::AtomicBool);

    impl MediaStore for FailingPlace {
        fn stage(&self, id: Uuid, i: &Ingested) -> io::Result<Staged> {
            self.0.stage(id, i)
        }
        fn place(&self, staged: Staged) -> io::Result<()> {
            if self.1.load(std::sync::atomic::Ordering::SeqCst) {
                return Err(io::Error::other("disk full"));
            }
            self.0.place(staged)
        }
        fn read(&self, id: Uuid, sha: &[u8], f: StoredFile) -> io::Result<Option<Vec<u8>>> {
            self.0.read(id, sha, f)
        }
        fn trash(&self, id: Uuid) -> io::Result<()> {
            self.0.trash(id)
        }
        fn sweep_trash(&self, d: Duration) -> io::Result<TmpSweep> {
            self.0.sweep_trash(d)
        }
        fn object_ids(&self) -> io::Result<Vec<Uuid>> {
            self.0.object_ids()
        }
        fn sweep_tmp(&self, d: Duration) -> io::Result<TmpSweep> {
            self.0.sweep_tmp(d)
        }
        fn sweep_orphan(&self, id: Uuid, d: Duration) -> io::Result<bool> {
            self.0.sweep_orphan(id, d)
        }
        fn sweep_asset(&self, id: Uuid, sha: &[u8], d: Duration) -> io::Result<AssetSweep> {
            self.0.sweep_asset(id, sha, d)
        }
    }

    // N5 failure 2: the row must never move ahead of its files.
    #[sqlx::test(migrations = false)]
    async fn a_failed_placement_leaves_the_row_and_the_old_url(admin: PgPool) {
        let root = std::env::temp_dir().join(format!("nnk-owner-media-test-{}", Uuid::new_v4()));
        let store = std::sync::Arc::new(FailingPlace(
            DiskStore::new(&root),
            std::sync::atomic::AtomicBool::new(false),
        ));
        let mut o = Owner::with_store(&admin, root, store.clone(), IngestPool::default()).await;
        let id = published(&mut o, &admin, PNG).await;
        let a = ingested(PNG);
        store.1.store(true, std::sync::atomic::Ordering::SeqCst);

        let r = replace(&mut o, &id, "1", WEBP).await;
        assert_eq!(r.status, StatusCode::INTERNAL_SERVER_ERROR, "{}", r.text);
        assert_eq!(row_sha(&admin, &id).await, (1, a.sha256.to_vec()));
        assert_eq!(
            fetch(&o, &url(&id, &a, "png")).await,
            (StatusCode::OK, a.master)
        );
        assert_eq!(o.events("media_replaced").await.len(), 0);
        assert_eq!(hash_dirs(&o, &id), vec![hex(&a.sha256)]);
        // An upload that cannot place its files writes no row.
        let r = o.upload("c.png", fixture(PNG)).await;
        assert_eq!(r.status, StatusCode::INTERNAL_SERVER_ERROR, "{}", r.text);
        let rows: i64 = sqlx::query_scalar("SELECT count(*) FROM media_assets")
            .fetch_one(&admin)
            .await
            .unwrap();
        assert_eq!(rows, 1);
        assert_eq!(
            std::fs::read_dir(o.root.join("tmp")).unwrap().count(),
            0,
            "staging dropped"
        );
    }

    fn sweep_ages(grace: Duration) -> Ages {
        Ages {
            tmp: Duration::from_secs(3600),
            trash: TRASH_MAX_AGE,
            grace,
        }
    }

    // A → B → A, with and without a sweep in between: hash A is served at the end, and nothing
    // the row names is ever trashed.
    #[sqlx::test(migrations = false)]
    async fn replacing_back_and_forth_keeps_what_the_row_names(admin: PgPool) {
        let mut o = Owner::new(&admin).await;
        let id = published(&mut o, &admin, PNG).await;
        let (a, b) = (ingested(PNG), ingested(WEBP));
        let pool = runtime_pool(&admin).await;
        let store: std::sync::Arc<dyn MediaStore> = std::sync::Arc::new(DiskStore::new(&o.root));

        assert_eq!(replace(&mut o, &id, "1", WEBP).await.status, StatusCode::OK);
        // A sweep with no grace period now: A is no longer named, so it goes.
        run_once(&pool, store.clone(), sweep_ages(Duration::ZERO))
            .await
            .unwrap();
        assert_eq!(hash_dirs(&o, &id), vec![hex(&b.sha256)]);
        assert_eq!(replace(&mut o, &id, "2", PNG).await.status, StatusCode::OK);
        assert_eq!(
            fetch(&o, &url(&id, &a, "png")).await,
            (StatusCode::OK, a.master.clone())
        );

        // B again, then A again without a sweep: A's directory is reused, and made young.
        assert_eq!(replace(&mut o, &id, "3", WEBP).await.status, StatusCode::OK);
        assert_eq!(replace(&mut o, &id, "4", PNG).await.status, StatusCode::OK);
        run_once(&pool, store.clone(), sweep_ages(Duration::from_secs(3600)))
            .await
            .unwrap();
        assert_eq!(hash_dirs(&o, &id).len(), 2, "both young: kept");
        run_once(&pool, store.clone(), sweep_ages(Duration::ZERO))
            .await
            .unwrap();
        assert_eq!(hash_dirs(&o, &id), vec![hex(&a.sha256)]);
        assert_eq!(
            fetch(&o, &url(&id, &a, "png")).await,
            (StatusCode::OK, a.master)
        );
        assert_eq!(
            fetch(&o, &url(&id, &b, "webp")).await.0,
            StatusCode::NOT_FOUND
        );
    }

    #[sqlx::test(migrations = false)]
    async fn a_delete_trashes_every_hash_of_the_asset(admin: PgPool) {
        let mut o = Owner::new(&admin).await;
        let r = o.upload("a.png", fixture(PNG)).await;
        let id = r.json()["id"].as_str().unwrap().to_owned();
        assert_eq!(replace(&mut o, &id, "1", WEBP).await.status, StatusCode::OK);
        assert_eq!(hash_dirs(&o, &id).len(), 2);
        let r = o.json("DELETE", &format!("/owner/media/{id}"), None).await;
        assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.text);
        assert_eq!(o.objects(), Vec::<String>::new());
        let trashed: Vec<_> = std::fs::read_dir(o.root.join("trash"))
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect();
        assert_eq!(trashed.len(), 1);
        assert_eq!(std::fs::read_dir(&trashed[0]).unwrap().count(), 2);
    }

    // The owner's raw route reads the row's hash directory, and stays `no-store`.
    #[sqlx::test(migrations = false)]
    async fn the_owner_raw_route_reads_the_rows_hash(admin: PgPool) {
        let mut o = Owner::new(&admin).await;
        let r = o.upload("a.png", fixture(PNG)).await;
        let id = r.json()["id"].as_str().unwrap().to_owned();
        assert_eq!(replace(&mut o, &id, "1", WEBP).await.status, StatusCode::OK);
        let (status, headers, bytes) = o.raw(&format!("/owner/media/{id}/raw/original")).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(bytes, ingested(WEBP).master);
        assert_eq!(headers["cache-control"], "no-store");
    }
}
