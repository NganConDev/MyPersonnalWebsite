# Personal Engineering Platform

Foundation for a personal portfolio and technical-writing site: a Rust API, a Next.js web app,
PostgreSQL and Caddy, served from one origin. This branch contains only the platform foundation
(health and readiness, error and logging conventions, the generated API contract, containers and
CI). No product features yet.

| Path                  | What                                                         |
| --------------------- | ------------------------------------------------------------ |
| `apps/api`            | Rust (Axum, Tokio, SQLx, utoipa): `/api/v1/health/*`         |
| `apps/web`            | Next.js App Router, TypeScript strict, Tailwind              |
| `packages/api-client` | `openapi.json` generated from the API, plus the typed client |
| `infra`               | Compose stacks and Caddy configuration                       |
| `e2e`                 | Playwright smoke, degraded-mode, header and axe tests        |
| `specs/`, `.specify/` | Spec Kit: constitution, spec, plan, tasks, acceptance        |

## Prerequisites

- Docker with Compose v2
- GNU Make, `openssl`, `lsof`
- For native development and the test gates: Rust from `apps/api/rust-toolchain.toml`, Node from
  `.nvmrc` with Corepack (pnpm is pinned in `package.json`), and `sqlx-cli` 0.9.1

## Run it

```sh
make env    # creates .env from .env.example with a generated database password (never overwrites)
make up     # builds db, migrate, api, web and caddy; migrations run once, then all must be healthy
open http://localhost:8080        # redirects to /en or /vi (the site_language cookie)
open http://localhost:8080/status # the foundation status page (development and test only)
```

Only Caddy publishes a port, and only on `127.0.0.1`. If a port is taken, `make up` names the
process holding it and tells you which variable to override.

**Database roles (Feature 004).** The API connects as a runtime role that cannot change the schema;
a one-shot `migrate` service applies migrations as the schema owner first. A volume created before
Feature 004 needs a one-time, non-destructive upgrade (the `migrate` service exits 6 until then):

```sh
make env       # adds the new generated values to .env; existing values are kept
make db-roles  # with the db running: creates the roles and moves ownership, in one transaction
make up
```

Production mode locally (HTTPS on `https://localhost:8443`, HSTS, status page disabled):

```sh
make prod-up && make trust   # trust only exports Caddy's local CA to .local/caddy-root.crt
curl --cacert .local/caddy-root.crt https://localhost:8443/api/v1/health/ready
```

The host trust store is never modified.

Every command, the acceptance tests and the performance workload are documented in
[`specs/001-platform-foundation/quickstart.md`](specs/001-platform-foundation/quickstart.md).
`make help` lists the targets and `make check` runs every local quality gate.

## Public portfolio

The public site lives at `/{en,vi}`: Home, About, Experience, Projects with case studies,
Résumé and Contact. `/` redirects to the visitor's saved language, defaulting to English. The
foundation status page moved from `/` to `/status` and still returns 404 in production.

- Content is typed data in `apps/web/src/content/`. Development and test render the fictional
  "Alex Example" fixtures. Production renders only owner-approved content, so until it exists
  every public page returns 404. The owner workflow is in
  [`apps/web/CONTENT.md`](apps/web/CONTENT.md).
- `make check` includes the content check. `make release-check` is the release gate. It fails
  until owner content, D4 and `SITE_URL` are in place.
- Validation, visual baselines, Lighthouse and exclusion runs:
  [`specs/003-public-portfolio/quickstart.md`](specs/003-public-portfolio/quickstart.md).
  Evidence: [`acceptance.md`](specs/003-public-portfolio/acceptance.md).

## Design system

The development-only preview is at <http://localhost:8080/dev/design-system>, with explicit
`/en/…` and `/vi/…` routes. It returns 404 when `APP_ENV` is `test` or `production`. The
header switches language and appearance (System, Light or Dark). Choices are saved in two
first-party cookies for 365 days.

- Direction, tokens, type and contrast: [`DESIGN.md`](DESIGN.md). Components use the semantic
  `--ds-*` roles in `apps/web/src/features/design-system/tokens.css`, never literal colors.
- Type uses native system stacks, with no downloaded fonts. The browser suite checks each
  specimen renders in one platform face, including Vietnamese.
- Gates, visual baselines, budgets and exclusion runs:
  [`specs/002-design-system/quickstart.md`](specs/002-design-system/quickstart.md). Reproduce
  the 27 pinned screenshots with the command in
  [`e2e/tests/design-system-visual.spec.ts-snapshots/README.md`](e2e/tests/design-system-visual.spec.ts-snapshots/README.md).

## Status

- Acceptance evidence: [`specs/001-platform-foundation/acceptance.md`](specs/001-platform-foundation/acceptance.md)
  and [`specs/002-design-system/acceptance.md`](specs/002-design-system/acceptance.md)
- **Branch protection: pending GitHub remote.** The CI workflow (`.github/workflows/ci.yml`,
  required check `ci-ok`) has not run on GitHub yet. Branch protection on `main` is not
  configured.

Private project. No license is granted.
