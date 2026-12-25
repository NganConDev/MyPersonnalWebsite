//! Publish validation of every portfolio table (FR-006, data model § Validation summary), used by
//! the owner publish/schedule routes and by the scheduler through [`publishers`].
//!
//! Each function reads the row inside the caller's transaction and returns every problem (empty:
//! valid). A row that does not exist has no problems: callers check existence themselves.

use sqlx::PgConnection;
use uuid::Uuid;

use crate::core::error::FieldProblem;
use crate::features::publishing::registry::{BoxFuture, ContentKind, Publisher};
use crate::features::publishing::validate::Validator;

/// `media_usages.owner_id` of the singletons (profile, contact), which have no uuid.
pub const SINGLETON_OWNER: Uuid = Uuid::nil();

type Problems = Result<Vec<FieldProblem>, sqlx::Error>;

fn done(v: Validator) -> Vec<FieldProblem> {
    v.finish().err().unwrap_or_default()
}

/// Images the item uses (from `media_usages`): alt text in each non-omitted locale or decorative.
async fn used_images(
    conn: &mut PgConnection,
    kind: ContentKind,
    owner: Uuid,
    v: &mut Validator,
) -> Result<(), sqlx::Error> {
    let rows = sqlx::query!(
        r#"SELECT u.field, m.decorative, m.alt_en, m.alt_vi
           FROM media_usages u JOIN media_assets m ON m.id = u.media_id
           WHERE u.owner_kind = $1 AND u.owner_id = $2 AND m.kind = 'image'
           ORDER BY u.field, m.id"#,
        kind.as_str(),
        owner
    )
    .fetch_all(&mut *conn)
    .await?;
    for r in rows {
        v.image_alt(
            &r.field,
            r.decorative,
            r.alt_en.as_deref(),
            r.alt_vi.as_deref(),
        );
    }
    Ok(())
}

pub async fn profile(conn: &mut PgConnection) -> Problems {
    let Some(p) = sqlx::query!(
        "SELECT name_en, name_vi, role_en, role_vi, positioning_en, positioning_vi,
                bio_short_en, bio_short_vi, bio_long_en, bio_long_vi, location_en, location_vi,
                availability_en, availability_vi, omitted_locales FROM profile WHERE id = 1"
    )
    .fetch_optional(&mut *conn)
    .await?
    else {
        return Ok(Vec::new());
    };
    let mut v = Validator::new(&p.omitted_locales);
    v.localized("name", p.name_en.as_deref(), p.name_vi.as_deref());
    v.localized("role", p.role_en.as_deref(), p.role_vi.as_deref());
    v.localized(
        "positioning",
        p.positioning_en.as_deref(),
        p.positioning_vi.as_deref(),
    );
    v.localized(
        "bioShort",
        p.bio_short_en.as_deref(),
        p.bio_short_vi.as_deref(),
    );
    v.optional_list("bioLong", &p.bio_long_en, &p.bio_long_vi);
    v.optional_localized(
        "location",
        p.location_en.as_deref(),
        p.location_vi.as_deref(),
    );
    v.optional_localized(
        "availability",
        p.availability_en.as_deref(),
        p.availability_vi.as_deref(),
    );
    used_images(conn, ContentKind::Profile, SINGLETON_OWNER, &mut v).await?;
    Ok(done(v))
}

pub async fn contact(conn: &mut PgConnection) -> Problems {
    let Some(c) = sqlx::query!(
        "SELECT address, response_time_en, response_time_vi, omitted_locales
         FROM contact_channel WHERE id = 1"
    )
    .fetch_optional(&mut *conn)
    .await?
    else {
        return Ok(Vec::new());
    };
    let mut v = Validator::new(&c.omitted_locales);
    if c.address.as_deref().is_none_or(|a| a.trim().is_empty()) {
        v.required("address");
    }
    v.localized(
        "responseTime",
        c.response_time_en.as_deref(),
        c.response_time_vi.as_deref(),
    );
    Ok(done(v))
}

pub async fn social_profile(conn: &mut PgConnection, id: Uuid) -> Problems {
    let Some(s) = sqlx::query!(
        "SELECT url, label_en, label_vi, omitted_locales FROM social_profiles WHERE id = $1",
        id
    )
    .fetch_optional(&mut *conn)
    .await?
    else {
        return Ok(Vec::new());
    };
    let mut v = Validator::new(&s.omitted_locales);
    v.https_url("url", &s.url);
    v.optional_localized("label", s.label_en.as_deref(), s.label_vi.as_deref());
    Ok(done(v))
}

pub async fn experience(conn: &mut PgConnection, id: Uuid) -> Problems {
    let Some(e) = sqlx::query!(
        "SELECT organization_en, organization_vi, title_en, title_vi, contributions_en,
                contributions_vi, location_en, location_vi, omitted_locales
         FROM experiences WHERE id = $1",
        id
    )
    .fetch_optional(&mut *conn)
    .await?
    else {
        return Ok(Vec::new());
    };
    let mut v = Validator::new(&e.omitted_locales);
    v.localized(
        "organization",
        e.organization_en.as_deref(),
        e.organization_vi.as_deref(),
    );
    v.localized("title", e.title_en.as_deref(), e.title_vi.as_deref());
    v.contributions("contributions", &e.contributions_en, &e.contributions_vi);
    v.optional_localized(
        "location",
        e.location_en.as_deref(),
        e.location_vi.as_deref(),
    );
    Ok(done(v))
}

pub async fn education(conn: &mut PgConnection, id: Uuid) -> Problems {
    let Some(e) = sqlx::query!(
        "SELECT institution_en, institution_vi, qualification_en, qualification_vi, field_en,
                field_vi, notes_en, notes_vi, omitted_locales FROM education WHERE id = $1",
        id
    )
    .fetch_optional(&mut *conn)
    .await?
    else {
        return Ok(Vec::new());
    };
    let mut v = Validator::new(&e.omitted_locales);
    v.localized(
        "institution",
        e.institution_en.as_deref(),
        e.institution_vi.as_deref(),
    );
    v.localized(
        "qualification",
        e.qualification_en.as_deref(),
        e.qualification_vi.as_deref(),
    );
    v.optional_localized("field", e.field_en.as_deref(), e.field_vi.as_deref());
    v.optional_localized("notes", e.notes_en.as_deref(), e.notes_vi.as_deref());
    Ok(done(v))
}

pub async fn skill_group(conn: &mut PgConnection, id: Uuid) -> Problems {
    let Some(g) = sqlx::query!(
        "SELECT area_en, area_vi, omitted_locales FROM skill_groups WHERE id = $1",
        id
    )
    .fetch_optional(&mut *conn)
    .await?
    else {
        return Ok(Vec::new());
    };
    let mut v = Validator::new(&g.omitted_locales);
    v.localized("area", g.area_en.as_deref(), g.area_vi.as_deref());
    Ok(done(v))
}

/// `{en?, vi?}` from a case-study JSON node.
fn loc(node: Option<&serde_json::Value>) -> (Option<&str>, Option<&str>) {
    let get = |l: &str| node.and_then(|n| n.get(l)).and_then(|s| s.as_str());
    (get("en"), get("vi"))
}

pub async fn project(conn: &mut PgConnection, id: Uuid) -> Problems {
    let Some(p) = sqlx::query!(
        "SELECT slug, title_en, title_vi, summary_en, summary_vi, role_en, role_vi, case_study,
                omitted_locales FROM projects WHERE id = $1",
        id
    )
    .fetch_optional(&mut *conn)
    .await?
    else {
        return Ok(Vec::new());
    };
    let mut v = Validator::new(&p.omitted_locales);
    v.slug("slug", &p.slug);
    v.localized("title", p.title_en.as_deref(), p.title_vi.as_deref());
    v.localized("summary", p.summary_en.as_deref(), p.summary_vi.as_deref());
    v.localized("role", p.role_en.as_deref(), p.role_vi.as_deref());
    let links = sqlx::query!(
        "SELECT url, label_en, label_vi FROM project_links WHERE project_id = $1
         ORDER BY position, id",
        id
    )
    .fetch_all(&mut *conn)
    .await?;
    for (i, l) in links.iter().enumerate() {
        v.https_url(&format!("links[{i}].url"), &l.url);
        v.optional_localized(
            &format!("links[{i}].label"),
            l.label_en.as_deref(),
            l.label_vi.as_deref(),
        );
    }
    if let Some(cs) = p.case_study.as_ref() {
        let arr = |k: &str| {
            cs.get(k)
                .and_then(|a| a.as_array())
                .cloned()
                .unwrap_or_default()
        };
        let (en, vi) = loc(cs.get("overview").and_then(|o| o.get("team")));
        v.optional_localized("caseStudy.overview.team", en, vi);
        let arch_text = cs
            .get("architecture")
            .and_then(|a| a.get("text"))
            .and_then(|t| t.as_array())
            .cloned()
            .unwrap_or_default();
        for (i, t) in arch_text.iter().enumerate() {
            let (en, vi) = loc(Some(t));
            v.localized(&format!("caseStudy.architecture.text[{i}]"), en, vi);
        }
        for (i, c) in arr("context").iter().enumerate() {
            let (en, vi) = loc(Some(c));
            v.localized(&format!("caseStudy.context[{i}]"), en, vi);
        }
        for (i, c) in arr("challenges").iter().enumerate() {
            let (en, vi) = loc(c.get("challenge"));
            v.localized(&format!("caseStudy.challenges[{i}].challenge"), en, vi);
            let (en, vi) = loc(c.get("solution"));
            v.localized(&format!("caseStudy.challenges[{i}].solution"), en, vi);
        }
        for (i, r) in arr("results").iter().enumerate() {
            let (en, vi) = loc(r.get("text"));
            v.localized(&format!("caseStudy.results[{i}].text"), en, vi);
            v.evidence(
                &format!("caseStudy.results[{i}].evidenceUrl"),
                r.get("evidence_url").and_then(|u| u.as_str()),
                r.get("evidence_note").and_then(|n| n.as_str()),
            );
        }
    }
    used_images(conn, ContentKind::Project, id, &mut v).await?;
    Ok(done(v))
}

pub async fn resume(conn: &mut PgConnection, id: Uuid) -> Problems {
    let Some(r) = sqlx::query!(
        r#"SELECT r.filename, (m.kind = 'document') AS "is_document!"
           FROM resumes r JOIN media_assets m ON m.id = r.media_id WHERE r.id = $1"#,
        id
    )
    .fetch_optional(&mut *conn)
    .await?
    else {
        return Ok(Vec::new());
    };
    let mut v = Validator::new(&[]);
    v.resume("mediaId", r.is_document, &r.filename);
    Ok(done(v))
}

pub async fn media(conn: &mut PgConnection, id: Uuid) -> Problems {
    let Some(m) = sqlx::query!(
        r#"SELECT kind::text AS "kind!", decorative, alt_en, alt_vi, caption_en, caption_vi,
                  omitted_locales
           FROM media_assets WHERE id = $1"#,
        id
    )
    .fetch_optional(&mut *conn)
    .await?
    else {
        return Ok(Vec::new());
    };
    let mut v = Validator::new(&m.omitted_locales);
    if m.kind == "image" {
        v.image_alt(
            "alt",
            m.decorative,
            m.alt_en.as_deref(),
            m.alt_vi.as_deref(),
        );
        v.optional_localized("caption", m.caption_en.as_deref(), m.caption_vi.as_deref());
    }
    Ok(done(v))
}

/// Dispatch by kind for the owner routes. Singletons ignore `id`.
pub async fn validate(conn: &mut PgConnection, kind: ContentKind, id: Uuid) -> Problems {
    match kind {
        ContentKind::Profile => profile(conn).await,
        ContentKind::ContactChannel => contact(conn).await,
        ContentKind::SocialProfile => social_profile(conn, id).await,
        ContentKind::Experience => experience(conn, id).await,
        ContentKind::Education => education(conn, id).await,
        ContentKind::SkillGroup => skill_group(conn, id).await,
        ContentKind::Project => project(conn, id).await,
        ContentKind::Resume => resume(conn, id).await,
        ContentKind::Media => media(conn, id).await,
    }
}

macro_rules! boxed {
    ($f:ident) => {{
        fn wrapped(conn: &mut PgConnection, id: Uuid) -> BoxFuture<'_, Problems> {
            Box::pin($f(conn, id))
        }
        wrapped
    }};
}

fn profile_row(conn: &mut PgConnection, _id: Uuid) -> BoxFuture<'_, Problems> {
    Box::pin(profile(conn))
}

fn contact_row(conn: &mut PgConnection, _id: Uuid) -> BoxFuture<'_, Problems> {
    Box::pin(contact(conn))
}

/// Profile and contact (`id = 1`), for live-save validation (security review N1).
pub fn singletons() -> Vec<Publisher> {
    vec![
        Publisher {
            kind: ContentKind::Profile,
            table: "profile",
            title_sql: "'Profile'",
            validate: profile_row,
        },
        Publisher {
            kind: ContentKind::ContactChannel,
            table: "contact_channel",
            title_sql: "'Contact'",
            validate: contact_row,
        },
    ]
}

/// Every schedulable portfolio and media table (singletons are never scheduled).
pub fn publishers() -> Vec<Publisher> {
    vec![
        Publisher {
            kind: ContentKind::SocialProfile,
            table: "social_profiles",
            title_sql: "COALESCE(label_en, label_vi, platform::text)",
            validate: boxed!(social_profile),
        },
        Publisher {
            kind: ContentKind::Experience,
            table: "experiences",
            title_sql: "concat_ws(' — ', COALESCE(title_en, title_vi), COALESCE(organization_en, organization_vi))",
            validate: boxed!(experience),
        },
        Publisher {
            kind: ContentKind::Education,
            table: "education",
            title_sql: "COALESCE(qualification_en, qualification_vi, institution_en, institution_vi)",
            validate: boxed!(education),
        },
        Publisher {
            kind: ContentKind::SkillGroup,
            table: "skill_groups",
            title_sql: "COALESCE(area_en, area_vi)",
            validate: boxed!(skill_group),
        },
        Publisher {
            kind: ContentKind::Project,
            table: "projects",
            title_sql: "COALESCE(title_en, title_vi, slug)",
            validate: boxed!(project),
        },
        Publisher {
            kind: ContentKind::Resume,
            table: "resumes",
            title_sql: "filename",
            validate: boxed!(resume),
        },
        Publisher {
            kind: ContentKind::Media,
            table: "media_assets",
            title_sql: "original_name",
            validate: boxed!(media),
        },
    ]
}
