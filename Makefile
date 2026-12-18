# Single command surface (FR-004). Command reference: specs/001-platform-foundation/quickstart.md
SHELL := /bin/bash
.DEFAULT_GOAL := help

.PHONY: help env

help: ## List targets
	@grep -hE '^[a-zA-Z0-9_-]+:.*## ' $(MAKEFILE_LIST) | awk -F':.*## ' '{printf "  %-16s %s\n", $$1, $$2}'

env: ## Create .env from .env.example with generated secrets (never overwrites)
	@if [ -f .env ]; then echo ".env already exists; leaving it unchanged."; else \
	  pw=$$(openssl rand -hex 24); \
	  sed -e "s|^POSTGRES_PASSWORD=.*|POSTGRES_PASSWORD=$$pw|" \
	      -e "s|^DATABASE_URL=.*|DATABASE_URL=postgres://platform:$$pw@127.0.0.1:5432/platform|" \
	      .env.example > .env && chmod 600 .env && \
	  echo "Created .env (secrets generated locally; not committed)."; fi
