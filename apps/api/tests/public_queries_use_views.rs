//! Feature 005 T013/T013b (R2, FR-002, security review F4): public read paths query only the
//! `public_*` views.
//!
//! A public module must never name a base table — a mistake in a handler then cannot read a
//! draft, because the views do not contain one. This is a static check over the source text: it
//! looks at the table position of SQL (`FROM`, `JOIN`, `UPDATE`, `INTO`, `TABLE`, `USING`) and at
//! `public.<table>` qualifications, after removing comments.
//!
//! List-driven (T013b): a later feature adds its public module to [`PUBLIC_MODULES`] and its base
//! tables to a table group, by appending; nothing here is rewritten. A listed module that does not
//! exist fails the check.

use std::path::{Path, PathBuf};

/// Feature 005 base tables (data-model.md § Media, Publishing, Portfolio and the join tables).
/// `slug_history` is one too (F4): the 308 reads `public_slug_redirects`, never the table.
const CMS_005: &[&str] = &[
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
    "slug_history",
];

/// Every base-table group; 006/007/008 append theirs.
const TABLE_GROUPS: &[&[&str]] = &[CMS_005];

/// A module serving public traffic (`<path>.rs` and/or every `.rs` below `<path>/`) and the
/// table groups it must not name. A public module normally forbids every group.
struct PublicModule {
    path: &'static str,
    forbidden: &'static [&'static [&'static str]],
}

const PUBLIC_MODULES: &[PublicModule] = &[
    PublicModule {
        path: "src/features/portfolio/public",
        forbidden: TABLE_GROUPS,
    },
    PublicModule {
        path: "src/features/media/serve",
        forbidden: TABLE_GROUPS,
    },
];

fn all_tables() -> Vec<&'static str> {
    TABLE_GROUPS
        .iter()
        .flat_map(|g| g.iter().copied())
        .collect()
}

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

/// Every place `source` names one of `tables` where SQL expects a table.
fn violations_of(source: &str, tables: &[&str]) -> Vec<String> {
    let src = strip_comments(source);
    let t = tokens(&src);
    let mut found = Vec::new();
    let blank = |s: &str| s.chars().all(char::is_whitespace);
    for (i, pair) in t.windows(2).enumerate() {
        let (word, sep) = (&pair[0].0, &pair[0].1);
        let next = &pair[1].0;
        if !tables.contains(&next.as_str()) {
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

/// [`violations_of`] against every known base table.
fn violations(source: &str) -> Vec<String> {
    violations_of(source, &all_tables())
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
        let tables: Vec<&str> = module
            .forbidden
            .iter()
            .flat_map(|g| g.iter().copied())
            .collect();
        let files = module_files(root, module.path);
        if files.is_empty() {
            problems.push(format!("{}: listed but no source found", module.path));
        }
        for f in files {
            checked += 1;
            let text = std::fs::read_to_string(&f).unwrap();
            for v in violations_of(&text, &tables) {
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
        "SELECT item_id FROM slug_history WHERE kind = $1",
        "SELECT p.slug FROM public_projects p JOIN slug_history h ON h.item_id = p.id",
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
        "SELECT slug FROM public_slug_redirects WHERE old_slug = $1",
        "String::from(\"profile\")",
    ] {
        assert!(
            violations(ok).is_empty(),
            "wrongly flagged: {ok}: {:?}",
            violations(ok)
        );
    }
}

#[test]
fn a_module_is_checked_only_against_its_listed_groups() {
    const OTHER: &[&str] = &["posts"];
    assert!(violations_of("SELECT * FROM posts", CMS_005).is_empty());
    assert!(!violations_of("SELECT * FROM posts", OTHER).is_empty());
    assert!(all_tables().contains(&"slug_history"));
}
