//! Owner CRUD for social profiles, experience and education (T027).

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::PgConnection;
use utoipa::ToSchema;
use utoipa_axum::router::OpenApiRouter;
use uuid::Uuid;

use super::{Editable, Meta, Month, Spec, crud, month_sql, row_of, select_sql, write_error};
use crate::AppState;
use crate::core::error::ApiError;
use crate::features::publishing::registry::{BoxFuture, ContentKind};

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .merge(social_profiles::router())
        .merge(experiences::router())
        .merge(education::router())
}

// --- Social profiles -------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum SocialPlatform {
    Github,
    Linkedin,
    Gitlab,
    Mastodon,
    Website,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all(deserialize = "camelCase"), deny_unknown_fields)]
pub struct SocialProfileInput {
    #[serde(skip_serializing)]
    pub version: i32,
    pub platform: SocialPlatform,
    /// `https://…`, at most 2,000 characters.
    pub url: String,
    pub label_en: Option<String>,
    pub label_vi: Option<String>,
    #[serde(default)]
    pub verified: bool,
    #[schema(value_type = Option<String>, format = Date)]
    pub checked_on: Option<String>,
    #[serde(default)]
    pub omitted_locales: Vec<String>,
}

impl Editable for SocialProfileInput {
    fn version(&self) -> i32 {
        self.version
    }
    fn row(&self) -> Result<Value, ApiError> {
        row_of(self, &self.omitted_locales)
    }
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all(serialize = "camelCase"))]
pub struct SocialProfile {
    #[schema(value_type = String)]
    pub id: Uuid,
    pub platform: SocialPlatform,
    pub url: String,
    pub label_en: Option<String>,
    pub label_vi: Option<String>,
    pub verified: bool,
    #[schema(value_type = Option<String>, format = Date)]
    pub checked_on: Option<String>,
    pub position: i32,
    pub omitted_locales: Vec<String>,
    #[serde(flatten)]
    pub meta: Meta,
}

pub(crate) const SOCIAL: Spec = Spec {
    kind: ContentKind::SocialProfile,
    table: "social_profiles",
    select: select_sql!(
        "t.id, t.platform, t.url, t.label_en, t.label_vi, t.verified, t.checked_on, t.position, \
         t.omitted_locales"
    ),
    columns: "platform, url, label_en, label_vi, verified, checked_on, omitted_locales",
    order: "position, created_at, id",
};

crud!(
    social_profiles,
    SOCIAL,
    SocialProfileInput,
    SocialProfile,
    "/social-profiles",
    "/social-profiles/{id}",
    "/social-profiles/order",
    "listSocialProfiles",
    "createSocialProfile",
    "getSocialProfile",
    "updateSocialProfile",
    "deleteSocialProfile",
    "orderSocialProfiles"
);

// --- Experience ------------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "kebab-case")]
pub enum ExperienceKind {
    FullTime,
    PartTime,
    Contract,
    Freelance,
    Internship,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all(deserialize = "camelCase"), deny_unknown_fields)]
pub struct ExperienceInput {
    #[serde(skip_serializing)]
    pub version: i32,
    pub organization_en: Option<String>,
    pub organization_vi: Option<String>,
    pub title_en: Option<String>,
    pub title_vi: Option<String>,
    pub kind: ExperienceKind,
    pub start_month: Month,
    pub end_month: Option<Month>,
    pub location_en: Option<String>,
    pub location_vi: Option<String>,
    #[serde(default)]
    pub remote: bool,
    /// One to five per locale to publish; each at most 400 characters.
    #[serde(default)]
    pub contributions_en: Vec<String>,
    #[serde(default)]
    pub contributions_vi: Vec<String>,
    #[serde(default)]
    pub omitted_locales: Vec<String>,
    /// Skills used (ids from skill groups).
    #[serde(default, skip_serializing)]
    #[schema(value_type = Vec<String>)]
    pub skill_ids: Vec<Uuid>,
    /// Related projects.
    #[serde(default, skip_serializing)]
    #[schema(value_type = Vec<String>)]
    pub project_ids: Vec<Uuid>,
}

/// Replaces a join table's rows for `owner` (unknown ids are `400`).
pub(crate) async fn replace_links(
    conn: &mut PgConnection,
    table_sql: (&'static str, &'static str),
    owner: Uuid,
    ids: &[Uuid],
) -> Result<(), ApiError> {
    let (delete, insert) = table_sql;
    sqlx::query(sqlx::AssertSqlSafe(delete))
        .bind(owner)
        .execute(&mut *conn)
        .await
        .map_err(write_error("join delete"))?;
    sqlx::query(sqlx::AssertSqlSafe(insert))
        .bind(owner)
        .bind(ids)
        .execute(&mut *conn)
        .await
        .map_err(write_error("join insert"))?;
    Ok(())
}

impl Editable for ExperienceInput {
    fn version(&self) -> i32 {
        self.version
    }
    fn row(&self) -> Result<Value, ApiError> {
        row_of(self, &self.omitted_locales)
    }
    fn after_save<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        id: Uuid,
        _old: Option<&'a Value>,
    ) -> BoxFuture<'a, Result<(), ApiError>> {
        Box::pin(async move {
            replace_links(
                conn,
                (
                    "DELETE FROM experience_skills WHERE experience_id = $1",
                    "INSERT INTO experience_skills (experience_id, skill_id)
                     SELECT DISTINCT $1, s FROM unnest($2::uuid[]) s",
                ),
                id,
                &self.skill_ids,
            )
            .await?;
            replace_links(
                conn,
                (
                    "DELETE FROM experience_projects WHERE experience_id = $1",
                    "INSERT INTO experience_projects (experience_id, project_id)
                     SELECT DISTINCT $1, p FROM unnest($2::uuid[]) p",
                ),
                id,
                &self.project_ids,
            )
            .await
        })
    }
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all(serialize = "camelCase"))]
pub struct Experience {
    #[schema(value_type = String)]
    pub id: Uuid,
    pub organization_en: Option<String>,
    pub organization_vi: Option<String>,
    pub title_en: Option<String>,
    pub title_vi: Option<String>,
    pub kind: ExperienceKind,
    /// `YYYY-MM`.
    pub start_month: String,
    pub end_month: Option<String>,
    pub location_en: Option<String>,
    pub location_vi: Option<String>,
    pub remote: bool,
    pub contributions_en: Vec<String>,
    pub contributions_vi: Vec<String>,
    pub position: i32,
    pub omitted_locales: Vec<String>,
    #[schema(value_type = Vec<String>)]
    pub skill_ids: Vec<Uuid>,
    #[schema(value_type = Vec<String>)]
    pub project_ids: Vec<Uuid>,
    #[serde(flatten)]
    pub meta: Meta,
}

pub(crate) const EXPERIENCE: Spec = Spec {
    kind: ContentKind::Experience,
    table: "experiences",
    select: select_sql!(
        "t.id, t.organization_en, t.organization_vi, t.title_en, t.title_vi, t.kind, ",
        month_sql!("start_month"),
        ", ",
        month_sql!("end_month"),
        ", t.location_en, t.location_vi, t.remote, t.contributions_en, t.contributions_vi, \
         t.position, t.omitted_locales, \
         ARRAY(SELECT skill_id FROM experience_skills WHERE experience_id = t.id ORDER BY 1) AS skill_ids, \
         ARRAY(SELECT project_id FROM experience_projects WHERE experience_id = t.id ORDER BY 1) AS project_ids"
    ),
    columns: "organization_en, organization_vi, title_en, title_vi, kind, start_month, end_month, \
              location_en, location_vi, remote, contributions_en, contributions_vi, omitted_locales",
    order: "position, start_month DESC, id",
};

crud!(
    experiences,
    EXPERIENCE,
    ExperienceInput,
    Experience,
    "/experiences",
    "/experiences/{id}",
    "/experiences/order",
    "listExperiences",
    "createExperience",
    "getExperience",
    "updateExperience",
    "deleteExperience",
    "orderExperiences"
);

// --- Education -------------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all(deserialize = "camelCase"), deny_unknown_fields)]
pub struct EducationInput {
    #[serde(skip_serializing)]
    pub version: i32,
    pub institution_en: Option<String>,
    pub institution_vi: Option<String>,
    pub qualification_en: Option<String>,
    pub qualification_vi: Option<String>,
    pub field_en: Option<String>,
    pub field_vi: Option<String>,
    pub start_month: Month,
    pub end_month: Option<Month>,
    pub notes_en: Option<String>,
    pub notes_vi: Option<String>,
    #[serde(default)]
    pub omitted_locales: Vec<String>,
}

impl Editable for EducationInput {
    fn version(&self) -> i32 {
        self.version
    }
    fn row(&self) -> Result<Value, ApiError> {
        row_of(self, &self.omitted_locales)
    }
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all(serialize = "camelCase"))]
pub struct Education {
    #[schema(value_type = String)]
    pub id: Uuid,
    pub institution_en: Option<String>,
    pub institution_vi: Option<String>,
    pub qualification_en: Option<String>,
    pub qualification_vi: Option<String>,
    pub field_en: Option<String>,
    pub field_vi: Option<String>,
    pub start_month: String,
    pub end_month: Option<String>,
    pub notes_en: Option<String>,
    pub notes_vi: Option<String>,
    pub position: i32,
    pub omitted_locales: Vec<String>,
    #[serde(flatten)]
    pub meta: Meta,
}

pub(crate) const EDUCATION: Spec = Spec {
    kind: ContentKind::Education,
    table: "education",
    select: select_sql!(
        "t.id, t.institution_en, t.institution_vi, t.qualification_en, t.qualification_vi, \
         t.field_en, t.field_vi, ",
        month_sql!("start_month"),
        ", ",
        month_sql!("end_month"),
        ", t.notes_en, t.notes_vi, t.position, t.omitted_locales"
    ),
    columns: "institution_en, institution_vi, qualification_en, qualification_vi, field_en, \
              field_vi, start_month, end_month, notes_en, notes_vi, omitted_locales",
    order: "position, start_month DESC, id",
};

crud!(
    education,
    EDUCATION,
    EducationInput,
    Education,
    "/education",
    "/education/{id}",
    "/education/order",
    "listEducation",
    "createEducation",
    "getEducation",
    "updateEducation",
    "deleteEducation",
    "orderEducation"
);
