//! Public portfolio API (T035; contracts/cms-api.md § Public; R2, FR-002, FR-003, FR-007, FR-009).
//!
//! `GET /public/portfolio`, `GET /public/projects/{slug}`, `GET /public/sitemap`. Read only the
//! `public_*` views (checked by `tests/public_queries_use_views.rs`); the old-slug `308` reads
//! `public_slug_redirects`, never `slug_history` (security review F4), so an old link to a
//! non-public project gets the same `404` as an unknown slug. Items that omit the requested
//! locale are left out. Media ids inside a case study are returned only when the asset is in
//! `public_media` (FR-007). Every answer carries `Cache-Control: public, max-age=30` (5xx:
//! `no-store`).

use std::collections::{BTreeMap, HashMap};

use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use time::format_description::well_known::Rfc3339;
use time::{Date, OffsetDateTime};
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;
use uuid::Uuid;

use crate::AppState;
use crate::core::error::{ApiError, Problem};
use crate::features::media::filename::path_segment;

pub const CACHE: &str = "public, max-age=30";

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(portfolio))
        .routes(routes!(project))
        .routes(routes!(sitemap))
        .layer(axum::middleware::map_response(cache_headers))
}

async fn cache_headers(mut res: Response) -> Response {
    let value = if res.status().is_server_error() {
        "no-store"
    } else {
        CACHE
    };
    res.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static(value));
    res
}

// ---------------------------------------------------------------- locale

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum Locale {
    En,
    Vi,
}

impl Locale {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::Vi => "vi",
        }
    }

    pub(crate) fn pick<T>(self, en: T, vi: T) -> T {
        match self {
            Self::En => en,
            Self::Vi => vi,
        }
    }

    /// Visible in this locale: not in the row's `omitted_locales`.
    fn shows(self, omitted: &[String]) -> bool {
        !omitted.iter().any(|o| o == self.as_str())
    }
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct LocaleQuery {
    /// `en` (default) or `vi`.
    #[param(value_type = Option<Locale>)]
    locale: Option<String>,
}

impl LocaleQuery {
    pub(crate) fn locale(&self) -> Result<Locale, ApiError> {
        match self.locale.as_deref() {
            None | Some("en") => Ok(Locale::En),
            Some("vi") => Ok(Locale::Vi),
            Some(_) => Err(ApiError::BadRequest),
        }
    }
}

// ---------------------------------------------------------------- formatting

fn month(d: Date) -> String {
    format!("{:04}-{:02}", d.year(), u8::from(d.month()))
}

fn day(d: Date) -> String {
    format!("{}-{:02}", month(d), d.day())
}

fn stamp(t: OffsetDateTime) -> String {
    t.format(&Rfc3339).unwrap_or_default()
}

fn sha8(sha: &[u8]) -> String {
    sha.iter().take(4).map(|b| format!("{b:02x}")).collect()
}

// ---------------------------------------------------------------- media

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct MediaVariant {
    pub width: i32,
    pub url: String,
}

/// A published, public image or document (contract § Media object JSON).
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PublicMediaObject {
    #[schema(value_type = String)]
    pub id: Uuid,
    pub url: String,
    pub width: Option<i32>,
    pub height: Option<i32>,
    /// Empty when the image is decorative.
    pub alt: Option<String>,
    pub caption: Option<String>,
    pub variants: Vec<MediaVariant>,
}

pub(crate) struct MediaRow {
    pub(crate) id: Uuid,
    pub(crate) content_type: String,
    pub(crate) width: Option<i32>,
    pub(crate) height: Option<i32>,
    pub(crate) sha256: Vec<u8>,
    pub(crate) alt_en: Option<String>,
    pub(crate) alt_vi: Option<String>,
    pub(crate) decorative: bool,
    pub(crate) caption_en: Option<String>,
    pub(crate) caption_vi: Option<String>,
    pub(crate) variants: Vec<i32>,
}

pub(crate) fn media_object(m: &MediaRow, l: Locale) -> PublicMediaObject {
    let h = sha8(&m.sha256);
    let ext = match m.content_type.as_str() {
        "image/jpeg" => "jpg",
        "image/png" => "png",
        "image/webp" => "webp",
        _ => "pdf",
    };
    let url = if ext == "pdf" {
        format!("/files/{}/{h}/document.pdf", m.id)
    } else {
        format!("/media/{}/{h}/original.{ext}", m.id)
    };
    PublicMediaObject {
        id: m.id,
        url,
        width: m.width,
        height: m.height,
        alt: if m.decorative {
            Some(String::new())
        } else {
            l.pick(m.alt_en.clone(), m.alt_vi.clone())
        },
        caption: l.pick(m.caption_en.clone(), m.caption_vi.clone()),
        variants: m
            .variants
            .iter()
            .map(|w| MediaVariant {
                width: *w,
                url: format!("/media/{}/{h}/{w}.webp", m.id),
            })
            .collect(),
    }
}

/// The public assets among `ids`; any id not in `public_media` is simply absent.
async fn public_media(
    state: &AppState,
    ids: &[Uuid],
    l: Locale,
) -> Result<HashMap<Uuid, PublicMediaObject>, ApiError> {
    if ids.is_empty() {
        return Ok(HashMap::new());
    }
    let rows = sqlx::query_as!(
        MediaRow,
        r#"SELECT id AS "id!", content_type AS "content_type!", width, height,
                  sha256 AS "sha256!", alt_en, alt_vi, decorative AS "decorative!",
                  caption_en, caption_vi, variants AS "variants!"
           FROM public_media WHERE id = ANY($1)"#,
        ids
    )
    .fetch_all(&state.pool)
    .await
    .map_err(db("public media"))?;
    Ok(rows.iter().map(|m| (m.id, media_object(m, l))).collect())
}

pub(crate) fn db(context: &'static str) -> impl FnOnce(sqlx::Error) -> ApiError {
    move |e| ApiError::internal(context, e)
}

// ---------------------------------------------------------------- portfolio

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PublicProfile {
    pub name: Option<String>,
    pub role: Option<String>,
    pub positioning: Option<String>,
    pub bio_short: Option<String>,
    pub bio_long: Vec<String>,
    pub location: Option<String>,
    pub availability: Option<String>,
    pub name_confirmed: bool,
    pub portrait: Option<PublicMediaObject>,
    pub share_image: Option<PublicMediaObject>,
    pub updated_at: String,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PublicContact {
    pub address: Option<String>,
    pub response_time: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PublicSocial {
    #[schema(value_type = String)]
    pub id: Uuid,
    pub platform: String,
    pub url: String,
    pub label: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PublicExperience {
    #[schema(value_type = String)]
    pub id: Uuid,
    pub organization: Option<String>,
    pub title: Option<String>,
    pub kind: String,
    /// `YYYY-MM`.
    pub start_month: String,
    /// `YYYY-MM`; absent while ongoing.
    pub end_month: Option<String>,
    pub location: Option<String>,
    pub remote: bool,
    pub contributions: Vec<String>,
    /// `{id, name}`: ids are the skill group entries' ids, so equal names cannot collide.
    pub skills: Vec<PublicSkill>,
    /// Slugs of public projects done in this role.
    pub projects: Vec<String>,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PublicEducation {
    #[schema(value_type = String)]
    pub id: Uuid,
    pub institution: Option<String>,
    pub qualification: Option<String>,
    pub field: Option<String>,
    pub start_month: String,
    pub end_month: Option<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PublicSkill {
    #[schema(value_type = String)]
    pub id: Uuid,
    pub name: String,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PublicSkillGroup {
    #[schema(value_type = String)]
    pub id: Uuid,
    pub area: Option<String>,
    pub skills: Vec<PublicSkill>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PublicProjectSummary {
    pub slug: String,
    pub title: Option<String>,
    pub summary: Option<String>,
    pub role: Option<String>,
    pub start_month: String,
    pub end_month: Option<String>,
    /// 1–3 when featured.
    pub featured: Option<i16>,
    pub skills: Vec<PublicSkill>,
    /// Verified public links (also on the list, so the site needs no request per project).
    pub links: Vec<PublicLink>,
    /// The case study has content in this locale. Without it there is no detail page: the
    /// project is listed, but `/public/projects/{slug}` is `404` and the sitemap leaves it out
    /// (003 behaviour).
    pub has_case_study: bool,
    pub updated_at: String,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PublicResume {
    pub locale: String,
    pub filename: String,
    /// `YYYY-MM-DD`.
    pub updated_on: String,
    /// Download (`Content-Disposition: attachment`).
    pub url: String,
    /// The same PDF inline, for the browser's viewer (`/files/{id}/{sha8}/view/{name}`).
    pub view_url: String,
    /// File size in bytes.
    pub bytes: i64,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PublicPortfolio {
    pub locale: Locale,
    pub profile: Option<PublicProfile>,
    pub contact: Option<PublicContact>,
    pub social: Vec<PublicSocial>,
    pub experience: Vec<PublicExperience>,
    pub education: Vec<PublicEducation>,
    pub skills: Vec<PublicSkillGroup>,
    /// Featured projects in slot order.
    pub featured: Vec<PublicProjectSummary>,
    pub projects: Vec<PublicProjectSummary>,
    /// Every public résumé (each locale), whatever the requested locale.
    pub resumes: Vec<PublicResume>,
    /// The content is fixture-imported (the site labels it "Sample content"); never true in
    /// production.
    pub sample: bool,
}

pub(crate) struct ProjectRow {
    pub(crate) id: Uuid,
    pub(crate) slug: String,
    pub(crate) title_en: Option<String>,
    pub(crate) title_vi: Option<String>,
    pub(crate) summary_en: Option<String>,
    pub(crate) summary_vi: Option<String>,
    pub(crate) role_en: Option<String>,
    pub(crate) role_vi: Option<String>,
    pub(crate) start_month: Date,
    pub(crate) end_month: Option<Date>,
    pub(crate) featured: Option<i16>,
    pub(crate) case_study: Option<Value>,
    pub(crate) updated_at: OffsetDateTime,
    pub(crate) omitted_locales: Vec<String>,
}

pub(crate) fn summary(
    p: &ProjectRow,
    l: Locale,
    skills: Vec<PublicSkill>,
    links: Vec<PublicLink>,
    has_case_study: bool,
) -> PublicProjectSummary {
    PublicProjectSummary {
        slug: p.slug.clone(),
        title: l.pick(p.title_en.clone(), p.title_vi.clone()),
        summary: l.pick(p.summary_en.clone(), p.summary_vi.clone()),
        role: l.pick(p.role_en.clone(), p.role_vi.clone()),
        start_month: month(p.start_month),
        end_month: p.end_month.map(month),
        featured: p.featured,
        skills,
        links,
        has_case_study,
        updated_at: stamp(p.updated_at),
    }
}

async fn public_projects(state: &AppState) -> Result<Vec<ProjectRow>, ApiError> {
    sqlx::query_as!(
        ProjectRow,
        r#"SELECT id AS "id!", slug AS "slug!", title_en, title_vi, summary_en, summary_vi,
                  role_en, role_vi, start_month AS "start_month!", end_month, featured,
                  case_study, updated_at AS "updated_at!", omitted_locales AS "omitted_locales!"
           FROM public_projects ORDER BY position, start_month DESC, slug"#
    )
    .fetch_all(&state.pool)
    .await
    .map_err(db("public projects"))
}

/// `project id → has case-study content in this locale` (public media only, as the page).
async fn case_studies(
    state: &AppState,
    projects: &[ProjectRow],
    l: Locale,
) -> Result<HashMap<Uuid, bool>, ApiError> {
    let ids: Vec<Uuid> = projects
        .iter()
        .flat_map(|p| case_study_media(p.case_study.as_ref()))
        .collect();
    let media = public_media(state, &ids, l).await?;
    Ok(projects
        .iter()
        .map(|p| {
            let cs = build_case_study(p.case_study.as_ref(), l, &media);
            (p.id, cs.has_content())
        })
        .collect())
}

// ---------------------------------------------------------------- portfolio rows

/// Rows of every portfolio type, with the column names the views and the base tables share. The
/// public route reads them from the `public_*` views; the owner preview (`super::preview`) from
/// the base tables. [`build_portfolio`] shapes both, so the two cannot drift.
pub(crate) struct PortfolioRows {
    pub(crate) profile: Option<ProfileRow>,
    pub(crate) contact: Option<ContactRow>,
    pub(crate) social: Vec<SocialRow>,
    pub(crate) projects: Vec<ProjectRow>,
    pub(crate) project_skills: Vec<SkillRefRow>,
    pub(crate) project_links: Vec<LinkRow>,
    pub(crate) experiences: Vec<ExperienceRow>,
    pub(crate) experience_skills: Vec<SkillRefRow>,
    pub(crate) experience_projects: Vec<PairRow>,
    pub(crate) education: Vec<EducationRow>,
    pub(crate) skills: Vec<SkillRow>,
    pub(crate) groups: Vec<GroupRow>,
    pub(crate) resumes: Vec<ResumeRow>,
}

pub(crate) struct ProfileRow {
    pub(crate) name_en: Option<String>,
    pub(crate) name_vi: Option<String>,
    pub(crate) role_en: Option<String>,
    pub(crate) role_vi: Option<String>,
    pub(crate) positioning_en: Option<String>,
    pub(crate) positioning_vi: Option<String>,
    pub(crate) bio_short_en: Option<String>,
    pub(crate) bio_short_vi: Option<String>,
    pub(crate) bio_long_en: Vec<String>,
    pub(crate) bio_long_vi: Vec<String>,
    pub(crate) location_en: Option<String>,
    pub(crate) location_vi: Option<String>,
    pub(crate) availability_en: Option<String>,
    pub(crate) availability_vi: Option<String>,
    pub(crate) name_confirmed: bool,
    pub(crate) portrait_id: Option<Uuid>,
    pub(crate) share_image_id: Option<Uuid>,
    pub(crate) updated_at: OffsetDateTime,
    pub(crate) omitted_locales: Vec<String>,
    /// Written by a `--fixtures` import (the `import_key` starts `fixture:`).
    pub(crate) is_sample: bool,
}

pub(crate) struct ContactRow {
    pub(crate) address: Option<String>,
    pub(crate) response_time_en: Option<String>,
    pub(crate) response_time_vi: Option<String>,
    pub(crate) omitted_locales: Vec<String>,
}

pub(crate) struct SocialRow {
    pub(crate) id: Uuid,
    pub(crate) platform: String,
    pub(crate) url: String,
    pub(crate) label_en: Option<String>,
    pub(crate) label_vi: Option<String>,
    pub(crate) omitted_locales: Vec<String>,
}

/// `(owner id, skill)` for project and experience skills.
pub(crate) struct SkillRefRow {
    pub(crate) owner_id: Uuid,
    pub(crate) id: Uuid,
    pub(crate) name: String,
}

pub(crate) struct LinkRow {
    pub(crate) project_id: Uuid,
    pub(crate) url: String,
    pub(crate) label_en: Option<String>,
    pub(crate) label_vi: Option<String>,
}

pub(crate) struct PairRow {
    pub(crate) experience_id: Uuid,
    pub(crate) project_id: Uuid,
}

pub(crate) struct ExperienceRow {
    pub(crate) id: Uuid,
    pub(crate) organization_en: Option<String>,
    pub(crate) organization_vi: Option<String>,
    pub(crate) title_en: Option<String>,
    pub(crate) title_vi: Option<String>,
    pub(crate) kind: String,
    pub(crate) start_month: Date,
    pub(crate) end_month: Option<Date>,
    pub(crate) location_en: Option<String>,
    pub(crate) location_vi: Option<String>,
    pub(crate) remote: bool,
    pub(crate) contributions_en: Vec<String>,
    pub(crate) contributions_vi: Vec<String>,
    pub(crate) omitted_locales: Vec<String>,
}

pub(crate) struct EducationRow {
    pub(crate) id: Uuid,
    pub(crate) institution_en: Option<String>,
    pub(crate) institution_vi: Option<String>,
    pub(crate) qualification_en: Option<String>,
    pub(crate) qualification_vi: Option<String>,
    pub(crate) field_en: Option<String>,
    pub(crate) field_vi: Option<String>,
    pub(crate) start_month: Date,
    pub(crate) end_month: Option<Date>,
    pub(crate) notes_en: Option<String>,
    pub(crate) notes_vi: Option<String>,
    pub(crate) omitted_locales: Vec<String>,
}

pub(crate) struct SkillRow {
    pub(crate) id: Uuid,
    pub(crate) group_id: Uuid,
    pub(crate) name: String,
}

pub(crate) struct GroupRow {
    pub(crate) id: Uuid,
    pub(crate) area_en: Option<String>,
    pub(crate) area_vi: Option<String>,
    pub(crate) omitted_locales: Vec<String>,
}

pub(crate) struct ResumeRow {
    pub(crate) locale: String,
    pub(crate) filename: String,
    pub(crate) updated_on: Date,
    pub(crate) media_id: Uuid,
    pub(crate) sha256: Vec<u8>,
    pub(crate) bytes: i64,
}

/// Where media and résumé URLs point: the public byte routes, or the owner raw route (preview).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Urls {
    Public,
    Owner,
}

/// Points a media object at the owner raw route (any asset state).
pub(crate) fn owner_urls(o: &mut PublicMediaObject) {
    let base = format!("/api/v1/owner/media/{}/raw", o.id);
    o.url = format!("{base}/original");
    for v in &mut o.variants {
        v.url = format!("{base}/{}", v.width);
    }
}

impl PortfolioRows {
    /// Every media id the rows reference (portrait, share image, case-study images).
    pub(crate) fn media_ids(&self) -> Vec<Uuid> {
        let mut ids: Vec<Uuid> = self
            .profile
            .iter()
            .flat_map(|p| [p.portrait_id, p.share_image_id])
            .flatten()
            .collect();
        for p in &self.projects {
            ids.extend(case_study_media(p.case_study.as_ref()));
        }
        ids
    }
}

fn skill_map(rows: Vec<SkillRefRow>) -> HashMap<Uuid, Vec<PublicSkill>> {
    let mut map: HashMap<Uuid, Vec<PublicSkill>> = HashMap::new();
    for r in rows {
        map.entry(r.owner_id).or_default().push(PublicSkill {
            id: r.id,
            name: r.name,
        });
    }
    map
}

/// The "sample content" flag the API reports: the profile was fixture-imported, and the API is
/// not running as production (a test database restored into production is never labelled).
pub(crate) fn public_sample(is_sample: bool, env: crate::config::AppEnv) -> bool {
    is_sample && env != crate::config::AppEnv::Production
}

/// The portfolio in one locale from `rows`; `media` holds the objects to show (already pointed
/// at the right route), anything missing from it is left out.
pub(crate) fn build_portfolio(
    rows: PortfolioRows,
    l: Locale,
    media: &HashMap<Uuid, PublicMediaObject>,
    urls: Urls,
) -> PublicPortfolio {
    let sample = rows.profile.as_ref().is_some_and(|p| p.is_sample);
    let profile = rows
        .profile
        .filter(|p| l.shows(&p.omitted_locales))
        .map(|p| PublicProfile {
            name: l.pick(p.name_en, p.name_vi),
            role: l.pick(p.role_en, p.role_vi),
            positioning: l.pick(p.positioning_en, p.positioning_vi),
            bio_short: l.pick(p.bio_short_en, p.bio_short_vi),
            bio_long: l.pick(p.bio_long_en, p.bio_long_vi),
            location: l.pick(p.location_en, p.location_vi),
            availability: l.pick(p.availability_en, p.availability_vi),
            name_confirmed: p.name_confirmed,
            portrait: p.portrait_id.and_then(|id| media.get(&id).cloned()),
            share_image: p.share_image_id.and_then(|id| media.get(&id).cloned()),
            updated_at: stamp(p.updated_at),
        });
    let contact = rows
        .contact
        .filter(|c| l.shows(&c.omitted_locales))
        .map(|c| PublicContact {
            address: c.address,
            response_time: l.pick(c.response_time_en, c.response_time_vi),
        });
    let social = rows
        .social
        .into_iter()
        .filter(|s| l.shows(&s.omitted_locales))
        .map(|s| PublicSocial {
            id: s.id,
            platform: s.platform,
            url: s.url,
            label: l.pick(s.label_en, s.label_vi),
        })
        .collect();

    let mut skills_of = skill_map(rows.project_skills);
    let mut links_of: HashMap<Uuid, Vec<PublicLink>> = HashMap::new();
    for k in rows.project_links {
        links_of.entry(k.project_id).or_default().push(PublicLink {
            url: k.url,
            label: l.pick(k.label_en, k.label_vi),
        });
    }
    let mut slug_of: HashMap<Uuid, String> = HashMap::new();
    let mut summaries = Vec::new();
    for p in rows.projects.iter().filter(|p| l.shows(&p.omitted_locales)) {
        slug_of.insert(p.id, p.slug.clone());
        let has = build_case_study(p.case_study.as_ref(), l, media).has_content();
        summaries.push(summary(
            p,
            l,
            skills_of.remove(&p.id).unwrap_or_default(),
            links_of.remove(&p.id).unwrap_or_default(),
            has,
        ));
    }
    let mut featured: Vec<PublicProjectSummary> = summaries
        .iter()
        .filter(|p| p.featured.is_some())
        .cloned()
        .collect();
    featured.sort_by_key(|p| p.featured);

    let mut exp_skills = skill_map(rows.experience_skills);
    let mut exp_projects: HashMap<Uuid, Vec<String>> = HashMap::new();
    for r in rows.experience_projects {
        // Only projects visible in this locale are linked.
        if let Some(slug) = slug_of.get(&r.project_id) {
            exp_projects
                .entry(r.experience_id)
                .or_default()
                .push(slug.clone());
        }
    }
    let experience = rows
        .experiences
        .into_iter()
        .filter(|e| l.shows(&e.omitted_locales))
        .map(|e| PublicExperience {
            id: e.id,
            organization: l.pick(e.organization_en, e.organization_vi),
            title: l.pick(e.title_en, e.title_vi),
            kind: e.kind,
            start_month: month(e.start_month),
            end_month: e.end_month.map(month),
            location: l.pick(e.location_en, e.location_vi),
            remote: e.remote,
            contributions: l.pick(e.contributions_en, e.contributions_vi),
            skills: exp_skills.remove(&e.id).unwrap_or_default(),
            projects: exp_projects.remove(&e.id).unwrap_or_default(),
        })
        .collect();
    let education = rows
        .education
        .into_iter()
        .filter(|e| l.shows(&e.omitted_locales))
        .map(|e| PublicEducation {
            id: e.id,
            institution: l.pick(e.institution_en, e.institution_vi),
            qualification: l.pick(e.qualification_en, e.qualification_vi),
            field: l.pick(e.field_en, e.field_vi),
            start_month: month(e.start_month),
            end_month: e.end_month.map(month),
            notes: l.pick(e.notes_en, e.notes_vi),
        })
        .collect();

    let mut group_skills: HashMap<Uuid, Vec<PublicSkill>> = HashMap::new();
    for s in rows.skills {
        group_skills
            .entry(s.group_id)
            .or_default()
            .push(PublicSkill {
                id: s.id,
                name: s.name,
            });
    }
    let skills = rows
        .groups
        .into_iter()
        .filter(|g| l.shows(&g.omitted_locales))
        .map(|g| PublicSkillGroup {
            id: g.id,
            area: l.pick(g.area_en, g.area_vi),
            skills: group_skills.remove(&g.id).unwrap_or_default(),
        })
        .collect();

    let resumes = rows
        .resumes
        .into_iter()
        .map(|r| {
            let (url, view_url) = match urls {
                Urls::Public => {
                    let base = format!("/files/{}/{}", r.media_id, sha8(&r.sha256));
                    let name = path_segment(&r.filename);
                    (format!("{base}/{name}"), format!("{base}/view/{name}"))
                }
                Urls::Owner => {
                    let raw = format!("/api/v1/owner/media/{}/raw/original", r.media_id);
                    (raw.clone(), raw)
                }
            };
            PublicResume {
                url,
                view_url,
                bytes: r.bytes,
                locale: r.locale,
                filename: r.filename,
                updated_on: day(r.updated_on),
            }
        })
        .collect();

    PublicPortfolio {
        locale: l,
        profile,
        contact,
        social,
        experience,
        education,
        skills,
        featured,
        projects: summaries,
        resumes,
        sample,
    }
}

/// The rows of the public site: `public_*` views only.
async fn public_rows(state: &AppState) -> Result<PortfolioRows, ApiError> {
    let pool = &state.pool;
    Ok(PortfolioRows {
        profile: sqlx::query_as!(
            ProfileRow,
            r#"SELECT name_en, name_vi, role_en, role_vi, positioning_en, positioning_vi,
                      bio_short_en, bio_short_vi, bio_long_en AS "bio_long_en!",
                      bio_long_vi AS "bio_long_vi!", location_en, location_vi, availability_en,
                      availability_vi, name_confirmed AS "name_confirmed!", portrait_id,
                      share_image_id, updated_at AS "updated_at!",
                      omitted_locales AS "omitted_locales!", is_sample AS "is_sample!"
               FROM public_profile"#
        )
        .fetch_optional(pool)
        .await
        .map_err(db("public profile"))?,
        contact: sqlx::query_as!(
            ContactRow,
            r#"SELECT address, response_time_en, response_time_vi,
                      omitted_locales AS "omitted_locales!"
               FROM public_contact_channel"#
        )
        .fetch_optional(pool)
        .await
        .map_err(db("public contact"))?,
        social: sqlx::query_as!(
            SocialRow,
            r#"SELECT id AS "id!", platform::text AS "platform!", url AS "url!", label_en,
                      label_vi, omitted_locales AS "omitted_locales!"
               FROM public_social_profiles ORDER BY position, id"#
        )
        .fetch_all(pool)
        .await
        .map_err(db("public social"))?,
        projects: public_projects(state).await?,
        project_skills: sqlx::query_as!(
            SkillRefRow,
            r#"SELECT ps.project_id AS "owner_id!", s.id AS "id!", s.name AS "name!"
               FROM public_project_skills ps JOIN public_skills s ON s.id = ps.skill_id
               JOIN public_skill_groups g ON g.id = s.group_id
               ORDER BY g.position, g.id, s.position, s.name"#
        )
        .fetch_all(pool)
        .await
        .map_err(db("public project skills"))?,
        project_links: sqlx::query_as!(
            LinkRow,
            r#"SELECT project_id AS "project_id!", url AS "url!", label_en, label_vi
               FROM public_project_links ORDER BY position, id"#
        )
        .fetch_all(pool)
        .await
        .map_err(db("public project links"))?,
        experiences: sqlx::query_as!(
            ExperienceRow,
            r#"SELECT id AS "id!", organization_en, organization_vi, title_en, title_vi,
                      kind::text AS "kind!", start_month AS "start_month!", end_month,
                      location_en, location_vi, remote AS "remote!",
                      contributions_en AS "contributions_en!",
                      contributions_vi AS "contributions_vi!",
                      omitted_locales AS "omitted_locales!"
               FROM public_experiences ORDER BY position, start_month DESC, id"#
        )
        .fetch_all(pool)
        .await
        .map_err(db("public experiences"))?,
        experience_skills: sqlx::query_as!(
            SkillRefRow,
            r#"SELECT es.experience_id AS "owner_id!", s.id AS "id!", s.name AS "name!"
               FROM public_experience_skills es JOIN public_skills s ON s.id = es.skill_id
               JOIN public_skill_groups g ON g.id = s.group_id
               ORDER BY g.position, g.id, s.position, s.name"#
        )
        .fetch_all(pool)
        .await
        .map_err(db("public experience skills"))?,
        experience_projects: sqlx::query_as!(
            PairRow,
            r#"SELECT experience_id AS "experience_id!", project_id AS "project_id!"
               FROM public_experience_projects"#
        )
        .fetch_all(pool)
        .await
        .map_err(db("public experience projects"))?,
        education: sqlx::query_as!(
            EducationRow,
            r#"SELECT id AS "id!", institution_en, institution_vi, qualification_en,
                      qualification_vi, field_en, field_vi, start_month AS "start_month!",
                      end_month, notes_en, notes_vi, omitted_locales AS "omitted_locales!"
               FROM public_education ORDER BY position, start_month DESC, id"#
        )
        .fetch_all(pool)
        .await
        .map_err(db("public education"))?,
        skills: sqlx::query_as!(
            SkillRow,
            r#"SELECT id AS "id!", group_id AS "group_id!", name AS "name!"
               FROM public_skills ORDER BY position, name"#
        )
        .fetch_all(pool)
        .await
        .map_err(db("public skills"))?,
        groups: sqlx::query_as!(
            GroupRow,
            r#"SELECT id AS "id!", area_en, area_vi, omitted_locales AS "omitted_locales!"
               FROM public_skill_groups ORDER BY position, id"#
        )
        .fetch_all(pool)
        .await
        .map_err(db("public skill groups"))?,
        resumes: sqlx::query_as!(
            ResumeRow,
            r#"SELECT r.locale AS "locale!", r.filename AS "filename!",
                      r.updated_on AS "updated_on!", r.media_id AS "media_id!",
                      m.sha256 AS "sha256!", m.bytes AS "bytes!"
               FROM public_resumes r JOIN public_media m ON m.id = r.media_id
               ORDER BY r.locale"#
        )
        .fetch_all(pool)
        .await
        .map_err(db("public resumes"))?,
    })
}

/// Public portfolio in one locale.
#[utoipa::path(
    get,
    path = "/portfolio",
    operation_id = "getPublicPortfolio",
    tag = "public",
    params(LocaleQuery),
    responses(
        (status = 200, description = "Published, public content in the requested locale; Cache-Control: public, max-age=30", body = PublicPortfolio),
        (status = 400, description = "Unknown locale", body = Problem, content_type = "application/problem+json"),
    )
)]
async fn portfolio(
    State(state): State<AppState>,
    Query(q): Query<LocaleQuery>,
) -> Result<Json<PublicPortfolio>, ApiError> {
    let l = q.locale()?;
    let rows = public_rows(&state).await?;
    let media = public_media(&state, &rows.media_ids(), l).await?;
    let mut out = build_portfolio(rows, l, &media, Urls::Public);
    // Defence in depth: a test database restored into production must not be labelled.
    out.sample = public_sample(out.sample, state.app_env);
    Ok(Json(out))
}

// ---------------------------------------------------------------- project detail

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PublicLink {
    pub url: String,
    pub label: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PublicChallenge {
    pub challenge: String,
    pub solution: String,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PublicResult {
    pub text: String,
    /// `https` only.
    pub evidence_url: Option<String>,
}

/// Case study in one locale. Built from known keys only; media that is not public is left out.
#[derive(Debug, Default, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PublicCaseStudy {
    pub team: Option<String>,
    pub context: Vec<String>,
    pub architecture: Vec<String>,
    pub diagrams: Vec<PublicMediaObject>,
    pub challenges: Vec<PublicChallenge>,
    pub screenshots: Vec<PublicMediaObject>,
    pub results: Vec<PublicResult>,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PublicProject {
    /// Includes `links`.
    #[serde(flatten)]
    pub summary: PublicProjectSummary,
    pub case_study: PublicCaseStudy,
}

impl PublicCaseStudy {
    /// Anything to show (the web app's former `hasCaseStudy`).
    pub fn has_content(&self) -> bool {
        self.team.is_some()
            || !self.context.is_empty()
            || !self.architecture.is_empty()
            || !self.diagrams.is_empty()
            || !self.challenges.is_empty()
            || !self.screenshots.is_empty()
            || !self.results.is_empty()
    }
}

/// `{en?, vi?}` → the locale's string.
fn text(v: Option<&Value>, l: Locale) -> Option<String> {
    v?.get(l.as_str())?
        .as_str()
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}

fn texts(v: Option<&Value>, l: Locale) -> Vec<String> {
    v.and_then(Value::as_array)
        .map(|a| a.iter().filter_map(|t| text(Some(t), l)).collect())
        .unwrap_or_default()
}

fn media_ids(v: Option<&Value>) -> Vec<Uuid> {
    v.and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|x| x.as_str().and_then(|s| Uuid::try_parse(s).ok()))
                .collect()
        })
        .unwrap_or_default()
}

async fn case_study(
    state: &AppState,
    cs: Option<&Value>,
    l: Locale,
) -> Result<PublicCaseStudy, ApiError> {
    let media = public_media(state, &case_study_media(cs), l).await?;
    Ok(build_case_study(cs, l, &media))
}

/// Every media id a stored case study references (diagrams, then screenshots).
pub(crate) fn case_study_media(cs: Option<&Value>) -> Vec<Uuid> {
    let Some(cs) = cs.filter(|v| v.is_object()) else {
        return Vec::new();
    };
    let mut ids = media_ids(cs.get("architecture").and_then(|a| a.get("diagrams")));
    ids.extend(media_ids(cs.get("screenshots")));
    ids
}

/// The locale's case study from the stored form; ids missing from `media` are left out.
pub(crate) fn build_case_study(
    cs: Option<&Value>,
    l: Locale,
    media: &HashMap<Uuid, PublicMediaObject>,
) -> PublicCaseStudy {
    let Some(cs) = cs.filter(|v| v.is_object()) else {
        return PublicCaseStudy::default();
    };
    let arch = cs.get("architecture");
    let diagram_ids = media_ids(arch.and_then(|a| a.get("diagrams")));
    let shot_ids = media_ids(cs.get("screenshots"));
    let resolve = |ids: &[Uuid]| ids.iter().filter_map(|id| media.get(id).cloned()).collect();
    PublicCaseStudy {
        team: text(cs.get("overview").and_then(|o| o.get("team")), l),
        context: texts(cs.get("context"), l),
        architecture: texts(arch.and_then(|a| a.get("text")), l),
        diagrams: resolve(&diagram_ids),
        challenges: cs
            .get("challenges")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(|c| {
                        Some(PublicChallenge {
                            challenge: text(c.get("challenge"), l)?,
                            solution: text(c.get("solution"), l)?,
                        })
                    })
                    .collect()
            })
            .unwrap_or_default(),
        screenshots: resolve(&shot_ids),
        results: cs
            .get("results")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(|r| {
                        Some(PublicResult {
                            text: text(r.get("text"), l)?,
                            evidence_url: r
                                .get("evidence_url")
                                .and_then(Value::as_str)
                                .filter(|u| u.starts_with("https://"))
                                .map(str::to_owned),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default(),
    }
}

/// One public project with its case study, or `308` from an old slug.
#[utoipa::path(
    get,
    path = "/projects/{slug}",
    operation_id = "getPublicProject",
    tag = "public",
    params(("slug" = String, Path, description = "Current or old project slug"), LocaleQuery),
    responses(
        (status = 200, description = "The project; Cache-Control: public, max-age=30", body = PublicProject),
        (status = 308, description = "Old slug of a public project; Location is the current URL"),
        (status = 400, description = "Unknown locale", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "Unknown, not public, or without case-study content (indistinguishable)", body = Problem, content_type = "application/problem+json"),
    )
)]
async fn project(
    State(state): State<AppState>,
    Path(slug): Path<String>,
    Query(q): Query<LocaleQuery>,
) -> Result<Response, ApiError> {
    let l = q.locale()?;
    let row = sqlx::query_as!(
        ProjectRow,
        r#"SELECT id AS "id!", slug AS "slug!", title_en, title_vi, summary_en, summary_vi,
                  role_en, role_vi, start_month AS "start_month!", end_month, featured,
                  case_study, updated_at AS "updated_at!", omitted_locales AS "omitted_locales!"
           FROM public_projects WHERE slug = $1"#,
        slug
    )
    .fetch_optional(&state.pool)
    .await
    .map_err(db("public project"))?;
    let Some(p) = row else {
        let target = sqlx::query_scalar!(
            r#"SELECT slug AS "slug!" FROM public_slug_redirects WHERE old_slug = $1"#,
            slug
        )
        .fetch_optional(&state.pool)
        .await
        .map_err(db("public slug redirect"))?;
        return match target {
            Some(to) => {
                let mut location = format!("/api/v1/public/projects/{to}");
                if q.locale.is_some() {
                    location.push_str("?locale=");
                    location.push_str(l.as_str());
                }
                let value = HeaderValue::from_str(&location)
                    .map_err(|e| ApiError::internal("public slug redirect location", e))?;
                Ok((StatusCode::PERMANENT_REDIRECT, [(header::LOCATION, value)]).into_response())
            }
            None => Err(ApiError::NotFound),
        };
    };
    if !l.shows(&p.omitted_locales) {
        return Err(ApiError::NotFound);
    }
    let skills = sqlx::query!(
        r#"SELECT s.id AS "id!", s.name AS "name!" FROM public_project_skills ps
           JOIN public_skills s ON s.id = ps.skill_id
           JOIN public_skill_groups g ON g.id = s.group_id
           WHERE ps.project_id = $1 ORDER BY g.position, g.id, s.position, s.name"#,
        p.id
    )
    .fetch_all(&state.pool)
    .await
    .map_err(db("public project skills"))?
    .into_iter()
    .map(|s| PublicSkill {
        id: s.id,
        name: s.name,
    })
    .collect();
    let links = sqlx::query!(
        r#"SELECT url AS "url!", label_en, label_vi FROM public_project_links
           WHERE project_id = $1 ORDER BY position, id"#,
        p.id
    )
    .fetch_all(&state.pool)
    .await
    .map_err(db("public project links"))?
    .into_iter()
    .map(|k| PublicLink {
        url: k.url,
        label: l.pick(k.label_en, k.label_vi),
    })
    .collect();
    let case_study = case_study(&state, p.case_study.as_ref(), l).await?;
    // 003: a project without case-study content has no page (it is still listed).
    if !case_study.has_content() {
        return Err(ApiError::NotFound);
    }
    Ok(Json(PublicProject {
        summary: summary(&p, l, skills, links, true),
        case_study,
    })
    .into_response())
}

// ---------------------------------------------------------------- sitemap

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SitemapEntry {
    /// Locale-less site path; the web app prefixes `/en` or `/vi`.
    pub path: String,
    pub updated_at: String,
    pub locales: Vec<Locale>,
}

/// Public pages and projects for `sitemap.xml`.
#[utoipa::path(
    get,
    path = "/sitemap",
    operation_id = "getPublicSitemap",
    tag = "public",
    responses(
        (status = 200, description = "Published, public pages; Cache-Control: public, max-age=30", body = Vec<SitemapEntry>),
    )
)]
async fn sitemap(State(state): State<AppState>) -> Result<Json<Vec<SitemapEntry>>, ApiError> {
    let locales = |omitted: &[String]| -> Vec<Locale> {
        [Locale::En, Locale::Vi]
            .into_iter()
            .filter(|l| l.shows(omitted))
            .collect()
    };
    let home = sqlx::query_scalar!(
        r#"SELECT max(t) AS "t" FROM (
             SELECT updated_at AS t FROM public_profile
             UNION ALL SELECT updated_at FROM public_experiences
             UNION ALL SELECT updated_at FROM public_education
             UNION ALL SELECT updated_at FROM public_skill_groups
             UNION ALL SELECT updated_at FROM public_social_profiles
             UNION ALL SELECT updated_at FROM public_projects) u"#
    )
    .fetch_one(&state.pool)
    .await
    .map_err(db("public sitemap home"))?;
    let mut entries = Vec::new();
    if let Some(t) = home {
        entries.push(SitemapEntry {
            path: "/".to_owned(),
            updated_at: stamp(t),
            locales: vec![Locale::En, Locale::Vi],
        });
    }
    let rows = public_projects(&state).await?;
    // Only projects with a page: case-study content in that locale (003 behaviour).
    let with_page = [
        (Locale::En, case_studies(&state, &rows, Locale::En).await?),
        (Locale::Vi, case_studies(&state, &rows, Locale::Vi).await?),
    ];
    let projects: BTreeMap<String, ProjectRow> =
        rows.into_iter().map(|p| (p.slug.clone(), p)).collect();
    for (slug, p) in projects {
        let ls: Vec<Locale> = locales(&p.omitted_locales)
            .into_iter()
            .filter(|l| {
                with_page
                    .iter()
                    .any(|(wl, m)| wl == l && m.get(&p.id).copied().unwrap_or(false))
            })
            .collect();
        if ls.is_empty() {
            continue;
        }
        entries.push(SitemapEntry {
            path: format!("/projects/{slug}"),
            updated_at: stamp(p.updated_at),
            locales: ls,
        });
    }
    Ok(Json(entries))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn locale_query_defaults_to_en_and_refuses_others() {
        let q = |s: Option<&str>| LocaleQuery {
            locale: s.map(str::to_owned),
        };
        assert_eq!(q(None).locale().unwrap(), Locale::En);
        assert_eq!(q(Some("vi")).locale().unwrap(), Locale::Vi);
        assert!(q(Some("fr")).locale().is_err());
        assert!(q(Some("EN")).locale().is_err());
    }

    #[test]
    fn omitted_locales_hide_items() {
        assert!(Locale::En.shows(&[]));
        assert!(!Locale::Vi.shows(&["vi".to_owned()]));
        assert!(Locale::En.shows(&["vi".to_owned()]));
    }

    #[test]
    fn dates_format_as_month_and_day() {
        let d = Date::from_calendar_date(2024, time::Month::March, 1).unwrap();
        assert_eq!(month(d), "2024-03");
        assert_eq!(day(d), "2024-03-01");
    }

    #[test]
    fn localized_text_helpers() {
        let v = json!({"en": "Hello", "vi": ""});
        assert_eq!(text(Some(&v), Locale::En).as_deref(), Some("Hello"));
        assert_eq!(text(Some(&v), Locale::Vi), None);
        let arr = json!([{"en": "a"}, {"vi": "b"}, "bare"]);
        assert_eq!(texts(Some(&arr), Locale::En), vec!["a"]);
        let ids = json!(["not-a-uuid", "00000000-0000-0000-0000-000000000001", 5]);
        assert_eq!(media_ids(Some(&ids)).len(), 1);
    }
}

#[cfg(test)]
mod sample_tests {
    use super::public_sample;
    use crate::config::AppEnv::{Development, Production, Test};

    #[test]
    fn sample_is_never_reported_in_production() {
        assert!(!public_sample(true, Production));
        assert!(!public_sample(false, Production));
        for env in [Test, Development] {
            assert!(public_sample(true, env));
            assert!(!public_sample(false, env));
        }
    }
}
