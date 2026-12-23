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
             role_vi, start_month, position, state, visibility, published_at, omitted_locales)
           VALUES ($1, $2, 'Title ' || $2, 'Tiêu đề ' || $2, 's', 's', 'r', 'r', '2025-01-01', 1,
                   $3::publish_state, $4::publish_visibility,
                   CASE WHEN $3 IN ('published', 'archived') THEN now() END, $5)"#,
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
