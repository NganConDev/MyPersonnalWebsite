//! Feature 004 SC-006, FR-041 (research R10): upgrading a volume created before Feature 004 is
//! non-destructive and idempotent, and the result passes the privilege suite.
//!
//! Runs the real shell scripts: `tests/fixtures/pre004/10-app-role.sh` (a verbatim copy of the
//! script on `main` before 004) builds the old layout, then `infra/db/init/10-app-role.sh` upgrades
//! it, twice. Needs `psql` on PATH (`make test` adds `scripts/psql-shim` when none is installed)
//! and the role variables from `.env` (CI: the role-init step exports them).
mod common;

use std::path::{Path, PathBuf};
use std::process::Command;

use common::roles::*;
use sqlx::{Connection, PgPool};

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn env(name: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| {
        panic!("{name} is not set: run through `make test`, which loads .env (CI: role-init step)")
    })
}

/// Runs a role script against `db` as the bootstrap user, with the environment it expects.
fn run_script(script: &Path, db: &str) {
    let out = Command::new("bash")
        .arg(script)
        .env("POSTGRES_DB", db)
        .env("POSTGRES_USER", env("POSTGRES_USER"))
        .env("APP_DB_USER", runtime_user())
        .env("APP_DB_PASSWORD", env("APP_DB_PASSWORD"))
        .env("MIGRATION_DB_USER", migrator_user())
        .env("MIGRATION_DB_PASSWORD", env("MIGRATION_DB_PASSWORD"))
        .env("RETENTION_DB_USER", retention_user())
        .env("RETENTION_DB_PASSWORD", env("RETENTION_DB_PASSWORD"))
        .output()
        .expect("bash");
    assert!(
        out.status.success(),
        "{} failed:\n{}",
        script.display(),
        String::from_utf8_lossy(&out.stderr)
    );
}

/// Everything the upgrade must not change (data) and everything a second run must not change
/// (catalog): row data, migration history, owners and ACLs.
async fn snapshot(pool: &PgPool) -> (Vec<String>, Vec<String>) {
    // Not macros: these tables exist only inside this test's database.
    let data = sqlx::query_scalar::<_, String>(
        "SELECT x FROM (
           SELECT 'canary:' || id || ':' || note AS x FROM public.legacy_canary
           UNION ALL SELECT 'migration:' || version || ':' || encode(checksum, 'hex')
             || ':' || success FROM public._sqlx_migrations
         ) s ORDER BY 1",
    )
    .fetch_all(pool)
    .await
    .unwrap();
    let catalog = sqlx::query_scalar!(
        r#"SELECT x AS "x!" FROM (
             SELECT 'rel:' || relname || ':' || pg_get_userbyid(relowner) || ':'
               || coalesce(relacl::text, '') AS x
             FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace
             WHERE n.nspname = 'public'
             UNION ALL SELECT 'db:' || pg_get_userbyid(datdba) || ':' || coalesce(datacl::text, '')
               FROM pg_database WHERE datname = current_database()
             UNION ALL SELECT 'schema:' || pg_get_userbyid(nspowner) || ':'
               || coalesce(nspacl::text, '') FROM pg_namespace WHERE nspname = 'public'
           ) s ORDER BY 1"#
    )
    .fetch_all(pool)
    .await
    .unwrap();
    (data, catalog)
}

#[sqlx::test(migrations = false)]
async fn pre_004_volume_upgrades_without_data_change_and_idempotently(pool: PgPool) {
    let db = sqlx::query_scalar!(r#"SELECT current_database() AS "d!""#)
        .fetch_one(&pool)
        .await
        .unwrap();

    // The scripts set the three login users' passwords: only run them when doing so changes
    // nothing (see `require_matching_logins`).
    require_matching_logins(
        &pool,
        &[
            (runtime_user(), "APP_DB_PASSWORD"),
            (migrator_user(), "MIGRATION_DB_PASSWORD"),
            (retention_user(), "RETENTION_DB_PASSWORD"),
        ],
    )
    .await;

    // 1. A volume as `main` left it: the app user owns the database and its objects, and the old
    //    in-process migrator has created its history table.
    run_script(
        &repo().join("apps/api/tests/fixtures/pre004/10-app-role.sh"),
        &db,
    );
    let mut app = sqlx::PgConnection::connect_with(&pool.connect_options())
        .await
        .unwrap();
    sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
        r#"SET SESSION AUTHORIZATION "{}";
           CREATE TABLE public._sqlx_migrations (
             version BIGINT PRIMARY KEY, description TEXT NOT NULL,
             installed_on TIMESTAMPTZ NOT NULL DEFAULT now(), success BOOLEAN NOT NULL,
             checksum BYTEA NOT NULL, execution_time BIGINT NOT NULL);
           INSERT INTO public._sqlx_migrations VALUES (1, 'legacy', now(), true, '\xab', 1);
           CREATE TABLE public.legacy_canary (id serial PRIMARY KEY, note text NOT NULL);
           INSERT INTO public.legacy_canary (note) VALUES ('one'), ('two'), ('three');"#,
        runtime_user()
    )))
    .execute(&mut app)
    .await
    .unwrap();
    drop(app);
    let (data_before, _) = snapshot(&pool).await;

    // 2. Upgrade twice: data unchanged, and the second run changes nothing at all.
    let script = repo().join("infra/db/init/10-app-role.sh");
    run_script(&script, &db);
    let first = snapshot(&pool).await;
    run_script(&script, &db);
    let second = snapshot(&pool).await;
    assert_eq!(first.0, data_before, "the upgrade changed data");
    assert_eq!(second, first, "the second run changed something");
    check_everything_owned_by_migrator(&pool).await;

    // 3. The legacy history row is not part of this binary's set, so remove it the way an operator
    //    would before the first 004 migrate (it came from the fixture, not from a real release).
    sqlx::query("DELETE FROM public._sqlx_migrations WHERE description = 'legacy'")
        .execute(&pool)
        .await
        .unwrap();
    apply_as_migrator_user(&pool).await;
    check_all(&pool).await;
    let canaries = sqlx::query_scalar::<_, i64>("SELECT count(*) FROM public.legacy_canary")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(canaries, 3);
}
