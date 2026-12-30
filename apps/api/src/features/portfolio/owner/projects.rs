//! Owner CRUD for projects (T027): links, skills, the `CaseStudy` type (R5), featured 1–3 with
//! swaps (deferrable `projects_featured_key`), slug history on a slug change (FR-009) and media
//! usages for case-study images (T026).

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::PgConnection;
use utoipa::ToSchema;
use utoipa_axum::router::OpenApiRouter;
use uuid::Uuid;

use super::items::replace_links;
use super::{
    Editable, Meta, Month, Spec, crud, internal, month_sql, row_of, select_sql, write_error,
};
use crate::AppState;
use crate::core::error::{ApiError, FieldProblem};
use crate::features::portfolio::usage;
use crate::features::publishing::registry::{BoxFuture, ContentKind};
use crate::features::publishing::validate::is_https_url;

pub fn router() -> OpenApiRouter<AppState> {
    projects::router()
}

const TEXT_MAX: usize = 2_000;
const LIST_MAX: usize = 20;

/// A localized text of the case study.
#[derive(Debug, Clone, Default, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct Loc {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub en: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vi: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct Overview {
    pub team: Option<Loc>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct Architecture {
    #[serde(default)]
    pub text: Vec<Loc>,
    /// Image asset ids.
    #[serde(default)]
    #[schema(value_type = Vec<String>)]
    pub diagrams: Vec<Uuid>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct Challenge {
    pub challenge: Loc,
    pub solution: Loc,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct CaseResult {
    pub text: Loc,
    /// Public evidence link, `https://…`. Publishing needs this or `evidenceNote`.
    #[serde(rename = "evidenceUrl", alias = "evidence_url")]
    pub evidence_url: Option<String>,
    /// Private evidence note (003 `evidence`): owner-only, never in a public view, the public
    /// API or a preview.
    #[serde(rename = "evidenceNote", alias = "evidence_note")]
    pub evidence_note: Option<String>,
}

/// data-model.md `case_study` (R5): read and written whole, at most 64 KB stored.
#[derive(Debug, Clone, Default, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct CaseStudy {
    pub overview: Option<Overview>,
    #[serde(default)]
    pub context: Vec<Loc>,
    pub architecture: Option<Architecture>,
    #[serde(default)]
    pub challenges: Vec<Challenge>,
    /// Image asset ids.
    #[serde(default)]
    #[schema(value_type = Vec<String>)]
    pub screenshots: Vec<Uuid>,
    #[serde(default)]
    pub results: Vec<CaseResult>,
}

impl CaseStudy {
    fn texts(&self) -> Vec<&Loc> {
        let mut all: Vec<&Loc> = self.context.iter().collect();
        if let Some(t) = self.overview.as_ref().and_then(|o| o.team.as_ref()) {
            all.push(t);
        }
        if let Some(a) = &self.architecture {
            all.extend(a.text.iter());
        }
        for c in &self.challenges {
            all.push(&c.challenge);
            all.push(&c.solution);
        }
        all.extend(self.results.iter().map(|r| &r.text));
        all
    }

    fn check(&self) -> Result<(), ApiError> {
        let arch = self.architecture.clone().unwrap_or_default();
        let lists = [
            self.context.len(),
            arch.text.len(),
            arch.diagrams.len(),
            self.challenges.len(),
            self.screenshots.len(),
            self.results.len(),
        ];
        let long = |s: &Option<String>| s.as_ref().is_some_and(|s| s.chars().count() > TEXT_MAX);
        if lists.iter().any(|n| *n > LIST_MAX)
            || self.texts().iter().any(|l| long(&l.en) || long(&l.vi))
            || self
                .results
                .iter()
                .any(|r| long(&r.evidence_url) || long(&r.evidence_note))
        {
            return Err(ApiError::BadRequest);
        }
        // Security review N1: an evidence link is https on every save, whatever the state (link
        // columns have a CHECK; this one lives in JSONB).
        let problems: Vec<FieldProblem> = self
            .results
            .iter()
            .enumerate()
            .filter(|(_, r)| {
                r.evidence_url
                    .as_deref()
                    .is_some_and(|u| !u.trim().is_empty() && !is_https_url(u))
            })
            .map(|(i, _)| FieldProblem {
                field: format!("caseStudy.results[{i}].evidenceUrl"),
                locale: None,
                code: "url-not-https",
                message: "Use an https:// link.".into(),
            })
            .collect();
        if !problems.is_empty() {
            return Err(ApiError::InvalidInput { problems });
        }
        Ok(())
    }

    /// Stored form: `evidence_url` and `evidence_note`, as public reads (which drop the note) and
    /// publish validation expect.
    fn to_db(&self) -> Value {
        let mut v =
            serde_json::to_value(self).unwrap_or_else(|_| Value::Object(Default::default()));
        if let Some(results) = v.get_mut("results").and_then(Value::as_array_mut) {
            for r in results {
                if let Some(o) = r.as_object_mut() {
                    for (camel, snake) in [
                        ("evidenceUrl", "evidence_url"),
                        ("evidenceNote", "evidence_note"),
                    ] {
                        if let Some(x) = o.remove(camel) {
                            o.insert(snake.into(), x);
                        }
                    }
                }
            }
        }
        v
    }

    fn media_refs(&self) -> Vec<usage::Ref> {
        let arch = self.architecture.clone().unwrap_or_default();
        let mut refs: Vec<usage::Ref> = arch
            .diagrams
            .iter()
            .enumerate()
            .map(|(i, m)| (*m, format!("caseStudy.architecture.diagrams[{i}]")))
            .collect();
        refs.extend(
            self.screenshots
                .iter()
                .enumerate()
                .map(|(i, m)| (*m, format!("caseStudy.screenshots[{i}]"))),
        );
        refs
    }
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectLinkInput {
    pub url: String,
    pub label_en: Option<String>,
    pub label_vi: Option<String>,
    #[serde(default)]
    pub verified: bool,
    #[schema(value_type = Option<String>, format = Date)]
    pub checked_on: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectInput {
    pub version: i32,
    /// Kebab-case, at most 80; changing it keeps the old address as a redirect.
    pub slug: String,
    pub title_en: Option<String>,
    pub title_vi: Option<String>,
    pub summary_en: Option<String>,
    pub summary_vi: Option<String>,
    pub role_en: Option<String>,
    pub role_vi: Option<String>,
    pub start_month: Month,
    pub end_month: Option<Month>,
    /// 1–3; taking a number another project holds swaps them.
    pub featured: Option<i16>,
    #[serde(default)]
    pub omitted_locales: Vec<String>,
    pub case_study: Option<CaseStudy>,
    #[serde(default)]
    pub links: Vec<ProjectLinkInput>,
    #[serde(default)]
    #[schema(value_type = Vec<String>)]
    pub skill_ids: Vec<Uuid>,
}

impl Editable for ProjectInput {
    fn version(&self) -> i32 {
        self.version
    }
    fn row(&self) -> Result<Value, ApiError> {
        if self.links.len() > LIST_MAX || self.featured.is_some_and(|f| !(1..=3).contains(&f)) {
            return Err(ApiError::BadRequest);
        }
        let mut row = row_of(self, &self.omitted_locales)?;
        let cs = match &self.case_study {
            Some(cs) => {
                cs.check()?;
                cs.to_db()
            }
            None => Value::Null,
        };
        row["case_study"] = cs;
        Ok(row)
    }
    fn after_save<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        id: Uuid,
        old: Option<&'a Value>,
    ) -> BoxFuture<'a, Result<(), ApiError>> {
        Box::pin(async move {
            self.save_links(conn, id).await?;
            replace_links(
                conn,
                (
                    "DELETE FROM project_skills WHERE project_id = $1",
                    "INSERT INTO project_skills (project_id, skill_id)
                     SELECT DISTINCT $1, s FROM unnest($2::uuid[]) s",
                ),
                id,
                &self.skill_ids,
            )
            .await?;
            let refs = self
                .case_study
                .as_ref()
                .map(CaseStudy::media_refs)
                .unwrap_or_default();
            let ids: Vec<Uuid> = refs.iter().map(|r| r.0).collect();
            usage::require_kind(conn, &ids, "image").await?;
            usage::sync(conn, ContentKind::Project, id, &refs).await?;
            self.slug_history(conn, id, old).await?;
            self.featured_swap(conn, id, old).await
        })
    }
}

impl ProjectInput {
    async fn save_links(&self, conn: &mut PgConnection, id: Uuid) -> Result<(), ApiError> {
        sqlx::query!("DELETE FROM project_links WHERE project_id = $1", id)
            .execute(&mut *conn)
            .await
            .map_err(internal("links delete"))?;
        if self.links.is_empty() {
            return Ok(());
        }
        let urls: Vec<String> = self.links.iter().map(|l| l.url.clone()).collect();
        let en: Vec<Option<String>> = self.links.iter().map(|l| l.label_en.clone()).collect();
        let vi: Vec<Option<String>> = self.links.iter().map(|l| l.label_vi.clone()).collect();
        let verified: Vec<bool> = self.links.iter().map(|l| l.verified).collect();
        let checked: Vec<Option<String>> =
            self.links.iter().map(|l| l.checked_on.clone()).collect();
        sqlx::query(
            "INSERT INTO project_links (id, project_id, url, label_en, label_vi, verified, checked_on, position)
             SELECT gen_random_uuid(), $1, u, e, v, ok, c::date, (p - 1)::int
             FROM unnest($2::text[], $3::text[], $4::text[], $5::bool[], $6::text[])
                  WITH ORDINALITY AS l(u, e, v, ok, c, p)",
        )
        .bind(id)
        .bind(&urls)
        .bind(&en)
        .bind(&vi)
        .bind(&verified)
        .bind(&checked)
        .execute(conn)
        .await
        .map_err(write_error("links insert"))?;
        Ok(())
    }

    /// The old slug keeps answering with a 308 (FR-009); a slug taken back stops redirecting.
    async fn slug_history(
        &self,
        conn: &mut PgConnection,
        id: Uuid,
        old: Option<&Value>,
    ) -> Result<(), ApiError> {
        sqlx::query!(
            "DELETE FROM slug_history WHERE kind = 'project' AND old_slug = $1",
            self.slug
        )
        .execute(&mut *conn)
        .await
        .map_err(internal("slug history"))?;
        let Some(previous) = old.and_then(|o| o.get("slug")).and_then(Value::as_str) else {
            return Ok(());
        };
        if previous != self.slug {
            sqlx::query!(
                r#"INSERT INTO slug_history (kind, old_slug, item_id) VALUES ('project', $1, $2)
                   ON CONFLICT (kind, old_slug) DO UPDATE SET item_id = EXCLUDED.item_id,
                                                             changed_at = now()"#,
                previous,
                id
            )
            .execute(conn)
            .await
            .map_err(internal("slug history"))?;
        }
        Ok(())
    }

    /// Taking a featured number another project holds gives that project this one's old number
    /// (or none); the unique check runs at commit.
    async fn featured_swap(
        &self,
        conn: &mut PgConnection,
        id: Uuid,
        old: Option<&Value>,
    ) -> Result<(), ApiError> {
        let Some(n) = self.featured else {
            return Ok(());
        };
        let previous = old
            .and_then(|o| o.get("featured"))
            .and_then(Value::as_i64)
            .and_then(|v| i16::try_from(v).ok());
        if previous == Some(n) {
            return Ok(());
        }
        sqlx::query!(
            "UPDATE projects SET featured = $3, version = version + 1, updated_at = now()
             WHERE featured = $1 AND id <> $2",
            n,
            id,
            previous
        )
        .execute(conn)
        .await
        .map_err(write_error("featured swap"))?;
        Ok(())
    }
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ProjectLink {
    #[schema(value_type = String)]
    pub id: Uuid,
    pub url: String,
    pub label_en: Option<String>,
    pub label_vi: Option<String>,
    pub verified: bool,
    #[schema(value_type = Option<String>, format = Date)]
    pub checked_on: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    #[schema(value_type = String)]
    pub id: Uuid,
    pub slug: String,
    pub title_en: Option<String>,
    pub title_vi: Option<String>,
    pub summary_en: Option<String>,
    pub summary_vi: Option<String>,
    pub role_en: Option<String>,
    pub role_vi: Option<String>,
    pub start_month: String,
    pub end_month: Option<String>,
    pub featured: Option<i16>,
    pub position: i32,
    pub omitted_locales: Vec<String>,
    pub case_study: Option<CaseStudy>,
    pub links: Vec<ProjectLink>,
    #[schema(value_type = Vec<String>)]
    pub skill_ids: Vec<Uuid>,
    #[serde(flatten)]
    pub meta: Meta,
}

pub(crate) const PROJECT: Spec = Spec {
    kind: ContentKind::Project,
    table: "projects",
    select: select_sql!(
        "t.id, t.slug, t.title_en, t.title_vi, t.summary_en, t.summary_vi, t.role_en, t.role_vi, ",
        month_sql!("start_month"),
        ", ",
        month_sql!("end_month"),
        ", t.featured, t.position, t.omitted_locales, t.case_study, \
         (SELECT COALESCE(jsonb_agg(jsonb_build_object('id', l.id, 'url', l.url, \
                 'label_en', l.label_en, 'label_vi', l.label_vi, 'verified', l.verified, \
                 'checked_on', l.checked_on) ORDER BY l.position, l.id), '[]'::jsonb) \
            FROM project_links l WHERE l.project_id = t.id) AS links, \
         ARRAY(SELECT skill_id FROM project_skills WHERE project_id = t.id ORDER BY 1) AS skill_ids"
    ),
    columns: "slug, title_en, title_vi, summary_en, summary_vi, role_en, role_vi, start_month, \
              end_month, featured, omitted_locales, case_study",
    order: "position, start_month DESC, slug",
};

crud!(
    projects,
    PROJECT,
    ProjectInput,
    Project,
    "/projects",
    "/projects/{id}",
    "/projects/order",
    "listProjects",
    "createProject",
    "getProject",
    "updateProject",
    "deleteProject",
    "orderProjects"
);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn case_study_takes_camel_case_and_stores_evidence_url() {
        let cs: CaseStudy = serde_json::from_value(serde_json::json!({
            "context": [{"en": "Why"}],
            "results": [{"text": {"en": "Faster"}, "evidenceUrl": "https://example.com/x"}],
            "screenshots": ["00000000-0000-0000-0000-000000000001"]
        }))
        .unwrap();
        let db = cs.to_db();
        assert_eq!(db["results"][0]["evidence_url"], "https://example.com/x");
        assert!(db["results"][0].get("evidenceUrl").is_none());
        // The stored form reads back.
        let back: CaseStudy = serde_json::from_value(db).unwrap();
        assert_eq!(
            back.results[0].evidence_url.as_deref(),
            Some("https://example.com/x")
        );
        assert_eq!(cs.media_refs()[0].1, "caseStudy.screenshots[0]");
        assert!(serde_json::from_value::<CaseStudy>(serde_json::json!({"extra": 1})).is_err());
    }
}
