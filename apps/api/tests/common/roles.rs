//! Privilege checks shared by `privileges.rs` and `upgrade.rs` (Feature 004 R10, data-model.md
//! § Role privileges). Each check acts as the real login user: `SET ROLE <login user>` from the
//! bootstrap connection drops superuser rights, so PostgreSQL evaluates exactly that user's
//! inherited privileges. Login users and group roles are cluster-wide, created by
//! `infra/db/init/10-app-role.sh` (`make db-roles`; in CI, the role-init step).

use super::own_by_migrator;
use api::core::db::{MIGRATOR, apply};
use sqlx::{Connection, PgConnection, PgPool};

pub fn login(var: &str, default: &str) -> String {
    std::env::var(var).unwrap_or_else(|_| default.to_owned())
}

pub fn runtime_user() -> String {
    login("APP_DB_USER", "platform_app")
}
pub fn retention_user() -> String {
    login("RETENTION_DB_USER", "platform_retention")
}
pub fn migrator_user() -> String {
    login("MIGRATION_DB_USER", "platform_migrator")
}

/// Fails, with a message naming only the variables, unless every `(login user, password
/// variable)` pair already logs in to this cluster.
///
/// Login users are cluster-wide, and `#[sqlx::test]` loads the passwords from the nearest `.env`.
/// On a shared test cluster another checkout's `.env` may differ from the one that set the
/// passwords; a test that then resets them (the role scripts do) locks the owning stack's api and
/// jobs out, and a test that logs in with them fails for a reason that has nothing to do with
/// the code. So such tests check first and stop with a clear message.
pub async fn require_matching_logins(pool: &PgPool, logins: &[(String, &str)]) {
    let mut mismatched = Vec::new();
    for (user, var) in logins {
        let password = std::env::var(var).unwrap_or_else(|_| {
            panic!(
                "{var} is not set: run through `make test`, which loads .env (CI: role-init step)"
            )
        });
        let opts = pool
            .connect_options()
            .as_ref()
            .clone()
            .username(user)
            .password(&password);
        match PgConnection::connect_with(&opts).await {
            Ok(conn) => drop(conn),
            // 28P01 invalid_password.
            Err(sqlx::Error::Database(e)) if e.code().as_deref() == Some("28P01") => {
                mismatched.push(*var);
            }
            // Any other refusal after authentication (no CONNECT, …) still proves the password.
            Err(sqlx::Error::Database(_)) => {}
            Err(e) => panic!("cannot reach the cluster as {user}: {e}"),
        }
    }
    assert!(
        mismatched.is_empty(),
        "{mismatched:?} from this .env do not match the cluster's login users, so this .env \
         belongs to another stack. Run the suite with the .env of the stack that owns this \
         cluster; tests never reset shared passwords"
    );
}

/// A migrated database, owned the way production is.
pub async fn migrated(pool: &PgPool) {
    own_by_migrator(pool).await;
    let mut conn = pool.acquire().await.unwrap();
    apply(&mut conn, &MIGRATOR).await.unwrap();
}

/// A fresh connection acting as `user` (not pooled, so the role never leaks to another test).
pub async fn as_user(pool: &PgPool, user: &str) -> PgConnection {
    let opts = pool.connect_options();
    let mut conn = PgConnection::connect_with(&opts).await.unwrap();
    sqlx::raw_sql(sqlx::AssertSqlSafe(format!(r#"SET ROLE "{user}""#)))
        .execute(&mut conn)
        .await
        .unwrap();
    conn
}

/// Runs `sql` in a savepoint and reports whether PostgreSQL refused it for lack of privilege.
pub async fn refused(conn: &mut PgConnection, sql: &str) -> bool {
    let mut tx = conn.begin().await.unwrap();
    let result = sqlx::raw_sql(sqlx::AssertSqlSafe(sql.to_owned()))
        .execute(&mut *tx)
        .await;
    let _ = tx.rollback().await;
    match result {
        // 42501 insufficient_privilege; 42P01 undefined_table can't happen for listed tables.
        Err(sqlx::Error::Database(db)) => db.code().as_deref() == Some("42501"),
        _ => false,
    }
}

pub async fn public_tables(pool: &PgPool) -> Vec<String> {
    sqlx::query_scalar!(
        r#"SELECT tablename AS "t!" FROM pg_tables WHERE schemaname = 'public' ORDER BY 1"#
    )
    .fetch_all(pool)
    .await
    .unwrap()
}

/// Table privileges `role` holds through any path (direct or inherited).
pub async fn table_privileges(pool: &PgPool, role: &str, table: &str) -> Vec<&'static str> {
    let mut held = Vec::new();
    for privilege in [
        "SELECT",
        "INSERT",
        "UPDATE",
        "DELETE",
        "TRUNCATE",
        "REFERENCES",
        "TRIGGER",
    ] {
        let has = sqlx::query_scalar!(
            r#"SELECT has_table_privilege($1, ('public.' || quote_ident($2))::regclass, $3) AS "h!""#,
            role,
            table,
            privilege
        )
        .fetch_one(pool)
        .await
        .unwrap();
        if has {
            held.push(privilege);
        }
    }
    held
}

/// data-model.md § Role privileges, for the runtime login user.
/// Tables that predate Feature 004 and are not in the data model keep no runtime access once the
/// app user stops owning them (`upgrade.rs` canary).
pub fn expected_runtime(table: &str) -> Vec<&'static str> {
    match table {
        "legacy_canary" => vec![],
        "security_events" => vec!["SELECT", "INSERT"],
        "_sqlx_migrations" => vec!["SELECT"],
        _ => vec!["SELECT", "INSERT", "UPDATE", "DELETE"],
    }
}

pub async fn check_runtime_grants_match_the_data_model_exactly(pool: &PgPool) {
    let tables = public_tables(pool).await;
    assert!(tables.contains(&"sessions".to_owned()), "{tables:?}");
    assert!(tables.contains(&"security_events".to_owned()), "{tables:?}");
    for table in &tables {
        assert_eq!(
            table_privileges(pool, &runtime_user(), table).await,
            expected_runtime(table),
            "runtime on {table}"
        );
        assert_eq!(
            table_privileges(pool, &retention_user(), table).await,
            Vec::<&str>::new(),
            "retention on {table}"
        );
    }
}

pub async fn check_runtime_cannot_change_the_schema(pool: &PgPool) {
    let mut rt = as_user(pool, &runtime_user()).await;
    for sql in [
        "CREATE TABLE public.intruder (id int)",
        "CREATE FUNCTION public.intruder() RETURNS int LANGUAGE sql AS 'SELECT 1'",
        "CREATE ROLE intruder",
        "ALTER TABLE public.sessions ADD COLUMN intruder int",
        "DROP TABLE public.sessions",
        "ALTER TABLE public.security_events OWNER TO CURRENT_USER",
        "CREATE SCHEMA intruder",
    ] {
        assert!(refused(&mut rt, sql).await, "runtime was allowed: {sql}");
    }
    for table in public_tables(pool).await {
        let sql = format!(r#"TRUNCATE public."{table}""#);
        assert!(refused(&mut rt, &sql).await, "runtime was allowed: {sql}");
    }
}

pub async fn check_security_events_are_append_only_for_runtime(pool: &PgPool) {
    let mut rt = as_user(pool, &runtime_user()).await;
    sqlx::raw_sql(
        "INSERT INTO public.security_events (event_type, outcome) VALUES ('signed_out', 'success')",
    )
    .execute(&mut rt)
    .await
    .unwrap();
    for sql in [
        "UPDATE public.security_events SET outcome = 'failure'",
        "DELETE FROM public.security_events",
        "TRUNCATE public.security_events",
        "SELECT public.purge_expired_security_events()",
        "CREATE TRIGGER t BEFORE INSERT ON public.security_events \
         FOR EACH ROW EXECUTE FUNCTION suppress_redundant_updates_trigger()",
    ] {
        assert!(refused(&mut rt, sql).await, "runtime was allowed: {sql}");
    }
}

pub async fn check_retention_can_only_purge_events_older_than_180_days(pool: &PgPool) {
    let count = || async {
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM public.security_events")
            .fetch_one(pool)
            .await
            .unwrap()
    };
    let before = count().await;
    sqlx::raw_sql(
        "INSERT INTO public.security_events (event_type, outcome, occurred_at) VALUES
           ('signed_out', 'success', now() - interval '181 days'),
           ('signed_out', 'success', now() - interval '181 days'),
           ('signed_out', 'success', now() - interval '179 days'),
           ('signed_out', 'success', now())",
    )
    .execute(pool)
    .await
    .unwrap();

    let mut ret = as_user(pool, &retention_user()).await;
    for table in public_tables(pool).await {
        for sql in [
            format!(r#"SELECT 1 FROM public."{table}" LIMIT 1"#),
            format!(r#"DELETE FROM public."{table}""#),
            format!(r#"TRUNCATE public."{table}""#),
        ] {
            assert!(
                refused(&mut ret, &sql).await,
                "retention was allowed: {sql}"
            );
        }
    }
    assert!(refused(&mut ret, "CREATE TABLE public.intruder (id int)").await);

    let purged: i64 = sqlx::query_scalar("SELECT public.purge_expired_security_events()")
        .fetch_one(&mut ret)
        .await
        .unwrap();
    assert_eq!(purged, 2);
    assert_eq!(count().await, before + 2, "only the two old rows go");
}

/// Applies the real migrations as the migrator **login user** (not the bootstrap superuser).
pub async fn apply_as_migrator_user(pool: &PgPool) {
    let opts = pool.connect_options();
    let mut conn = PgConnection::connect_with(&opts).await.unwrap();
    sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
        r#"SET SESSION AUTHORIZATION "{}""#,
        migrator_user()
    )))
    .execute(&mut conn)
    .await
    .unwrap();
    apply(&mut conn, &MIGRATOR).await.unwrap();
    let _ = conn.close().await;
}

/// Every relation, routine and type in `public` belongs to `app_migrator`.
pub async fn check_everything_owned_by_migrator(pool: &PgPool) {
    let foreign = sqlx::query_scalar!(
        r#"SELECT count(*) AS "n!" FROM (
             SELECT relowner AS o FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace
               WHERE n.nspname = 'public'
             UNION ALL SELECT proowner FROM pg_proc p JOIN pg_namespace n ON n.oid = p.pronamespace
               WHERE n.nspname = 'public'
             UNION ALL SELECT typowner FROM pg_type t JOIN pg_namespace n ON n.oid = t.typnamespace
               WHERE n.nspname = 'public' AND t.typrelid = 0 AND t.typelem = 0
           ) x WHERE pg_get_userbyid(o) <> 'app_migrator'"#
    )
    .fetch_one(pool)
    .await
    .unwrap();
    assert_eq!(foreign, 0, "every object in public belongs to app_migrator");
}

/// T015 and T016 together.
pub async fn check_all(pool: &PgPool) {
    check_runtime_grants_match_the_data_model_exactly(pool).await;
    check_runtime_cannot_change_the_schema(pool).await;
    check_security_events_are_append_only_for_runtime(pool).await;
    check_retention_can_only_purge_events_older_than_180_days(pool).await;
    check_purge_function_is_hardened(pool).await;
    check_no_login_user_owns_anything_and_no_role_is_elevated(pool).await;
    check_everything_owned_by_migrator(pool).await;
}

// --- T016: catalog assertions ---

pub async fn check_purge_function_is_hardened(pool: &PgPool) {
    let f = sqlx::query!(
        r#"SELECT p.prosecdef AS "definer!", p.proconfig AS "config",
                  pg_get_userbyid(p.proowner) AS "owner!", p.pronargs AS "nargs!",
                  has_function_privilege('public', p.oid, 'EXECUTE') AS "public_exec!"
           FROM pg_proc p JOIN pg_namespace n ON n.oid = p.pronamespace
           WHERE n.nspname = 'public' AND p.proname = 'purge_expired_security_events'"#
    )
    .fetch_one(pool)
    .await
    .unwrap();
    assert!(f.definer, "SECURITY DEFINER");
    assert_eq!(
        f.config,
        Some(vec!["search_path=pg_catalog, pg_temp".to_owned()])
    );
    assert_eq!(f.owner, "app_migrator");
    assert_eq!(f.nargs, 0);
    assert!(!f.public_exec, "PUBLIC must not execute it");

    // EXECUTE on any public function: only app_retention (and the owner) on the purge, and
    // app_runtime on the 005 CHECK helpers (constraints run them as the inserting role).
    let grants = sqlx::query!(
        r#"SELECT p.proname AS "fn!", r.rolname AS "role!"
           FROM pg_proc p JOIN pg_namespace n ON n.oid = p.pronamespace
           CROSS JOIN pg_roles r
           WHERE n.nspname = 'public'
             AND r.rolname IN ('app_runtime', 'app_retention', $1, $2)
             AND has_function_privilege(r.oid, p.oid, 'EXECUTE')
           ORDER BY 1, 2"#,
        runtime_user(),
        retention_user()
    )
    .fetch_all(pool)
    .await
    .unwrap();
    let grants: Vec<_> = grants.into_iter().map(|g| (g.r#fn, g.role)).collect();
    let mut expected = vec![
        (
            "purge_expired_security_events".to_owned(),
            "app_retention".to_owned(),
        ),
        ("purge_expired_security_events".to_owned(), retention_user()),
    ];
    for helper in ["is_safe_file_name", "text_array_within"] {
        expected.push((helper.to_owned(), "app_runtime".to_owned()));
        expected.push((helper.to_owned(), runtime_user()));
    }
    expected.sort();
    assert_eq!(grants, expected);
}

pub async fn check_no_login_user_owns_anything_and_no_role_is_elevated(pool: &PgPool) {
    let users = [runtime_user(), retention_user(), migrator_user()];
    let owned = sqlx::query_scalar!(
        r#"SELECT count(*) AS "n!" FROM (
             SELECT relowner AS o FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace
               WHERE n.nspname = 'public'
             UNION ALL SELECT proowner FROM pg_proc p JOIN pg_namespace n ON n.oid = p.pronamespace
               WHERE n.nspname = 'public'
             UNION ALL SELECT typowner FROM pg_type t JOIN pg_namespace n ON n.oid = t.typnamespace
               WHERE n.nspname = 'public'
             UNION ALL SELECT nspowner FROM pg_namespace WHERE nspname = 'public'
           ) x WHERE pg_get_userbyid(o) = ANY($1)"#,
        &users[..]
    )
    .fetch_one(pool)
    .await
    .unwrap();
    assert_eq!(owned, 0);

    let elevated = sqlx::query_scalar!(
        r#"SELECT rolname AS "r!" FROM pg_roles
           WHERE (rolname = ANY($1) OR rolname IN ('app_migrator', 'app_runtime', 'app_retention'))
             AND (rolsuper OR rolcreaterole OR rolcreatedb OR rolreplication OR rolbypassrls)"#,
        &users[..]
    )
    .fetch_all(pool)
    .await
    .unwrap();
    assert!(elevated.is_empty(), "{elevated:?}");

    for user in &users[..2] {
        let can_create = sqlx::query_scalar!(
            r#"SELECT has_schema_privilege($1, 'public', 'CREATE') AS "c!""#,
            user
        )
        .fetch_one(pool)
        .await
        .unwrap();
        assert!(!can_create, "{user} can CREATE in public");
    }
}
