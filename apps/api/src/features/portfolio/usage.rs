//! `media_usages` upkeep (T026; data model § media_usages; FR-013, FR-020).
//!
//! Every save rewrites the usages of the saved item, so the table always lists exactly the media
//! an item references; a referenced asset cannot be deleted (`ON DELETE RESTRICT`, `409 in-use`)
//! and shows the item under "used in". Skills are protected the same way by the RESTRICT foreign
//! keys of `project_skills` and `experience_skills`.

use sqlx::PgConnection;
use uuid::Uuid;

use super::owner::{internal, write_error};
use crate::core::error::ApiError;
use crate::features::publishing::registry::ContentKind;

/// One reference: the asset and the field that holds it (e.g. `caseStudy.screenshots[2]`).
pub type Ref = (Uuid, String);

/// Replaces the usages of `(kind, owner)` with `refs`. An unknown media id is `400`.
pub async fn sync(
    conn: &mut PgConnection,
    kind: ContentKind,
    owner: Uuid,
    refs: &[Ref],
) -> Result<(), ApiError> {
    clear(conn, kind, owner).await?;
    if refs.is_empty() {
        return Ok(());
    }
    let (ids, fields): (Vec<Uuid>, Vec<String>) = refs.iter().cloned().unzip();
    sqlx::query!(
        r#"INSERT INTO media_usages (media_id, owner_kind, owner_id, field)
           SELECT m, $3, $4, f FROM unnest($1::uuid[], $2::text[]) AS u(m, f)
           ON CONFLICT DO NOTHING"#,
        &ids,
        &fields,
        kind.as_str(),
        owner
    )
    .execute(conn)
    .await
    .map_err(write_error("media usages"))?;
    Ok(())
}

pub async fn clear(
    conn: &mut PgConnection,
    kind: ContentKind,
    owner: Uuid,
) -> Result<(), ApiError> {
    sqlx::query!(
        "DELETE FROM media_usages WHERE owner_kind = $1 AND owner_id = $2",
        kind.as_str(),
        owner
    )
    .execute(conn)
    .await
    .map_err(internal("media usages clear"))?;
    Ok(())
}

/// `400` unless every id is an asset of `kind` (`image` or `document`).
pub async fn require_kind(
    conn: &mut PgConnection,
    ids: &[Uuid],
    kind: &str,
) -> Result<(), ApiError> {
    if ids.is_empty() {
        return Ok(());
    }
    let found = sqlx::query_scalar!(
        r#"SELECT count(DISTINCT id) AS "n!" FROM media_assets
           WHERE id = ANY($1) AND kind::text = $2"#,
        ids,
        kind
    )
    .fetch_one(conn)
    .await
    .map_err(internal("media kind check"))?;
    let distinct = ids.iter().collect::<std::collections::BTreeSet<_>>().len();
    if usize::try_from(found).ok() == Some(distinct) {
        Ok(())
    } else {
        Err(ApiError::BadRequest)
    }
}
