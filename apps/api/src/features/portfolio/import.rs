//! `api portfolio import` (T037; contracts/cli.md, research R10, FR-016, FR-024, FR-026, SC-005).
//!
//! Imports a `content:export` file (version 1, `apps/web/scripts/content-export.md`), once:
//!
//! - **Idempotent and never destructive.** Every row carries the entry's `import_key`; an entry
//!   whose key exists is skipped, never updated, so a re-run creates nothing and an item the
//!   owner edited since the import is left as it is. A singleton or a slug/locale that already
//!   exists without that key (made in the workspace) is a reported *conflict*, also untouched.
//! - **Approved → published/public, otherwise draft/private.** Approved items still pass publish
//!   validation; one that fails is imported as a draft with the problems in `attention`.
//! - **Assets through the upload path.** Files are read from `--assets <dir>` (`content/` and
//!   `local/` below it, the export's two roots), ingested by the same [`IngestPool`]
//!   (sniffing, re-encoding, metadata stripping, PDF checks) and inserted by the same
//!   [`insert_asset`] as uploads. SVGs are listed, not imported. A refused file is a reported
//!   failure and leaves no row and no file.
//! - **All or nothing per entry, and per run.** The run is one transaction with a savepoint per
//!   entry: a failing entry rolls back alone. Files are committed after the transaction, as for
//!   uploads. `--dry-run` runs everything, prints the plan, and rolls back without staging files.
//! - **Audit (R11), `trigger: "import"`:** `media_uploaded` per asset, `content_published` per item
//!   imported as published, and one `content_imported` with the number of rows created.
//! - **Guards (exit 7).** The port of `DATABASE_URL` says nothing (every compose stack reaches
//!   its database as `db:5432`), so the guards look at intent and at the data instead:
//!   - `--dry-run` is always allowed: it rolls back and writes no files.
//!   - A real import of real content needs `--confirm-real-import`, on any database. On the
//!     owner's stack it is an owner-gated step.
//!   - `--fixtures` (test personas) needs `APP_ENV=test`, and is refused when the database holds
//!     any portfolio or media row a fixture import did not create: a key outside
//!     [`FIXTURE_NS`], or no key at all (made in the workspace). A mistaken `APP_ENV=test` on the
//!     owner's stack still cannot mix fixtures into real data. Fixture imports write every key
//!     under [`FIXTURE_NS`].
//!   - Without `--fixtures`, any entry or medium marked `fixture` is refused.

use std::collections::{BTreeMap, HashMap};
use std::path::{Component, Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::{Acquire, AssertSqlSafe, PgConnection, PgPool};
use time::{Date, Month};
use uuid::Uuid;

use super::usage;
use super::validation::{self, SINGLETON_OWNER};
use crate::core::error::{ApiError, FieldProblem};
use crate::features::identity::events::{self, Details, Event, EventType, Outcome};
use crate::features::media::filename::{pdf_download_name, sanitize_name};
use crate::features::media::ingest::{Ingested, Kind as IngestKind};
use crate::features::media::pool::IngestPool;
use crate::features::media::routes::{NewAsset, insert_asset};
use crate::features::media::store::{DiskStore, MediaStore, Staged};
use crate::features::publishing::registry::{ContentKind, Trigger};
use crate::features::publishing::validate::is_https_url;

pub const EXIT_INVALID: u8 = 2;
pub const EXIT_REFUSED: u8 = 7;
/// Required for a real (not dry-run, not fixture) import, whatever the database.
pub const CONFIRM_FLAG: &str = "--confirm-real-import";
/// Prefix of every `import_key` a `--fixtures` import writes.
pub const FIXTURE_NS: &str = "fixture:";
/// Every table with an `import_key`. Child rows (skills, links, joins) hang off these.
const KEYED_TABLES: [&str; 9] = [
    "profile",
    "contact_channel",
    "social_profiles",
    "experiences",
    "education",
    "skill_groups",
    "projects",
    "resumes",
    "media_assets",
];
const VERSION: u64 = 1;
/// Résumés carry no rights field in 003; the owner's own document.
const RESUME_RIGHTS: &str = "Owner's own résumé";

const USAGE: &str = "usage: api portfolio import <export.json> [--assets <dir>] [--dry-run] [--fixtures] [--confirm-real-import]";

// ------------------------------------------------------------------------------ export format

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Export {
    pub version: u64,
    #[serde(default)]
    pub types: Types,
    #[serde(default)]
    pub assets: Vec<Asset>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Types {
    pub profile: Vec<Entry>,
    pub contact: Vec<Entry>,
    pub social: Vec<Entry>,
    pub experience: Vec<Entry>,
    pub education: Vec<Entry>,
    pub skills: Vec<Entry>,
    pub projects: Vec<Entry>,
    pub resumes: Vec<Entry>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub import_key: String,
    #[serde(default)]
    pub approved: bool,
    pub item: Value,
}

#[derive(Debug, Deserialize)]
pub struct Asset {
    pub root: String,
    pub file: String,
    pub format: String,
    pub kind: String,
    #[serde(default)]
    pub approved: bool,
}

// ------------------------------------------------------------------------------ options, report

#[derive(Debug, Clone)]
pub struct Options {
    pub export: PathBuf,
    pub assets: Option<PathBuf>,
    pub dry_run: bool,
    pub fixtures: bool,
    /// `APP_ENV == "test"`, read by the caller.
    pub app_env_test: bool,
    /// `--confirm-real-import` was given.
    pub confirmed: bool,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Counts {
    pub published: usize,
    pub drafted: usize,
    /// Approved, but publish validation failed: imported as a draft with `attention`.
    pub drafted_with_problems: usize,
    /// The `import_key` exists: never updated.
    pub skipped: usize,
    /// Exists without the key (made in the workspace): untouched.
    pub conflicts: usize,
    pub failed: usize,
}

impl Counts {
    pub fn created(&self) -> usize {
        self.published + self.drafted + self.drafted_with_problems
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct AssetCounts {
    pub imported: usize,
    /// The `import_key` exists: the earlier row is reused.
    pub reused: usize,
    pub svg_listed: usize,
    pub refused: usize,
}

#[derive(Debug, Default)]
pub struct Report {
    pub dry_run: bool,
    pub types: BTreeMap<&'static str, Counts>,
    pub assets: AssetCounts,
    /// One line per skipped, conflicting, refused or failed entry, and per unresolved reference.
    pub notes: Vec<String>,
}

impl Report {
    pub fn created(&self) -> usize {
        self.types.values().map(Counts::created).sum::<usize>() + self.assets.imported
    }

    pub fn render(&self) -> String {
        let mut out = String::new();
        if self.dry_run {
            out.push_str("dry run: nothing was written\n");
        }
        for (ty, c) in &self.types {
            out.push_str(&format!(
                "{ty}: {} created ({} published, {} draft, {} drafted with problems), {} skipped, {} conflicts, {} failed\n",
                c.created(),
                c.published,
                c.drafted,
                c.drafted_with_problems,
                c.skipped,
                c.conflicts,
                c.failed
            ));
        }
        let a = self.assets;
        out.push_str(&format!(
            "assets: {} imported, {} reused, {} SVG listed (not imported), {} refused\n",
            a.imported, a.reused, a.svg_listed, a.refused
        ));
        for n in &self.notes {
            out.push_str("  - ");
            out.push_str(n);
            out.push('\n');
        }
        out
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ImportError {
    #[error("export file invalid: {0}")]
    Invalid(String),
    #[error("--fixtures is allowed only when APP_ENV=test")]
    FixturesRefused,
    #[error(
        "refused: a real import writes to this database; run --dry-run first, then pass \
         --confirm-real-import (on the owner's stack this is an owner-approved step)"
    )]
    NotConfirmed,
    #[error(
        "refused: --fixtures, but the database holds {0} portfolio or media row(s) not created by \
         a fixture import; fixtures never mix with real content"
    )]
    RealData(i64),
    #[error("database: {0}")]
    Db(String),
    #[error("{0}")]
    Other(String),
}

impl ImportError {
    pub fn exit_code(&self) -> u8 {
        match self {
            Self::Invalid(_) => EXIT_INVALID,
            Self::FixturesRefused | Self::NotConfirmed | Self::RealData(_) => EXIT_REFUSED,
            Self::Db(_) | Self::Other(_) => 1,
        }
    }
}

fn db_err(e: sqlx::Error) -> ImportError {
    ImportError::Db(crate::core::db::error_kind(&e).to_owned())
}

/// The guards that need no database, in the order the CLI reports them.
pub fn check_intent(opts: &Options) -> Result<(), ImportError> {
    if opts.fixtures && !opts.app_env_test {
        return Err(ImportError::FixturesRefused);
    }
    if !opts.fixtures && !opts.dry_run && !opts.confirmed {
        return Err(ImportError::NotConfirmed);
    }
    Ok(())
}

/// Portfolio and media rows a fixture import did not create (no key, or a key outside
/// [`FIXTURE_NS`]).
async fn real_rows(conn: &mut PgConnection) -> Result<i64, ImportError> {
    let sql = KEYED_TABLES
        .iter()
        .map(|t| {
            format!(
                "SELECT count(*) AS n FROM {t} \
                 WHERE import_key IS NULL OR NOT starts_with(import_key, '{FIXTURE_NS}')"
            )
        })
        .collect::<Vec<_>>()
        .join(" UNION ALL ");
    sqlx::query_scalar::<_, i64>(AssertSqlSafe(format!(
        "SELECT coalesce(sum(n), 0)::bigint FROM ({sql}) c"
    )))
    .fetch_one(conn)
    .await
    .map_err(db_err)
}

// ------------------------------------------------------------------------------ CLI

fn parse_args(args: &[String]) -> Option<Options> {
    let mut export = None;
    let mut assets = None;
    let (mut dry_run, mut fixtures, mut confirmed) = (false, false, false);
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--assets" => assets = Some(PathBuf::from(it.next()?)),
            "--dry-run" => dry_run = true,
            "--fixtures" => fixtures = true,
            CONFIRM_FLAG => confirmed = true,
            s if s.starts_with("--") => return None,
            s if export.is_none() => export = Some(PathBuf::from(s)),
            _ => return None,
        }
    }
    Some(Options {
        export: export?,
        assets,
        dry_run,
        fixtures,
        app_env_test: std::env::var("APP_ENV").is_ok_and(|v| v.trim() == "test"),
        confirmed,
    })
}

/// `api portfolio …`. `args` starts after `portfolio`.
pub async fn cli(args: &[String]) -> ExitCode {
    let Some(("import", rest)) = args.split_first().map(|(c, r)| (c.as_str(), r)) else {
        eprintln!("{USAGE}");
        return ExitCode::from(EXIT_INVALID);
    };
    let Some(opts) = parse_args(rest) else {
        eprintln!("{USAGE}");
        return ExitCode::from(EXIT_INVALID);
    };
    // Intent guards run before any connection; the real-data guard of --fixtures runs in `run`.
    if let Err(e) = check_intent(&opts) {
        eprintln!("{e}");
        return ExitCode::from(e.exit_code());
    }
    let Ok(url) = std::env::var("DATABASE_URL") else {
        eprintln!("missing configuration: DATABASE_URL");
        return ExitCode::FAILURE;
    };
    if let Err(e) = read_export(&opts.export) {
        eprintln!("{e}");
        return ExitCode::from(e.exit_code());
    }
    let pool = match sqlx::postgres::PgPoolOptions::new()
        .max_connections(1)
        .acquire_timeout(std::time::Duration::from_secs(10))
        .connect(&url)
        .await
    {
        Ok(p) => p,
        Err(e) => {
            eprintln!("database unavailable ({})", crate::core::db::error_kind(&e));
            return ExitCode::FAILURE;
        }
    };
    let root = std::env::var("MEDIA_ROOT")
        .ok()
        .filter(|v| !v.trim().is_empty())
        .unwrap_or_else(|| crate::config::DEFAULT_MEDIA_ROOT.to_owned());
    let store: Arc<dyn MediaStore> = Arc::new(DiskStore::new(root));
    match run(&pool, store, &opts).await {
        Ok(report) => {
            print!("{}", report.render());
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{e}");
            ExitCode::from(e.exit_code())
        }
    }
}

// ------------------------------------------------------------------------------ the run

/// Reads and checks the export file.
pub fn read_export(path: &Path) -> Result<Export, ImportError> {
    let bytes = std::fs::read(path).map_err(|e| ImportError::Invalid(e.kind().to_string()))?;
    let export: Export =
        serde_json::from_slice(&bytes).map_err(|e| ImportError::Invalid(e.to_string()))?;
    if export.version != VERSION {
        return Err(ImportError::Invalid(format!(
            "version {} (expected {VERSION})",
            export.version
        )));
    }
    Ok(export)
}

/// One import. Applies every guard again, so library callers cannot skip them.
pub async fn run(
    pool: &PgPool,
    store: Arc<dyn MediaStore>,
    opts: &Options,
) -> Result<Report, ImportError> {
    check_intent(opts)?;
    let mut export = read_export(&opts.export)?;
    if opts.fixtures {
        // Every key a fixture import writes is in the fixture namespace (see `real_rows`).
        let t = &mut export.types;
        for e in [
            &mut t.profile,
            &mut t.contact,
            &mut t.social,
            &mut t.experience,
            &mut t.education,
            &mut t.skills,
            &mut t.projects,
            &mut t.resumes,
        ]
        .into_iter()
        .flatten()
        {
            e.import_key = format!("{FIXTURE_NS}{}", e.import_key);
        }
    }
    let mut report = Report {
        dry_run: opts.dry_run,
        ..Report::default()
    };
    let mut outer = pool.begin().await.map_err(db_err)?;
    sqlx::query("SET CONSTRAINTS ALL DEFERRED")
        .execute(&mut *outer)
        .await
        .map_err(db_err)?;
    if opts.fixtures {
        let n = real_rows(&mut outer).await?;
        if n > 0 {
            return Err(ImportError::RealData(n));
        }
    }

    let media_meta = media_metadata(&export.types);
    let mut ctx = Ctx {
        fixtures: opts.fixtures,
        assets: HashMap::new(),
        skills: skill_names(&export.types.skills),
    };
    let mut staged: Vec<(Uuid, Staged)> = Vec::new();
    let ingest = IngestPool::default();
    for a in &export.assets {
        import_asset(
            &mut outer,
            &store,
            &ingest,
            opts,
            a,
            &media_meta,
            &mut ctx,
            &mut staged,
            &mut report,
        )
        .await;
    }

    let t = &export.types;
    for (ty, entries) in [
        (Type::Profile, &t.profile),
        (Type::Contact, &t.contact),
        (Type::Social, &t.social),
        (Type::Skills, &t.skills),
        (Type::Projects, &t.projects),
        (Type::Experience, &t.experience),
        (Type::Education, &t.education),
        (Type::Resumes, &t.resumes),
    ] {
        report.types.entry(ty.name()).or_default();
        for e in entries {
            import_entry(&mut outer, &ctx, ty, e, &mut report).await?;
        }
    }

    let summary = Event::new(EventType::ContentImported, Outcome::Success).details(Details {
        count: i64::try_from(report.created()).ok(),
        trigger: Some(Trigger::Import),
        ..Details::default()
    });
    events::record(&mut *outer, &summary)
        .await
        .map_err(db_err)?;

    if opts.dry_run {
        outer.rollback().await.map_err(db_err)?;
        return Ok(report);
    }
    outer.commit().await.map_err(db_err)?;
    // Files after the rows, as for uploads; a failure removes the row that would point at nothing.
    for (id, s) in staged {
        let st = store.clone();
        let done = tokio::task::spawn_blocking(move || st.commit(s)).await;
        if !matches!(done, Ok(Ok(()))) {
            report.notes.push(format!(
                "asset {id}: files not committed; its row was removed"
            ));
            report.assets.imported -= 1;
            report.assets.refused += 1;
            let _ = sqlx::query("DELETE FROM media_assets WHERE id = $1")
                .bind(id)
                .execute(pool)
                .await;
        }
    }
    Ok(report)
}

struct Ctx {
    fixtures: bool,
    /// `<root>:<file>` → imported (or reused) asset id.
    assets: HashMap<String, Uuid>,
    /// 003 skill id → (skill group import key, skill name).
    skills: HashMap<String, (String, String)>,
}

impl Ctx {
    /// The key namespace of this run: [`FIXTURE_NS`] for `--fixtures`, none otherwise.
    fn ns(&self) -> &'static str {
        if self.fixtures { FIXTURE_NS } else { "" }
    }

    fn approved(&self, e: &Entry) -> bool {
        e.approved || (self.fixtures && e.item["status"] == "verified")
    }

    /// The asset id for a 003 media object, if it was imported.
    fn media(&self, m: &Value) -> Option<Uuid> {
        if is_fixture(m) && !self.fixtures {
            return None;
        }
        let file = m["file"].as_str()?;
        self.assets.get(&asset_ref(file)).copied()
    }
}

fn is_fixture(v: &Value) -> bool {
    v["fixture"] == true
}

/// `local/a.png` → `local:a.png`; `images/b.png` → `content:images/b.png` (export.ts roots).
fn asset_ref(file: &str) -> String {
    match file.strip_prefix("local/") {
        Some(rel) => format!("local:{rel}"),
        None => format!("content:{file}"),
    }
}

/// Media objects by `<root>:<file>`, for the asset rows' alt text, caption and rights.
fn media_metadata(t: &Types) -> HashMap<String, Value> {
    let mut out = HashMap::new();
    let mut add = |m: &Value| {
        if let Some(f) = m["file"].as_str() {
            out.entry(asset_ref(f)).or_insert_with(|| m.clone());
        }
    };
    for e in &t.profile {
        add(&e.item["portrait"]);
        add(&e.item["shareImage"]);
    }
    for e in &t.projects {
        let cs = &e.item["caseStudy"];
        for m in list(&cs["architecture"]["diagrams"]) {
            add(m);
        }
        for m in list(&cs["screenshots"]) {
            add(m);
        }
    }
    out
}

fn skill_names(groups: &[Entry]) -> HashMap<String, (String, String)> {
    let mut out = HashMap::new();
    for g in groups {
        for s in list(&g.item["skills"]) {
            if let (Some(id), Some(name)) = (s["id"].as_str(), s["name"].as_str()) {
                out.insert(id.to_owned(), (g.import_key.clone(), name.to_owned()));
            }
        }
    }
    out
}

fn list(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}

// ------------------------------------------------------------------------------ assets

/// `<root>/<file>` below `--assets`, or `None` for an unknown root or a path that leaves it.
fn asset_path(dir: &Path, a: &Asset) -> Option<PathBuf> {
    let root = match a.root.as_str() {
        "content" => "content",
        "local" => "local",
        _ => return None,
    };
    let rel = Path::new(&a.file);
    if a.file.is_empty() || !rel.components().all(|c| matches!(c, Component::Normal(_))) {
        return None;
    }
    Some(dir.join(root).join(rel))
}

/// Security review N7: `Some(why)` when `path` (below `dir`) is not a plain file reached without
/// symlinks. Every component from `dir/<root>` down to the file is checked with `lstat`, so a
/// symlink anywhere under the assets directory cannot pull in a file from outside it. (`dir`
/// itself, the operator's `--assets`, may be a symlink.)
fn not_a_plain_file(dir: &Path, path: &Path) -> Option<String> {
    let rel = path.strip_prefix(dir).ok()?;
    let mut at = dir.to_path_buf();
    for c in rel.components() {
        at.push(c);
        match std::fs::symlink_metadata(&at) {
            Ok(m) if m.file_type().is_symlink() => return Some("symlink".into()),
            Ok(_) => {}
            Err(e) => return Some(format!("file: {}", e.kind())),
        }
    }
    match std::fs::symlink_metadata(path) {
        Ok(m) if m.is_file() => None,
        Ok(_) => Some("not a file".into()),
        Err(e) => Some(format!("file: {}", e.kind())),
    }
}

#[allow(clippy::too_many_arguments)]
async fn import_asset(
    outer: &mut PgConnection,
    store: &Arc<dyn MediaStore>,
    ingest: &IngestPool,
    opts: &Options,
    a: &Asset,
    meta: &HashMap<String, Value>,
    ctx: &mut Ctx,
    staged: &mut Vec<(Uuid, Staged)>,
    report: &mut Report,
) {
    let key = format!("{}asset:{}:{}", ctx.ns(), a.root, a.file);
    let reference = format!("{}:{}", a.root, a.file);
    let refuse = |report: &mut Report, why: String| {
        report.assets.refused += 1;
        report.notes.push(format!("{key}: refused ({why})"));
    };
    if a.format.eq_ignore_ascii_case("svg") {
        report.assets.svg_listed += 1;
        report.notes.push(format!(
            "{key}: SVG listed, not imported; upload a PNG or WebP export instead"
        ));
        return;
    }
    match sqlx::query_scalar::<_, Uuid>("SELECT id FROM media_assets WHERE import_key = $1")
        .bind(&key)
        .fetch_optional(&mut *outer)
        .await
    {
        Ok(Some(id)) => {
            ctx.assets.insert(reference, id);
            report.assets.reused += 1;
            return;
        }
        Ok(None) => {}
        Err(e) => return refuse(report, crate::core::db::error_kind(&e).to_owned()),
    }
    let m = meta.get(&reference).cloned().unwrap_or(Value::Null);
    if is_fixture(&m) && !opts.fixtures {
        return refuse(report, "fixture".into());
    }
    let Some(dir) = &opts.assets else {
        return refuse(report, "no --assets directory".into());
    };
    let Some(path) = asset_path(dir, a) else {
        return refuse(report, "unsafe path".into());
    };
    if let Some(why) = not_a_plain_file(dir, &path) {
        return refuse(report, why);
    }
    let bytes = match tokio::fs::read(&path).await {
        Ok(b) => b,
        Err(e) => return refuse(report, format!("file: {}", e.kind())),
    };
    // The upload path: the same permit pool and ingest (sniff, re-encode, strip, PDF checks).
    let ingested = match ingest.try_acquire() {
        Ok(permit) => match permit.ingest(bytes).await {
            Ok(i) => Arc::new(i),
            Err(reason) => return refuse(report, reason.as_str().into()),
        },
        Err(_) => return refuse(report, "busy".into()),
    };
    let want = if a.kind == "resume" {
        IngestKind::Document
    } else {
        IngestKind::Image
    };
    if ingested.kind != want {
        return refuse(report, "type".into());
    }

    let id = Uuid::new_v4();
    let files = if opts.dry_run {
        None
    } else {
        let st = store.clone();
        let ing = ingested.clone();
        match tokio::task::spawn_blocking(move || st.stage(id, &ing)).await {
            Ok(Ok(s)) => Some(s),
            _ => return refuse(report, "files not staged".into()),
        }
    };
    let approved = a.approved || opts.fixtures;
    match asset_row(outer, id, &key, a, &m, &ingested, approved).await {
        Ok(()) => {
            ctx.assets.insert(reference, id);
            report.assets.imported += 1;
            if let Some(s) = files {
                staged.push((id, s));
            }
        }
        // Dropping `files` removes the staged directory: no row, no file.
        Err(why) => refuse(report, why),
    }
}

async fn asset_row(
    outer: &mut PgConnection,
    id: Uuid,
    key: &str,
    a: &Asset,
    m: &Value,
    ingested: &Ingested,
    approved: bool,
) -> Result<(), String> {
    let mut sp = outer.begin().await.map_err(|e| e.to_string())?;
    let base = a.file.rsplit('/').next().unwrap_or(&a.file);
    let name = if ingested.kind == IngestKind::Document {
        pdf_download_name(base)
    } else {
        sanitize_name(base)
    };
    let (alt_en, alt_vi) = text(&m["alt"]);
    let (cap_en, cap_vi) = text(&m["caption"]);
    let rights = m["rights"]
        .as_str()
        .filter(|r| !r.trim().is_empty())
        .unwrap_or(RESUME_RIGHTS)
        .to_owned();
    insert_asset(
        &mut sp,
        id,
        ingested,
        &NewAsset {
            original_name: &name,
            alt_en: alt_en.as_deref(),
            alt_vi: alt_vi.as_deref(),
            decorative: m["decorative"] == true && ingested.kind == IngestKind::Image,
            caption_en: cap_en.as_deref(),
            caption_vi: cap_vi.as_deref(),
            rights: &rights,
            import_key: Some(key),
        },
    )
    .await
    .map_err(sql_why)?;
    if approved {
        let problems = validation::media(&mut sp, id).await.map_err(sql_why)?;
        settle(&mut sp, "media_assets", Some(id), &problems).await?;
        if problems.is_empty() {
            published_event(&mut sp, ContentKind::Media, id).await?;
        }
    }
    events::record(
        &mut *sp,
        &Event::new(EventType::MediaUploaded, Outcome::Success).details(Details {
            kind: Some(ContentKind::Media),
            id: Some(id),
            trigger: Some(Trigger::Import),
            ..Details::default()
        }),
    )
    .await
    .map_err(sql_why)?;
    sp.commit().await.map_err(sql_why)
}

// ------------------------------------------------------------------------------ entries

#[derive(Debug, Clone, Copy)]
enum Type {
    Profile,
    Contact,
    Social,
    Experience,
    Education,
    Skills,
    Projects,
    Resumes,
}

impl Type {
    fn name(self) -> &'static str {
        match self {
            Self::Profile => "profile",
            Self::Contact => "contact",
            Self::Social => "social",
            Self::Experience => "experience",
            Self::Education => "education",
            Self::Skills => "skills",
            Self::Projects => "projects",
            Self::Resumes => "resumes",
        }
    }

    fn kind(self) -> ContentKind {
        match self {
            Self::Profile => ContentKind::Profile,
            Self::Contact => ContentKind::ContactChannel,
            Self::Social => ContentKind::SocialProfile,
            Self::Experience => ContentKind::Experience,
            Self::Education => ContentKind::Education,
            Self::Skills => ContentKind::SkillGroup,
            Self::Projects => ContentKind::Project,
            Self::Resumes => ContentKind::Resume,
        }
    }

    fn table(self) -> &'static str {
        match self {
            Self::Profile => "profile",
            Self::Contact => "contact_channel",
            Self::Social => "social_profiles",
            Self::Experience => "experiences",
            Self::Education => "education",
            Self::Skills => "skill_groups",
            Self::Projects => "projects",
            Self::Resumes => "resumes",
        }
    }

    fn singleton(self) -> bool {
        matches!(self, Self::Profile | Self::Contact)
    }
}

enum Fail {
    Conflict(String),
    Error(String),
}

impl From<sqlx::Error> for Fail {
    fn from(e: sqlx::Error) -> Self {
        Self::Error(sql_why(e))
    }
}

impl From<ApiError> for Fail {
    fn from(e: ApiError) -> Self {
        Self::Error(e.to_string())
    }
}

/// A database error without values: the SQLSTATE and constraint, if any.
fn sql_why(e: sqlx::Error) -> String {
    match &e {
        sqlx::Error::Database(d) => format!(
            "database {} {}",
            d.code().unwrap_or_default(),
            d.constraint().unwrap_or_default()
        )
        .trim_end()
        .to_owned(),
        _ => crate::core::db::error_kind(&e).to_owned(),
    }
}

async fn import_entry(
    outer: &mut PgConnection,
    ctx: &Ctx,
    ty: Type,
    e: &Entry,
    report: &mut Report,
) -> Result<(), ImportError> {
    let key = &e.import_key;
    let note = |report: &mut Report, s: String| report.notes.push(format!("{key}: {s}"));
    if is_fixture(&e.item) && !ctx.fixtures {
        report.types.entry(ty.name()).or_default().failed += 1;
        note(report, "refused (fixture outside --fixtures)".into());
        return Ok(());
    }
    let exists = sqlx::query_scalar::<_, i32>(AssertSqlSafe(format!(
        "SELECT 1 FROM {} WHERE import_key = $1",
        ty.table()
    )))
    .bind(key)
    .fetch_optional(&mut *outer)
    .await
    .map_err(db_err)?;
    if exists.is_some() {
        report.types.entry(ty.name()).or_default().skipped += 1;
        note(report, "skipped (already imported; never updated)".into());
        return Ok(());
    }

    let mut sp = outer.begin().await.map_err(db_err)?;
    let mut refs_notes = Vec::new();
    let outcome = match insert(&mut sp, ctx, ty, e, &mut refs_notes).await {
        Ok(id) => finish(&mut sp, ctx, ty, e, id).await,
        Err(f) => Err(f),
    };
    let c = report.types.entry(ty.name()).or_default();
    match outcome {
        Ok(Settled::Published) => c.published += 1,
        Ok(Settled::Drafted) => c.drafted += 1,
        Ok(Settled::Problems(n)) => {
            c.drafted_with_problems += 1;
            refs_notes.push(format!(
                "imported as a draft: {n} publish problem(s) in attention"
            ));
        }
        Err(Fail::Conflict(why)) => {
            c.conflicts += 1;
            sp.rollback().await.map_err(db_err)?;
            note(report, format!("conflict ({why}); left untouched"));
            return Ok(());
        }
        Err(Fail::Error(why)) => {
            c.failed += 1;
            sp.rollback().await.map_err(db_err)?;
            note(report, format!("failed ({why}); nothing written"));
            return Ok(());
        }
    }
    sp.commit().await.map_err(db_err)?;
    for n in refs_notes {
        note(report, n);
    }
    Ok(())
}

enum Settled {
    Published,
    Drafted,
    Problems(usize),
}

/// Approved entries: publish when valid, else keep the draft with the problems in `attention`.
async fn finish(
    conn: &mut PgConnection,
    ctx: &Ctx,
    ty: Type,
    e: &Entry,
    id: Uuid,
) -> Result<Settled, Fail> {
    if !ctx.approved(e) {
        return Ok(Settled::Drafted);
    }
    let problems = validation::validate(conn, ty.kind(), id).await?;
    let row = (!ty.singleton()).then_some(id);
    settle(conn, ty.table(), row, &problems)
        .await
        .map_err(Fail::Error)?;
    if !problems.is_empty() {
        return Ok(Settled::Problems(problems.len()));
    }
    published_event(conn, ty.kind(), id)
        .await
        .map_err(Fail::Error)?;
    Ok(Settled::Published)
}

/// Published/public when `problems` is empty, otherwise `attention = problems`. `id` is `None`
/// for a singleton (row 1).
async fn settle(
    conn: &mut PgConnection,
    table: &str,
    id: Option<Uuid>,
    problems: &[FieldProblem],
) -> Result<(), String> {
    let filter = if id.is_some() {
        "id = $1"
    } else {
        "id = 1 AND $1::uuid IS NULL"
    };
    let sql = if problems.is_empty() {
        format!(
            "UPDATE {table} SET state = 'published', visibility = 'public', published_at = now() \
             WHERE {filter}"
        )
    } else {
        format!("UPDATE {table} SET attention = ($2::text)::jsonb WHERE {filter}")
    };
    let attention = serde_json::to_string(problems).unwrap_or_else(|_| "[]".into());
    sqlx::query(AssertSqlSafe(sql))
        .bind(id)
        .bind(attention)
        .execute(conn)
        .await
        .map(|_| ())
        .map_err(sql_why)
}

async fn published_event(
    conn: &mut PgConnection,
    kind: ContentKind,
    id: Uuid,
) -> Result<(), String> {
    events::record(
        conn,
        &Event::new(EventType::ContentPublished, Outcome::Success).details(Details {
            kind: Some(kind),
            id: Some(id),
            trigger: Some(Trigger::Import),
            ..Details::default()
        }),
    )
    .await
    .map_err(sql_why)
}

// ------------------------------------------------------------------------------ field mapping

/// `{en, vi}` → the two columns (blank is absent).
fn text(v: &Value) -> (Option<String>, Option<String>) {
    let one = |l: &str| {
        v[l].as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
    };
    (one("en"), one("vi"))
}

/// `[{en, vi}, …]` → the two arrays.
fn texts(v: &Value) -> (Vec<String>, Vec<String>) {
    let (mut en, mut vi) = (Vec::new(), Vec::new());
    for t in list(v) {
        let (e, i) = text(t);
        en.extend(e);
        vi.extend(i);
    }
    (en, vi)
}

fn omitted(item: &Value) -> Vec<String> {
    list(&item["omit"])
        .iter()
        .filter_map(|l| l.as_str().map(str::to_owned))
        .collect()
}

/// `YYYY-MM` → the first of that month; `present` or absent → `None`.
fn month(v: &Value) -> Result<Option<Date>, Fail> {
    let Some(s) = v.as_str().filter(|s| *s != "present") else {
        return Ok(None);
    };
    let bad = || Fail::Error(format!("month `{s}` is not YYYY-MM"));
    let (y, m) = s.split_once('-').ok_or_else(bad)?;
    let y: i32 = y.parse().map_err(|_| bad())?;
    let m: u8 = m.parse().map_err(|_| bad())?;
    let m = Month::try_from(m).map_err(|_| bad())?;
    Date::from_calendar_date(y, m, 1)
        .map(Some)
        .map_err(|_| bad())
}

/// `YYYY-MM-DD` → a date; absent → `None`.
fn day(v: &Value) -> Result<Option<Date>, Fail> {
    let Some(s) = v.as_str() else {
        return Ok(None);
    };
    let fmt = time::macros::format_description!("[year]-[month]-[day]");
    Date::parse(s, fmt)
        .map(Some)
        .map_err(|_| Fail::Error(format!("date `{s}` is not YYYY-MM-DD")))
}

fn str_of<'a>(v: &'a Value, field: &str) -> Result<&'a str, Fail> {
    v[field]
        .as_str()
        .ok_or_else(|| Fail::Error(format!("`{field}` missing")))
}

/// Appends after existing rows, so imported items never take a position the owner chose.
fn next_position(table: &str) -> String {
    format!("(SELECT coalesce(max(position) + 1, 0) FROM {table})")
}

async fn insert(
    conn: &mut PgConnection,
    ctx: &Ctx,
    ty: Type,
    e: &Entry,
    notes: &mut Vec<String>,
) -> Result<Uuid, Fail> {
    let i = &e.item;
    let key = e.import_key.as_str();
    let om = omitted(i);
    match ty {
        Type::Profile => {
            let (name_en, name_vi) = text(&i["name"]);
            let (role_en, role_vi) = text(&i["role"]);
            let (pos_en, pos_vi) = text(&i["positioning"]);
            let (bs_en, bs_vi) = text(&i["bioShort"]);
            let (bl_en, bl_vi) = texts(&i["bioLong"]);
            let (loc_en, loc_vi) = text(&i["location"]);
            let (av_en, av_vi) = text(&i["availability"]);
            let portrait = media_ref(ctx, &i["portrait"], "portrait", notes);
            let share = media_ref(ctx, &i["shareImage"], "shareImage", notes);
            let done = sqlx::query(
                "INSERT INTO profile (id, name_en, name_vi, role_en, role_vi, positioning_en,
                   positioning_vi, bio_short_en, bio_short_vi, bio_long_en, bio_long_vi,
                   location_en, location_vi, availability_en, availability_vi, name_confirmed,
                   portrait_id, share_image_id, import_key, omitted_locales)
                 VALUES (1, $1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15,
                   $16, $17, $18, $19)
                 ON CONFLICT (id) DO NOTHING",
            )
            .bind(name_en)
            .bind(name_vi)
            .bind(role_en)
            .bind(role_vi)
            .bind(pos_en)
            .bind(pos_vi)
            .bind(bs_en)
            .bind(bs_vi)
            .bind(bl_en)
            .bind(bl_vi)
            .bind(loc_en)
            .bind(loc_vi)
            .bind(av_en)
            .bind(av_vi)
            .bind(i["nameConfirmed"] == true)
            .bind(portrait)
            .bind(share)
            .bind(key)
            .bind(&om)
            .execute(&mut *conn)
            .await?;
            if done.rows_affected() == 0 {
                return Err(Fail::Conflict("a profile exists in the workspace".into()));
            }
            let refs: Vec<usage::Ref> = [(portrait, "portrait"), (share, "shareImage")]
                .into_iter()
                .filter_map(|(m, f)| m.map(|m| (m, f.to_owned())))
                .collect();
            usage::sync(conn, ContentKind::Profile, SINGLETON_OWNER, &refs).await?;
            Ok(SINGLETON_OWNER)
        }
        Type::Contact => {
            let (rt_en, rt_vi) = text(&i["responseTime"]);
            let done = sqlx::query(
                "INSERT INTO contact_channel (id, address, response_time_en, response_time_vi,
                   import_key, omitted_locales)
                 VALUES (1, $1, $2, $3, $4, $5) ON CONFLICT (id) DO NOTHING",
            )
            .bind(i["address"].as_str())
            .bind(rt_en)
            .bind(rt_vi)
            .bind(key)
            .bind(&om)
            .execute(&mut *conn)
            .await?;
            if done.rows_affected() == 0 {
                return Err(Fail::Conflict(
                    "a contact channel exists in the workspace".into(),
                ));
            }
            Ok(SINGLETON_OWNER)
        }
        Type::Social => {
            let id = Uuid::new_v4();
            let link = &i["link"];
            let (label_en, label_vi) = text(&link["label"]);
            sqlx::query(AssertSqlSafe(format!(
                "INSERT INTO social_profiles (id, platform, url, label_en, label_vi, verified,
                   checked_on, position, import_key, omitted_locales)
                 VALUES ($1, $2::text::social_platform, $3, $4, $5, $6, $7, {}, $8, $9)",
                next_position("social_profiles")
            )))
            .bind(id)
            .bind(str_of(i, "platform")?)
            .bind(str_of(link, "url")?)
            .bind(label_en)
            .bind(label_vi)
            .bind(link["verified"] == true)
            .bind(day(&link["checkedOn"])?)
            .bind(key)
            .bind(&om)
            .execute(&mut *conn)
            .await?;
            Ok(id)
        }
        Type::Skills => {
            let id = Uuid::new_v4();
            let (area_en, area_vi) = text(&i["area"]);
            sqlx::query(AssertSqlSafe(format!(
                "INSERT INTO skill_groups (id, area_en, area_vi, position, import_key,
                   omitted_locales) VALUES ($1, $2, $3, {}, $4, $5)",
                next_position("skill_groups")
            )))
            .bind(id)
            .bind(area_en)
            .bind(area_vi)
            .bind(key)
            .bind(&om)
            .execute(&mut *conn)
            .await?;
            for (pos, s) in list(&i["skills"]).iter().enumerate() {
                sqlx::query(
                    "INSERT INTO skills (id, group_id, name, position) VALUES ($1, $2, $3, $4)",
                )
                .bind(Uuid::new_v4())
                .bind(id)
                .bind(str_of(s, "name")?)
                .bind(i32::try_from(pos).unwrap_or(i32::MAX))
                .execute(&mut *conn)
                .await?;
            }
            Ok(id)
        }
        Type::Projects => {
            let slug = str_of(i, "slug")?;
            let taken = sqlx::query_scalar::<_, i32>("SELECT 1 FROM projects WHERE slug = $1")
                .bind(slug)
                .fetch_optional(&mut *conn)
                .await?;
            if taken.is_some() {
                return Err(Fail::Conflict(format!(
                    "slug `{slug}` exists in the workspace"
                )));
            }
            let mut featured = i["featured"].as_i64().and_then(|f| i16::try_from(f).ok());
            if let Some(f) = featured {
                let held =
                    sqlx::query_scalar::<_, i32>("SELECT 1 FROM projects WHERE featured = $1")
                        .bind(f)
                        .fetch_optional(&mut *conn)
                        .await?;
                if held.is_some() {
                    notes.push(format!(
                        "featured {f} is held by another project; imported unfeatured"
                    ));
                    featured = None;
                }
            }
            let (cs, refs) = case_study(ctx, &i["caseStudy"], notes);
            let id = Uuid::new_v4();
            let (t_en, t_vi) = text(&i["title"]);
            let (s_en, s_vi) = text(&i["summary"]);
            let (r_en, r_vi) = text(&i["role"]);
            let period = &i["period"];
            sqlx::query(AssertSqlSafe(format!(
                "INSERT INTO projects (id, slug, title_en, title_vi, summary_en, summary_vi,
                   role_en, role_vi, start_month, end_month, featured, case_study, position,
                   import_key, omitted_locales)
                 VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, ($12::text)::jsonb, {},
                   $13, $14)",
                next_position("projects")
            )))
            .bind(id)
            .bind(slug)
            .bind(t_en)
            .bind(t_vi)
            .bind(s_en)
            .bind(s_vi)
            .bind(r_en)
            .bind(r_vi)
            .bind(
                month(&period["start"])?
                    .ok_or_else(|| Fail::Error("`period.start` missing".into()))?,
            )
            .bind(month(&period["end"])?)
            .bind(featured)
            .bind(cs.map(|v| v.to_string()))
            .bind(key)
            .bind(&om)
            .execute(&mut *conn)
            .await?;
            for (pos, l) in list(&i["links"]).iter().enumerate() {
                let (le, lv) = text(&l["label"]);
                sqlx::query(
                    "INSERT INTO project_links (id, project_id, url, label_en, label_vi, verified,
                       checked_on, position) VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
                )
                .bind(Uuid::new_v4())
                .bind(id)
                .bind(str_of(l, "url")?)
                .bind(le)
                .bind(lv)
                .bind(l["verified"] == true)
                .bind(day(&l["checkedOn"])?)
                .bind(i32::try_from(pos).unwrap_or(i32::MAX))
                .execute(&mut *conn)
                .await?;
            }
            for skill in skills(conn, ctx, &i["technologies"], notes).await? {
                sqlx::query("INSERT INTO project_skills (project_id, skill_id) VALUES ($1, $2) ON CONFLICT DO NOTHING")
                    .bind(id)
                    .bind(skill)
                    .execute(&mut *conn)
                    .await?;
            }
            usage::sync(conn, ContentKind::Project, id, &refs).await?;
            Ok(id)
        }
        Type::Experience => {
            let id = Uuid::new_v4();
            let (o_en, o_vi) = text(&i["organization"]);
            let (t_en, t_vi) = text(&i["title"]);
            let (l_en, l_vi) = text(&i["location"]);
            let (c_en, c_vi) = texts(&i["contributions"]);
            let period = &i["period"];
            sqlx::query(AssertSqlSafe(format!(
                "INSERT INTO experiences (id, organization_en, organization_vi, title_en, title_vi,
                   kind, start_month, end_month, location_en, location_vi, remote,
                   contributions_en, contributions_vi, position, import_key, omitted_locales)
                 VALUES ($1, $2, $3, $4, $5, $6::text::experience_kind, $7, $8, $9, $10, $11,
                   $12, $13, {}, $14, $15)",
                next_position("experiences")
            )))
            .bind(id)
            .bind(o_en)
            .bind(o_vi)
            .bind(t_en)
            .bind(t_vi)
            .bind(str_of(i, "type")?)
            .bind(
                month(&period["start"])?
                    .ok_or_else(|| Fail::Error("`period.start` missing".into()))?,
            )
            .bind(month(&period["end"])?)
            .bind(l_en)
            .bind(l_vi)
            .bind(i["remote"] == true)
            .bind(c_en)
            .bind(c_vi)
            .bind(key)
            .bind(&om)
            .execute(&mut *conn)
            .await?;
            for skill in skills(conn, ctx, &i["skills"], notes).await? {
                sqlx::query("INSERT INTO experience_skills (experience_id, skill_id) VALUES ($1, $2) ON CONFLICT DO NOTHING")
                    .bind(id)
                    .bind(skill)
                    .execute(&mut *conn)
                    .await?;
            }
            for slug in list(&i["projects"]).iter().filter_map(Value::as_str) {
                let project = sqlx::query_scalar::<_, Uuid>(
                    "SELECT id FROM projects WHERE import_key = $1 OR slug = $2 LIMIT 1",
                )
                .bind(format!("{}projects:{slug}", ctx.ns()))
                .bind(slug)
                .fetch_optional(&mut *conn)
                .await?;
                match project {
                    Some(p) => {
                        sqlx::query("INSERT INTO experience_projects (experience_id, project_id) VALUES ($1, $2) ON CONFLICT DO NOTHING")
                            .bind(id)
                            .bind(p)
                            .execute(&mut *conn)
                            .await?;
                    }
                    None => notes.push(format!("project `{slug}` not found; link left out")),
                }
            }
            Ok(id)
        }
        Type::Education => {
            let id = Uuid::new_v4();
            let (in_en, in_vi) = text(&i["institution"]);
            let (q_en, q_vi) = text(&i["qualification"]);
            let (f_en, f_vi) = text(&i["field"]);
            let (n_en, n_vi) = text(&i["notes"]);
            let period = &i["period"];
            sqlx::query(AssertSqlSafe(format!(
                "INSERT INTO education (id, institution_en, institution_vi, qualification_en,
                   qualification_vi, field_en, field_vi, start_month, end_month, notes_en,
                   notes_vi, position, import_key, omitted_locales)
                 VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, {}, $12, $13)",
                next_position("education")
            )))
            .bind(id)
            .bind(in_en)
            .bind(in_vi)
            .bind(q_en)
            .bind(q_vi)
            .bind(f_en)
            .bind(f_vi)
            .bind(
                month(&period["start"])?
                    .ok_or_else(|| Fail::Error("`period.start` missing".into()))?,
            )
            .bind(month(&period["end"])?)
            .bind(n_en)
            .bind(n_vi)
            .bind(key)
            .bind(&om)
            .execute(&mut *conn)
            .await?;
            Ok(id)
        }
        Type::Resumes => {
            let locale = str_of(i, "locale")?;
            let taken = sqlx::query_scalar::<_, i32>("SELECT 1 FROM resumes WHERE locale = $1")
                .bind(locale)
                .fetch_optional(&mut *conn)
                .await?;
            if taken.is_some() {
                return Err(Fail::Conflict(format!(
                    "a {locale} résumé exists in the workspace"
                )));
            }
            let file = str_of(i, "file")?;
            let media = ctx
                .assets
                .get(&asset_ref(file))
                .copied()
                .ok_or_else(|| Fail::Error("its PDF was not imported".into()))?;
            usage::require_kind(conn, &[media], "document").await?;
            let id = Uuid::new_v4();
            sqlx::query(
                "INSERT INTO resumes (id, locale, media_id, updated_on, filename, import_key)
                 VALUES ($1, $2, $3, $4, $5, $6)",
            )
            .bind(id)
            .bind(locale)
            .bind(media)
            .bind(day(&i["updatedOn"])?.ok_or_else(|| Fail::Error("`updatedOn` missing".into()))?)
            .bind(pdf_download_name(str_of(i, "filename")?))
            .bind(key)
            .execute(&mut *conn)
            .await?;
            usage::sync(conn, ContentKind::Resume, id, &[(media, "media".into())]).await?;
            Ok(id)
        }
    }
}

fn media_ref(ctx: &Ctx, m: &Value, field: &str, notes: &mut Vec<String>) -> Option<Uuid> {
    if m.is_null() {
        return None;
    }
    let id = ctx.media(m);
    if id.is_none() {
        notes.push(format!("{field}: image not imported; left empty"));
    }
    id
}

/// The stored case study (as the owner API writes it) and its media references.
fn case_study(ctx: &Ctx, cs: &Value, notes: &mut Vec<String>) -> (Option<Value>, Vec<usage::Ref>) {
    if !cs.is_object() {
        return (None, Vec::new());
    }
    let mut refs = Vec::new();
    let mut ids = |items: &[Value], field: &str, refs: &mut Vec<usage::Ref>| -> Vec<Value> {
        let mut out = Vec::new();
        for m in items {
            match ctx.media(m) {
                Some(id) => {
                    refs.push((id, format!("{field}[{}]", out.len())));
                    out.push(json!(id));
                }
                None => notes.push(format!("{field}: an image was not imported; left out")),
            }
        }
        out
    };
    let pair = |v: &Value| {
        let (en, vi) = text(v);
        json!({"en": en, "vi": vi})
    };
    let arch = &cs["architecture"];
    let diagrams = ids(
        list(&arch["diagrams"]),
        "caseStudy.architecture.diagrams",
        &mut refs,
    );
    let screenshots = ids(list(&cs["screenshots"]), "caseStudy.screenshots", &mut refs);
    let mut out = serde_json::Map::new();
    if cs["overview"]["team"].is_object() {
        out.insert(
            "overview".into(),
            json!({"team": pair(&cs["overview"]["team"])}),
        );
    }
    out.insert(
        "context".into(),
        list(&cs["context"]).iter().map(pair).collect(),
    );
    if arch.is_object() {
        out.insert(
            "architecture".into(),
            json!({"text": list(&arch["text"]).iter().map(pair).collect::<Vec<_>>(), "diagrams": diagrams}),
        );
    }
    out.insert(
        "challenges".into(),
        list(&cs["challenges"])
            .iter()
            .map(|c| json!({"challenge": pair(&c["challenge"]), "solution": pair(&c["solution"])}))
            .collect(),
    );
    out.insert("screenshots".into(), Value::Array(screenshots));
    out.insert(
        "results".into(),
        list(&cs["results"])
            .iter()
            .map(|r| {
                // 003 `evidence` is a free-text private note (rule 5), sometimes a link: an https
                // link becomes the public evidence link, anything else the private note.
                let evidence = r["evidence"]
                    .as_str()
                    .map(str::trim)
                    .filter(|e| !e.is_empty());
                match evidence {
                    Some(e) if is_https_url(e) => {
                        json!({"text": pair(&r["text"]), "evidence_url": e})
                    }
                    e => json!({"text": pair(&r["text"]), "evidence_note": e}),
                }
            })
            .collect(),
    );
    // Absent keys stay absent rather than `null`, as the owner API stores them.
    for v in out.values_mut() {
        strip_nulls(v);
    }
    (Some(Value::Object(out)), refs)
}

fn strip_nulls(v: &mut Value) {
    match v {
        Value::Object(m) => {
            m.retain(|_, x| !x.is_null());
            m.values_mut().for_each(strip_nulls);
        }
        Value::Array(a) => a.iter_mut().for_each(strip_nulls),
        _ => {}
    }
}

/// Skill ids for 003 skill ids, through the imported groups (by import key and name).
async fn skills(
    conn: &mut PgConnection,
    ctx: &Ctx,
    ids: &Value,
    notes: &mut Vec<String>,
) -> Result<Vec<Uuid>, Fail> {
    let mut out = Vec::new();
    for sid in list(ids).iter().filter_map(Value::as_str) {
        let found = match ctx.skills.get(sid) {
            Some((group, name)) => {
                sqlx::query_scalar::<_, Uuid>(
                    "SELECT s.id FROM skills s JOIN skill_groups g ON g.id = s.group_id
                     WHERE g.import_key = $1 AND s.name = $2 ORDER BY s.position LIMIT 1",
                )
                .bind(group)
                .bind(name)
                .fetch_optional(&mut *conn)
                .await?
            }
            None => None,
        };
        match found {
            Some(id) => out.push(id),
            None => notes.push(format!("skill `{sid}` not found; left out")),
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn intent_guards_do_not_look_at_the_port() {
        let o = |dry_run, fixtures, app_env_test, confirmed| Options {
            export: PathBuf::new(),
            assets: None,
            dry_run,
            fixtures,
            app_env_test,
            confirmed,
        };
        let code = |o: Options| check_intent(&o).err().map(|e| e.exit_code());
        assert_eq!(code(o(true, false, false, false)), None); // dry run: always
        assert_eq!(code(o(false, false, false, false)), Some(EXIT_REFUSED)); // real, unconfirmed
        assert_eq!(code(o(false, false, false, true)), None);
        assert_eq!(code(o(false, true, false, false)), Some(EXIT_REFUSED)); // fixtures, no test env
        assert_eq!(code(o(true, true, false, true)), Some(EXIT_REFUSED));
        assert_eq!(code(o(false, true, true, false)), None); // fixtures in test: data check next
    }

    #[test]
    fn asset_paths_stay_below_the_assets_dir() {
        let a = |root: &str, file: &str| Asset {
            root: root.into(),
            file: file.into(),
            format: "png".into(),
            kind: "screenshot".into(),
            approved: true,
        };
        let d = Path::new("/a");
        assert_eq!(
            asset_path(d, &a("local", "x/y.png")),
            Some(PathBuf::from("/a/local/x/y.png"))
        );
        assert_eq!(asset_path(d, &a("content", "../etc/passwd")), None);
        assert_eq!(asset_path(d, &a("content", "/etc/passwd")), None);
        assert_eq!(asset_path(d, &a("other", "y.png")), None);
        assert_eq!(asset_ref("local/a.png"), "local:a.png");
        assert_eq!(asset_ref("images/a.png"), "content:images/a.png");
    }

    #[test]
    fn symlinks_below_the_assets_dir_are_refused() {
        use std::os::unix::fs::symlink;
        let base = std::env::temp_dir().join(format!("nnk-n7-{}", Uuid::new_v4()));
        let dir = base.join("assets");
        let outside = base.join("outside");
        std::fs::create_dir_all(dir.join("local/sub")).unwrap();
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::write(outside.join("secret.png"), b"x").unwrap();
        std::fs::write(dir.join("local/sub/ok.png"), b"x").unwrap();
        symlink(outside.join("secret.png"), dir.join("local/link.png")).unwrap();
        symlink(&outside, dir.join("local/linkdir")).unwrap();
        std::fs::create_dir(dir.join("local/dir.png")).unwrap();

        let check = |rel: &str| not_a_plain_file(&dir, &dir.join(rel));
        assert_eq!(check("local/sub/ok.png"), None);
        assert_eq!(check("local/link.png").as_deref(), Some("symlink"));
        assert_eq!(
            check("local/linkdir/secret.png").as_deref(),
            Some("symlink")
        );
        assert_eq!(check("local/dir.png").as_deref(), Some("not a file"));
        assert_eq!(
            check("local/missing.png").as_deref(),
            Some("file: entity not found")
        );
        // The --assets directory itself may be a symlink (the operator chose it).
        symlink(&dir, base.join("alias")).unwrap();
        let alias = base.join("alias");
        assert_eq!(
            not_a_plain_file(&alias, &alias.join("local/sub/ok.png")),
            None
        );
        std::fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn months_and_days_parse_strictly() {
        assert_eq!(
            month(&json!("2024-02")).ok().flatten(),
            Date::from_calendar_date(2024, Month::February, 1).ok()
        );
        assert!(month(&json!("present")).ok().flatten().is_none());
        assert!(month(&json!("2024-13")).is_err());
        assert!(day(&json!("2024-02-30")).is_err());
    }
}
