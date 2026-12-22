#!/usr/bin/env bash
# `make env`: create .env from .env.example, then add any missing generated value. Idempotent:
# existing values are never changed, so existing database volumes keep working.
set -euo pipefail
cd "$(dirname "$0")/.."
umask 077
if [ ! -f .env ]; then cp .env.example .env; echo "Created .env from .env.example."; fi
chmod 600 .env

get() { sed -n "s/^$1=//p" .env | tail -n 1; }
set_if_empty() { # name value
  if grep -q "^$1=." .env; then return; fi
  if grep -q "^$1=" .env; then
    awk -v k="$1" -v v="$2" 'BEGIN{FS=OFS="="} $1==k{print k"="v; next} {print}' .env > .env.new
  else
    cp .env .env.new; printf '%s=%s\n' "$1" "$2" >> .env.new
  fi
  mv .env.new .env; chmod 600 .env; echo "Set $1 in .env."
}
secret() { openssl rand -hex 24; }

set_if_empty POSTGRES_PASSWORD "$(secret)"
set_if_empty APP_DB_USER platform_app
set_if_empty APP_DB_PASSWORD "$(secret)"
set_if_empty MIGRATION_DB_USER platform_migrator
set_if_empty MIGRATION_DB_PASSWORD "$(secret)"
set_if_empty RETENTION_DB_USER platform_retention
set_if_empty RETENTION_DB_PASSWORD "$(secret)"
db=$(get POSTGRES_DB); port=${DB_PORT:-5432}
set_if_empty DATABASE_URL "postgres://$(get APP_DB_USER):$(get APP_DB_PASSWORD)@127.0.0.1:$port/$db"
set_if_empty MIGRATION_DATABASE_URL "postgres://$(get MIGRATION_DB_USER):$(get MIGRATION_DB_PASSWORD)@127.0.0.1:$port/$db"
set_if_empty RETENTION_DATABASE_URL "postgres://$(get RETENTION_DB_USER):$(get RETENTION_DB_PASSWORD)@127.0.0.1:$port/$db"
set_if_empty TOTP_ENCRYPTION_KEY "$(openssl rand -base64 32)"
set_if_empty TOTP_KEY_ID "k$(date +%Y-%m)"
set_if_empty SITE_ORIGIN http://localhost:8080
set_if_empty TRUSTED_PROXY_CIDRS 127.0.0.1/32
set_if_empty EDGE_SUBNET 172.31.240.0/24
echo ".env is complete. For an existing database volume, run 'make db-roles' once."
