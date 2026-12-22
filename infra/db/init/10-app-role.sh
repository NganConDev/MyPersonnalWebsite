#!/usr/bin/env bash
# Database roles (Principle IV; Feature 004 research R10). The bootstrap superuser
# (POSTGRES_USER) is used only here.
#
# Group roles (NOLOGIN) hold every privilege; login users only inherit them:
#   app_migrator   owns the database, the public schema and every object in it  <- MIGRATION_DB_USER
#   app_runtime    data access only, no DDL; security events: SELECT, INSERT    <- APP_DB_USER
#   app_retention  EXECUTE on public.purge_expired_security_events() only       <- RETENTION_DB_USER
# Table grants live in the migrations, which name the fixed group roles.
#
# Idempotent and non-destructive: it runs on a fresh volume through docker-entrypoint-initdb.d,
# and on an existing volume through `make db-roles`. One transaction; ownership moves object by
# object (never REASSIGN OWNED); nothing is dropped, truncated or rewritten. It ends with a
# verification query that fails the whole step.
set -euo pipefail
: "${APP_DB_USER:?APP_DB_USER is required}" "${APP_DB_PASSWORD:?APP_DB_PASSWORD is required}"
: "${MIGRATION_DB_USER:?MIGRATION_DB_USER is required (run make env)}"
: "${MIGRATION_DB_PASSWORD:?MIGRATION_DB_PASSWORD is required (run make env)}"
: "${RETENTION_DB_USER:?RETENTION_DB_USER is required (run make env)}"
: "${RETENTION_DB_PASSWORD:?RETENTION_DB_PASSWORD is required (run make env)}"

psql -v ON_ERROR_STOP=1 --single-transaction -U "$POSTGRES_USER" -d "$POSTGRES_DB" \
  -v app_db="$POSTGRES_DB" \
  -v runtime_user="$APP_DB_USER" -v runtime_password="$APP_DB_PASSWORD" \
  -v migrator_user="$MIGRATION_DB_USER" -v migrator_password="$MIGRATION_DB_PASSWORD" \
  -v retention_user="$RETENTION_DB_USER" -v retention_password="$RETENTION_DB_PASSWORD" <<'SQL'
-- 1. Group roles and login users. Login users stay NOINHERIT-free (they inherit their group).
SELECT format('CREATE ROLE %I NOLOGIN', r)
FROM unnest(ARRAY['app_migrator', 'app_runtime', 'app_retention']) AS r
WHERE NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = r) \gexec
SELECT format('CREATE ROLE %I LOGIN', u)
FROM unnest(ARRAY[:'migrator_user', :'runtime_user', :'retention_user']) AS u
WHERE NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = u) \gexec

ALTER ROLE app_migrator  NOLOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE NOREPLICATION NOBYPASSRLS;
ALTER ROLE app_runtime   NOLOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE NOREPLICATION NOBYPASSRLS;
ALTER ROLE app_retention NOLOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE NOREPLICATION NOBYPASSRLS;
ALTER ROLE :"migrator_user"  LOGIN INHERIT NOSUPERUSER NOCREATEDB NOCREATEROLE NOREPLICATION
  NOBYPASSRLS PASSWORD :'migrator_password';
ALTER ROLE :"runtime_user"   LOGIN INHERIT NOSUPERUSER NOCREATEDB NOCREATEROLE NOREPLICATION
  NOBYPASSRLS PASSWORD :'runtime_password';
ALTER ROLE :"retention_user" LOGIN INHERIT NOSUPERUSER NOCREATEDB NOCREATEROLE NOREPLICATION
  NOBYPASSRLS PASSWORD :'retention_password';

-- Exactly one group per login user: drop any other membership among the managed roles.
SELECT format('REVOKE %I FROM %I', g.rolname, m.rolname)
FROM pg_auth_members am
JOIN pg_roles g ON g.oid = am.roleid
JOIN pg_roles m ON m.oid = am.member
WHERE g.rolname IN ('app_migrator', 'app_runtime', 'app_retention')
  AND (m.rolname, g.rolname) NOT IN ((:'migrator_user', 'app_migrator'),
                                     (:'runtime_user', 'app_runtime'),
                                     (:'retention_user', 'app_retention')) \gexec
GRANT app_migrator  TO :"migrator_user"  WITH INHERIT TRUE, SET TRUE;
GRANT app_runtime   TO :"runtime_user"   WITH INHERIT TRUE, SET FALSE;
GRANT app_retention TO :"retention_user" WITH INHERIT TRUE, SET FALSE;

-- 2-3. The migrator group owns the database and the public schema.
ALTER DATABASE :"app_db" OWNER TO app_migrator;
ALTER SCHEMA public OWNER TO app_migrator;

-- 4. Existing objects (volumes from before Feature 004, owned by the app user): per object.
-- Sequences owned by a table (serial or identity) follow their table, so they are skipped.
SELECT format('ALTER %s public.%I OWNER TO app_migrator',
              CASE c.relkind WHEN 'v' THEN 'VIEW' WHEN 'm' THEN 'MATERIALIZED VIEW'
                             WHEN 'S' THEN 'SEQUENCE' WHEN 'f' THEN 'FOREIGN TABLE'
                             ELSE 'TABLE' END,
              c.relname)
FROM pg_class c
JOIN pg_namespace n ON n.oid = c.relnamespace
WHERE n.nspname = 'public' AND c.relkind IN ('r', 'p', 'v', 'm', 'S', 'f')
  AND pg_get_userbyid(c.relowner) <> 'app_migrator'
  AND NOT (c.relkind = 'S' AND EXISTS (
    SELECT 1 FROM pg_depend d
    WHERE d.classid = 'pg_class'::regclass AND d.objid = c.oid AND d.deptype IN ('a', 'i')))
ORDER BY c.relkind = 'S' \gexec
SELECT format('ALTER ROUTINE %s OWNER TO app_migrator', p.oid::regprocedure)
FROM pg_proc p JOIN pg_namespace n ON n.oid = p.pronamespace
WHERE n.nspname = 'public' AND pg_get_userbyid(p.proowner) <> 'app_migrator' \gexec
SELECT format('ALTER TYPE public.%I OWNER TO app_migrator', t.typname)
FROM pg_type t JOIN pg_namespace n ON n.oid = t.typnamespace
WHERE n.nspname = 'public' AND t.typtype IN ('e', 'd', 'c') AND t.typrelid = 0
  AND pg_get_userbyid(t.typowner) <> 'app_migrator' \gexec

-- 5. Connect rights and schema rights. Only the migrator can create anything.
REVOKE ALL ON DATABASE :"app_db" FROM PUBLIC;
SELECT format('REVOKE ALL ON DATABASE %I FROM %I', :'app_db', u)
FROM unnest(ARRAY[:'migrator_user', :'runtime_user', :'retention_user']) AS u \gexec
GRANT CONNECT ON DATABASE :"app_db" TO app_migrator, app_runtime, app_retention;
GRANT TEMPORARY ON DATABASE :"app_db" TO app_migrator;
REVOKE CONNECT ON DATABASE postgres FROM PUBLIC;
REVOKE CREATE ON SCHEMA public FROM PUBLIC, app_runtime, app_retention;
GRANT USAGE ON SCHEMA public TO app_runtime, app_retention;
-- Readiness compares the migration history with the binary (R17).
SELECT 'GRANT SELECT ON public._sqlx_migrations TO app_runtime'
WHERE to_regclass('public._sqlx_migrations') IS NOT NULL \gexec

-- 6. Verification: any failure aborts the transaction, so nothing above is kept.
SELECT set_config('nnk.migrator_user', :'migrator_user', true),
       set_config('nnk.runtime_user', :'runtime_user', true),
       set_config('nnk.retention_user', :'retention_user', true) \g /dev/null
DO $verify$
DECLARE
  problems text[] := ARRAY[]::text[];
  managed text[] := ARRAY['app_migrator', 'app_runtime', 'app_retention',
                          current_setting('nnk.migrator_user'), current_setting('nnk.runtime_user'),
                          current_setting('nnk.retention_user')];
BEGIN
  IF (SELECT pg_get_userbyid(datdba) FROM pg_database WHERE datname = current_database())
     <> 'app_migrator' THEN
    problems := problems || 'database not owned by app_migrator';
  END IF;
  IF (SELECT pg_get_userbyid(nspowner) FROM pg_namespace WHERE nspname = 'public')
     <> 'app_migrator' THEN
    problems := problems || 'schema public not owned by app_migrator';
  END IF;
  problems := problems || ARRAY(
    SELECT 'object owned by ' || pg_get_userbyid(c.relowner) || ': ' || c.relname
    FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace
    WHERE n.nspname = 'public' AND pg_get_userbyid(c.relowner) <> 'app_migrator');
  problems := problems || ARRAY(
    SELECT 'routine owned by ' || pg_get_userbyid(p.proowner) || ': ' || p.proname
    FROM pg_proc p JOIN pg_namespace n ON n.oid = p.pronamespace
    WHERE n.nspname = 'public' AND pg_get_userbyid(p.proowner) <> 'app_migrator');
  problems := problems || ARRAY(
    SELECT r || ' can CREATE in public' FROM unnest(managed) AS r
    WHERE r NOT IN ('app_migrator', current_setting('nnk.migrator_user'))
      AND has_schema_privilege(r, 'public', 'CREATE'));
  problems := problems || ARRAY(
    SELECT rolname || ' has an elevated attribute' FROM pg_roles
    WHERE rolname = ANY (managed)
      AND (rolsuper OR rolcreaterole OR rolcreatedb OR rolreplication OR rolbypassrls));
  IF array_length(problems, 1) > 0 THEN
    RAISE EXCEPTION 'role verification failed: %', array_to_string(problems, '; ');
  END IF;
END
$verify$;
SQL
echo "database roles ready: ${MIGRATION_DB_USER} (migrator), ${APP_DB_USER} (runtime), ${RETENTION_DB_USER} (retention)"
