//! Feature 005 T021 (R8, FR-018, FR-019): public media bytes, every header, and 404 for
//! everything that is not a published + public asset with the right hash.
mod common;

use std::path::PathBuf;

use api::features::media::Media;
use api::features::media::ingest::{Ingested, ingest};
use axum::body::Body;
use axum::http::{Request, StatusCode};
use common::*;
use sqlx::PgPool;
use uuid::Uuid;

fn fixture(rel: &str) -> Ingested {
    let bytes = std::fs::read(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/media")
            .join(rel),
    )
    .unwrap();
    ingest(&bytes).unwrap()
}

fn sha8(sha: &[u8; 32]) -> String {
    sha.iter().take(4).map(|b| format!("{b:02x}")).collect()
}

struct World {
    app: axum::Router,
    root: PathBuf,
}

impl World {
    async fn new(admin: &PgPool) -> Self {
        let pool = runtime_pool(admin).await;
        let root = std::env::temp_dir().join(format!("nnk-serve-test-{}", Uuid::new_v4()));
        let app = with_peer(
            api::build_app(state(pool).with_media(Media::on_disk(&root))),
            "192.0.2.60:4000",
        );
        Self { app, root }
    }

    /// Inserts a row in `state`/`vis` and stores its files; returns (id, sha8).
    async fn asset(
        &self,
        admin: &PgPool,
        ing: &Ingested,
        state: &str,
        vis: &str,
    ) -> (Uuid, String) {
        let id = Uuid::new_v4();
        let image = ing.width.is_some();
        let widths: Vec<i32> = ing.variants.iter().map(|v| v.width as i32).collect();
        sqlx::query(
            r#"INSERT INTO media_assets (id, kind, content_type, bytes, width, height, sha256,
                 original_name, rights, variants, state, visibility, published_at)
               VALUES ($1, $2::media_kind, $3, $4, $5, $6, $7, 'x', 'test fixture', $8,
                       $9::publish_state, $10::publish_visibility,
                       CASE WHEN $9 = 'published' THEN now() END)"#,
        )
        .bind(id)
        .bind(if image { "image" } else { "document" })
        .bind(ing.content_type)
        .bind(ing.master.len() as i64)
        .bind(ing.width.map(|w| w as i32))
        .bind(ing.height.map(|h| h as i32))
        .bind(&ing.sha256[..])
        .bind(&widths)
        .bind(state)
        .bind(vis)
        .execute(admin)
        .await
        .unwrap();
        let media = Media::on_disk(&self.root);
        media
            .store
            .place(media.store.stage(id, ing).unwrap())
            .unwrap();
        (id, sha8(&ing.sha256))
    }

    /// A published + public item that uses `id` (security review N2: only used files are
    /// served): a project showing an image, or a résumé of a PDF. Returns the item's table and id.
    async fn use_publicly(&self, admin: &PgPool, id: Uuid, image: bool) -> (&'static str, Uuid) {
        let item = Uuid::new_v4();
        if image {
            sqlx::query(
                r#"INSERT INTO projects (id, slug, title_en, start_month, case_study, state,
                     visibility, published_at)
                   VALUES ($1, $2, 'Atlas', '2024-01-01', jsonb_build_object('screenshots',
                           jsonb_build_array($3::text)), 'published', 'public', now())"#,
            )
            .bind(item)
            .bind(format!("p-{}", &item.simple().to_string()[..12]))
            .bind(id.to_string())
            .execute(admin)
            .await
            .unwrap();
            ("projects", item)
        } else {
            sqlx::query(
                r#"INSERT INTO resumes (id, locale, media_id, updated_on, filename, state,
                     visibility, published_at)
                   VALUES ($1, 'en', $2, '2026-01-01', 'cv.pdf', 'published', 'public', now())"#,
            )
            .bind(item)
            .bind(id)
            .execute(admin)
            .await
            .unwrap();
            ("resumes", item)
        }
    }

    async fn req(&self, method: &str, uri: &str) -> axum::http::Response<Body> {
        let req = Request::builder()
            .method(method)
            .uri(uri)
            .body(Body::empty())
            .unwrap();
        send(self.app.clone(), req).await
    }
}

impl World {
    /// Like [`World::asset`], with the files in the pre-N5 flat layout `objects/<id>/…` that
    /// stacks from before content-addressed storage hold.
    async fn legacy_asset(&self, admin: &PgPool, ing: &Ingested) -> (Uuid, String) {
        let (id, sha) = self.asset(admin, ing, "published", "public").await;
        let objects = self.root.join("objects");
        let hashed = objects.join(id.to_string());
        let flat = self.root.join(format!("flat-{id}"));
        let hash_dir = std::fs::read_dir(&hashed)
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .path();
        std::fs::rename(&hash_dir, &flat).unwrap();
        std::fs::remove_dir(&hashed).unwrap();
        std::fs::rename(&flat, &hashed).unwrap();
        (id, sha)
    }
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn assert_security_headers(h: &axum::http::HeaderMap, what: &str) {
    assert_eq!(h["x-content-type-options"], "nosniff", "{what}");
    assert_eq!(
        h["content-security-policy"], "default-src 'none'; sandbox",
        "{what}"
    );
    assert_eq!(h["cross-origin-resource-policy"], "same-origin", "{what}");
}

fn without_request_id(text: &str) -> serde_json::Value {
    let mut v: serde_json::Value = serde_json::from_str(text).unwrap();
    v.as_object_mut().unwrap().remove("request_id");
    v
}

#[sqlx::test(migrations = false)]
async fn public_image_and_variants_are_served_with_r8_headers(admin: PgPool) {
    let w = World::new(&admin).await;
    let ing = fixture("accepted/text-chunk.png");
    let (id, sha) = w.asset(&admin, &ing, "published", "public").await;
    w.use_publicly(&admin, id, true).await;

    let res = w
        .req("GET", &format!("/media/{id}/{sha}/original.png"))
        .await;
    assert_eq!(res.status(), StatusCode::OK);
    let h = res.headers().clone();
    assert_security_headers(&h, "original");
    assert_eq!(h["content-type"], "image/png");
    assert_eq!(h["content-disposition"], "inline");
    assert_eq!(h["cache-control"], "public, max-age=31536000, immutable");
    assert!(h.get("x-robots-tag").is_none());
    assert_eq!(body_bytes(res).await, ing.master);

    let width = ing.variants[0].width;
    let res = w
        .req("GET", &format!("/media/{id}/{sha}/{width}.webp"))
        .await;
    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(res.headers()["content-type"], "image/webp");
    assert_security_headers(res.headers(), "variant");
    assert_eq!(body_bytes(res).await, ing.variants[0].bytes);

    // HEAD answers with the same headers and no body.
    let res = w
        .req("HEAD", &format!("/media/{id}/{sha}/original.png"))
        .await;
    assert_eq!(res.status(), StatusCode::OK);
    assert_security_headers(res.headers(), "HEAD");
    assert!(body_bytes(res).await.is_empty());
}

#[sqlx::test(migrations = false)]
async fn every_miss_is_the_same_404(admin: PgPool) {
    let w = World::new(&admin).await;
    let ing = fixture("accepted/text-chunk.png");
    let (id, sha) = w.asset(&admin, &ing, "published", "public").await;
    w.use_publicly(&admin, id, true).await;
    let unknown = w
        .req(
            "GET",
            &format!("/media/{}/00000000/original.png", Uuid::new_v4()),
        )
        .await;
    assert_eq!(unknown.status(), StatusCode::NOT_FOUND);
    let reference_headers = unknown.headers().clone();
    assert_security_headers(&reference_headers, "unknown");
    assert_eq!(reference_headers["cache-control"], "no-store");
    let reference = without_request_id(&body_text(unknown).await);

    let mut misses = vec![
        format!("/media/{id}/00000000/original.png"), // wrong hash
        format!("/media/{id}/{}/original.png", sha.to_uppercase()), // hash case
        format!("/media/{id}/{sha}/original.jpg"),    // wrong extension
        format!("/media/{id}/{sha}/1920.webp"),       // width not produced
        format!("/media/{id}/{sha}/0064.webp"),       // non-canonical width
        format!("/media/{id}/{sha}/original.png.html"),
        format!("/media/not-a-uuid/{sha}/original.png"),
        format!("/media/{id}/{sha}/..%2f..%2fetc%2fpasswd"),
        format!("/files/{id}/{sha}/x.pdf"), // an image is not a file
    ];
    for (s, v) in [
        ("draft", "private"),
        ("draft", "public"),
        ("published", "private"),
        ("archived", "public"),
    ] {
        let (hid, hsha) = w.asset(&admin, &ing, s, v).await;
        w.use_publicly(&admin, hid, true).await;
        misses.push(format!("/media/{hid}/{hsha}/original.png"));
        misses.push(format!("/media/{hid}/{hsha}/64.webp"));
    }
    for uri in misses {
        let res = w.req("GET", &uri).await;
        assert_eq!(res.status(), StatusCode::NOT_FOUND, "{uri}");
        assert_security_headers(res.headers(), &uri);
        assert_eq!(
            res.headers()["content-type"],
            reference_headers["content-type"],
            "{uri}"
        );
        assert_eq!(res.headers()["cache-control"], "no-store", "{uri}");
        if uri.starts_with("/media/") {
            assert_eq!(
                without_request_id(&body_text(res).await),
                reference,
                "{uri}"
            );
        }
    }

    // A row whose files are gone is a 404 too, never a 500.
    let (gone, gsha) = w.asset(&admin, &ing, "published", "public").await;
    w.use_publicly(&admin, gone, true).await;
    std::fs::remove_dir_all(w.root.join("objects").join(gone.to_string())).unwrap();
    let res = w
        .req("GET", &format!("/media/{gone}/{gsha}/original.png"))
        .await;
    assert_eq!(res.status(), StatusCode::NOT_FOUND);
}

#[sqlx::test(migrations = false)]
async fn public_pdf_downloads_as_attachment_and_noindex(admin: PgPool) {
    let w = World::new(&admin).await;
    let ing = fixture("accepted/metadata.pdf");
    let (id, sha) = w.asset(&admin, &ing, "published", "public").await;

    // A published PDF no published résumé uses is not served (security review N2).
    let res = w.req("GET", &format!("/files/{id}/{sha}/cv.pdf")).await;
    assert_eq!(res.status(), StatusCode::NOT_FOUND);

    sqlx::query(
        r#"INSERT INTO resumes (id, locale, media_id, updated_on, filename, state, visibility,
             published_at)
           VALUES (gen_random_uuid(), 'vi', $1, '2026-01-01', 'Hồ-sơ NNK.pdf', 'published',
                   'public', now())"#,
    )
    .bind(id)
    .execute(&admin)
    .await
    .unwrap();
    // Only the canonical name serves (security review N6): the résumé's stored file name,
    // percent-encoded as the public portfolio links it. Any other name is the same 404.
    for wrong in [
        "cv.pdf",
        "document.pdf",
        "evil%22.pdf",
        "H%E1%BB%93-s%C6%A1%20NNK.PDF",
        "..%2FH%E1%BB%93-s%C6%A1%20NNK.pdf",
        "view%2FH%E1%BB%93-s%C6%A1%20NNK.pdf",
    ] {
        for uri in [
            format!("/files/{id}/{sha}/{wrong}"),
            format!("/files/{id}/{sha}/view/{wrong}"),
        ] {
            let res = w.req("GET", &uri).await;
            assert_eq!(res.status(), StatusCode::NOT_FOUND, "{uri}");
            assert_eq!(res.headers()["cache-control"], "no-store", "{uri}");
            assert_eq!(res.headers()["x-robots-tag"], "noindex", "{uri}");
        }
    }
    let canonical = "H%E1%BB%93-s%C6%A1%20NNK.pdf";
    let res = w
        .req("GET", &format!("/files/{id}/{sha}/view/{canonical}"))
        .await;
    assert_eq!(res.status(), StatusCode::OK);
    let res = w
        .req("GET", &format!("/files/{id}/{sha}/{canonical}"))
        .await;
    assert_eq!(res.status(), StatusCode::OK);
    let h = res.headers().clone();
    assert_security_headers(&h, "pdf");
    assert_eq!(h["content-type"], "application/pdf");
    assert_eq!(h["x-robots-tag"], "noindex");
    assert_eq!(h["cache-control"], "public, max-age=31536000, immutable");
    assert_eq!(
        h["content-disposition"],
        "attachment; filename=\"H_-s_ NNK.pdf\"; filename*=UTF-8''H%E1%BB%93-s%C6%A1%20NNK.pdf"
    );
    assert_eq!(body_bytes(res).await, ing.master);

    // Misses on /files carry noindex too.
    let (hid, hsha) = w.asset(&admin, &ing, "draft", "private").await;
    for uri in [
        format!("/files/{hid}/{hsha}/cv.pdf"),
        format!("/files/{id}/{sha}/cv.exe"),
        format!("/files/{id}/00000000/cv.pdf"),
        format!("/media/{id}/{sha}/original.pdf"), // a document is not an image
    ] {
        let res = w.req("GET", &uri).await;
        assert_eq!(res.status(), StatusCode::NOT_FOUND, "{uri}");
        assert_security_headers(res.headers(), &uri);
        if uri.starts_with("/files/") {
            assert_eq!(res.headers()["x-robots-tag"], "noindex", "{uri}");
        }
    }
}

#[sqlx::test(migrations = false)]
async fn public_pdf_view_is_inline_without_sandbox(admin: PgPool) {
    let w = World::new(&admin).await;
    let ing = fixture("accepted/metadata.pdf");
    let (id, sha) = w.asset(&admin, &ing, "published", "public").await;
    w.use_publicly(&admin, id, false).await;
    let res = w
        .req("GET", &format!("/files/{id}/{sha}/view/cv.pdf"))
        .await;
    assert_eq!(res.status(), StatusCode::OK);
    let h = res.headers().clone();
    assert_eq!(h["content-type"], "application/pdf");
    assert_eq!(h["x-content-type-options"], "nosniff");
    assert_eq!(h["x-robots-tag"], "noindex");
    // Chromium's PDF viewer does not run under `sandbox` (007 R4); framing stays forbidden.
    assert_eq!(
        h["content-security-policy"],
        "default-src 'none'; frame-ancestors 'none'"
    );
    assert!(
        h["content-disposition"]
            .to_str()
            .unwrap()
            .starts_with("inline"),
        "{:?}",
        h["content-disposition"]
    );
    assert_eq!(body_bytes(res).await, ing.master);

    // Same lookup as the download: a draft, a wrong hash or a non-PDF name is the same 404.
    let (hid, hsha) = w.asset(&admin, &ing, "draft", "private").await;
    for uri in [
        format!("/files/{hid}/{hsha}/view/cv.pdf"),
        format!("/files/{id}/00000000/view/cv.pdf"),
        format!("/files/{id}/{sha}/view/cv.exe"),
    ] {
        let res = w.req("GET", &uri).await;
        assert_eq!(res.status(), StatusCode::NOT_FOUND, "{uri}");
        assert_security_headers(res.headers(), &uri);
        assert_eq!(res.headers()["x-robots-tag"], "noindex", "{uri}");
    }
}

#[sqlx::test(migrations = false)]
async fn byte_routes_are_read_only(admin: PgPool) {
    let w = World::new(&admin).await;
    for uri in ["/media/x/y/z", "/files/x/y/z.pdf"] {
        for m in ["POST", "PUT", "DELETE"] {
            let res = w.req(m, uri).await;
            assert_eq!(res.status(), StatusCode::METHOD_NOT_ALLOWED, "{m} {uri}");
        }
    }
}

async fn body_bytes(res: axum::http::Response<Body>) -> Vec<u8> {
    use http_body_util::BodyExt;
    res.into_body().collect().await.unwrap().to_bytes().to_vec()
}

/// Security review N2 (FR-005): file serving follows the visibility of the items that use the
/// file. The asset row stays published throughout; only the users change.
#[sqlx::test(migrations = false)]
async fn files_leave_the_site_with_the_items_that_use_them(admin: PgPool) {
    let w = World::new(&admin).await;
    let png = fixture("accepted/text-chunk.png");
    let pdf = fixture("accepted/metadata.pdf");
    let (img, isha) = w.asset(&admin, &png, "published", "public").await;
    let (doc, dsha) = w.asset(&admin, &pdf, "published", "public").await;
    let image_url = format!("/media/{img}/{isha}/original.png");
    let file_url = format!("/files/{doc}/{dsha}/cv.pdf");
    let status = |uri: String| {
        let w = &w;
        async move { w.req("GET", &uri).await.status() }
    };
    let set = |table: &'static str, id: Uuid, state: &'static str| {
        let admin = admin.clone();
        async move {
            let sql = format!("UPDATE {table} SET state = $2::publish_state WHERE id = $1");
            sqlx::query(sqlx::AssertSqlSafe(sql))
                .bind(id)
                .bind(state)
                .execute(&admin)
                .await
                .unwrap();
        }
    };

    // Published but unused: not served.
    assert_eq!(status(image_url.clone()).await, StatusCode::NOT_FOUND);
    assert_eq!(status(file_url.clone()).await, StatusCode::NOT_FOUND);

    // A published project shows the image, a published résumé is the PDF: served, immutable.
    let (pt, project) = w.use_publicly(&admin, img, true).await;
    let (rt, resume) = w.use_publicly(&admin, doc, false).await;
    let res = w.req("GET", &image_url).await;
    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(res.headers()["cache-control"], IMMUTABLE_HEADER);
    let res = w.req("GET", &file_url).await;
    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(res.headers()["cache-control"], IMMUTABLE_HEADER);
    let variant = format!("/media/{img}/{isha}/{}.webp", png.variants[0].width);
    assert_eq!(status(variant.clone()).await, StatusCode::OK);

    // Unpublished: off the site, variants included.
    set(pt, project, "draft").await;
    set(rt, resume, "archived").await;
    for uri in [&image_url, &variant, &file_url] {
        assert_eq!(status(uri.clone()).await, StatusCode::NOT_FOUND, "{uri}");
    }

    // A private item does not make it public either.
    sqlx::query("UPDATE projects SET state = 'published', visibility = 'private' WHERE id = $1")
        .bind(project)
        .execute(&admin)
        .await
        .unwrap();
    assert_eq!(status(image_url.clone()).await, StatusCode::NOT_FOUND);

    // The published profile's portrait and an architecture diagram are uses too.
    sqlx::query(
        "INSERT INTO profile (id, portrait_id, state, visibility, published_at)
         VALUES (1, $1, 'published', 'public', now())",
    )
    .bind(img)
    .execute(&admin)
    .await
    .unwrap();
    assert_eq!(status(image_url.clone()).await, StatusCode::OK);
    sqlx::query("UPDATE profile SET state = 'draft'")
        .execute(&admin)
        .await
        .unwrap();
    assert_eq!(status(image_url.clone()).await, StatusCode::NOT_FOUND);
    sqlx::query(
        "UPDATE projects SET visibility = 'public',
                case_study = jsonb_build_object('architecture',
                  jsonb_build_object('diagrams', jsonb_build_array($2::text)))
         WHERE id = $1",
    )
    .bind(project)
    .bind(img.to_string())
    .execute(&admin)
    .await
    .unwrap();
    assert_eq!(status(image_url).await, StatusCode::OK);
}

const IMMUTABLE_HEADER: &str = "public, max-age=31536000, immutable";

// --- Security review N5: assets stored before content-addressed storage -------------------------

#[sqlx::test(migrations = false)]
async fn legacy_flat_files_are_served_while_their_hash_matches(admin: PgPool) {
    let w = World::new(&admin).await;
    let ing = fixture("accepted/text-chunk.png");
    let (id, sha) = w.legacy_asset(&admin, &ing).await;
    w.use_publicly(&admin, id, true).await;
    assert!(
        w.root.join(format!("objects/{id}/original.png")).is_file(),
        "flat layout"
    );

    let res = w
        .req("GET", &format!("/media/{id}/{sha}/original.png"))
        .await;
    assert_eq!(res.status(), StatusCode::OK);
    assert_security_headers(res.headers(), "legacy original");
    assert_eq!(
        res.headers()["cache-control"],
        "public, max-age=31536000, immutable"
    );
    assert_eq!(body_bytes(res).await, ing.master);
    let width = ing.variants[0].width;
    let res = w
        .req("GET", &format!("/media/{id}/{sha}/{width}.webp"))
        .await;
    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(body_bytes(res).await, ing.variants[0].bytes);

    // The PDF download takes the same fallback.
    let pdf = fixture("accepted/metadata.pdf");
    let (doc, doc_sha) = w.legacy_asset(&admin, &pdf).await;
    w.use_publicly(&admin, doc, false).await;
    let res = w
        .req("GET", &format!("/files/{doc}/{doc_sha}/cv.pdf"))
        .await;
    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(res.headers()["content-type"], "application/pdf");
    assert_eq!(body_bytes(res).await, pdf.master);
}

// A flat file that is not what the row names fails closed: the same 404, the file untouched.
#[sqlx::test(migrations = false)]
async fn a_legacy_file_that_does_not_match_its_row_is_a_404(admin: PgPool) {
    let w = World::new(&admin).await;
    let ing = fixture("accepted/text-chunk.png");
    let (id, sha) = w.legacy_asset(&admin, &ing).await;
    w.use_publicly(&admin, id, true).await;
    let original = w.root.join(format!("objects/{id}/original.png"));
    std::fs::write(&original, b"not the bytes the row names").unwrap();

    let res = w
        .req("GET", &format!("/media/{id}/{sha}/original.png"))
        .await;
    assert_eq!(res.status(), StatusCode::NOT_FOUND);
    assert_eq!(res.headers()["cache-control"], "no-store");
    let width = ing.variants[0].width;
    let res = w
        .req("GET", &format!("/media/{id}/{sha}/{width}.webp"))
        .await;
    assert_eq!(
        res.status(),
        StatusCode::NOT_FOUND,
        "a mismatch vouches for no sibling"
    );
    assert_eq!(
        std::fs::read(&original).unwrap(),
        b"not the bytes the row names"
    );
}
