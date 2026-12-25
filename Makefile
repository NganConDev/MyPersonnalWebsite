# Single command surface (FR-004). Command reference: specs/001-platform-foundation/quickstart.md
SHELL := /bin/bash
.DEFAULT_GOAL := help

.PHONY: help artifact-check release-check env db-roles owner-create owner-reset up-deps down test sqlx-prepare contract contract-check dev-api dev-web up prod-up trust logs e2e e2e-prod audit secrets perf ci-lint compose-check web-env-check check

COMPOSE := docker compose --env-file .env -f infra/compose.yaml
DEPS := $(COMPOSE) -f infra/compose.deps.yaml
PROD := $(COMPOSE) -f infra/compose.prod.yaml
PROD_ENV := APP_ENV=production LOG_FORMAT=json SITE_ADDRESS=localhost:8443 HTTP_PORT=8080 HTTPS_PORT=8443
GIT_SHA ?= $(shell git rev-parse --short HEAD 2>/dev/null || echo dev)
export GIT_SHA
API := cd apps/api &&
PNPM := COREPACK_ENABLE_DOWNLOAD_PROMPT=0 corepack pnpm

# Fail early with an actionable message instead of a Docker bind error.
define require_free_port
	@if lsof -nP -iTCP:$(1) -sTCP:LISTEN >/dev/null 2>&1 && ! $(COMPOSE) ps --format "{{.Ports}}" 2>/dev/null | grep -q ":$(1)->"; then \
	  echo "Port $(1) is already in use by another process:"; lsof -nP -iTCP:$(1) -sTCP:LISTEN | tail -n +2; \
	  echo "Stop that process, or override the port (see .env.example)."; exit 1; fi
endef

help: ## List targets
	@grep -hE '^[a-zA-Z0-9_-]+:.*## ' $(MAKEFILE_LIST) | awk -F':.*## ' '{printf "  %-16s %s\n", $$1, $$2}'

env: ## Create .env, or add any missing generated value (never changes existing values)
	@scripts/env.sh

owner-create: .env ## Create the workspace owner: make owner-create USERNAME=<name> (hidden password prompt; needs make up)
	@test -n "$(USERNAME)" || { echo "usage: make owner-create USERNAME=<name>"; exit 2; }
	$(COMPOSE) run --rm --no-deps api owner create --username "$(USERNAME)"

owner-reset: .env ## Operator reset: make owner-reset MODE=password|second-factor|all|throttle (ends every session except throttle)
	@case "$(MODE)" in password|second-factor|all|throttle) ;; *) echo "usage: make owner-reset MODE=password|second-factor|all|throttle"; exit 2;; esac
	$(COMPOSE) run --rm --no-deps api owner reset --$(MODE)

db-roles: .env ## Create or upgrade the database roles on an existing volume (idempotent; fresh volumes do it at init)
	set -a && . ./.env && set +a && $(COMPOSE) exec -T \
	  -e APP_DB_USER -e APP_DB_PASSWORD -e MIGRATION_DB_USER -e MIGRATION_DB_PASSWORD \
	  -e RETENTION_DB_USER -e RETENTION_DB_PASSWORD db bash /docker-entrypoint-initdb.d/10-app-role.sh

up-deps: .env ## Start db only, on 127.0.0.1:5432 (native loop and tests)
	$(call require_free_port,$${DB_PORT:-5432})
	$(DEPS) up -d --wait db

down: ## Stop every stack container (data volumes kept)
	$(COMPOSE) -f infra/compose.deps.yaml -f infra/compose.prod.yaml down --remove-orphans

test: ## Backend unit + integration tests (needs make up-deps; bootstrap user: tests create databases)
	$(API) set -a && . ../../.env && set +a && \
	  { command -v psql >/dev/null || export PATH="$(CURDIR)/scripts/psql-shim:$$PATH"; } && \
	  DATABASE_URL=postgres://$$POSTGRES_USER:$$POSTGRES_PASSWORD@127.0.0.1:$${DB_PORT:-5432}/$$POSTGRES_DB cargo test

sqlx-prepare: ## Refresh committed .sqlx offline query metadata (needs make up-deps)
	$(API) set -a && . ../../.env && set +a && cargo sqlx prepare -- --all-targets

.env:
	@echo "Missing .env: run 'make env' first."; exit 1

contract: ## Regenerate openapi.json (from Rust) and schema.d.ts (from openapi.json)
	$(API) SQLX_OFFLINE=true cargo run -q -- openapi > ../../packages/api-client/openapi.json
	$(PNPM) --filter @platform/api-client generate
	$(PNPM) exec prettier --log-level warn --write packages/api-client/openapi.json packages/api-client/src/schema.d.ts

contract-check: contract ## Fail if the committed contract or client is stale
	@git diff --exit-code -- packages/api-client || { echo "Contract drift: run 'make contract' and commit the result."; exit 1; }

dev-api: .env ## Apply migrations, then run the API natively against make up-deps (http://127.0.0.1:8080)
	$(API) set -a && . ../../.env && set +a && export LOG_FORMAT=pretty && \
	  cargo run -q -- migrate && API_BIND_ADDR=127.0.0.1:8080 cargo run

# Native web gets only web variables (Principle II, audit H01): .env is never sourced, and
# database variables inherited from the caller's shell are removed.
DB_VARS := DATABASE_URL POSTGRES_PASSWORD POSTGRES_USER POSTGRES_DB APP_DB_USER APP_DB_PASSWORD
WEB_ENV = env $(addprefix -u ,$(DB_VARS)) APP_ENV=$$(sed -n 's/^APP_ENV=//p' .env) \
	API_INTERNAL_URL=http://127.0.0.1:8080 NEXT_TELEMETRY_DISABLED=1

dev-web: .env ## Run Next.js natively (http://localhost:3000) against make dev-api
	$(WEB_ENV) $(PNPM) --filter web dev

web-env-check: .env ## Fail if the native web launcher would pass any database variable
	@DATABASE_URL=leak POSTGRES_PASSWORD=leak $(WEB_ENV) node -e \
	  'const l=process.argv.slice(1).filter(k=>k in process.env); if(l.length){console.error("web env leaks: "+l.join(", "));process.exit(1)} console.log("web env: no database variables")' $(DB_VARS)

up: .env ## Build and start the full stack at http://localhost:8080
	$(call require_free_port,8080)
	$(COMPOSE) up -d --build --wait

prod-up: .env ## Production-mode stack: https://localhost:8443 (http://localhost:8080 redirects)
	$(call require_free_port,8080)
	$(call require_free_port,8443)
	$(PROD_ENV) $(PROD) up -d --build --wait

logs: ## Follow stack logs
	$(COMPOSE) logs -f

trust: ## Export Caddy's local root CA to .local/caddy-root.crt (host trust store untouched)
	@mkdir -p .local
	@$(COMPOSE) cp caddy:/data/caddy/pki/authorities/local/root.crt .local/caddy-root.crt
	@echo "Exported .local/caddy-root.crt. Verify with TLS checks on, e.g.:"
	@echo "  curl --cacert .local/caddy-root.crt https://localhost:8443/api/v1/health/live"
	@echo "  NODE_EXTRA_CA_CERTS=.local/caddy-root.crt make e2e-prod"
	@echo "Installing it into the OS trust store is optional, manual, and needs your approval."

E2E := cd e2e && $(PNPM) exec playwright test

e2e: ## Playwright smoke, a11y and degraded-mode tests against make up
	$(E2E)

e2e-prod: ## Playwright header tests against make prod-up (TLS verified via make trust)
	@test -f .local/caddy-root.crt || { echo "Run 'make trust' first."; exit 1; }
	cd e2e && E2E_BASE_URL=https://localhost:8443 NODE_EXTRA_CA_CERTS=../.local/caddy-root.crt $(PNPM) exec playwright test

audit: ## Dependency audit: cargo-deny (advisories, licenses, bans) + pnpm audit (high+)
	$(API) cargo deny check
	$(PNPM) audit --audit-level=high

GITLEAKS_IMAGE := zricethezav/gitleaks:v8.30.1@sha256:c00b6bd0aeb3071cbcb79009cb16a60dd9e0a7c60e2be9ab65d25e6bc8abbb7f
# In a git worktree, .git is a file pointing into the main repository's git directory: mount that
# directory at its own path so the pointer resolves, and fail if no commit was scanned (a scan of
# nothing must never read as "no leaks found").
GIT_COMMON_DIR := $(shell git rev-parse --path-format=absolute --git-common-dir 2>/dev/null)
secrets: ## Scan the full git history for committed secrets
	@mkdir -p .local; set -o pipefail; status=0; \
	docker run --rm -v "$(CURDIR):/repo:ro" -v "$(GIT_COMMON_DIR):$(GIT_COMMON_DIR):ro" \
	  $(GITLEAKS_IMAGE) git /repo --redact --no-banner --gitleaks-ignore-path /repo/.gitleaksignore 2>&1 \
	  | tee .local/secrets.log || status=$$?; \
	if grep -Eq '(^|[^0-9])0 commits scanned' .local/secrets.log || ! grep -q 'commits scanned' .local/secrets.log; then \
	  echo "secrets: no commits were scanned; refusing to report a pass" >&2; exit 1; fi; \
	exit $$status

PERF_URL ?= https://localhost:8443
PERF_P95_MS ?= 50
perf: ## p95 latency of status endpoints (quickstart workload); needs make prod-up + make trust
	@mkdir -p .local/perf
	@set -e; for path in /api/v1/health/live /api/v1/health/ready; do \
	  oha --no-tui --ipv4 -z 10s --cacert .local/caddy-root.crt "$(PERF_URL)$$path" >/dev/null; \
	  for c in 1 10; do \
	    out=.local/perf/$$(echo $$path | tr / _)-c$$c.json; \
	    oha --no-tui --ipv4 --output-format json -n 2000 -c $$c --cacert .local/caddy-root.crt "$(PERF_URL)$$path" > $$out; \
	    printf "%-22s c=%-3s " "$$path" "$$c"; \
	    node scripts/perf-summary.mjs "$$out" $(PERF_P95_MS); \
	  done; \
	done

branch: ## New branch from origin/main: make branch TYPE=feat ID=004 NAME=auth-workspace (docs/git-workflow.md)
	@node scripts/branch-name-cli.mjs $(TYPE) $(ID) $(NAME) --create

ACTIONLINT_IMAGE := rhysd/actionlint:1.7.12@sha256:b1934ee5f1c509618f2508e6eb47ee0d3520686341fec936f3b79331f9315667
ci-lint: ## Lint GitHub Actions workflows (actionlint + shellcheck, in a container)
	docker run --rm -v "$(CURDIR):/repo:ro" -w /repo $(ACTIONLINT_IMAGE) -no-color -oneline
	node --test scripts/*.test.mjs

compose-check: ## Resolved dev/deps/prod configs: only caddy publishes, loopback only, db isolated
	@$(COMPOSE) config --format json | node scripts/compose-exposure-cli.mjs 8080
	@$(DEPS) config --format json | node scripts/compose-exposure-cli.mjs 8080 --deps
	@$(PROD_ENV) $(PROD) config --format json | node scripts/compose-exposure-cli.mjs 8080,8443 --prod
	@node --test scripts/compose-exposure.test.mjs >/dev/null && echo "compose exposure tests: ok"

RELEASE_IMAGE := platform-web:release-$(GIT_SHA)
artifact-check: ## Feature 004 T088: the built api and web images hold no .env, e2e content, test key or local credential, and the api media dir is nonroot-owned (run after make up)
	set -e; dir=$$(mktemp -d); cid=$$(docker create platform-api:$(GIT_SHA)); \
	  docker export $$cid > $$dir.tar; docker rm $$cid >/dev/null; \
	  tar -tvf $$dir.tar var/lib/platform/media/ | grep -Eq '^d.* (65532|nonroot)[/ ]+(65532|nonroot) ' \
	    || { echo "artifact-check: /var/lib/platform/media must exist and be owned by the nonroot runtime user (65532)"; rm -rf $$dir $$dir.tar; exit 1; }; \
	  tar -x -C $$dir -f $$dir.tar; \
	  node scripts/release-scan.mjs $$dir --all-files --no-fixtures --secrets-from .env; rm -rf $$dir $$dir.tar
	set -e; dir=$$(mktemp -d); cid=$$(docker create platform-web:$(GIT_SHA)); \
	  docker cp $$cid:/app - | tar -x -C $$dir; docker rm $$cid >/dev/null; \
	  node scripts/release-scan.mjs $$dir/app --no-fixtures --secrets-from .env; rm -rf $$dir

release-check: ## Release validation (Feature 003): content + online links, release image, artifact scan, tracked files
	$(PNPM) --filter web content:check --release --online
	docker build --build-arg CONTENT_RELEASE=1 --build-arg SITE_URL="$$SITE_URL" -f apps/web/Dockerfile -t $(RELEASE_IMAGE) .
	docker run --rm --network none --entrypoint node -v "$(CURDIR)/scripts:/scan:ro" $(RELEASE_IMAGE) /scan/release-scan.mjs /app

check: ## Every local quality gate (constitution: Development Workflow)
	$(PNPM) format:check
	$(API) cargo fmt --check
	$(API) SQLX_OFFLINE=true cargo clippy --all-targets -- -D warnings
	$(MAKE) test
	$(API) set -a && . ../../.env && set +a && cargo sqlx prepare --check -- --all-targets
	$(PNPM) --filter web lint
	$(PNPM) -r typecheck
	$(PNPM) --filter @platform/api-client test
	$(PNPM) --filter web test
	$(PNPM) --filter web content:check
	$(PNPM) --filter web brand:check
	$(PNPM) --filter web icons:check
	$(MAKE) contract-check
	$(MAKE) audit
	$(MAKE) secrets
	$(MAKE) ci-lint
	$(MAKE) compose-check
	$(MAKE) web-env-check
