# Single command surface (FR-004). Command reference: specs/001-platform-foundation/quickstart.md
SHELL := /bin/bash
.DEFAULT_GOAL := help

.PHONY: help env up-deps down test sqlx-prepare

COMPOSE := docker compose --env-file .env -f infra/compose.yaml
DEPS := $(COMPOSE) -f infra/compose.deps.yaml
API := cd apps/api &&

# Fail early with an actionable message instead of a Docker bind error.
define require_free_port
	@if lsof -nP -iTCP:$(1) -sTCP:LISTEN >/dev/null 2>&1 && ! $(COMPOSE) ps --format "{{.Ports}}" 2>/dev/null | grep -q ":$(1)->"; then \
	  echo "Port $(1) is already in use by another process:"; lsof -nP -iTCP:$(1) -sTCP:LISTEN | tail -n +2; \
	  echo "Stop that process, or override the port (see .env.example)."; exit 1; fi
endef

help: ## List targets
	@grep -hE '^[a-zA-Z0-9_-]+:.*## ' $(MAKEFILE_LIST) | awk -F':.*## ' '{printf "  %-16s %s\n", $$1, $$2}'

env: ## Create .env from .env.example with generated secrets (never overwrites)
	@if [ -f .env ]; then echo ".env already exists; leaving it unchanged."; else \
	  pw=$$(openssl rand -hex 24); \
	  sed -e "s|^POSTGRES_PASSWORD=.*|POSTGRES_PASSWORD=$$pw|" \
	      -e "s|^DATABASE_URL=.*|DATABASE_URL=postgres://platform:$$pw@127.0.0.1:5432/platform|" \
	      .env.example > .env && chmod 600 .env && \
	  echo "Created .env (secrets generated locally; not committed)."; fi

up-deps: .env ## Start db only, on 127.0.0.1:5432 (native loop and tests)
	$(call require_free_port,$${DB_PORT:-5432})
	$(DEPS) up -d --wait db

down: ## Stop every stack container (data volume kept)
	$(COMPOSE) -f infra/compose.deps.yaml down --remove-orphans

test: ## Backend unit + integration tests (needs make up-deps)
	$(API) set -a && . ../../.env && set +a && cargo test

sqlx-prepare: ## Refresh committed .sqlx offline query metadata (needs make up-deps)
	$(API) set -a && . ../../.env && set +a && cargo sqlx prepare -- --all-targets

.env:
	@echo "Missing .env: run 'make env' first."; exit 1
