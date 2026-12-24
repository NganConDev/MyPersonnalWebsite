//! Feature 005 T020 (R7, R12, R15; FR-013, FR-016–FR-020, FR-027, FR-029, FR-030): the owner
//! media API against a real database and a temporary media root.
mod common;

use std::path::PathBuf;

use api::features::identity::sessions::{self, Level};
use api::features::media::Media;
use api::features::media::pool::IngestPool;
use api::features::media::store::DiskStore;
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
        let pool = runtime_pool(admin).await;
        let owner = provision(&pool, true).await;
        let s = sessions::create(&pool, owner, Level::Full, "192.0.2.1", "Test")
            .await
            .unwrap();
        let root = std::env::temp_dir().join(format!("nnk-owner-media-test-{}", Uuid::new_v4()));
        let media = Media::new(std::sync::Arc::new(DiskStore::new(&root)), ingest);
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
