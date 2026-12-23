//! Feature 005 T013 (R2, FR-002): public read paths query only the `public_*` views.
//!
//! `portfolio/public.rs` and `media/serve.rs` must never name a base table — a mistake in a handler
//! then cannot read a draft, because the views do not contain one. This is a static check over the
//! source text: it looks at the table position of SQL (`FROM`, `JOIN`, `UPDATE`, `INTO`, `TABLE`,
//! `USING`) and at `public.<table>` qualifications, after removing comments.
//!
//! Until T029/T035 add those files the check passes explicitly (it says why on stdout); the
//! self-tests below always run so the checker itself cannot rot.

use std::path::{Path, PathBuf};

/// Base tables of data-model.md (§ Media, Publishing, Portfolio and the join tables).
/// `slug_history` is left out on purpose: it is a lookup of retired slugs, holds no content and
/// carries no state, and the public project route needs it for the 308 (FR-009).
const BASE_TABLES: &[&str] = &[
    "media_assets",
    "media_usages",
    "profile",
    "contact_channel",
    "social_profiles",
    "experiences",
    "education",
    "skill_groups",
    "skills",
    "projects",
    "project_links",
    "resumes",
    "experience_skills",
    "project_skills",
    "experience_projects",
];

/// Source files that serve public traffic. Each may also be a directory module (`public/`).
const PUBLIC_MODULES: &[&str] = &["src/features/portfolio/public", "src/features/media/serve"];

const TABLE_POSITION_KEYWORDS: &[&str] = &["from", "join", "update", "into", "table", "using"];

/// Removes `//` line comments and `/* */` blocks (string contents are kept: SQL lives there).
fn strip_comments(src: &str) -> String {
    let b = src.as_bytes();
    let mut out = String::with_capacity(src.len());
    let (mut i, mut in_str) = (0, false);
    while i < b.len() {
        let c = b[i] as char;
        if in_str {
            out.push(c);
            if c == '\\' && i + 1 < b.len() {
                out.push(b[i + 1] as char);
                i += 1;
            } else if c == '"' {
                in_str = false;
            }
        } else if c == '"' {
            in_str = true;
            out.push(c);
        } else if src[i..].starts_with("//") {
            while i < b.len() && b[i] != b'\n' {
                i += 1;
            }
            continue;
        } else if src[i..].starts_with("/*") {
            i += 2;
            while i + 1 < b.len() && !src[i..].starts_with("*/") {
                i += 1;
            }
            i += 2;
            continue;
        } else {
            out.push(c);
        }
        i += 1;
    }
    out
}

/// Lowercased words with the text separating each from the next.
fn tokens(src: &str) -> Vec<(String, String)> {
    let lower = src.to_ascii_lowercase();
    let is_word = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let mut out: Vec<(String, String)> = Vec::new();
    let mut rest = lower.as_str();
    while let Some(start) = rest.find(is_word) {
        rest = &rest[start..];
        let end = rest.find(|c: char| !is_word(c)).unwrap_or(rest.len());
        let word = rest[..end].to_owned();
        rest = &rest[end..];
        let sep_end = rest.find(is_word).unwrap_or(rest.len());
        out.push((word, rest[..sep_end].to_owned()));
        rest = &rest[sep_end..];
    }
    out
}

/// Every place `source` names a base table where SQL expects a table.
fn violations(source: &str) -> Vec<String> {
    let src = strip_comments(source);
    let t = tokens(&src);
    let mut found = Vec::new();
    let blank = |s: &str| s.chars().all(char::is_whitespace);
    for (i, pair) in t.windows(2).enumerate() {
        let (word, sep) = (&pair[0].0, &pair[0].1);
        let next = &pair[1].0;
        if !BASE_TABLES.contains(&next.as_str()) {
            continue;
        }
        // `FROM projects`, `JOIN\n  projects` — but not `String::from("projects")`.
        if TABLE_POSITION_KEYWORDS.contains(&word.as_str()) && !sep.is_empty() && blank(sep) {
            found.push(format!("`{} {next}`", word.to_uppercase()));
        }
        // `public.projects`
        if word == "public" && sep.trim() == "." {
            found.push(format!("`public.{next}`"));
        }
        // `FROM public_projects p, projects x`: a comma right before a table name, inside a
        // statement that already has a table list.
        if sep.trim() == "," && t[..=i].iter().rev().take(6).any(|(w, _)| w == "from") {
            found.push(format!("`, {next}` in a table list"));
        }
    }
    found.sort();
    found.dedup();
    found
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            rust_files(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs") {
            out.push(p);
        }
    }
}

/// `foo.rs` and, if present, every `.rs` below `foo/`.
fn module_files(root: &Path, module: &str) -> Vec<PathBuf> {
    let mut files = Vec::new();
    let file = root.join(format!("{module}.rs"));
    if file.is_file() {
        files.push(file);
    }
    rust_files(&root.join(module), &mut files);
    files
}

#[test]
fn public_modules_name_no_base_table() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut checked = 0;
    let mut problems = Vec::new();
    for module in PUBLIC_MODULES {
        let files = module_files(root, module);
        if files.is_empty() {
            println!(
                "check skipped for {module}: not written yet (T021/T035 add it); \
                 this test turns into a real check the moment the file exists"
            );
        }
        for f in files {
            checked += 1;
            let text = std::fs::read_to_string(&f).unwrap();
            for v in violations(&text) {
                problems.push(format!("{}: names base table {v}", f.display()));
            }
        }
    }
    println!("public_queries_use_views: {checked} source file(s) checked");
    assert!(
        problems.is_empty(),
        "public handlers must query only public_* views (R2):\n{}",
        problems.join("\n")
    );
}

// ---- the checker itself ----

#[test]
fn it_flags_base_tables_in_every_table_position() {
    for sql in [
        r#"sqlx::query!("SELECT id FROM projects WHERE slug = $1")"#,
        "SELECT * FROM public_projects p JOIN media_assets m ON m.id = p.x",
        "select * from\n    skills",
        "SELECT 1 FROM public.projects",
        "SELECT * FROM public_projects p, resumes r",
        "UPDATE profile SET name = $1",
        "INSERT INTO media_usages VALUES ($1)",
    ] {
        assert!(!violations(sql).is_empty(), "not flagged: {sql}");
    }
}

/// The join views added beyond the data-model list are views, not base tables (migration
/// 20261224090400): naming them is allowed, naming the tables behind them is not.
#[test]
fn it_treats_the_join_views_as_views() {
    for view in [
        "public_skills",
        "public_experience_skills",
        "public_project_skills",
        "public_experience_projects",
    ] {
        for kw in ["FROM", "JOIN"] {
            let sql = format!("SELECT * FROM public_projects p {kw} {view} v ON v.x = p.id");
            assert!(violations(&sql).is_empty(), "{view} wrongly flagged: {sql}");
        }
    }
    for table in [
        "skills",
        "experience_skills",
        "project_skills",
        "experience_projects",
    ] {
        assert!(
            !violations(&format!("SELECT * FROM {table}")).is_empty(),
            "{table} must stay a flagged base table"
        );
    }
}

#[test]
fn it_accepts_views_comments_and_unrelated_words() {
    for ok in [
        "SELECT * FROM public_projects WHERE slug = $1",
        "SELECT * FROM public_media m JOIN public_resumes r ON r.media_id = m.id",
        "SELECT * FROM public_experiences ORDER BY position",
        "// FROM projects would be a bug here\nlet x = 1;",
        "/* JOIN media_assets */ let y = 2;",
        "let skills = Vec::new(); // profile\nfor project in projects {}",
        "SELECT * FROM slug_history WHERE kind = $1",
        "String::from(\"profile\")",
    ] {
        assert!(
            violations(ok).is_empty(),
            "wrongly flagged: {ok}: {:?}",
            violations(ok)
        );
    }
}
