//! Feature 005 T026–T028 (FR-009–FR-013, FR-027, FR-031): the owner portfolio API against a real
//! database: CRUD with versions, order, transitions with validation and `alsoPublishMedia`,
//! singletons, featured swaps, slug history, media usages, in-use refusals and the overview.
mod common;

use api::features::identity::sessions::{self, Level};
use axum::http::StatusCode;
use common::identity::*;
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

struct Owner {
    b: Browser,
    csrf: String,
    admin: PgPool,
}

impl Owner {
    async fn new(admin: &PgPool) -> Self {
        let pool = runtime_pool(admin).await;
        let owner = provision(&pool, true).await;
        let s = sessions::create(&pool, owner, Level::Full, "192.0.2.1", "Test")
            .await
            .unwrap();
        let mut b = Browser::new(pool, "192.0.2.80:4000");
        b.jar
            .insert("nnk_session".into(), s.token.expose().to_owned());
        Self {
            b,
            csrf: sessions::csrf_token(s.token.expose()),
            admin: admin.clone(),
        }
    }
    async fn call(&mut self, method: &str, path: &str, body: Option<Value>) -> Reply {
        let csrf = self.csrf.clone();
        self.b.request(method, path, body, Some(&csrf)).await
    }
    async fn ok(&mut self, method: &str, path: &str, body: Option<Value>) -> Value {
        let r = self.call(method, path, body).await;
        assert!(
            r.status.is_success(),
            "{method} {path}: {} {}",
            r.status,
            r.text
        );
        r.json()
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
    /// An asset row (no files needed here): image with alt text, or a PDF.
    async fn media(&self, kind: &str) -> Uuid {
        let id = Uuid::new_v4();
        let (ct, w) = if kind == "image" {
            ("image/png", Some(10))
        } else {
            ("application/pdf", None)
        };
        sqlx::query(
            "INSERT INTO media_assets (id, kind, content_type, bytes, width, height, sha256,
                                       original_name, rights, alt_en, alt_vi)
             VALUES ($1, $2::media_kind, $3, 10, $4, $4, $5, 'f', 'mine', 'Alt', 'Chú thích')",
        )
        .bind(id)
        .bind(kind)
        .bind(ct)
        .bind(w)
        .bind(vec![7u8; 32])
        .execute(&self.admin)
        .await
        .unwrap();
        id
    }
}

fn experience(version: i32, title_vi: Option<&str>) -> Value {
    json!({
        "version": version, "organizationEn": "Acme", "organizationVi": "Acme",
        "titleEn": "Engineer", "titleVi": title_vi, "kind": "full-time",
        "startMonth": "2023-01", "endMonth": null,
        "contributionsEn": ["Built things"], "contributionsVi": ["Xây dựng"]
    })
}

fn project(version: i32, slug: &str, featured: Option<i16>, shot: Option<Uuid>) -> Value {
    json!({
        "version": version, "slug": slug, "titleEn": format!("T {slug}"), "titleVi": "Dự án",
        "summaryEn": "S", "summaryVi": "Tóm tắt", "roleEn": "Lead", "roleVi": "Trưởng nhóm",
        "startMonth": "2024-02", "featured": featured,
        "links": [{"url": "https://example.com/repo", "labelEn": "Code", "labelVi": "Mã"}],
        "caseStudy": {
            "context": [{"en": "Why", "vi": "Vì sao"}],
            "screenshots": shot.map(|s| vec![s]).unwrap_or_default(),
            "results": [{"text": {"en": "Faster", "vi": "Nhanh hơn"},
                         "evidenceUrl": "https://example.com/proof"}]
        }
    })
}

#[sqlx::test(migrations = false)]
async fn crud_with_versions_order_and_delete(admin: PgPool) {
    let mut o = Owner::new(&admin).await;
    let a = o
        .ok(
            "POST",
            "/owner/experiences",
            Some(experience(0, Some("Kỹ sư"))),
        )
        .await;
    assert_eq!(a["state"], "draft");
    assert_eq!(a["visibility"], "private");
    assert_eq!(a["version"], 1);
    assert_eq!(a["startMonth"], "2023-01");
    assert_eq!(a["position"], 0);
    let id_a = a["id"].as_str().unwrap().to_owned();
    let b = o
        .ok("POST", "/owner/experiences", Some(experience(0, None)))
        .await;
    let id_b = b["id"].as_str().unwrap().to_owned();
    assert_eq!(b["position"], 1);

    // R4: a stale version is a conflict with the current one.
    let path = format!("/owner/experiences/{id_a}");
    let r = o.call("PUT", &path, Some(experience(7, Some("x")))).await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    assert_eq!(r.json()["currentVersion"], 1);
    let saved = o
        .ok("PUT", &path, Some(experience(1, Some("Kỹ sư trưởng"))))
        .await;
    assert_eq!(saved["version"], 2);
    assert_eq!(saved["titleVi"], "Kỹ sư trưởng");
    // Unknown fields, bad months and over-long values are refused.
    for bad in [
        json!({"version": 2, "kind": "full-time", "startMonth": "2023-01", "extra": 1}),
        json!({"version": 2, "kind": "full-time", "startMonth": "2023-13"}),
        json!({"version": 2, "kind": "full-time", "startMonth": "2023-01", "titleEn": "x".repeat(201)}),
        json!({"version": 2, "kind": "full-time", "startMonth": "2023-01", "endMonth": "2022-01"}),
    ] {
        let r = o.call("PUT", &path, Some(bad.clone())).await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{bad}: {}", r.text);
    }

    // Order: exactly the type's ids.
    let r = o
        .call(
            "PUT",
            "/owner/experiences/order",
            Some(json!({"ids": [id_b, id_a]})),
        )
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.text);
    let list = o.ok("GET", "/owner/experiences", None).await;
    assert_eq!(list[0]["id"], id_b.as_str());
    let r = o
        .call(
            "PUT",
            "/owner/experiences/order",
            Some(json!({"ids": [id_b]})),
        )
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);

    // Delete: only draft or archived.
    let r = o
        .call("DELETE", &format!("/owner/experiences/{id_b}"), None)
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    assert_eq!(o.events("content_deleted").await[0]["kind"], "experience");
    let r = o
        .call("GET", &format!("/owner/experiences/{id_b}"), None)
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
}

#[sqlx::test(migrations = false)]
async fn publish_validates_and_also_publishes_used_images(admin: PgPool) {
    let mut o = Owner::new(&admin).await;
    let shot = o.media("image").await;
    let p = o
        .ok(
            "POST",
            "/owner/projects",
            Some(project(0, "atlas", None, Some(shot))),
        )
        .await;
    let id = p["id"].as_str().unwrap().to_owned();
    assert_eq!(
        p["caseStudy"]["results"][0]["evidenceUrl"],
        "https://example.com/proof"
    );
    assert_eq!(p["links"][0]["url"], "https://example.com/repo");
    let usages: Vec<String> =
        sqlx::query_scalar("SELECT field FROM media_usages WHERE owner_id = $1::uuid")
            .bind(&id)
            .fetch_all(&admin)
            .await
            .unwrap();
    assert_eq!(usages, vec!["caseStudy.screenshots[0]"]);

    // Invalid: missing Vietnamese title → 422 with every problem.
    let mut bad = project(1, "atlas", None, Some(shot));
    bad["titleVi"] = Value::Null;
    bad["roleVi"] = Value::Null;
    o.ok("PUT", &format!("/owner/projects/{id}"), Some(bad))
        .await;
    let r = o
        .call(
            "POST",
            &format!("/owner/projects/{id}/publish"),
            Some(json!({"version": 2})),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.text);
    let body = r.json();
    let fields: Vec<&str> = body["problems"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["field"].as_str().unwrap())
        .collect();
    assert!(
        fields.contains(&"title") && fields.contains(&"role"),
        "{fields:?}"
    );

    o.ok(
        "PUT",
        &format!("/owner/projects/{id}"),
        Some(project(2, "atlas", None, Some(shot))),
    )
    .await;
    let r = o
        .call(
            "POST",
            &format!("/owner/projects/{id}/publish"),
            Some(json!({"version": 3, "visibility": "public"})),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    assert_eq!(r.json()["state"], "published");
    assert_eq!(r.json()["visibility"], "public");
    let (state, vis): (String, String) =
        sqlx::query_as("SELECT state::text, visibility::text FROM media_assets WHERE id = $1")
            .bind(shot)
            .fetch_one(&admin)
            .await
            .unwrap();
    assert_eq!((state.as_str(), vis.as_str()), ("published", "public"));
    let published = o.events("content_published").await;
    assert_eq!(published.len(), 2, "{published:?}");
    assert!(published.iter().all(|e| e["trigger"] == "owner"));
    assert_eq!(o.events("content_visibility_changed").await.len(), 1);

    // It is public now; a published item cannot be deleted; a stale transition conflicts.
    let r =
        o.b.request("GET", "/public/projects/atlas", None, None)
            .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    let r = o
        .call("DELETE", &format!("/owner/projects/{id}"), None)
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    assert_eq!(r.json()["type"], "about:blank#invalid-transition");
    assert_eq!(r.json()["state"], "published");
    let r = o
        .call(
            "POST",
            &format!("/owner/projects/{id}/unpublish"),
            Some(json!({"version": 3})),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT);

    // Slug change keeps a redirect (FR-009); a taken slug is a field problem.
    o.ok(
        "PUT",
        &format!("/owner/projects/{id}"),
        Some(project(4, "atlas-two", None, Some(shot))),
    )
    .await;
    let r =
        o.b.request("GET", "/public/projects/atlas", None, None)
            .await;
    assert_eq!(r.status, StatusCode::PERMANENT_REDIRECT, "{}", r.text);
    let other = o
        .ok(
            "POST",
            "/owner/projects",
            Some(project(0, "other", None, None)),
        )
        .await;
    let r = o
        .call(
            "PUT",
            &format!("/owner/projects/{}", other["id"].as_str().unwrap()),
            Some(project(1, "atlas-two", None, None)),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.text);
    assert_eq!(r.json()["type"], "about:blank#invalid-input");
    assert_eq!(r.json()["problems"][0]["code"], "slug-taken");
}

#[sqlx::test(migrations = false)]
async fn schedule_cancel_archive_restore_and_featured(admin: PgPool) {
    let mut o = Owner::new(&admin).await;
    let a = o
        .ok(
            "POST",
            "/owner/projects",
            Some(project(0, "a", Some(1), None)),
        )
        .await;
    let b = o
        .ok("POST", "/owner/projects", Some(project(0, "b", None, None)))
        .await;
    let (ia, ib) = (
        a["id"].as_str().unwrap().to_owned(),
        b["id"].as_str().unwrap().to_owned(),
    );
    assert_eq!(a["featured"], 1);
    // Taking number 1 swaps: A had 1, B had none → A loses it.
    let b2 = o
        .ok(
            "PUT",
            &format!("/owner/projects/{ib}"),
            Some(project(1, "b", Some(1), None)),
        )
        .await;
    assert_eq!(b2["featured"], 1);
    let a2 = o.ok("GET", &format!("/owner/projects/{ia}"), None).await;
    assert_eq!(a2["featured"], Value::Null);
    let v = a2["version"].as_i64().unwrap();

    let at = (time::OffsetDateTime::now_utc() + time::Duration::hours(1))
        .format(&time::format_description::well_known::Rfc3339)
        .unwrap();
    let past = "2001-01-01T00:00:00Z";
    let r = o
        .call(
            "POST",
            &format!("/owner/projects/{ia}/schedule"),
            Some(json!({"version": v, "at": past})),
        )
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    let s = o
        .ok(
            "POST",
            &format!("/owner/projects/{ia}/schedule"),
            Some(json!({"version": v, "at": at})),
        )
        .await;
    assert_eq!(s["state"], "scheduled");
    assert!(s["scheduledAt"].is_string());
    let ov = o.ok("GET", "/owner/portfolio", None).await;
    assert_eq!(ov["nextScheduled"]["type"], "projects");
    assert_eq!(ov["nextScheduled"]["title"], "T a");
    let c = o
        .ok(
            "POST",
            &format!("/owner/projects/{ia}/cancel-schedule"),
            Some(json!({"version": v + 1})),
        )
        .await;
    assert_eq!(c["state"], "draft");
    assert_eq!(c["scheduledAt"], Value::Null);

    // Archive clears featured; restore returns to draft; then it can be deleted.
    let x = o
        .ok(
            "POST",
            &format!("/owner/projects/{ib}/archive"),
            Some(json!({"version": 2})),
        )
        .await;
    assert_eq!(x["state"], "archived");
    let b3 = o.ok("GET", &format!("/owner/projects/{ib}"), None).await;
    assert_eq!(b3["featured"], Value::Null);
    let r = o
        .call(
            "POST",
            &format!("/owner/projects/{ib}/publish"),
            Some(json!({"version": 3})),
        )
        .await;
    assert_eq!(
        r.status,
        StatusCode::CONFLICT,
        "archived → publish is not a transition"
    );
    o.ok(
        "POST",
        &format!("/owner/projects/{ib}/restore"),
        Some(json!({"version": 3})),
    )
    .await;
    assert_eq!(o.events("content_archived").await.len(), 1);
    assert_eq!(o.events("content_restored").await.len(), 1);
    assert_eq!(o.events("content_scheduled").await.len(), 1);

    let ov = o.ok("GET", "/owner/portfolio", None).await;
    let projects = ov["counts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["type"] == "projects")
        .unwrap()
        .clone();
    assert_eq!(projects["draft"], 2);
    assert_eq!(ov["nextScheduled"], Value::Null);
}

#[sqlx::test(migrations = false)]
async fn singletons_skills_in_use_and_resumes(admin: PgPool) {
    let mut o = Owner::new(&admin).await;
    // Profile: version 0 before the first save; only publish/unpublish.
    let p = o.ok("GET", "/owner/profile", None).await;
    assert_eq!(p["version"], 0);
    let portrait = o.media("image").await;
    let body = json!({"version": 0, "nameEn": "Khanh", "nameVi": "Khánh", "roleEn": "Engineer",
        "roleVi": "Kỹ sư", "positioningEn": "Backend", "positioningVi": "Phía máy chủ",
        "bioShortEn": "Hi", "bioShortVi": "Chào", "portraitId": portrait});
    let p = o.ok("PUT", "/owner/profile", Some(body.clone())).await;
    assert_eq!(p["version"], 1);
    let r = o.call("PUT", "/owner/profile", Some(body)).await;
    assert_eq!(
        r.status,
        StatusCode::CONFLICT,
        "a second first save conflicts"
    );
    let s = o
        .ok(
            "POST",
            "/owner/profile/publish",
            Some(json!({"version": 1, "visibility": "public"})),
        )
        .await;
    assert_eq!(s["state"], "published");
    let r = o
        .call(
            "POST",
            "/owner/profile/schedule",
            Some(json!({"version": 2, "at": "2999-01-01T00:00:00Z"})),
        )
        .await;
    assert!(
        r.status.is_client_error(),
        "no schedule for singletons: {}",
        r.status
    );
    let r = o
        .call(
            "POST",
            "/owner/projects/publish",
            Some(json!({"version": 1})),
        )
        .await;
    assert!(r.status.is_client_error());
    let r = o.b.request("GET", "/public/portfolio", None, None).await;
    assert_eq!(r.json()["profile"]["name"], "Khanh", "{}", r.text);

    // Skills used by a project: removing them, or deleting the group, is in-use.
    let g = o
        .ok(
            "POST",
            "/owner/skill-groups",
            Some(
                json!({"version": 0, "areaEn": "Backend", "areaVi": "Máy chủ",
            "skills": [{"name": "Rust"}, {"name": "SQL"}]}),
            ),
        )
        .await;
    let gid = g["id"].as_str().unwrap().to_owned();
    let rust = g["skills"][0]["id"].as_str().unwrap().to_owned();
    let mut pj = project(0, "uses-rust", None, None);
    pj["skillIds"] = json!([rust]);
    o.ok("POST", "/owner/projects", Some(pj)).await;
    let r = o
        .call(
            "PUT",
            &format!("/owner/skill-groups/{gid}"),
            Some(json!({"version": 1, "areaEn": "Backend",
            "skills": [{"id": g["skills"][1]["id"], "name": "SQL"}]})),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.text);
    assert_eq!(r.json()["usedBy"][0]["title"], "T uses-rust");
    let r = o
        .call("DELETE", &format!("/owner/skill-groups/{gid}"), None)
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.text);
    assert_eq!(r.json()["type"], "about:blank#in-use");

    // Résumés: a PDF asset only; the name is made safe.
    let image = o.media("image").await;
    let pdf = o.media("document").await;
    let r = o
        .call("PUT", "/owner/resumes/en", Some(json!({"version": 0, "mediaId": image, "filename": "cv.pdf", "updatedOn": "2026-12-01"})))
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    let cv = o
        .ok("PUT", "/owner/resumes/en", Some(json!({"version": 0, "mediaId": pdf, "filename": "../My CV", "updatedOn": "2026-12-01"})))
        .await;
    assert_eq!(cv["filename"], "My CV.pdf");
    assert_eq!(cv["locale"], "en");
    let r = o
        .call("PUT", "/owner/resumes/fr", Some(json!({"version": 0, "mediaId": pdf, "filename": "a.pdf", "updatedOn": "2026-12-01"})))
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    let list = o.ok("GET", "/owner/resumes", None).await;
    assert_eq!(list.as_array().unwrap().len(), 1);

    // Unauthenticated and cross-site requests are refused (FR-027).
    let r =
        o.b.request(
            "POST",
            "/owner/projects",
            Some(project(0, "z", None, None)),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    o.b.jar.clear();
    let r = o.b.request("GET", "/owner/portfolio", None, None).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    assert_eq!(r.headers["cache-control"], "no-store");
}

#[sqlx::test(migrations = false)]
async fn draft_project_preview_has_the_public_shape(admin: PgPool) {
    let mut o = Owner::new(&admin).await;
    let shot = o.media("image").await; // a draft asset: not in public_media
    let p = o
        .ok(
            "POST",
            "/owner/projects",
            Some(project(0, "atlas", None, Some(shot))),
        )
        .await;
    let id = p["id"].as_str().unwrap().to_owned();

    // The draft is not public…
    let r =
        o.b.request("GET", "/public/projects/atlas", None, None)
            .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    // …but previews, in the public shape, with owner raw media URLs.
    let r = o
        .call(
            "GET",
            &format!("/owner/projects/{id}/preview?locale=vi"),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    assert_eq!(r.headers["cache-control"], "no-store");
    assert_eq!(r.headers["x-robots-tag"], "noindex");
    let v = r.json();
    assert_eq!(v["slug"], "atlas");
    assert_eq!(v["title"], "Dự án");
    assert_eq!(v["links"][0]["url"], "https://example.com/repo");
    assert_eq!(v["caseStudy"]["context"], json!(["Vì sao"]));
    assert_eq!(v["caseStudy"]["results"][0]["text"], "Nhanh hơn");
    assert_eq!(
        v["caseStudy"]["results"][0]["evidenceUrl"],
        "https://example.com/proof"
    );
    assert_eq!(
        v["caseStudy"]["screenshots"][0]["url"],
        format!("/api/v1/owner/media/{shot}/raw/original")
    );
    assert_eq!(v["caseStudy"]["screenshots"][0]["alt"], "Chú thích");

    let r = o
        .call(
            "GET",
            &format!("/owner/projects/{id}/preview?locale=fr"),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    let r = o
        .call(
            "GET",
            &format!("/owner/projects/{}/preview", Uuid::new_v4()),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    o.b.jar.clear();
    let r =
        o.b.request("GET", &format!("/owner/projects/{id}/preview"), None, None)
            .await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
}

/// 003 D6: an optional text given in one language must be given in the other before publishing,
/// so the public site never shows a half translation (no silent English fallback).
#[sqlx::test(migrations = false)]
async fn a_half_translated_optional_field_blocks_publish(admin: PgPool) {
    let mut o = Owner::new(&admin).await;
    let s = o
        .ok(
            "POST",
            "/owner/social-profiles",
            Some(
                json!({"version": 0, "platform": "github", "url": "https://github.com/nnk",
                        "labelEn": "GitHub", "verified": true}),
            ),
        )
        .await;
    let id = s["id"].as_str().unwrap().to_owned();
    let r = o
        .call(
            "POST",
            &format!("/owner/social-profiles/{id}/publish"),
            Some(json!({"version": 1})),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.text);
    assert_eq!(
        r.json()["problems"],
        json!([{"field": "label", "locale": "vi", "code": "missing-locale",
                "message": "This field is required in this language."}])
    );
    // Omitting Vietnamese for the item makes English alone complete.
    o.ok(
        "PUT",
        &format!("/owner/social-profiles/{id}"),
        Some(
            json!({"version": 1, "platform": "github", "url": "https://github.com/nnk",
                    "labelEn": "GitHub", "verified": true, "omittedLocales": ["vi"]}),
        ),
    )
    .await;
    o.ok(
        "POST",
        &format!("/owner/social-profiles/{id}/publish"),
        Some(json!({"version": 2})),
    )
    .await;
}

/// T027b: the home preview shows the draft profile and draft items, in the public shape, with
/// owner raw media URLs; the public route shows none of them.
#[sqlx::test(migrations = false)]
async fn home_preview_shows_drafts_the_public_route_does_not(admin: PgPool) {
    let mut o = Owner::new(&admin).await;
    let portrait = o.media("image").await; // draft asset
    o.ok(
        "PUT",
        "/owner/profile",
        Some(
            json!({"version": 0, "nameEn": "Khanh", "nameVi": "Khánh", "roleEn": "Engineer",
                    "roleVi": "Kỹ sư", "portraitId": portrait}),
        ),
    )
    .await;
    o.ok(
        "POST",
        "/owner/projects",
        Some(project(0, "atlas", Some(1), None)),
    )
    .await;
    o.ok(
        "POST",
        "/owner/experiences",
        Some(experience(0, Some("Kỹ sư"))),
    )
    .await;

    let public =
        o.b.request("GET", "/public/portfolio?locale=vi", None, None)
            .await;
    let pv = public.json();
    assert!(pv["profile"].is_null(), "{pv}");
    assert_eq!(pv["projects"], json!([]));
    assert_eq!(pv["experience"], json!([]));

    let r = o
        .call("GET", "/owner/profile/preview?locale=vi", None)
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    assert_eq!(r.headers["cache-control"], "no-store");
    assert_eq!(r.headers["x-robots-tag"], "noindex");
    let v = r.json();
    assert_eq!(v["locale"], "vi");
    assert_eq!(v["profile"]["name"], "Khánh");
    assert_eq!(
        v["profile"]["portrait"]["url"],
        format!("/api/v1/owner/media/{portrait}/raw/original")
    );
    assert_eq!(v["projects"][0]["slug"], "atlas");
    assert_eq!(v["projects"][0]["hasCaseStudy"], true);
    assert_eq!(v["featured"][0]["slug"], "atlas");
    assert_eq!(v["experience"][0]["title"], "Kỹ sư");
    // The same top-level shape as the public route.
    let keys = |x: &Value| x.as_object().unwrap().keys().cloned().collect::<Vec<_>>();
    assert_eq!(keys(&v), keys(&pv));

    let r = o
        .call("GET", "/owner/profile/preview?locale=fr", None)
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    o.b.jar.clear();
    let r =
        o.b.request("GET", "/owner/profile/preview", None, None)
            .await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
}

/// 005 amendment (2026-12-24, 003 rule 5): a result needs a private evidence note or an https
/// link. The note is owner-only: it is absent from the public view, the public API and both
/// previews.
#[sqlx::test(migrations = false)]
async fn the_evidence_note_publishes_and_never_leaves_the_workspace(admin: PgPool) {
    const NOTE: &str = "Private: measured in the staging load test";
    let mut o = Owner::new(&admin).await;
    let mut p = project(0, "atlas", Some(1), None);
    p["caseStudy"]["results"] = json!([
        {"text": {"en": "Faster", "vi": "Nhanh hơn"}, "evidenceNote": NOTE},
        {"text": {"en": "Cheaper", "vi": "Rẻ hơn"}, "evidenceUrl": "https://example.com/proof"},
        {"text": {"en": "Both", "vi": "Cả hai"}, "evidenceNote": NOTE,
         "evidenceUrl": "https://example.com/both"}
    ]);
    let created = o.ok("POST", "/owner/projects", Some(p.clone())).await;
    let id = created["id"].as_str().unwrap().to_owned();
    assert_eq!(created["caseStudy"]["results"][0]["evidenceNote"], NOTE);
    let (stored,): (String,) = sqlx::query_as("SELECT case_study::text FROM projects")
        .fetch_one(&admin)
        .await
        .unwrap();
    assert!(stored.contains("\"evidence_note\""), "{stored}");

    // An http link is refused on save even with a note (security review N1).
    let mut http = p.clone();
    http["version"] = json!(1);
    http["caseStudy"]["results"] = json!([
        {"text": {"en": "Cheaper", "vi": "Rẻ hơn"}, "evidenceNote": NOTE,
         "evidenceUrl": "http://example.com/proof"}
    ]);
    let r = o
        .call("PUT", &format!("/owner/projects/{id}"), Some(http))
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.text);
    assert_eq!(r.json()["problems"][0]["code"], "url-not-https");
    // Neither a note nor a link: saves as a draft, but is not publishable.
    let mut bad = p.clone();
    bad["version"] = json!(1);
    bad["caseStudy"]["results"] = json!([
        {"text": {"en": "Faster", "vi": "Nhanh hơn"}},
        {"text": {"en": "Cheaper", "vi": "Rẻ hơn"}, "evidenceNote": NOTE}
    ]);
    o.ok("PUT", &format!("/owner/projects/{id}"), Some(bad))
        .await;
    let r = o
        .call(
            "POST",
            &format!("/owner/projects/{id}/publish"),
            Some(json!({"version": 2})),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.text);
    let problems: Vec<(String, String)> = r.json()["problems"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| {
            (
                x["field"].as_str().unwrap().into(),
                x["code"].as_str().unwrap().into(),
            )
        })
        .collect();
    assert_eq!(
        problems,
        [(
            "caseStudy.results[0].evidenceUrl".into(),
            "evidence-required".into()
        )]
    );

    p["version"] = json!(2);
    o.ok("PUT", &format!("/owner/projects/{id}"), Some(p)).await;
    let r = o
        .call(
            "POST",
            &format!("/owner/projects/{id}/publish"),
            Some(json!({"version": 3, "visibility": "public"})),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);

    let leaks = |what: &str, body: &str| {
        assert!(
            !body.contains(NOTE)
                && !body.contains("evidence_note")
                && !body.contains("evidenceNote"),
            "{what} carries the private note: {body}"
        );
    };
    let (view,): (String,) = sqlx::query_as("SELECT case_study::text FROM public_projects")
        .fetch_one(&admin)
        .await
        .unwrap();
    leaks("public_projects", &view);
    assert!(view.contains("https://example.com/proof"), "{view}");
    for path in [
        "/public/projects/atlas?locale=en".to_owned(),
        "/public/portfolio?locale=en".to_owned(),
        format!("/owner/projects/{id}/preview?locale=en"),
        "/owner/profile/preview?locale=en".to_owned(),
    ] {
        let r = o.call("GET", &path, None).await;
        assert_eq!(r.status, StatusCode::OK, "{path}: {}", r.text);
        leaks(&path, &r.text);
    }
    let detail = o
        .call("GET", "/public/projects/atlas?locale=en", None)
        .await
        .json();
    assert_eq!(
        detail["caseStudy"]["results"],
        json!([
            {"text": "Faster", "evidenceUrl": null},
            {"text": "Cheaper", "evidenceUrl": "https://example.com/proof"},
            {"text": "Both", "evidenceUrl": "https://example.com/both"}
        ])
    );
    // The owner still reads it.
    let own = o.ok("GET", &format!("/owner/projects/{id}"), None).await;
    assert_eq!(own["caseStudy"]["results"][0]["evidenceNote"], NOTE);
}

/// Skill positions are per group: per-item skill lists follow group position, then skill position
/// (qa-004), on every public route and in both previews.
#[sqlx::test(migrations = false)]
async fn item_skills_follow_group_then_skill_position(admin: PgPool) {
    let mut o = Owner::new(&admin).await;
    let project = o
        .ok(
            "POST",
            "/owner/projects",
            Some(project(0, "atlas", Some(1), None)),
        )
        .await;
    let exp = o
        .ok(
            "POST",
            "/owner/experiences",
            Some(experience(0, Some("Kỹ sư"))),
        )
        .await;
    let (pid, eid) = (project["id"].as_str().unwrap(), exp["id"].as_str().unwrap());
    // The later group is inserted first, and both groups have a skill at position 0.
    let mut skills = Vec::new();
    for (gpos, area, names) in [(1, "Later", ["A", "B"]), (0, "First", ["Z", "Y"])] {
        let g = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO skill_groups (id, area_en, area_vi, position, state, visibility, published_at)
             VALUES ($1, $2, $2, $3, 'published', 'public', now())",
        )
        .bind(g)
        .bind(area)
        .bind(gpos)
        .execute(&admin)
        .await
        .unwrap();
        for (spos, name) in names.iter().enumerate() {
            let s = Uuid::new_v4();
            sqlx::query(
                "INSERT INTO skills (id, group_id, name, position) VALUES ($1, $2, $3, $4)",
            )
            .bind(s)
            .bind(g)
            .bind(name)
            .bind(spos as i32)
            .execute(&admin)
            .await
            .unwrap();
            skills.push(s);
        }
    }
    for s in &skills {
        for (table, col, id) in [
            ("project_skills", "project_id", pid),
            ("experience_skills", "experience_id", eid),
        ] {
            sqlx::query(sqlx::AssertSqlSafe(format!(
                "INSERT INTO {table} ({col}, skill_id) VALUES ($1::uuid, $2)"
            )))
            .bind(id)
            .bind(s)
            .execute(&admin)
            .await
            .unwrap();
        }
    }
    for table in ["projects", "experiences"] {
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "UPDATE {table} SET state = 'published', visibility = 'public', published_at = now()"
        )))
        .execute(&admin)
        .await
        .unwrap();
    }

    let names = |v: &Value| -> Vec<String> {
        v.as_array()
            .unwrap()
            .iter()
            .map(|s| s["name"].as_str().unwrap().to_owned())
            .collect()
    };
    let want = ["Z", "Y", "A", "B"];
    for path in [
        "/public/portfolio?locale=en",
        "/owner/profile/preview?locale=en",
    ] {
        let v = o.ok("GET", path, None).await;
        assert_eq!(names(&v["projects"][0]["skills"]), want, "{path} project");
        assert_eq!(
            names(&v["experience"][0]["skills"]),
            want,
            "{path} experience"
        );
    }
    for path in [
        "/public/projects/atlas?locale=en".to_owned(),
        format!("/owner/projects/{pid}/preview?locale=en"),
    ] {
        let v = o.ok("GET", &path, None).await;
        assert_eq!(names(&v["skills"]), want, "{path}");
    }
}

fn problems_of(r: &Value) -> Vec<(String, Option<String>, String)> {
    r["problems"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| {
            (
                p["field"].as_str().unwrap().to_owned(),
                p["locale"].as_str().map(str::to_owned),
                p["code"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

fn problem(field: &str, locale: Option<&str>, code: &str) -> (String, Option<String>, String) {
    (field.into(), locale.map(Into::into), code.into())
}

/// Security review N1 (FR-006): a save of a published or scheduled item must still pass the
/// publish checks, or it is refused like a publish (`422 publish-invalid`) and nothing changes.
/// Drafts save freely; an evidence link must be https whatever the state.
#[sqlx::test(migrations = false)]
async fn live_items_keep_passing_the_publish_checks_on_save(admin: PgPool) {
    let mut o = Owner::new(&admin).await;
    let shot = o.media("image").await;
    let mut ids = Vec::new();
    for slug in ["live", "planned", "draft"] {
        let p = o
            .ok(
                "POST",
                "/owner/projects",
                Some(project(0, slug, None, Some(shot))),
            )
            .await;
        ids.push(p["id"].as_str().unwrap().to_owned());
    }
    let (live, planned, draft) = (&ids[0], &ids[1], &ids[2]);
    o.ok(
        "POST",
        &format!("/owner/projects/{live}/publish"),
        Some(json!({"version": 1, "visibility": "public"})),
    )
    .await;
    let at = (time::OffsetDateTime::now_utc() + time::Duration::hours(2))
        .format(&time::format_description::well_known::Rfc3339)
        .unwrap();
    o.ok(
        "POST",
        &format!("/owner/projects/{planned}/schedule"),
        Some(json!({"version": 1, "at": at})),
    )
    .await;

    // No Vietnamese title, and a result with no evidence at all.
    let broken = |version: i64, slug: &str| {
        let mut b = project(0, slug, None, Some(shot));
        b["version"] = json!(version);
        b["titleVi"] = Value::Null;
        b["caseStudy"]["results"] = json!([{"text": {"en": "Faster", "vi": "Nhanh hơn"}}]);
        b
    };
    for (id, slug) in [(live, "live"), (planned, "planned")] {
        let before = o.ok("GET", &format!("/owner/projects/{id}"), None).await;
        let version = before["version"].as_i64().unwrap();
        let r = o
            .call(
                "PUT",
                &format!("/owner/projects/{id}"),
                Some(broken(version, slug)),
            )
            .await;
        assert_eq!(
            r.status,
            StatusCode::UNPROCESSABLE_ENTITY,
            "{slug}: {}",
            r.text
        );
        let body = r.json();
        assert_eq!(body["type"], "about:blank#publish-invalid", "{slug}");
        assert_eq!(
            problems_of(&body),
            [
                problem("title", Some("vi"), "missing-locale"),
                problem(
                    "caseStudy.results[0].evidenceUrl",
                    None,
                    "evidence-required"
                ),
            ],
            "{slug}"
        );
        let after = o.ok("GET", &format!("/owner/projects/{id}"), None).await;
        assert_eq!(after, before, "{slug}: rolled back");
    }
    // A draft saves the same body.
    let r = o
        .call(
            "PUT",
            &format!("/owner/projects/{draft}"),
            Some(broken(1, "draft")),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    // An evidence link is https on every save, drafts included.
    let mut http = project(2, "draft", None, Some(shot));
    http["caseStudy"]["results"][0]["evidenceUrl"] = json!("http://example.com/proof");
    let r = o
        .call("PUT", &format!("/owner/projects/{draft}"), Some(http))
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.text);
    assert_eq!(r.json()["type"], "about:blank#invalid-input");
    assert_eq!(
        problems_of(&r.json()),
        [problem(
            "caseStudy.results[0].evidenceUrl",
            None,
            "url-not-https"
        )]
    );

    // A published image: clearing its Vietnamese alt text breaks the image itself and both live
    // projects that show it (published and scheduled); the draft that shows it is not reported.
    let m = o.ok("GET", &format!("/owner/media/{shot}"), None).await;
    assert_eq!(m["state"], "published", "published with the live project");
    let edit = json!({"version": m["version"], "altEn": "Alt", "altVi": null, "decorative": false,
                      "rights": "mine", "omittedLocales": []});
    let r = o
        .call("PUT", &format!("/owner/media/{shot}"), Some(edit))
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.text);
    assert_eq!(r.json()["type"], "about:blank#publish-invalid");
    let mut got = problems_of(&r.json());
    got.sort();
    let mut want = vec![
        problem("alt", Some("vi"), "alt-required"),
        problem(
            &format!("project[{live}].caseStudy.screenshots[0]"),
            Some("vi"),
            "alt-required",
        ),
        problem(
            &format!("project[{planned}].caseStudy.screenshots[0]"),
            Some("vi"),
            "alt-required",
        ),
    ];
    want.sort();
    assert_eq!(got, want);
    let still = o.ok("GET", &format!("/owner/media/{shot}"), None).await;
    assert_eq!(still["altVi"], "Chú thích");
}

/// N1 for the singletons: a published profile keeps passing the publish checks on save.
#[sqlx::test(migrations = false)]
async fn a_live_profile_keeps_passing_the_publish_checks_on_save(admin: PgPool) {
    let mut o = Owner::new(&admin).await;
    let body = |version: i64, name_vi: Option<&str>| {
        json!({
            "version": version, "nameEn": "Khanh", "nameVi": name_vi, "roleEn": "Engineer",
            "roleVi": "Kỹ sư", "positioningEn": "Backend", "positioningVi": "Máy chủ",
            "bioShortEn": "Hi", "bioShortVi": "Chào", "bioLongEn": ["Long"], "bioLongVi": ["Dài"],
            "nameConfirmed": true, "omittedLocales": []
        })
    };
    // As a draft, a missing Vietnamese name saves.
    o.ok("PUT", "/owner/profile", Some(body(0, None))).await;
    o.ok("PUT", "/owner/profile", Some(body(1, Some("Khánh"))))
        .await;
    o.ok(
        "POST",
        "/owner/profile/publish",
        Some(json!({"version": 2, "visibility": "public"})),
    )
    .await;
    let r = o.call("PUT", "/owner/profile", Some(body(3, None))).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.text);
    assert_eq!(r.json()["type"], "about:blank#publish-invalid");
    assert_eq!(
        problems_of(&r.json()),
        [problem("name", Some("vi"), "missing-locale")]
    );
    let p = o.ok("GET", "/owner/profile", None).await;
    assert_eq!(
        (p["nameVi"].as_str(), p["version"].as_i64()),
        (Some("Khánh"), Some(3))
    );
}
