//! T037: `api portfolio import` (contracts/cli.md, research R10, SC-005, FR-024, FR-026).
mod common;

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

use api::features::media::store::{DiskStore, MediaStore};
use api::features::portfolio::import::{
    EXIT_REFUSED, FIXTURE_NS, ImportError, Options, Report, run,
};
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

struct Dir(PathBuf);

impl Dir {
    fn new() -> Self {
        let d = std::env::temp_dir().join(format!("nnk-import-{}", Uuid::new_v4()));
        std::fs::create_dir_all(d.join("assets/content/images")).unwrap();
        std::fs::create_dir_all(d.join("assets/local")).unwrap();
        std::fs::create_dir_all(d.join("media")).unwrap();
        Self(d)
    }
    fn fixture(&self, from: &str, to: &str) {
        let src = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/media")
            .join(from);
        std::fs::copy(src, self.0.join("assets").join(to)).unwrap();
    }
    fn write(&self, to: &str, bytes: &[u8]) {
        std::fs::write(self.0.join("assets").join(to), bytes).unwrap();
    }
    fn store(&self) -> Arc<dyn MediaStore> {
        Arc::new(DiskStore::new(self.0.join("media")))
    }
    fn export(&self, v: &Value) -> PathBuf {
        let p = self.0.join("export.json");
        std::fs::write(&p, serde_json::to_vec(v).unwrap()).unwrap();
        p
    }
    fn opts(&self, export: PathBuf) -> Options {
        Options {
            export,
            assets: Some(self.0.join("assets")),
            dry_run: false,
            fixtures: false,
            app_env_test: false,
            confirmed: true,
        }
    }
    /// Every file below the media root (objects, tmp, trash).
    fn files(&self) -> usize {
        fn walk(p: &Path) -> usize {
            std::fs::read_dir(p).map_or(0, |rd| {
                rd.map(|e| {
                    let e = e.unwrap();
                    if e.file_type().unwrap().is_dir() {
                        walk(&e.path())
                    } else {
                        1
                    }
                })
                .sum()
            })
        }
        walk(&self.0.join("media"))
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn t(en: &str, vi: &str) -> Value {
    json!({"en": en, "vi": vi})
}

fn image(file: &str) -> Value {
    json!({"file": file, "alt": t("Screen", "Màn hình"), "width": 10, "height": 10,
           "rights": "mine", "kind": "screenshot", "status": "verified", "approvedOn": "2026-12-01"})
}

fn entry(key: &str, approved: bool, item: Value) -> Value {
    json!({"importKey": key, "approved": approved, "source": "published", "item": item})
}

fn project(title: &str, shots: &[&str]) -> Value {
    json!({
        "slug": "atlas", "title": t(title, "Dự án"), "summary": t("S", "Tóm tắt"),
        "role": t("Lead", "Trưởng nhóm"), "period": {"start": "2024-02", "end": "2024-08"},
        "technologies": ["rust"], "featured": 1, "status": "verified", "approvedOn": "2026-12-01",
        "links": [{"url": "https://example.com/repo", "label": t("Code", "Mã"), "verified": true,
                   "checkedOn": "2026-12-01"}],
        "caseStudy": {
            "context": [t("Why", "Vì sao")],
            "architecture": {"text": [t("API", "API")], "diagrams": [image("images/arch.svg")]},
            "screenshots": shots.iter().map(|s| image(s)).collect::<Vec<_>>(),
            "results": [{"text": t("Faster", "Nhanh"), "verified": true,
                         "evidence": "https://example.com/proof"}]
        }
    })
}

/// A full export: every type, a PNG, a PDF and an SVG.
fn export(title: &str) -> Value {
    json!({
        "version": 1, "generatedAt": "2026-12-24T00:00:00Z",
        "types": {
            "profile": [], "contact": [entry("contact:main", true, json!({
                "kind": "email", "address": "me@example.com", "responseTime": t("A day", "Một ngày"),
                "status": "verified", "approvedOn": "2026-12-01"}))],
            "social": [entry("social:github", true, json!({"platform": "github",
                "link": {"url": "https://github.com/nnk", "label": t("GitHub", "GitHub"),
                         "verified": true, "checkedOn": "2026-12-01"},
                "status": "verified", "approvedOn": "2026-12-01"}))],
            "skills": [entry("skills:backend", true, json!({"id": "backend", "area": t("Backend", "Máy chủ"),
                "skills": [{"id": "rust", "name": "Rust"}], "status": "verified", "approvedOn": "2026-12-01"}))],
            "projects": [entry("projects:atlas", true, project(title, &["local/shot.png"]))],
            "experience": [entry("experience:acme-engineer-2023-01", false, json!({
                "organization": t("Acme", "Acme"), "title": t("Engineer", "Kỹ sư"), "type": "full-time",
                "period": {"start": "2023-01", "end": "present"}, "remote": true,
                "contributions": [t("Built", "Xây")], "skills": ["rust"], "projects": ["atlas"],
                "status": "draft"}))],
            "education": [entry("education:hust-bsc-2018-09", false, json!({
                "institution": t("HUST", "ĐHBK"), "qualification": t("BSc", "Cử nhân"),
                "period": {"start": "2018-09", "end": "2022-06"}, "status": "draft"}))],
            "resumes": [entry("resumes:en", true, json!({"locale": "en", "file": "resume/cv.pdf",
                "updatedOn": "2026-12-01", "filename": "CV.pdf", "metadataReviewed": true,
                "status": "verified", "approvedOn": "2026-12-01"}))]
        },
        "assets": [
            {"root": "local", "file": "shot.png", "format": "png", "kind": "screenshot", "approved": true, "usedBy": ["projects:atlas"]},
            {"root": "content", "file": "images/arch.svg", "format": "svg", "kind": "diagram", "approved": true, "usedBy": ["projects:atlas"]},
            {"root": "content", "file": "resume/cv.pdf", "format": "pdf", "kind": "resume", "approved": true, "usedBy": ["resumes:en"]}
        ]
    })
}

fn full_dir() -> Dir {
    let d = Dir::new();
    d.fixture("accepted/text-chunk.png", "local/shot.png");
    std::fs::create_dir_all(d.0.join("assets/content/resume")).unwrap();
    d.fixture("accepted/metadata.pdf", "content/resume/cv.pdf");
    d.write("content/images/arch.svg", b"<svg/>");
    d
}

async fn count(admin: &PgPool, sql: &str) -> i64 {
    sqlx::query_scalar(sqlx::AssertSqlSafe(sql.to_owned()))
        .fetch_one(admin)
        .await
        .unwrap()
}

async fn rows(admin: &PgPool) -> i64 {
    count(
        admin,
        "SELECT (SELECT count(*) FROM media_assets) + (SELECT count(*) FROM projects)
              + (SELECT count(*) FROM contact_channel) + (SELECT count(*) FROM social_profiles)
              + (SELECT count(*) FROM skill_groups) + (SELECT count(*) FROM experiences)
              + (SELECT count(*) FROM education) + (SELECT count(*) FROM resumes)
              + (SELECT count(*) FROM skills) + (SELECT count(*) FROM project_links)",
    )
    .await
}

fn c(r: &Report, ty: &str) -> api::features::portfolio::import::Counts {
    r.types[ty]
}

#[sqlx::test(migrations = false)]
async fn imports_once_and_a_rerun_creates_nothing(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    let d = full_dir();
    let opts = d.opts(d.export(&export("Atlas")));
    let r = run(&pool, d.store(), &opts).await.unwrap();
    let out = r.render();

    assert_eq!(r.assets.imported, 2, "{out}");
    assert_eq!(r.assets.svg_listed, 1, "{out}");
    assert!(out.contains("SVG listed, not imported"), "{out}");
    assert_eq!(c(&r, "projects").published, 1, "{out}");
    assert_eq!(c(&r, "resumes").published, 1, "{out}");
    assert_eq!(c(&r, "contact").published, 1, "{out}");
    assert_eq!(c(&r, "social").published, 1, "{out}");
    assert_eq!(c(&r, "skills").published, 1, "{out}");
    assert_eq!(c(&r, "experience").drafted, 1, "{out}");
    assert_eq!(c(&r, "education").drafted, 1, "{out}");

    // Published and visible through the public views; links, skills and usages wired.
    assert_eq!(
        count(
            &admin,
            "SELECT count(*) FROM public_projects WHERE slug = 'atlas'"
        )
        .await,
        1
    );
    assert_eq!(count(&admin, "SELECT count(*) FROM public_media").await, 2);
    assert_eq!(
        count(&admin, "SELECT count(*) FROM project_skills").await,
        1
    );
    assert_eq!(
        count(&admin, "SELECT count(*) FROM experience_projects").await,
        1
    );
    assert_eq!(
        count(
            &admin,
            "SELECT count(*) FROM media_usages WHERE field = 'caseStudy.screenshots[0]'"
        )
        .await,
        1
    );
    let filename: String = sqlx::query_scalar("SELECT filename FROM resumes")
        .fetch_one(&admin)
        .await
        .unwrap();
    assert_eq!(filename, "CV.pdf");
    let stored: Value = sqlx::query_scalar("SELECT case_study FROM projects")
        .fetch_one(&admin)
        .await
        .unwrap();
    assert_eq!(
        stored["results"][0]["evidence_url"],
        "https://example.com/proof"
    );
    assert_eq!(
        stored["architecture"]["diagrams"],
        json!([]),
        "SVG left out"
    );
    let files = d.files();
    assert!(files > 2, "{files}");

    // Audit: one summary, per-item publishes and per-asset uploads, all trigger "import".
    let imported: Vec<Value> = sqlx::query_scalar(
        "SELECT details FROM security_events WHERE event_type = 'content_imported'",
    )
    .fetch_all(&admin)
    .await
    .unwrap();
    assert_eq!(imported.len(), 1);
    assert_eq!(imported[0]["trigger"], "import");
    assert_eq!(
        count(&admin, "SELECT count(*) FROM security_events WHERE event_type = 'media_uploaded' AND details->>'trigger' = 'import'").await,
        2
    );
    assert!(count(&admin, "SELECT count(*) FROM security_events WHERE event_type = 'content_published' AND details->>'trigger' = 'import'").await >= 5);

    // SC-005: the second run creates nothing.
    let before = rows(&admin).await;
    let again = run(&pool, d.store(), &opts).await.unwrap();
    assert_eq!(again.created(), 0, "{}", again.render());
    assert_eq!(again.assets.reused, 2);
    assert!(
        again
            .types
            .values()
            .all(|c| c.created() == 0 && c.failed == 0)
    );
    assert_eq!(c(&again, "projects").skipped, 1);
    assert_eq!(rows(&admin).await, before);
    assert_eq!(d.files(), files);
}

#[sqlx::test(migrations = false)]
async fn edited_and_workspace_rows_are_never_touched(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    let d = full_dir();
    run(&pool, d.store(), &d.opts(d.export(&export("Atlas"))))
        .await
        .unwrap();

    // The owner edits the imported project; a new export changes its title.
    sqlx::query("UPDATE projects SET title_en = 'Edited', version = version + 1")
        .execute(&admin)
        .await
        .unwrap();
    let r = run(
        &pool,
        d.store(),
        &d.opts(d.export(&export("Changed upstream"))),
    )
    .await
    .unwrap();
    assert_eq!(c(&r, "projects").skipped, 1);
    let (title, version): (String, i32) = sqlx::query_as("SELECT title_en, version FROM projects")
        .fetch_one(&admin)
        .await
        .unwrap();
    assert_eq!((title.as_str(), version), ("Edited", 2));

    // An item made in the workspace (no import key, same slug) is a conflict, untouched.
    sqlx::query("UPDATE projects SET import_key = NULL")
        .execute(&admin)
        .await
        .unwrap();
    let r = run(
        &pool,
        d.store(),
        &d.opts(d.export(&export("Changed upstream"))),
    )
    .await
    .unwrap();
    assert_eq!(c(&r, "projects").conflicts, 1, "{}", r.render());
    assert!(r.render().contains("projects:atlas: conflict"));
    assert_eq!(count(&admin, "SELECT count(*) FROM projects").await, 1);
    let title: String = sqlx::query_scalar("SELECT title_en FROM projects")
        .fetch_one(&admin)
        .await
        .unwrap();
    assert_eq!(title, "Edited");
}

#[sqlx::test(migrations = false)]
async fn a_refused_file_is_reported_and_leaves_no_row_or_file(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    let d = full_dir();
    d.write("local/shot.png", b"\x89PNG\r\n\x1a\n not really a png");
    d.write("content/resume/cv.pdf", b"not a pdf at all");
    let r = run(&pool, d.store(), &d.opts(d.export(&export("Atlas"))))
        .await
        .unwrap();
    let out = r.render();
    assert_eq!(r.assets.imported, 0, "{out}");
    assert_eq!(r.assets.refused, 2, "{out}");
    assert!(out.contains("asset:local:shot.png: refused"), "{out}");
    assert_eq!(count(&admin, "SELECT count(*) FROM media_assets").await, 0);
    assert_eq!(d.files(), 0, "no staged or committed files remain");
    // The résumé needs its PDF: failed, nothing written. The project imports without the image.
    assert_eq!(c(&r, "resumes").failed, 1, "{out}");
    assert_eq!(count(&admin, "SELECT count(*) FROM resumes").await, 0);
    assert_eq!(count(&admin, "SELECT count(*) FROM media_usages").await, 0);
    assert!(
        out.contains("caseStudy.screenshots: an image was not imported"),
        "{out}"
    );
}

/// The import applies publish validation, D6 included: an approved but half-translated item comes
/// in as a draft with its problems in `attention`, never published.
#[sqlx::test(migrations = false)]
async fn approved_but_half_translated_imports_as_a_draft(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    let d = full_dir();
    let mut ex = export("Atlas");
    ex["types"]["social"][0]["item"]["link"]["label"] = json!({"en": "GitHub"});
    let r = run(&pool, d.store(), &d.opts(d.export(&ex))).await.unwrap();
    let social = c(&r, "social");
    assert_eq!(
        (social.published, social.drafted_with_problems),
        (0, 1),
        "{}",
        r.render()
    );
    assert!(
        r.render()
            .contains("social:github: imported as a draft: 1 publish problem(s)")
    );
    let (state, attention): (String, Value) =
        sqlx::query_as("SELECT state::text, attention FROM social_profiles")
            .fetch_one(&admin)
            .await
            .unwrap();
    assert_eq!(state, "draft");
    assert_eq!(attention[0]["field"], "label");
    assert_eq!(attention[0]["locale"], "vi");
    assert_eq!(attention[0]["code"], "missing-locale");
    assert_eq!(
        count(&admin, "SELECT count(*) FROM public_social_profiles").await,
        0
    );
}

#[sqlx::test(migrations = false)]
async fn dry_run_writes_nothing(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    let d = full_dir();
    let mut opts = d.opts(d.export(&export("Atlas")));
    opts.dry_run = true;
    let r = run(&pool, d.store(), &opts).await.unwrap();
    assert!(r.render().starts_with("dry run: nothing was written"));
    assert_eq!(
        c(&r, "projects").published,
        1,
        "the plan is the real outcome"
    );
    assert_eq!(rows(&admin).await, 0);
    assert_eq!(
        count(&admin, "SELECT count(*) FROM security_events").await,
        0
    );
    assert_eq!(d.files(), 0);
}

#[sqlx::test(migrations = false)]
async fn fixtures_need_app_env_test_and_a_database_without_real_rows(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    let d = full_dir();
    let mut ex = export("Atlas");
    ex["types"]["projects"][0]["item"]["fixture"] = json!(true);
    ex["types"]["projects"][0]["approved"] = json!(false); // as content:export marks fixtures
    let path = d.export(&ex);

    // --fixtures outside APP_ENV=test: refused before anything is read or written.
    let mut opts = d.opts(path.clone());
    opts.fixtures = true;
    let e = run(&pool, d.store(), &opts).await.unwrap_err();
    assert!(matches!(e, ImportError::FixturesRefused));
    assert_eq!(e.exit_code(), EXIT_REFUSED);
    assert_eq!(rows(&admin).await, 0);

    // In a test environment on an empty database, --fixtures imports (verified → published),
    // every key in the fixture namespace.
    opts.app_env_test = true;
    opts.confirmed = false; // not needed for fixtures
    let r = run(&pool, d.store(), &opts).await.unwrap();
    assert_eq!(c(&r, "projects").published, 1, "{}", r.render());
    let created = rows(&admin).await;
    assert!(created > 0);
    assert_eq!(
        count(
            &admin,
            &format!(
                "SELECT (SELECT count(*) FROM projects WHERE NOT starts_with(import_key, '{FIXTURE_NS}'))
                      + (SELECT count(*) FROM media_assets WHERE NOT starts_with(import_key, '{FIXTURE_NS}'))"
            )
        )
        .await,
        0
    );
    // A fixture-only database: a rerun is allowed and creates nothing.
    let r = run(&pool, d.store(), &opts).await.unwrap();
    assert_eq!(r.created(), 0, "{}", r.render());
    assert_eq!(rows(&admin).await, created);

    // A row made in the workspace (no key) is real data: refused, nothing written.
    sqlx::query("UPDATE projects SET import_key = NULL")
        .execute(&admin)
        .await
        .unwrap();
    let e = run(&pool, d.store(), &opts).await.unwrap_err();
    assert!(matches!(e, ImportError::RealData(1)), "{e}");
    assert_eq!(e.exit_code(), EXIT_REFUSED);
    assert_eq!(rows(&admin).await, created);
}

#[sqlx::test(migrations = false)]
async fn fixtures_never_mix_into_imported_real_content(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    let d = full_dir();
    let mut ex = export("Atlas");
    ex["types"]["projects"][0]["item"]["fixture"] = json!(true);
    let path = d.export(&ex);

    // Normal mode: the fixture entry is refused; the real rest imports.
    let r = run(&pool, d.store(), &d.opts(path.clone())).await.unwrap();
    assert_eq!(c(&r, "projects").failed, 1, "{}", r.render());
    assert_eq!(count(&admin, "SELECT count(*) FROM projects").await, 0);
    let before = rows(&admin).await;
    assert!(before > 0);

    // --fixtures with APP_ENV=test against it (the mistaken owner-stack case): exit 7, also as
    // a dry run, and nothing is written.
    for dry_run in [false, true] {
        let mut opts = d.opts(path.clone());
        (opts.fixtures, opts.app_env_test, opts.dry_run) = (true, true, dry_run);
        let e = run(&pool, d.store(), &opts).await.unwrap_err();
        assert!(matches!(e, ImportError::RealData(n) if n > 0), "{e}");
        assert_eq!(e.exit_code(), EXIT_REFUSED);
    }
    assert_eq!(rows(&admin).await, before);
}

#[sqlx::test(migrations = false)]
async fn a_real_import_needs_confirmation_and_a_dry_run_does_not(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    let d = full_dir();
    let path = d.export(&export("Atlas"));
    let mut opts = d.opts(path);
    opts.confirmed = false;
    let e = run(&pool, d.store(), &opts).await.unwrap_err();
    assert!(matches!(e, ImportError::NotConfirmed));
    assert_eq!(e.exit_code(), EXIT_REFUSED);
    assert_eq!(rows(&admin).await, 0);

    opts.dry_run = true;
    let r = run(&pool, d.store(), &opts).await.unwrap();
    assert!(r.created() > 0, "{}", r.render());
    assert_eq!(rows(&admin).await, 0);
    assert_eq!(d.files(), 0);
}

#[test]
fn the_cli_guards_by_intent_not_by_port() {
    let bin = env!("CARGO_BIN_EXE_api");
    let d = Dir::new();
    let valid = d.export(&json!({"version": 1, "types": {}, "assets": []}));
    let valid = valid.to_str().unwrap().to_owned();
    // Unresolvable hosts: a run that passes the guards fails to connect (exit 1), so no guard
    // failure could ever reach a real database. db.invalid:5432 is what every compose stack uses.
    let run = |env: &str, url: &str, file: &str, extra: &[&str]| {
        Command::new(bin)
            .args(["portfolio", "import", file])
            .args(extra)
            .env("APP_ENV", env)
            .env("DATABASE_URL", url)
            .output()
            .unwrap()
    };
    let code = |o: &std::process::Output| {
        (
            o.status.code(),
            String::from_utf8_lossy(&o.stderr).into_owned(),
        )
    };
    let urls = [
        "postgres://u:p@db.invalid:5432/x",
        "postgres://u:p@db.invalid/x",
        "postgres://u:p@db.invalid:5433/x",
    ];
    for url in urls {
        // --fixtures outside APP_ENV=test: 7.
        let (c, err) = code(&run("development", url, &valid, &["--fixtures"]));
        assert_eq!(c, Some(i32::from(EXIT_REFUSED)), "{url}: {err}");
        assert!(err.contains("APP_ENV=test"), "{err}");
        // A real import without the flag: 7, on any port, also in a test environment.
        for env in ["production", "test"] {
            let (c, err) = code(&run(env, url, &valid, &[]));
            assert_eq!(c, Some(i32::from(EXIT_REFUSED)), "{url} {env}: {err}");
            assert!(err.contains("--confirm-real-import"), "{err}");
        }
        // Allowed by the guards (then the connection fails: 1, not 7): the confirmed real
        // import, a dry run, and fixtures in a test environment on db:5432.
        for (env, extra) in [
            ("production", &["--confirm-real-import"][..]),
            ("production", &["--dry-run"][..]),
            ("test", &["--fixtures"][..]),
        ] {
            let (c, err) = code(&run(env, url, &valid, extra));
            assert_eq!(c, Some(1), "{url} {env} {extra:?}: {err}");
        }
        // The old flag is gone: a usage error.
        let (c, _) = code(&run(
            "production",
            url,
            &valid,
            &["--i-know-this-is-the-owner-db"],
        ));
        assert_eq!(c, Some(2));
    }
    // An invalid or missing export file is exit 2, before any connection.
    std::fs::write(d.0.join("bad.json"), b"{\"version\": 2}").unwrap();
    for file in [d.0.join("bad.json"), d.0.join("missing.json")] {
        let (c, err) = code(&run(
            "test",
            urls[2],
            file.to_str().unwrap(),
            &["--dry-run"],
        ));
        assert_eq!(c, Some(2), "{err}");
    }
    let o = Command::new(bin)
        .args(["portfolio", "import"])
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(2));
}

/// 003 `evidence` is a private free-text note (rule 5), sometimes a link: an https link becomes
/// the public `evidence_url`, anything else the owner-only `evidence_note`. Both publish.
#[sqlx::test(migrations = false)]
async fn evidence_notes_and_links_both_publish(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    let d = full_dir();
    let mut ex = export("Atlas");
    ex["types"]["projects"][0]["item"]["caseStudy"]["results"] = json!([
        {"text": {"en": "Faster", "vi": "Nhanh"}, "verified": true,
         "evidence": "Measured in the 2025 load test."},
        {"text": {"en": "Cheaper", "vi": "Rẻ"}, "verified": true,
         "evidence": " https://example.com/proof "}
    ]);
    let r = run(&pool, d.store(), &d.opts(d.export(&ex))).await.unwrap();
    assert_eq!(c(&r, "projects").published, 1, "{}", r.render());
    let (results, state): (String, String) = sqlx::query_as(
        "SELECT (case_study -> 'results')::text, state::text FROM projects WHERE slug = 'atlas'",
    )
    .fetch_one(&admin)
    .await
    .unwrap();
    assert_eq!(state, "published");
    let results: Value = serde_json::from_str(&results).unwrap();
    assert_eq!(
        results,
        json!([
            {"text": {"en": "Faster", "vi": "Nhanh"}, "evidence_note": "Measured in the 2025 load test."},
            {"text": {"en": "Cheaper", "vi": "Rẻ"}, "evidence_url": "https://example.com/proof"}
        ])
    );
}

/// qa-004: the fixture flagship (a sentence as evidence, as `content:export --fixtures` writes
/// it) imports as published, not as a draft.
#[sqlx::test(migrations = false)]
async fn the_fixture_flagship_imports_as_published(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    let d = full_dir();
    let mut ex = export("Sample platform");
    let item = &mut ex["types"]["projects"][0];
    item["importKey"] = json!("projects:sample-platform");
    item["approved"] = json!(false); // as content:export marks fixtures
    item["item"]["fixture"] = json!(true);
    item["item"]["slug"] = json!("sample-platform");
    item["item"]["caseStudy"]["results"] = json!([{
        "text": {"en": "A sample verified result.", "vi": "Một kết quả mẫu đã xác minh."},
        "verified": true, "evidence": "Fixture: no real evidence exists."
    }]);
    let mut opts = d.opts(d.export(&ex));
    (opts.fixtures, opts.app_env_test, opts.confirmed) = (true, true, false);
    let r = run(&pool, d.store(), &opts).await.unwrap();
    assert_eq!(c(&r, "projects").published, 1, "{}", r.render());
    // No problems to attend to (`attention` NULL or empty).
    let (state, no_attention, note): (String, bool, Option<String>) = sqlx::query_as(
        "SELECT state::text, coalesce(attention = '[]'::jsonb, true), case_study -> 'results' -> 0 ->> 'evidence_note'
         FROM projects WHERE slug = 'sample-platform'",
    )
    .fetch_one(&admin)
    .await
    .unwrap();
    assert_eq!(state, "published");
    assert!(no_attention);
    assert_eq!(note.as_deref(), Some("Fixture: no real evidence exists."));
}
