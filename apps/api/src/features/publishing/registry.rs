//! Registered publishers (005 R3, R11; T014, T040).
//!
//! `publishing` cannot depend on `portfolio` (or 006's blog), so each content module registers a
//! [`Publisher`] for every table it owns: the table, how to name a row for people, and its publish
//! validation. The scheduler walks the registry; [`Registry::describe`] turns an audit event's
//! `{kind, id}` into a title at display time (security activity "Content" filter, 006A feed).

use std::future::Future;
use std::pin::Pin;

use serde::Serialize;
use sqlx::PgConnection;
use uuid::Uuid;

use crate::core::error::FieldProblem;

/// Every kind of publishable content. Serialized into audit `details.kind` and `media_usages`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ContentKind {
    Profile,
    ContactChannel,
    SocialProfile,
    Experience,
    Education,
    SkillGroup,
    Project,
    Resume,
    Media,
}

impl ContentKind {
    pub const ALL: [Self; 9] = [
        Self::Profile,
        Self::ContactChannel,
        Self::SocialProfile,
        Self::Experience,
        Self::Education,
        Self::SkillGroup,
        Self::Project,
        Self::Resume,
        Self::Media,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Profile => "profile",
            Self::ContactChannel => "contact_channel",
            Self::SocialProfile => "social_profile",
            Self::Experience => "experience",
            Self::Education => "education",
            Self::SkillGroup => "skill_group",
            Self::Project => "project",
            Self::Resume => "resume",
            Self::Media => "media",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.as_str() == s)
    }

    /// Single-row documents (`id = 1`): no schedule, no archive, no delete.
    pub fn is_singleton(self) -> bool {
        matches!(self, Self::Profile | Self::ContactChannel)
    }
}

/// What caused a content event (audit `details.trigger`; the 006A feed filters on `schedule`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Trigger {
    Owner,
    Schedule,
    Import,
}

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// Publish validation of one row, inside the caller's transaction: every problem, empty if valid.
pub type ValidateFn =
    for<'c> fn(&'c mut PgConnection, Uuid) -> BoxFuture<'c, Result<Vec<FieldProblem>, sqlx::Error>>;

/// One publishable table.
#[derive(Clone, Copy)]
pub struct Publisher {
    pub kind: ContentKind,
    /// Base table with a `uuid` `id` and the publishable columns. A code constant, never input.
    pub table: &'static str,
    /// SQL expression naming a row for people, e.g. `COALESCE(title_en, title_vi, slug)`.
    pub title_sql: &'static str,
    pub validate: ValidateFn,
}

/// The publishers of every content module, assembled at startup.
#[derive(Clone, Default)]
pub struct Registry {
    publishers: Vec<Publisher>,
    /// Profile and contact (`id = 1`): validated like the others, never scheduled, so kept out of
    /// [`Registry::publishers`], which the scheduler walks.
    singletons: Vec<Publisher>,
}

impl Registry {
    pub fn new(publishers: impl IntoIterator<Item = Publisher>) -> Self {
        Self {
            publishers: publishers.into_iter().collect(),
            singletons: Vec::new(),
        }
    }

    pub fn with_singletons(mut self, singletons: impl IntoIterator<Item = Publisher>) -> Self {
        self.singletons = singletons.into_iter().collect();
        self
    }

    fn any(&self, kind: ContentKind) -> Option<&Publisher> {
        self.get(kind)
            .or_else(|| self.singletons.iter().find(|p| p.kind == kind))
    }

    /// Security review N1 (FR-006): the publish problems of a row that is live (`published` or
    /// `scheduled`); empty for any other state. Saves of live rows call this inside their
    /// transaction, after the write, and refuse when it is not empty, so an edit can never put
    /// on the site what publishing would have refused.
    pub async fn live_problems(
        &self,
        conn: &mut PgConnection,
        kind: ContentKind,
        id: Uuid,
    ) -> Result<Vec<FieldProblem>, sqlx::Error> {
        let Some(p) = self.any(kind) else {
            return Ok(Vec::new());
        };
        // Table names are code constants from the registry, never request input.
        let state: Option<String> = if kind.is_singleton() {
            let sql = format!("SELECT state::text FROM {} WHERE id = 1", p.table);
            sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
                .fetch_optional(&mut *conn)
                .await?
        } else {
            let sql = format!("SELECT state::text FROM {} WHERE id = $1", p.table);
            sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
                .bind(id)
                .fetch_optional(&mut *conn)
                .await?
        };
        if !matches!(state.as_deref(), Some("published" | "scheduled")) {
            return Ok(Vec::new());
        }
        (p.validate)(conn, id).await
    }

    /// N1 for media metadata: the problems a medium's current metadata causes in the live items
    /// that use it (only the problems on the fields where they use it), each field prefixed
    /// `<kind>[<id>].`, as publish prefixes `media[<id>].`.
    pub async fn live_users_problems(
        &self,
        conn: &mut PgConnection,
        media_id: Uuid,
    ) -> Result<Vec<FieldProblem>, sqlx::Error> {
        let uses: Vec<(String, Uuid, String)> = sqlx::query_as(
            "SELECT owner_kind, owner_id, field FROM media_usages WHERE media_id = $1
             ORDER BY owner_kind, owner_id, field",
        )
        .bind(media_id)
        .fetch_all(&mut *conn)
        .await?;
        let mut out = Vec::new();
        let mut done: Vec<(String, Uuid)> = Vec::new();
        for (owner_kind, owner_id, _) in &uses {
            if done.contains(&(owner_kind.clone(), *owner_id)) {
                continue;
            }
            done.push((owner_kind.clone(), *owner_id));
            let Some(kind) = ContentKind::parse(owner_kind) else {
                continue;
            };
            let fields: Vec<&str> = uses
                .iter()
                .filter(|(k, i, _)| k == owner_kind && i == owner_id)
                .map(|(_, _, f)| f.as_str())
                .collect();
            for mut p in self.live_problems(conn, kind, *owner_id).await? {
                if fields.contains(&p.field.as_str()) {
                    p.field = format!("{owner_kind}[{owner_id}].{}", p.field);
                    out.push(p);
                }
            }
        }
        Ok(out)
    }

    pub fn publishers(&self) -> &[Publisher] {
        &self.publishers
    }

    pub fn get(&self, kind: ContentKind) -> Option<&Publisher> {
        self.publishers.iter().find(|p| p.kind == kind)
    }

    /// A display title for an audit row, `None` when the row is gone ("Deleted <type>").
    /// Singletons have no id and are named by their kind.
    pub async fn describe(
        &self,
        conn: &mut PgConnection,
        kind: ContentKind,
        id: Option<Uuid>,
    ) -> Result<Option<String>, sqlx::Error> {
        match (kind, id) {
            (ContentKind::Profile, _) => return Ok(Some("Profile".to_owned())),
            (ContentKind::ContactChannel, _) => return Ok(Some("Contact".to_owned())),
            (_, None) => return Ok(None),
            _ => {}
        }
        let Some(p) = self.get(kind) else {
            return Ok(None);
        };
        // Table and expression are code constants from the registry, never request input.
        let sql = format!(
            "SELECT ({})::text FROM {} WHERE id = $1",
            p.title_sql, p.table
        );
        let title: Option<Option<String>> = sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
            .bind(id)
            .fetch_optional(conn)
            .await?;
        Ok(title.map(|t| t.unwrap_or_default()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_round_trip_and_singletons() {
        for k in ContentKind::ALL {
            assert_eq!(ContentKind::parse(k.as_str()), Some(k));
            assert_eq!(
                serde_json::to_value(k).unwrap(),
                serde_json::Value::String(k.as_str().to_owned())
            );
        }
        assert!(ContentKind::Profile.is_singleton());
        assert!(!ContentKind::Project.is_singleton());
        assert_eq!(ContentKind::parse("posts"), None);
        assert_eq!(serde_json::to_value(Trigger::Schedule).unwrap(), "schedule");
    }
}
