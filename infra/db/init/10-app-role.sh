#!/usr/bin/env bash
# Least privilege (Principle IV, audit H04). The bootstrap superuser (POSTGRES_USER) is used only
# here. The API connects as APP_DB_USER: no superuser, role or database creation, replication
# or RLS bypass. It owns only its application database, so its migrations can create schema
# objects there. Idempotent: runs on a fresh volume via docker-entrypoint-initdb.d, and on an
# existing volume via `make db-roles`.
set -euo pipefail
: "${APP_DB_USER:?APP_DB_USER is required}" "${APP_DB_PASSWORD:?APP_DB_PASSWORD is required}"

psql -v ON_ERROR_STOP=1 -U "$POSTGRES_USER" -d "$POSTGRES_DB" \
  -v app_user="$APP_DB_USER" -v app_password="$APP_DB_PASSWORD" -v app_db="$POSTGRES_DB" <<'SQL'
SELECT format('CREATE ROLE %I LOGIN', :'app_user')
WHERE NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = :'app_user') \gexec
ALTER ROLE :"app_user" WITH LOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE NOREPLICATION NOBYPASSRLS
  PASSWORD :'app_password';
ALTER DATABASE :"app_db" OWNER TO :"app_user";
REVOKE ALL ON DATABASE :"app_db" FROM PUBLIC;
GRANT CONNECT, TEMPORARY ON DATABASE :"app_db" TO :"app_user";
REVOKE CONNECT ON DATABASE postgres FROM PUBLIC;
-- Volumes created before this role existed: hand over application objects (tables, sequences,
-- views) in the public schema, e.g. _sqlx_migrations, so the app role's migrator can use them.
SELECT format('ALTER TABLE public.%I OWNER TO %I', c.relname, :'app_user')
FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace
WHERE n.nspname = 'public' AND c.relkind IN ('r', 'p', 'v', 'm', 'S', 'f')
  AND pg_get_userbyid(c.relowner) <> :'app_user' \gexec
SQL
echo "app role ready: ${APP_DB_USER}"
