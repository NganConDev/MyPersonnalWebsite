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
make up     # builds and starts db, api, web and caddy; waits until all are healthy
open http://localhost:8080
```

Only Caddy publishes a port, and only on `127.0.0.1`. If a port is taken, `make up` names the
process holding it and tells you which variable to override.

Production mode locally (HTTPS on `https://localhost:8443`, HSTS, status page disabled):

```sh
make prod-up && make trust   # trust only exports Caddy's local CA to .local/caddy-root.crt
curl --cacert .local/caddy-root.crt https://localhost:8443/api/v1/health/ready
```

The host trust store is never modified.

Every command, the acceptance tests and the performance workload are documented in
[`specs/001-platform-foundation/quickstart.md`](specs/001-platform-foundation/quickstart.md).
`make help` lists the targets and `make check` runs every local quality gate.

## Status

- Acceptance evidence: [`specs/001-platform-foundation/acceptance.md`](specs/001-platform-foundation/acceptance.md)
- **Branch protection: pending GitHub remote.** The CI workflow (`.github/workflows/ci.yml`,
  required check `ci-ok`) has not run on GitHub yet. Branch protection on `main` is not
  configured.

Private project. No license is granted.
