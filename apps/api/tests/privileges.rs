//! Feature 004 US8, FR-038–FR-041, SC-006 (research R10): privilege separation, driven by the
//! catalog so every table and function added later is covered automatically. The checks live in
//! `common/roles.rs`, shared with the upgrade test.
mod common;

use common::roles::*;
use sqlx::PgPool;

#[sqlx::test(migrations = false)]
async fn runtime_grants_match_the_data_model_exactly(pool: PgPool) {
    migrated(&pool).await;
    check_runtime_grants_match_the_data_model_exactly(&pool).await;
}

#[sqlx::test(migrations = false)]
async fn runtime_cannot_change_the_schema(pool: PgPool) {
    migrated(&pool).await;
    check_runtime_cannot_change_the_schema(&pool).await;
}

#[sqlx::test(migrations = false)]
async fn security_events_are_append_only_for_runtime(pool: PgPool) {
    migrated(&pool).await;
    check_security_events_are_append_only_for_runtime(&pool).await;
}

#[sqlx::test(migrations = false)]
async fn retention_can_only_purge_events_older_than_180_days(pool: PgPool) {
    migrated(&pool).await;
    check_retention_can_only_purge_events_older_than_180_days(&pool).await;
}

#[sqlx::test(migrations = false)]
async fn migrator_login_user_applies_migrations_and_owns_nothing(pool: PgPool) {
    common::own_by_migrator(&pool).await;
    apply_as_migrator_user(&pool).await;
    check_everything_owned_by_migrator(&pool).await;
    check_no_login_user_owns_anything_and_no_role_is_elevated(&pool).await;
}

#[sqlx::test(migrations = false)]
async fn purge_function_is_hardened(pool: PgPool) {
    migrated(&pool).await;
    check_purge_function_is_hardened(&pool).await;
}

#[sqlx::test(migrations = false)]
async fn no_login_user_owns_anything_and_no_role_is_elevated(pool: PgPool) {
    migrated(&pool).await;
    check_no_login_user_owns_anything_and_no_role_is_elevated(&pool).await;
}
