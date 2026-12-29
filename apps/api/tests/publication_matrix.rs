//! Feature 005 T012 [V:B] (FR-002, FR-003, FR-007, SC-002): the publication-safety matrix.
//!
//! Every publishable entity is seeded once per state × visibility; the public endpoints must
//! return only the published + public row, every other row's marker must be absent from every
//! public body, 404s must be indistinguishable between "missing" and "not public", and a draft
//! image inside a published project must be omitted.
//!
//! The assertions are shape-agnostic (marker substrings in the body) on purpose. Media rows get
//! real files in a per-run temporary `MEDIA_ROOT`, so the byte routes are exercised too.
mod common;

use axum::http::StatusCode;
use common::*;
use serde_json::Value;
use sqlx::PgPool;
use uuid::Uuid;

const STATES: [&str; 4] = ["draft", "scheduled", "published", "archived"];
const VISIBILITIES: [&str; 2] = ["private", "public"];
const ENTITIES: [&str; 5] = [
    "experiences",
    "education",
    "skill_groups",
    "social_profiles",
    "projects",
];

fn is_public(state: &str, vis: &str) -> bool {
    state == "published" && vis == "public"
}

/// Unique, greppable per-row text. No marker is a substring of another.
fn marker(entity: &str, state: &str, vis: &str) -> String {
    format!("MX_{entity}_{state}_{vis}_XM")
}

/// `scheduled_at` is required exactly when the state is `scheduled`.
fn scheduled_at(state: &str) -> Option<&'static str> {
    (state == "scheduled").then_some("2099-01-01T00:00:00Z")
}

fn published_at(state: &str) -> Option<&'static str> {
    matches!(state, "published" | "archived").then_some("2026-01-01T00:00:00Z")
}

/// The project slug the seed derives from a marker (kebab-case, as the CHECK requires).
fn slug_of(marker: &str) -> String {
    marker.to_lowercase().replace('_', "-")
}

/// One media root per test process; files are written where `DiskStore` reads them.
fn media_root() -> std::path::PathBuf {
    std::env::temp_dir().join(format!("nnk-matrix-media-{}", std::process::id()))
}

/// The files of `(id, sha)` in the content-addressed layout (security review N5).
fn write_files(id: Uuid, sha: &[u8], ext: &str) {
    let dir = media_root()
        .join("objects")
        .join(id.to_string())
        .join(api::features::media::store::hex(sha));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(format!("original.{ext}")), b"fixture bytes").unwrap();
    if ext != "pdf" {
        std::fs::write(dir.join("320.webp"), b"fixture bytes").unwrap();
    }
}

fn hex8(sha: &[u8]) -> String {
    sha.iter().take(4).map(|b| format!("{b:02x}")).collect()
}

async fn seed_media(
    admin: &PgPool,
    kind: &str,
    state: &str,
    vis: &str,
    name: &str,
) -> (Uuid, String) {
    let id = Uuid::new_v4();
    let (ctype, ext) = if kind == "image" {
        ("image/png", "png")
    } else {
        ("application/pdf", "pdf")
    };
    let mut sha = id.as_bytes().to_vec();
    sha.extend_from_slice(id.as_bytes());
    sqlx::query(
        r#"INSERT INTO media_assets
             (id, kind, content_type, bytes, width, height, sha256, original_name,
              alt_en, alt_vi, decorative, rights, variants, state, visibility,
              scheduled_at, published_at)
           VALUES ($1, $2::media_kind, $3, 100, $4, $5, $6, $7, $8, $9, false, 'test fixture',
                   '{320}', $10::publish_state, $11::publish_visibility,
                   $12::timestamptz, $13::timestamptz)"#,
    )
    .bind(id)
    .bind(kind)
    .bind(ctype)
    .bind((kind == "image").then_some(320_i32))
    .bind((kind == "image").then_some(200_i32))
    .bind(&sha)
    .bind(format!("{name}.{ext}"))
    .bind(format!("alt en {name}"))
    .bind(format!("alt vi {name}"))
    .bind(state)
    .bind(vis)
    .bind(scheduled_at(state))
    .bind(published_at(state))
    .execute(admin)
    .await
    .unwrap();
    write_files(id, &sha, ext);
    (id, hex8(&sha))
}

/// A bilingual publishable row of `entity`; every text field carries the row's marker.
async fn seed(admin: &PgPool, entity: &str, state: &str, vis: &str) -> Uuid {
    let id = Uuid::new_v4();
    // Column lists follow data-model.md; reconcile with the real migrations (T010) if they differ.
    let sql = match entity {
        "experiences" => {
            r#"INSERT INTO experiences (id, organization_en, organization_vi, title_en, title_vi,
                 kind, start_month,
                 location_en, location_vi, remote, contributions_en, contributions_vi, position,
                 state, visibility, scheduled_at, published_at)
               VALUES ($1, $2, $2, $2, $2, 'full-time', '2024-01-01', 'x', 'x', false,
                       ARRAY[$2], ARRAY[$2], 1, $3::publish_state, $4::publish_visibility,
                       $5::timestamptz, $6::timestamptz)"#
        }
        "education" => {
            r#"INSERT INTO education (id, institution_en, institution_vi, qualification_en,
                 qualification_vi,
                 field_en, field_vi, start_month, position,
                 state, visibility, scheduled_at, published_at)
               VALUES ($1, $2, $2, $2, $2, 'x', 'x', '2020-01-01', 1, $3::publish_state,
                       $4::publish_visibility, $5::timestamptz, $6::timestamptz)"#
        }
        "skill_groups" => {
            r#"INSERT INTO skill_groups (id, area_en, area_vi, position,
                 state, visibility, scheduled_at, published_at)
               VALUES ($1, $2, $2, 1, $3::publish_state, $4::publish_visibility,
                       $5::timestamptz, $6::timestamptz)"#
        }
        "social_profiles" => {
            r#"INSERT INTO social_profiles (id, platform, url, label_en, label_vi, verified,
                 checked_on, position, state, visibility, scheduled_at, published_at)
               VALUES ($1, 'github', 'https://example.com/' || $2, $2, $2, true, '2026-01-01', 1,
                       $3::publish_state, $4::publish_visibility,
                       $5::timestamptz, $6::timestamptz)"#
        }
        "projects" => {
            r#"INSERT INTO projects (id, slug, title_en, title_vi, summary_en, summary_vi,
                 role_en, role_vi, start_month, position, case_study,
                 state, visibility, scheduled_at, published_at)
               VALUES ($1, lower(replace($2, '_', '-')), $2, $2, $2, $2, 'x', 'x', '2025-01-01', 1,
                       '{"context": [{"en": "x", "vi": "x"}]}'::jsonb,
                       $3::publish_state, $4::publish_visibility,
                       $5::timestamptz, $6::timestamptz)"#
        }
        other => panic!("unknown entity {other}"),
    };
    sqlx::query(sql)
        .bind(id)
        .bind(marker(entity, state, vis))
        .bind(state)
        .bind(vis)
        .bind(scheduled_at(state))
        .bind(published_at(state))
        .execute(admin)
        .await
        .unwrap_or_else(|e| panic!("seeding {entity}/{state}/{vis}: {e}"));
    id
}

/// The singletons (`id = 1`, state draft|published only): one row, replaced per case.
async fn seed_singleton(admin: &PgPool, entity: &str, state: &str, vis: &str) {
    let sql = match entity {
        "profile" => {
            r#"INSERT INTO profile (id, name_en, name_vi, role_en, role_vi, positioning_en, positioning_vi,
                 bio_short_en, bio_short_vi, bio_long_en, bio_long_vi, location_en, location_vi,
                 availability_en, availability_vi, name_confirmed,
                 state, visibility, scheduled_at, published_at)
               VALUES (1, $1, $1, $1, $1, $1, $1, $1, $1, ARRAY[$1], ARRAY[$1], 'x', 'x', 'x', 'x',
                       true, $2::publish_state, $3::publish_visibility,
                       $4::timestamptz, $5::timestamptz)"#
        }
        "contact_channel" => {
            r#"INSERT INTO contact_channel (id, address, response_time_en, response_time_vi,
                 state, visibility, scheduled_at, published_at)
               VALUES (1, $1 || '@example.com', $1, $1, $2::publish_state,
                       $3::publish_visibility, $4::timestamptz, $5::timestamptz)"#
        }
        other => panic!("unknown singleton {other}"),
    };
    sqlx::query(sql)
        .bind(marker(entity, state, vis))
        .bind(state)
        .bind(vis)
        .bind(scheduled_at(state))
        .bind(published_at(state))
        .execute(admin)
        .await
        .unwrap_or_else(|e| panic!("seeding {entity}/{state}/{vis}: {e}"));
}

async fn public_get(pool: &PgPool, uri: &str) -> (StatusCode, axum::http::HeaderMap, String) {
    let app = with_peer(
        api::build_app(
            state(pool.clone()).with_media(api::features::media::Media::on_disk(media_root())),
        ),
        "192.0.2.50:4000",
    );
    // `/media/*` and `/files/*` are not under /api/v1.
    let uri = if uri.starts_with("/public") {
        format!("/api/v1{uri}")
    } else {
        uri.to_owned()
    };
    let res = send(app, get(&uri)).await;
    let (status, headers) = (res.status(), res.headers().clone());
    (status, headers, body_text(res).await)
}

/// A refusal compared without its per-request id.
fn generic(text: &str) -> Value {
    let mut v: Value = serde_json::from_str(text).unwrap_or(Value::Null);
    if let Some(o) = v.as_object_mut() {
        o.remove("request_id");
    }
    v
}

/// The body has the marker of the one public row and none of the other seven.
fn assert_only_public_marker(entity: &str, body: &str, locale: &str) {
    for s in STATES {
        for v in VISIBILITIES {
            let m = marker(entity, s, v);
            assert_eq!(
                body.contains(&m),
                is_public(s, v),
                "{entity} {s}/{v}: marker {m} wrongly {} in /public/portfolio ({locale}): {body}",
                if is_public(s, v) {
                    "missing"
                } else {
                    "present"
                },
            );
        }
    }
}

#[sqlx::test(migrations = false)]
async fn only_published_public_rows_reach_the_public_portfolio(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    for entity in ENTITIES {
        for s in STATES {
            for v in VISIBILITIES {
                seed(&admin, entity, s, v).await;
            }
        }
    }
    for locale in ["en", "vi"] {
        let (status, headers, body) =
            public_get(&pool, &format!("/public/portfolio?locale={locale}")).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(headers["cache-control"], "public, max-age=30");
        for entity in ENTITIES {
            assert_only_public_marker(entity, &body, locale);
        }
    }
}

#[sqlx::test(migrations = false)]
async fn singletons_appear_only_when_published_and_public(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    // Singletons allow only draft and published (CHECK state IN ('draft','published')).
    for entity in ["profile", "contact_channel"] {
        for s in ["draft", "published"] {
            for v in VISIBILITIES {
                sqlx::query(sqlx::AssertSqlSafe(format!("DELETE FROM {entity}")))
                    .execute(&admin)
                    .await
                    .unwrap();
                seed_singleton(&admin, entity, s, v).await;
                let (status, _, body) = public_get(&pool, "/public/portfolio?locale=en").await;
                assert_eq!(status, StatusCode::OK, "{body}");
                assert_eq!(
                    body.contains(&marker(entity, s, v)),
                    is_public(s, v),
                    "{entity} {s}/{v}: {body}"
                );
            }
        }
    }
}

#[sqlx::test(migrations = false)]
async fn project_detail_and_sitemap_hide_every_non_public_state(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    let mut slugs = Vec::new();
    for s in STATES {
        for v in VISIBILITIES {
            seed(&admin, "projects", s, v).await;
            slugs.push((slug_of(&marker("projects", s, v)), s, v));
        }
    }
    // What "missing" looks like: the reference every refusal must equal (FR-003).
    let (missing_status, missing_headers, missing_body) =
        public_get(&pool, "/public/projects/no-such-slug-at-all?locale=en").await;
    assert_eq!(missing_status, StatusCode::NOT_FOUND);

    for (slug, s, v) in &slugs {
        let (status, headers, body) =
            public_get(&pool, &format!("/public/projects/{slug}?locale=en")).await;
        if is_public(s, v) {
            assert_eq!(status, StatusCode::OK, "{slug}: {body}");
            assert_eq!(headers["cache-control"], "public, max-age=30");
        } else {
            assert_eq!(status, StatusCode::NOT_FOUND, "{slug} ({s}/{v}): {body}");
            assert_eq!(
                generic(&body),
                generic(&missing_body),
                "{slug}: 404 body differs"
            );
            assert_eq!(headers["content-type"], missing_headers["content-type"]);
            assert_eq!(headers["cache-control"], missing_headers["cache-control"]);
        }
    }

    let (status, _, body) = public_get(&pool, "/public/sitemap").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    for (slug, s, v) in &slugs {
        assert_eq!(
            body.contains(slug.as_str()),
            is_public(s, v),
            "sitemap {slug} ({s}/{v}): {body}"
        );
    }
}

/// A published, public project never exposes images that are not published + public (FR-007).
#[sqlx::test(migrations = false)]
async fn a_draft_image_inside_a_published_project_is_omitted(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    let (ok_id, ok_sha) = seed_media(&admin, "image", "published", "public", "good").await;
    let mut hidden = Vec::new();
    for (s, v) in [
        ("draft", "private"),
        ("draft", "public"),
        ("scheduled", "public"),
        ("archived", "public"),
        ("published", "private"),
    ] {
        let (id, sha) = seed_media(&admin, "image", s, v, &format!("hidden-{s}-{v}")).await;
        hidden.push((id, sha, s, v));
    }
    let project = seed(&admin, "projects", "published", "public").await;
    let screenshots: Vec<String> = std::iter::once(ok_id)
        .chain(hidden.iter().map(|h| h.0))
        .map(|u| u.to_string())
        .collect();
    sqlx::query(
        "UPDATE projects SET case_study = jsonb_build_object('screenshots', $2::jsonb) WHERE id = $1",
    )
    .bind(project)
    .bind(serde_json::to_string(&screenshots).unwrap())
    .execute(&admin)
    .await
    .unwrap();
    let slug = slug_of(&marker("projects", "published", "public"));

    let (status, _, body) = public_get(&pool, &format!("/public/projects/{slug}?locale=en")).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(
        body.contains(&ok_id.to_string()),
        "the published image stays: {body}"
    );
    for (id, sha, s, v) in &hidden {
        assert!(
            !body.contains(&id.to_string()),
            "{s}/{v} image id leaked: {body}"
        );
        assert!(
            !body.contains(sha.as_str()),
            "{s}/{v} image hash leaked: {body}"
        );
    }

    // The bytes follow the same rule: 404 for non-public, identical to an unknown id (FR-019).
    let served = public_get(&pool, &format!("/media/{ok_id}/{ok_sha}/original.png")).await;
    assert_ne!(
        served.0,
        StatusCode::NOT_FOUND,
        "the published image is served"
    );
    let missing = public_get(
        &pool,
        &format!("/media/{}/00000000/original.png", Uuid::new_v4()),
    )
    .await;
    assert_eq!(missing.0, StatusCode::NOT_FOUND);
    for (id, sha, s, v) in &hidden {
        let r = public_get(&pool, &format!("/media/{id}/{sha}/original.png")).await;
        assert_eq!(r.0, StatusCode::NOT_FOUND, "{s}/{v} bytes must be 404");
        assert_eq!(
            generic(&r.2),
            generic(&missing.2),
            "{s}/{v}: body differs from unknown id"
        );
        let w = public_get(&pool, &format!("/media/{id}/{sha}/320.webp")).await;
        assert_eq!(w.0, StatusCode::NOT_FOUND, "{s}/{v} variant must be 404");
    }
}

/// A résumé is listed only when its PDF is public too, and the file route agrees.
#[sqlx::test(migrations = false)]
async fn a_resume_is_listed_only_when_its_pdf_is_public_too(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    let (open, open_sha) = seed_media(&admin, "document", "published", "public", "open").await;
    let (shut, shut_sha) = seed_media(&admin, "document", "draft", "private", "shut").await;
    for (locale, media) in [("en", open), ("vi", shut)] {
        sqlx::query(
            r#"INSERT INTO resumes (id, locale, media_id, updated_on, filename,
                 state, visibility, published_at)
               VALUES (gen_random_uuid(), $1, $2, '2026-01-01', $3,
                       'published', 'public', now())"#,
        )
        .bind(locale)
        .bind(media)
        .bind(format!("cv-{locale}.pdf"))
        .execute(&admin)
        .await
        .unwrap();
    }
    let (_, _, en) = public_get(&pool, "/public/portfolio?locale=en").await;
    let (_, _, vi) = public_get(&pool, "/public/portfolio?locale=vi").await;
    assert!(
        en.contains("cv-en.pdf"),
        "public résumé with a public PDF is listed: {en}"
    );
    assert!(
        !vi.contains("cv-vi.pdf") && !vi.contains(&shut_sha),
        "résumé with a draft PDF leaked: {vi}"
    );
    let ok = public_get(&pool, &format!("/files/{open}/{open_sha}/cv-en.pdf")).await;
    assert_eq!(ok.0, StatusCode::OK);
    let no = public_get(&pool, &format!("/files/{shut}/{shut_sha}/cv-vi.pdf")).await;
    assert_eq!(no.0, StatusCode::NOT_FOUND);
}

/// The public surface is read-only (contract § Public).
#[sqlx::test(migrations = false)]
async fn public_routes_accept_get_only(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    for path in ["/public/portfolio", "/public/projects/x", "/public/sitemap"] {
        for method in ["POST", "PUT", "PATCH", "DELETE"] {
            let app = with_peer(api::build_app(state(pool.clone())), "192.0.2.51:4000");
            let req = axum::http::Request::builder()
                .method(method)
                .uri(format!("/api/v1{path}"))
                .header("origin", "http://localhost:8080")
                .body(axum::body::Body::empty())
                .unwrap();
            let res = send(app, req).await;
            assert!(
                matches!(
                    res.status(),
                    StatusCode::METHOD_NOT_ALLOWED | StatusCode::NOT_FOUND
                ),
                "{method} {path} -> {}",
                res.status()
            );
        }
    }
}

/// Child rows are visible only through a public parent: the join views and `public_skills` /
/// `public_project_links` (migration 20261224090400) hide children of draft or private parents.
#[sqlx::test(migrations = false)]
async fn child_views_follow_their_parents_visibility(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    let mut cases = Vec::new(); // (marker, public?)
    for s in STATES {
        for v in VISIBILITIES {
            let group = seed(&admin, "skill_groups", s, v).await;
            let project = seed(&admin, "projects", s, v).await;
            let exp = seed(&admin, "experiences", s, v).await;
            let m = marker("children", s, v);
            let skill = Uuid::new_v4();
            sqlx::query("INSERT INTO skills (id, group_id, name) VALUES ($1, $2, $3)")
                .bind(skill)
                .bind(group)
                .bind(&m)
                .execute(&admin)
                .await
                .unwrap();
            sqlx::query(
                "INSERT INTO project_links (id, project_id, url, label_en, label_vi, verified)
                 VALUES (gen_random_uuid(), $1, $2, $3, $3, true)",
            )
            .bind(project)
            .bind(format!("https://example.com/{m}"))
            .bind(&m)
            .execute(&admin)
            .await
            .unwrap();
            for (q, x, y) in [
                ("INSERT INTO experience_skills VALUES ($1, $2)", exp, skill),
                ("INSERT INTO project_skills VALUES ($1, $2)", project, skill),
                (
                    "INSERT INTO experience_projects VALUES ($1, $2)",
                    exp,
                    project,
                ),
            ] {
                sqlx::query(q)
                    .bind(x)
                    .bind(y)
                    .execute(&admin)
                    .await
                    .unwrap();
            }
            cases.push((m, skill, is_public(s, v)));
        }
    }
    // Unverified link on a public project stays hidden too.
    let public_project: Uuid = sqlx::query_scalar(
        "SELECT id FROM projects WHERE state = 'published' AND visibility = 'public'",
    )
    .fetch_one(&admin)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO project_links (id, project_id, url, label_en, label_vi, verified)
         VALUES (gen_random_uuid(), $1, 'https://example.com/unverified', 'UNVERIFIED', 'UNVERIFIED', false)",
    )
    .bind(public_project)
    .execute(&admin)
    .await
    .unwrap();

    let skills: Vec<String> = sqlx::query_scalar("SELECT name FROM public_skills")
        .fetch_all(&pool)
        .await
        .unwrap();
    let links: Vec<String> = sqlx::query_scalar("SELECT label_en FROM public_project_links")
        .fetch_all(&pool)
        .await
        .unwrap();
    for (m, _, public) in &cases {
        assert_eq!(skills.contains(m), *public, "public_skills {m}: {skills:?}");
        assert_eq!(
            links.contains(m),
            *public,
            "public_project_links {m}: {links:?}"
        );
    }
    assert!(
        !links.iter().any(|l| l == "UNVERIFIED"),
        "unverified link leaked"
    );

    let public_skill_ids: Vec<Uuid> = cases.iter().filter(|c| c.2).map(|c| c.1).collect();
    for view in ["public_experience_skills", "public_project_skills"] {
        let ids: Vec<Uuid> =
            sqlx::query_scalar(sqlx::AssertSqlSafe(format!("SELECT skill_id FROM {view}")))
                .fetch_all(&pool)
                .await
                .unwrap();
        // Only the fully public chain (public parent and public skill group) survives.
        assert_eq!(ids, public_skill_ids, "{view}");
    }
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM public_experience_projects")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(
        n, 1,
        "only (public experience, public project) pairs are visible"
    );
}
