//! Owner CRUD for skill groups and their skills (T027). Skills have no state of their own; a
//! group save replaces its skill list. Removing a skill a project or experience uses is
//! `409 in-use` (RESTRICT foreign keys, FR-013).

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::PgConnection;
use utoipa::ToSchema;
use utoipa_axum::router::OpenApiRouter;
use uuid::Uuid;

use super::{Editable, Meta, Spec, crud, internal, row_of, select_sql, titled, write_error};
use crate::AppState;
use crate::core::error::ApiError;
use crate::features::publishing::registry::{BoxFuture, ContentKind};

pub fn router() -> OpenApiRouter<AppState> {
    skill_groups::router()
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all(deserialize = "camelCase"), deny_unknown_fields)]
pub struct SkillInput {
    /// Absent for a new skill.
    #[schema(value_type = Option<String>)]
    pub id: Option<Uuid>,
    /// 1–60 characters.
    pub name: String,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all(deserialize = "camelCase"), deny_unknown_fields)]
pub struct SkillGroupInput {
    #[serde(skip_serializing)]
    pub version: i32,
    pub area_en: Option<String>,
    pub area_vi: Option<String>,
    #[serde(default)]
    pub omitted_locales: Vec<String>,
    /// The whole list, in order; skills left out are removed.
    #[serde(default, skip_serializing)]
    pub skills: Vec<SkillInput>,
}

impl Editable for SkillGroupInput {
    fn version(&self) -> i32 {
        self.version
    }
    fn row(&self) -> Result<Value, ApiError> {
        if self.skills.len() > 100 {
            return Err(ApiError::BadRequest);
        }
        row_of(self, &self.omitted_locales)
    }
    fn after_save<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        id: Uuid,
        _old: Option<&'a Value>,
    ) -> BoxFuture<'a, Result<(), ApiError>> {
        Box::pin(save_skills(conn, id, &self.skills))
    }
}

async fn save_skills(
    conn: &mut PgConnection,
    group: Uuid,
    skills: &[SkillInput],
) -> Result<(), ApiError> {
    let existing: Vec<Uuid> =
        sqlx::query_scalar!("SELECT id FROM skills WHERE group_id = $1", group)
            .fetch_all(&mut *conn)
            .await
            .map_err(internal("skills"))?;
    let kept: Vec<Uuid> = skills.iter().filter_map(|s| s.id).collect();
    if kept.iter().any(|k| !existing.contains(k))
        || kept.len() != kept.iter().collect::<std::collections::BTreeSet<_>>().len()
    {
        return Err(ApiError::BadRequest);
    }
    let removed: Vec<Uuid> = existing.into_iter().filter(|e| !kept.contains(e)).collect();
    if !removed.is_empty() {
        let refs: Vec<(String, Uuid)> = sqlx::query_as(
            "SELECT DISTINCT 'project', project_id FROM project_skills WHERE skill_id = ANY($1)
             UNION SELECT DISTINCT 'experience', experience_id FROM experience_skills
                   WHERE skill_id = ANY($1)
             ORDER BY 1, 2",
        )
        .bind(&removed)
        .fetch_all(&mut *conn)
        .await
        .map_err(internal("skill references"))?;
        if !refs.is_empty() {
            // Skills are referenced only by portfolio items, which this module's registry names.
            let used_by = titled(conn, &crate::features::portfolio::registry(), refs).await?;
            return Err(ApiError::InUse { used_by });
        }
        sqlx::query!("DELETE FROM skills WHERE id = ANY($1)", &removed)
            .execute(&mut *conn)
            .await
            .map_err(internal("skills delete"))?;
    }
    let ids: Vec<Uuid> = skills
        .iter()
        .map(|s| s.id.unwrap_or_else(Uuid::new_v4))
        .collect();
    let names: Vec<String> = skills.iter().map(|s| s.name.trim().to_owned()).collect();
    sqlx::query!(
        r#"INSERT INTO skills (id, group_id, name, position)
           SELECT i, $3, n, (p - 1)::int FROM unnest($1::uuid[], $2::text[]) WITH ORDINALITY AS u(i, n, p)
           ON CONFLICT (id) DO UPDATE SET name = EXCLUDED.name, position = EXCLUDED.position,
                                          updated_at = now()"#,
        &ids,
        &names,
        group
    )
    .execute(conn)
    .await
    .map_err(write_error("skills upsert"))?;
    Ok(())
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct Skill {
    #[schema(value_type = String)]
    pub id: Uuid,
    pub name: String,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all(serialize = "camelCase"))]
pub struct SkillGroup {
    #[schema(value_type = String)]
    pub id: Uuid,
    pub area_en: Option<String>,
    pub area_vi: Option<String>,
    pub position: i32,
    pub omitted_locales: Vec<String>,
    pub skills: Vec<Skill>,
    #[serde(flatten)]
    pub meta: Meta,
}

pub(crate) const SKILL_GROUP: Spec = Spec {
    kind: ContentKind::SkillGroup,
    table: "skill_groups",
    select: select_sql!(
        "t.id, t.area_en, t.area_vi, t.position, t.omitted_locales, \
         (SELECT COALESCE(jsonb_agg(jsonb_build_object('id', s.id, 'name', s.name) \
                                    ORDER BY s.position, s.name), '[]'::jsonb) \
            FROM skills s WHERE s.group_id = t.id) AS skills"
    ),
    columns: "area_en, area_vi, omitted_locales",
    order: "position, created_at, id",
};

crud!(
    skill_groups,
    SKILL_GROUP,
    SkillGroupInput,
    SkillGroup,
    "/skill-groups",
    "/skill-groups/{id}",
    "/skill-groups/order",
    "listSkillGroups",
    "createSkillGroup",
    "getSkillGroup",
    "updateSkillGroup",
    "deleteSkillGroup",
    "orderSkillGroups"
);
