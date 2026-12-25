//! Feature 005 T035: public portfolio routes — locale omission, old-slug 308 through
//! `public_slug_redirects` (security review F4), cache header, sitemap shape.
mod common;

use axum::http::StatusCode;
use common::*;
use serde_json::Value;
use sqlx::PgPool;
use uuid::Uuid;

async fn project(admin: &PgPool, slug: &str, state: &str, vis: &str, omitted: &[&str]) -> Uuid {
    let id = Uuid::new_v4();
    sqlx::query(
        r#"INSERT INTO projects (id, slug, title_en, title_vi, summary_en, summary_vi, role_en,
             role_vi, start_month, position, state, visibility, published_at, omitted_locales,
             case_study)
           VALUES ($1, $2, 'Title ' || $2, 'Tiêu đề ' || $2, 's', 's', 'r', 'r', '2025-01-01', 1,
                   $3::publish_state, $4::publish_visibility,
                   CASE WHEN $3 IN ('published', 'archived') THEN now() END, $5,
                   '{"context": [{"en": "Why", "vi": "Vì sao"}]}')"#,
    )
    .bind(id)
    .bind(slug)
    .bind(state)
    .bind(vis)
    .bind(omitted.iter().map(|s| s.to_string()).collect::<Vec<_>>())
    .execute(admin)
    .await
    .unwrap();
    id
}

async fn old_slug(admin: &PgPool, old: &str, item: Uuid) {
    sqlx::query("INSERT INTO slug_history (kind, old_slug, item_id) VALUES ('project', $1, $2)")
        .bind(old)
        .bind(item)
        .execute(admin)
        .await
        .unwrap();
}

async fn get_public(pool: &PgPool, uri: &str) -> (StatusCode, axum::http::HeaderMap, String) {
    let app = with_peer(api::build_app(state(pool.clone())), "192.0.2.70:4000");
    let res = send(app, get(&format!("/api/v1{uri}"))).await;
    let (s, h) = (res.status(), res.headers().clone());
    (s, h, body_text(res).await)
}

fn without_request_id(text: &str) -> Value {
    let mut v: Value = serde_json::from_str(text).unwrap();
    v.as_object_mut().unwrap().remove("request_id");
    v
}

#[sqlx::test(migrations = false)]
async fn old_slugs_redirect_only_to_public_projects(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    let live = project(&admin, "new-name", "published", "public", &[]).await;
    old_slug(&admin, "old-name", live).await;
    let hidden = project(&admin, "secret-now", "published", "private", &[]).await;
    old_slug(&admin, "secret-before", hidden).await;
    let draft = project(&admin, "draft-now", "draft", "public", &[]).await;
    old_slug(&admin, "draft-before", draft).await;

    let (s, h, _) = get_public(&pool, "/public/projects/old-name?locale=vi").await;
    assert_eq!(s, StatusCode::PERMANENT_REDIRECT);
    assert_eq!(h["location"], "/api/v1/public/projects/new-name?locale=vi");
    assert_eq!(h["cache-control"], "public, max-age=30");
    let (_, h, _) = get_public(&pool, "/public/projects/old-name").await;
    assert_eq!(h["location"], "/api/v1/public/projects/new-name");

    let (missing_s, missing_h, missing_b) =
        get_public(&pool, "/public/projects/never-existed").await;
    assert_eq!(missing_s, StatusCode::NOT_FOUND);
    assert_eq!(missing_h["cache-control"], "public, max-age=30");
    for uri in [
        "/public/projects/secret-before",
        "/public/projects/draft-before",
        "/public/projects/secret-now",
        "/public/projects/draft-now",
    ] {
        let (s, h, b) = get_public(&pool, uri).await;
        assert_eq!(s, StatusCode::NOT_FOUND, "{uri}");
        assert!(h.get("location").is_none(), "{uri} leaks a redirect");
        assert_eq!(
            without_request_id(&b),
            without_request_id(&missing_b),
            "{uri}"
        );
        assert!(
            !b.contains("secret-now") && !b.contains("draft-now"),
            "{uri}: {b}"
        );
    }
}

#[sqlx::test(migrations = false)]
async fn a_locale_omitted_item_is_left_out_of_that_locale_only(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    project(&admin, "both-locales", "published", "public", &[]).await;
    project(&admin, "english-only", "published", "public", &["vi"]).await;

    let (s, h, en) = get_public(&pool, "/public/portfolio?locale=en").await;
    assert_eq!(s, StatusCode::OK, "{en}");
    assert_eq!(h["cache-control"], "public, max-age=30");
    let en: Value = serde_json::from_str(&en).unwrap();
    let slugs = |v: &Value| -> Vec<String> {
        v["projects"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["slug"].as_str().unwrap().to_owned())
            .collect()
    };
    assert_eq!(slugs(&en), vec!["both-locales", "english-only"]);
    assert_eq!(en["locale"], "en");
    assert_eq!(en["projects"][0]["title"], "Title both-locales");

    let (_, _, vi) = get_public(&pool, "/public/portfolio?locale=vi").await;
    let vi: Value = serde_json::from_str(&vi).unwrap();
    assert_eq!(slugs(&vi), vec!["both-locales"]);
    assert_eq!(vi["projects"][0]["title"], "Tiêu đề both-locales");

    let (s, _, _) = get_public(&pool, "/public/projects/english-only?locale=vi").await;
    assert_eq!(s, StatusCode::NOT_FOUND);
    let (s, _, _) = get_public(&pool, "/public/projects/english-only?locale=en").await;
    assert_eq!(s, StatusCode::OK);

    let (s, _, sitemap) = get_public(&pool, "/public/sitemap").await;
    assert_eq!(s, StatusCode::OK);
    let sitemap: Value = serde_json::from_str(&sitemap).unwrap();
    let entry = sitemap
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["path"] == "/projects/english-only")
        .unwrap();
    assert_eq!(entry["locales"], serde_json::json!(["en"]));
    assert!(sitemap.as_array().unwrap().iter().any(|e| e["path"] == "/"));

    let (s, _, b) = get_public(&pool, "/public/portfolio?locale=fr").await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "{b}");
}

#[sqlx::test(migrations = false)]
async fn an_empty_site_is_an_empty_portfolio(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    let (s, _, b) = get_public(&pool, "/public/portfolio").await;
    assert_eq!(s, StatusCode::OK, "{b}");
    let v: Value = serde_json::from_str(&b).unwrap();
    assert!(v["profile"].is_null() && v["contact"].is_null());
    assert_eq!(v["projects"], serde_json::json!([]));
    let (_, _, b) = get_public(&pool, "/public/sitemap").await;
    assert_eq!(b, "[]");
}

#[sqlx::test(migrations = false)]
async fn summaries_carry_links_skills_and_case_study_presence(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    let with = project(&admin, "with-case-study", "published", "public", &[]).await;
    let without = project(&admin, "no-case-study", "published", "public", &[]).await;
    sqlx::query("UPDATE projects SET case_study = NULL WHERE id = $1")
        .bind(without)
        .execute(&admin)
        .await
        .unwrap();
    // Two groups with a skill named the same: ids keep them apart.
    for (g, area) in [(Uuid::new_v4(), "Backend"), (Uuid::new_v4(), "Tools")] {
        sqlx::query(
            "INSERT INTO skill_groups (id, area_en, area_vi, state, visibility, published_at)
             VALUES ($1, $2, $2, 'published', 'public', now())",
        )
        .bind(g)
        .bind(area)
        .execute(&admin)
        .await
        .unwrap();
        let skill = Uuid::new_v4();
        sqlx::query("INSERT INTO skills (id, group_id, name) VALUES ($1, $2, 'Docker')")
            .bind(skill)
            .bind(g)
            .execute(&admin)
            .await
            .unwrap();
        sqlx::query("INSERT INTO project_skills (project_id, skill_id) VALUES ($1, $2)")
            .bind(with)
            .bind(skill)
            .execute(&admin)
            .await
            .unwrap();
    }
    for (url, verified) in [
        ("https://example.com/ok", true),
        ("https://example.com/no", false),
    ] {
        sqlx::query(
            "INSERT INTO project_links (id, project_id, url, label_en, label_vi, verified)
             VALUES (gen_random_uuid(), $1, $2, 'Code', 'Mã', $3)",
        )
        .bind(with)
        .bind(url)
        .bind(verified)
        .execute(&admin)
        .await
        .unwrap();
    }

    let (_, _, b) = get_public(&pool, "/public/portfolio?locale=vi").await;
    let v: Value = serde_json::from_str(&b).unwrap();
    let by = |slug: &str| {
        v["projects"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["slug"] == slug)
            .cloned()
            .unwrap()
    };
    let w = by("with-case-study");
    assert_eq!(w["hasCaseStudy"], true);
    assert_eq!(
        w["links"],
        serde_json::json!([{"url": "https://example.com/ok", "label": "Mã"}])
    );
    let skills = w["skills"].as_array().unwrap();
    assert_eq!(skills.len(), 2);
    assert!(
        skills
            .iter()
            .all(|s| s["name"] == "Docker" && s["id"].is_string())
    );
    assert_ne!(skills[0]["id"], skills[1]["id"]);
    // Listed, but no page and no sitemap entry (003).
    assert_eq!(by("no-case-study")["hasCaseStudy"], false);
    let (s, _, _) = get_public(&pool, "/public/projects/no-case-study").await;
    assert_eq!(s, StatusCode::NOT_FOUND);
    let (s, _, b) = get_public(&pool, "/public/projects/with-case-study").await;
    assert_eq!(s, StatusCode::OK, "{b}");
    let d: Value = serde_json::from_str(&b).unwrap();
    assert_eq!(d["links"].as_array().unwrap().len(), 1);
    let (_, _, sm) = get_public(&pool, "/public/sitemap").await;
    assert!(sm.contains("/projects/with-case-study"), "{sm}");
    assert!(!sm.contains("/projects/no-case-study"), "{sm}");
}

#[sqlx::test(migrations = false)]
async fn resumes_carry_size_and_an_inline_view_url(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    let media = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO media_assets (id, kind, content_type, bytes, sha256, original_name, rights,
                                   state, visibility, published_at)
         VALUES ($1, 'document', 'application/pdf', 1234, $2, 'cv.pdf', 'mine', 'published',
                 'public', now())",
    )
    .bind(media)
    .bind(vec![0xabu8; 32])
    .execute(&admin)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO resumes (id, locale, media_id, updated_on, filename, state, visibility,
                              published_at)
         VALUES (gen_random_uuid(), 'en', $1, '2026-12-01', 'CV.pdf', 'published', 'public', now())",
    )
    .bind(media)
    .execute(&admin)
    .await
    .unwrap();
    let (_, _, b) = get_public(&pool, "/public/portfolio").await;
    let v: Value = serde_json::from_str(&b).unwrap();
    let r = &v["resumes"][0];
    assert_eq!(r["bytes"], 1234);
    assert_eq!(r["url"], format!("/files/{media}/abababab/CV.pdf"));
    assert_eq!(r["viewUrl"], format!("/files/{media}/abababab/view/CV.pdf"));
}

/// Résumé URLs carry the stored file name percent-encoded: `#`, `%`, spaces and Vietnamese
/// letters would otherwise cut the URL (a fragment) or make it invalid.
#[sqlx::test(migrations = false)]
async fn resume_urls_encode_the_file_name(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    for (locale, name, encoded) in [
        ("en", "CV #2 100%.pdf", "CV%20%232%20100%25.pdf"),
        (
            "vi",
            "Hồ sơ Nam Khánh.pdf",
            "H%E1%BB%93%20s%C6%A1%20Nam%20Kh%C3%A1nh.pdf",
        ),
    ] {
        let media = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO media_assets (id, kind, content_type, bytes, sha256, original_name,
                                       rights, state, visibility, published_at)
             VALUES ($1, 'document', 'application/pdf', 10, $2, 'cv.pdf', 'mine', 'published',
                     'public', now())",
        )
        .bind(media)
        .bind(vec![0xcdu8; 32])
        .execute(&admin)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO resumes (id, locale, media_id, updated_on, filename, state, visibility,
                                  published_at)
             VALUES (gen_random_uuid(), $1, $2, '2026-12-01', $3, 'published', 'public', now())",
        )
        .bind(locale)
        .bind(media)
        .bind(name)
        .execute(&admin)
        .await
        .unwrap();
        let (_, _, b) = get_public(&pool, &format!("/public/portfolio?locale={locale}")).await;
        let v: Value = serde_json::from_str(&b).unwrap();
        let r = v["resumes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["url"].as_str().unwrap().contains(&media.to_string()))
            .unwrap_or_else(|| panic!("{locale}: {b}"));
        assert_eq!(
            r["url"],
            format!("/files/{media}/cdcdcdcd/{encoded}"),
            "{locale}"
        );
        assert_eq!(
            r["viewUrl"],
            format!("/files/{media}/cdcdcdcd/view/{encoded}"),
            "{locale}"
        );
    }
}

async fn public_profile(admin: &PgPool, import_key: Option<&str>) {
    sqlx::query(
        "INSERT INTO profile (id, name_en, name_vi, state, visibility, published_at, import_key)
         VALUES (1, 'Alex', 'Alex', 'published', 'public', now(), $1)",
    )
    .bind(import_key)
    .execute(admin)
    .await
    .unwrap();
}

#[sqlx::test(migrations = false)]
async fn sample_follows_the_origin_of_the_public_profile(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    // Real content: no marker.
    public_profile(&admin, None).await;
    let (_, _, b) = get_public(&pool, "/public/portfolio?locale=en").await;
    let v: Value = serde_json::from_str(&b).unwrap();
    assert_eq!(v["sample"], false, "{b}");
    // The same profile written by a --fixtures import: marked, in both locales.
    sqlx::query("UPDATE profile SET import_key = 'fixture:profile' WHERE id = 1")
        .execute(&admin)
        .await
        .unwrap();
    for locale in ["en", "vi"] {
        let (_, _, b) = get_public(&pool, &format!("/public/portfolio?locale={locale}")).await;
        let v: Value = serde_json::from_str(&b).unwrap();
        assert_eq!(v["sample"], true, "{locale}: {b}");
        // The view exposes the boolean only, never the key.
        assert!(!b.contains("fixture:profile"), "{b}");
    }
}

#[sqlx::test(migrations = false)]
async fn public_profile_view_keeps_its_grants_and_hides_import_key(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    public_profile(&admin, Some("fixture:profile")).await;
    // The runtime role reads the replaced view...
    let sample: bool = sqlx::query_scalar("SELECT is_sample FROM public_profile")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert!(sample);
    // ...but the view has no import_key column to read.
    let err = sqlx::query("SELECT import_key FROM public_profile")
        .fetch_one(&pool)
        .await
        .unwrap_err();
    assert!(err.to_string().contains("import_key"), "{err}");
}
