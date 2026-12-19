# 001 Platform Foundation architecture audit

**Verdict — CONDITIONAL PASS for 002-design-system**

**Snapshot — 2026-12-19 · `001-platform-foundation` · `6e6d43c33fc1f545a68810e56d18ce7a0f7a51bc`**

## 1. Executive summary

The current modular monolith can support a design system without a service split, a new state layer or a database change. Keep tokens, layout, themes and component behavior in Next.js. Keep data access, authorization and business rules in Rust.

- **Database separation holds in the resolved production Compose stack.** Only the API joins both networks. Web receives no database credentials and has no declared database driver or query path. **The native developer workflow weakens this guarantee** by exporting the database URL and password to the Next.js process on a host with a published database port. No direct query by the current frontend was found.
- **Both GitHub PR runs for this SHA passed all eight jobs.** GitHub reported a public repository, unprotected `main` and no active branch rules. The plan assumes privacy. A successful check is currently advisory at the branch level.
- **Foundation acceptance remains open.** Five hosted scenarios lack the specified proof, VoiceOver is outstanding and some local assertions are narrower than the acceptance catalogue. The only tracked spec is marked Draft. Approval outside the repository cannot be inferred.
- **Decision for 002.** The architecture is suitable for visual work. Use the isolated stack until native web credentials are removed. Require an approved Spec Kit scope before planning or implementing 002, and preserve the distinction between a design system and launching a public site. Resolve repository visibility before publishing more material and enforce CI before merging. No 002 work was started.

The review used tracked source, history, resolved configuration, targeted read-only probes and GitHub metadata. Line numbers refer to the snapshot above. Prior acceptance is identified separately. Excluded build output, dependency trees, unrelated skills and unrelated host workloads.

## Remediation status (2026-12-19)

Pre-002 hardening on `001-platform-foundation` after snapshot `6e6d43c`. Every finding was reproduced
against the code before it was changed. Fixes are test-first where the defect was reproducible.
Nothing was pushed, merged or deployed, and no repository setting was changed.

**Before:** 0 CRITICAL, 4 HIGH, 10 MEDIUM, 4 LOW.
**After:** 12 RESOLVED (3 with a deferred remainder), 1 BLOCKED, 5 DEFERRED.

| ID  | Status                        | Commit    | Evidence                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                        |
| --- | ----------------------------- | --------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| H01 | RESOLVED                      | `fe0b671` | `dev-web` never sources `.env`. It passes only `APP_ENV` and `API_INTERNAL_URL`, and unsets every database variable. `make web-env-check` (in `make check`) plants `DATABASE_URL`/`POSTGRES_PASSWORD` and fails if any survives; the old launcher leaked both. A running `next dev` process had 0 database variables, and the native loop still showed Ready.                                                                                                                                                                                                                                                                                                   |
| H02 | **BLOCKED**                   | —         | Read-only GitHub API on 2026-12-19: `visibility: public`, owned by a personal account; `main` `protected: false`, 0 required checks, 0 rulesets. PR #2 is open at `6e6d43c`, with 3 successful `pull_request` runs. Classic branch protection and rulesets are available for public repositories on GitHub Free; a private repository on a personal Free plan would need GitHub Pro. Changing visibility or protection needs the owner's authorization.                                                                                                                                                                                                         |
| H03 | RESOLVED                      | `82c9b5c` | Spans log the route template, never the raw path (`route=unmatched` otherwise). `ApiError::Internal` logs only a reviewed static context, never the cause. `tests/logging.rs` captures a matched route, an unmatched path with an email and token, and a routed 500 whose cause holds `postgres://u:hunter2@10.0.0.5`: none of these appear in logs or body. Restoring the raw path makes the test fail.                                                                                                                                                                                                                                                        |
| H04 | RESOLVED (remainder deferred) | `a49b854` | `infra/db/init/10-app-role.sh` (idempotent; `make db-roles` for existing volumes) creates `platform_app`: NOSUPERUSER, NOCREATEDB, NOCREATEROLE, NOREPLICATION, NOBYPASSRLS, owner of the application database only; PUBLIC loses CONNECT. The API URL uses it. Fresh volume and existing volume: live API sessions run as `platform_app` (`rolsuper=f`). CREATE ROLE, CREATE DATABASE, `pg_read_file` and connecting to `postgres` are all denied, while DDL in the application database works. `compose-check` fails if the API uses `POSTGRES_USER`. **Deferred:** separate migration and serving roles (DML-only serving), before the first product schema. |
| M01 | RESOLVED                      | `4cd346e` | Web startup validates the `APP_ENV` enum and that `API_INTERNAL_URL` is an http(s) origin without credentials (exit 2, names only). The container exited 2 for `APP_ENV=prod`, a credentialed URL and a missing URL, without echoing the secret. 4 web unit tests. `compose-check --prod` rejects an `http://` site address and non-production `APP_ENV`, and it flags a direct production merge without the Make overrides.                                                                                                                                                                                                                                    |
| M02 | RESOLVED (hosted run pending) | `98f7eb8` | `push` runs on every branch (FR-017). `pnpm format:check` moves to the always-run `contract` job. `changes` gets `pull-requests: read`. `actionlint` is clean. It has not run on GitHub yet, because pushing is not authorized.                                                                                                                                                                                                                                                                                                                                                                                                                                 |
| M03 | RESOLVED                      | `67f2db2` | `apps/api/.cargo/config.toml` sets `SQLX_OFFLINE=true`. A build with an unreachable `DATABASE_URL` succeeds. `cargo sqlx prepare --check` still connects: it fails with connection refused against an unreachable database and passes against the live one.                                                                                                                                                                                                                                                                                                                                                                                                     |
| M04 | RESOLVED (remainder deferred) | `3ca05be` | `build.rs` emits `rerun-if-changed=migrations`; adding a migration file recompiles the `api` crate. **Deferred:** applying migrations to the CI database before `prepare --check`, which is needed only once a query depends on an application table (no application migrations exist yet).                                                                                                                                                                                                                                                                                                                                                                     |
| M05 | RESOLVED                      | `221e11b` | The timeout middleware moves to `core::timeout`, so dependencies run one way (`timeout → error → telemetry`). `tests/timeout.rs`: a routed timeout gives a 503 Problem whose `request_id` matches the header (paused clock), plus a guard against the reverse import.                                                                                                                                                                                                                                                                                                                                                                                           |
| M06 | RESOLVED                      | `706c1b3` | The client returns `ok` only for a documented status, JSON media type and a contract-shaped body. Enum guards are `Record<GeneratedEnum, true>`, so they stay exhaustive. Each call has a deadline (default 5 s). New cases: 502 `{}`, missing fields, unknown enum value, `text/html`, a non-readiness 503, a malformed Problem, liveness 503 and a stalled upstream. All 12 pass.                                                                                                                                                                                                                                                                             |
| M07 | DEFERRED                      | —         | No duplicate API type exists, and 002 (design system) adds no data adapter. Widen the lint to restrict `@platform/api-client` imports to reviewed adapters when the first adapter outside `src/lib/api.ts` lands. Until then, AT-07 covers the single adapter only.                                                                                                                                                                                                                                                                                                                                                                                             |
| M08 | RESOLVED (remainder deferred) | `a49b854` | `compose-check` asserts the exact service set, exact network membership, Caddy host = target port over TCP, no database variables in web, and that the API does not use the bootstrap user. Covered by 13 `node:test` cases, and it fails on the pre-fix `compose.yaml`. **Deferred:** a routed Caddy healthcheck, until the first real page ships; the production e2e covers routing meanwhile.                                                                                                                                                                                                                                                                |
| M09 | RESOLVED (remainder deferred) | `5aede4c` | The production e2e now requires live and ready to return 200 with contract bodies and a request ID through Caddy over verified TLS (5/5 pass). **Deferred:** mobile, theme, keyboard and reduced-motion evidence, to 002's actual UI surfaces.                                                                                                                                                                                                                                                                                                                                                                                                                  |
| M10 | RESOLVED                      | `349cad1` | The spec status records approval, analysis (`8341e3e`) and open acceptance. The bundled Spec Kit workflow's missing analyze step is a tooling item; run `/speckit-analyze` explicitly for 002.                                                                                                                                                                                                                                                                                                                                                                                                                                                                  |
| L01 | DEFERRED                      | —         | Documentation drift only; no runtime effect. Routine maintenance.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                               |
| L02 | DEFERRED                      | —         | Small dependency-scope and export narrowing; no defect. Routine maintenance.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                    |
| L03 | DEFERRED                      | —         | History is not rewritten. This remediation kept governance commits (`349cad1`) separate from code.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              |
| L04 | DEFERRED                      | —         | Agent tooling portability; it doesn't affect the product. Resolve at the step that needs it.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                    |

### Verification at the remediated HEAD

- **Rust:** `cargo fmt --check` and clippy (`-D warnings`) are clean; 30 tests pass and 0 fail (`make test`, which uses the bootstrap user only to create test databases). `cargo sqlx prepare --check` is OK.
- **Frontend:** Prettier and ESLint (max 0 warnings) are clean; `tsc` is clean in every workspace package; api-client tests 12/12, web tests 4/4.
- **Contract and scripts:** `make contract-check` passes with no drift (the API contract is unchanged). `make ci-lint` (actionlint plus 24 script tests) passes. `make compose-check` reports ok for dev, deps and production, plus 13 cases. `make web-env-check` passes.
- **Security:** `cargo deny check` passes all four checks (the first attempt timed out fetching the advisory database; the retry passed). `pnpm audit --audit-level=high` finds nothing. gitleaks: 33 commits, no leaks.
- **E2E:** production `make e2e-prod` 5/5; dev `make e2e` 3/3 (outage at 29 ms, recovery 7 ms after the database was healthy).
- **Runtime production network** (rebuilt images):
  - Only Caddy publishes ports (`127.0.0.1:8080`, `127.0.0.1:8443`); none of the containers is privileged.
  - From `web`: `db` → ENOTFOUND, the database's address on port 5432 → timeout, the API's data-network address → timeout, `api:8080` on edge → reachable.
  - From `caddy`: the database's address → blocked.
  - From the host: ports 5432 and 3000 are closed.
  - `web` holds 0 database variables, and the API's sessions run as `platform_app`.

### Feature 002 readiness

**READY for 002 specification and local design work. NOT READY to merge or publish.** Remaining
gates: H02 (owner decision on visibility and enforced `ci-ok`), the five hosted acceptance tests,
the owner's VoiceOver check, and an approved 002 Spec Kit scope (with `/speckit-analyze`) before
any 002 plan or code.

## 2. Actual repository structure and history

Git initially reported a clean tree, 130 tracked files and 22 commits reachable from HEAD. The feature branch matched `origin/001-platform-foundation`. Local `main` was `94abdb4`, one commit ahead of `origin/main` at `2095949`. HEAD was 18 commits beyond local main. [PR #2](https://github.com/NganConDev/MyPersonnalWebsite/pull/2) was open. [PR #1](https://github.com/NganConDev/MyPersonnalWebsite/pull/1) was closed. Both referenced this SHA.

| Location                                                  | Observed responsibility                                                                                                                                                                   |
| --------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `.specify/memory/constitution.md`, `PRODUCT.md`           | Ratified v1.0.0 governance, product and audience constraints                                                                                                                              |
| `specs/001-platform-foundation/`                          | Spec, checklist, plan, research, data model, quickstart, retired-contract pointer, tasks and acceptance                                                                                   |
| `.specify/`, `.claude/`, `.gemini/`, `apps/web/AGENTS.md` | Spec Kit integration, workflow and skills, plugin settings, hooks and Next.js guidance                                                                                                    |
| `apps/api/`                                               | Independent Rust package with a library, one binary, config, core, health, OpenAPI, two committed SQLx query descriptions, empty application migration directory and integration fixtures |
| `apps/web/`                                               | App Router status page, layout, global CSS, server-only client factory, startup check, CSP proxy and standalone image                                                                     |
| `packages/api-client/`                                    | Committed OpenAPI JSON, generated declarations, typed fetch wrapper and unit tests                                                                                                        |
| `e2e/`                                                    | Playwright config, smoke, axe, outage, TLS/header checks and Compose helper                                                                                                               |
| `infra/`                                                  | Base, native database and production Compose files plus three Caddy configuration files                                                                                                   |
| `Makefile`, `scripts/`, `.github/workflows/ci.yml`        | Local commands, exposure and CI gate helpers/tests, latency summary and one CI workflow                                                                                                   |
| Root JS configuration                                     | pnpm workspace and lock, Node pin, Prettier, ignores and environment template                                                                                                             |

History follows constitution `94abdb4`, spec `c7eb6f3`, plan `7117b2e`, tasks `8341e3e`, workspace `558e110`, API `216d081`, DB `b274a60`, contract `e313f78`, contract pointer `9bc6535`, web `74386a5`, infrastructure `3e4a0cb`, tests `ed264b8`, security `3ad15ed`, CI `e05a842`, image pins `30535c8`, evidence `df23dfb` and `a9b684d`, network isolation `53fa636` and task reconciliation `6e6d43c`. Only the task file changed after segmentation. No evidence establishes that every intermediate commit passed independently.

## 3. Actual architecture

The diagram shows the local production profile and the separate build-time contract path. The status page calls readiness in development only. Native host execution is outside these networks.

```mermaid
flowchart LR
    browser["Browser / host"]
    subgraph edge["platform_edge"]
        caddy["Caddy"]
        web["Next.js standalone :3000"]
    end
    api["Axum :8080<br/>edge + data"]
    subgraph data["platform_data"]
        db[("PostgreSQL :5432")]
    end
    browser -->|"127.0.0.1:8080 redirect / :8443 TLS"| caddy
    caddy -->|"/api/* on edge"| api
    caddy -->|"other paths"| web
    web -->|"server fetch on edge, dev status only"| api
    api -->|"SQLx pool on data"| db
    rust["Rust route and schema definitions"] -.->|"api openapi"| doc["openapi.json"]
    doc -.->|"openapi-typescript"| types["schema.d.ts"]
    types -.-> client["openapi-fetch + typed wrapper"]
    client -.-> web
```

## 4. Runtime request and data flow

1. **Ingress.** In `make prod-up`, Caddy redirects HTTP with 308, preserving the URI. HTTPS adds HSTS. Shared policy removes Server, adds nosniff, strict-origin-when-cross-origin, Permissions-Policy and DENY framing. API CSP denies all sources and framing. Next sets a per-request nonce and frame restrictions on matched HTML. The matcher excludes API, static assets, image paths, favicon and specified prefetch requests. Development Compose uses HTTP. See `infra/caddy/Caddyfile:1-7`, `infra/caddy/Caddyfile.prod:2-18`, `infra/caddy/common.caddy:2-23`, `apps/web/src/proxy.ts:7-46`.
2. **Rendering.** The server component awaits `connection()`. Production returns 404 before fetching. Otherwise the server-only factory creates a client at the internal origin plus `/api/v1`. Readiness uses `no-store`. The UI distinguishes ready, not ready, Problem and unavailable on each render. No app-authored client component, polling, route handler or browser DB access was found. The root is English and noindex. See `apps/web/src/app/page.tsx:10-53`, `apps/web/src/app/layout.tsx:6-16`, `apps/web/src/lib/api.ts:1-12`.
3. **API.** Request ID validation or UUID generation wraps trace, a 10 s timeout and the versioned router. Liveness returns 200 independently of SQL. Readiness checks a bounded `SELECT 1` in 1 s and the in-memory migrator state. It returns 200 or a documented 503 JSON status. Ordinary application errors use Problem Details with stable codes and matching request IDs. Unknown routes and methods map to 404 and 405. See `apps/api/src/lib.rs:45-58`, `apps/api/src/features/health/routes.rs:23-92`, `apps/api/src/core/error.rs:45-94`.
4. **Startup and recovery.** The API binds after validating configuration and creating a lazy pool of at most 10 connections, with 2 s acquisition and 300 s idle limits. An embedded migrator retries classified transient failures with 1, 2, 4 and then 5 s waits. Permanent failures stay failed until restart. Once successful, the migrator exits. Subsequent probes test connectivity and the last startup result, without rechecking schema identity. The fixture rollback covers the failed migration only. An earlier successful migration remains applied. See `apps/api/src/main.rs:45-84`, `apps/api/src/core/db.rs:16-27,79-158`, `apps/api/tests/migrations.rs:51-75`.
5. **Dependency order and shutdown.** Compose starts the API after DB start, web after API readiness, and Caddy after web health. A cold DB outage can therefore leave API liveness available inside the stack while preventing the public entry point from starting. After startup, outage recovery needs no API restart. SIGINT/SIGTERM flips a watch signal, drains Axum, joins the migrator and closes the pool. Retry sleeps observe shutdown. An active migration is awaited within the outer 10 s deadline, shorter than Compose's 15 s grace period. See `infra/compose.yaml:34-45,55-69,83-92`, `apps/api/src/main.rs:86-124`, `apps/api/src/lib.rs:60-80`.

## 5. Dependency boundaries and delivery

- **Workspace.** `pnpm-workspace.yaml:1-4` includes web, packages and E2E. Web depends on the client via `workspace:*`. E2E drives the external origin. Rust has its own Cargo root and lock. No workspace package cycle, Rust source import into web, persistence package in web or duplicated domain rule was found. The one concrete Rust module cycle is M05.
- **Contract.** Utoipa assembles the runtime router and document together. The Rust CLI emits JSON, `openapi-typescript` emits declarations, and a handwritten wrapper binds typed `openapi-fetch` calls. Runtime methods are handwritten. The plan explicitly chose this arrangement in `specs/001-platform-foundation/research.md:42-52`. `make contract-check` regenerates and compares tracked client files. It does not prove valid runtime payloads. Compare `apps/api/src/openapi.rs:12-35`, `packages/api-client/openapi.json:12-117`, `packages/api-client/src/schema.d.ts:96-168` and `Makefile:50-56`. The version prefix is repeated in `apps/api/src/lib.rs:51`, `apps/api/src/openapi.rs:18` and `apps/web/src/lib/api.ts:11`. Change all callers atomically on a version change.
- **Images.** Independent multi-stage builds use digest-pinned bases. The API copies one locked release binary into distroless and runs as nonroot. Web uses a frozen filtered install and copies standalone plus static output as node. Root environment and local state are excluded by `.dockerignore:1-16`. The API context is `apps/api`. Neither app mounts the host project at runtime. Dockerfile EXPOSE is distinct from host publication. CI exercises both images without publishing or deploying them.
- **CI graph.** `changes` selects `api` and `web` independently on PRs. Shared paths run both. Other triggers force both. `contract`, `audit`, `secrets` and `stack` also depend on `changes`, irrespective of path flags. A failed prerequisite can skip them. `ci-ok` always evaluates all seven results and permits only an unchanged app's expected skip. See `.github/workflows/ci.yml:25-68,100-203` and `scripts/ci-gate.mjs:5-24`.
- **Gates.** API runs format, strict Clippy, tests with ephemeral PostgreSQL and metadata checking. Web runs repository formatting, lint, workspace type checks, client and script tests, and Next build. Thus a docs-only PR can skip repository formatting. Contract regeneration still compiles Rust on web-only PRs. Audit runs cargo-deny and pnpm high-or-worse checks. Gitleaks scans full history. Stack checks Compose, builds, exercises dev journeys and runs trusted TLS requests. Performance and manual checks are separate. No CD or registry publication is specified.

## 6. Technology stack and version pins

| Area                 | Effective versions                                                                                                                                     | Pin evidence                                                                                                                                                                                        |
| -------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------ | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Rust                 | 1.100.1, edition 2024, API 0.1.0, Axum 0.8.9, Tokio 1.54.2, SQLx 0.9.1 with Postgres, rustls, macros and migrate                                       | `apps/api/rust-toolchain.toml:1-4`, `apps/api/Cargo.toml:1-40`, `apps/api/Cargo.lock:62-63,1216-1217,1494-1495`                                                                                     |
| API libraries        | serde 1.0.230, serde_json 1.0.157, thiserror 2.0.21, tower-http 0.7.1, tracing 0.1.45, subscriber 0.3.24, utoipa 6.0.0, utoipa-axum 0.3.0, uuid 1.29.3 | `apps/api/Cargo.toml:22-40` and committed Cargo lock. Manifest requirements allow compatible releases                                                                                               |
| JS tooling           | Node 24.24.0, pnpm 10.34.10, TypeScript 5.9.3, ESLint 10.17.0, Prettier locked 3.10.3                                                                  | `.nvmrc:1`, `package.json:5-15`, `pnpm-lock.yaml:7-88`. Node engine allows compatible 24.x                                                                                                          |
| Web                  | Next 16.5.3, React and React DOM 19.3.1, Tailwind and PostCSS plugin 4.3.5, server-only 0.0.1                                                          | `apps/web/package.json:13-29`                                                                                                                                                                       |
| Contract and browser | OpenAPI 3.1.0, openapi-typescript 7.13.0, openapi-fetch 0.17.0, Playwright 1.66.1, axe Playwright 4.14.1                                               | `packages/api-client/openapi.json:2`, `packages/api-client/package.json:9-21`, `e2e/package.json:10-15`                                                                                             |
| Containers           | Rust 1.100.1 slim Bookworm → distroless cc-debian12 nonroot. Node 24.24.0 Bookworm slim. PostgreSQL 18.7 Bookworm. Caddy 2.11.9 Alpine                 | `apps/api/Dockerfile:3-18`, `apps/web/Dockerfile:3-23`, `infra/compose.yaml:7,72`                                                                                                                   |
| Verification         | Ubuntu 24.04 runners, SHA-pinned actions, SQLx CLI 0.9.1 and cargo-deny 0.22.3 on install, Gitleaks 8.30.1, actionlint 1.7.12                          | `.github/workflows/ci.yml:27-40,87-98,135-150`, `Makefile:97-99,115-118`. Existing CLI executables are accepted without version comparison. `oha` 1.17.0 was recorded locally, not enforced by Make |

## 7. Constitution compliance matrix

The reference is [constitution v1.0.0](../../.specify/memory/constitution.md). The plan's pre/post checkmarks at `specs/001-platform-foundation/plan.md:79-96` are design-time assertions. The fixed stack and required locations at constitution lines 185–206 are present. No prohibited infrastructure was found.

| Principle and lines                                             | Assessment      | Implementation and exceptions                                                                                                                                                                                                        |
| --------------------------------------------------------------- | --------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| I · Simplicity & maintainability · 5–16                         | Partial         | The four-process topology fits. No speculative services or framework layers. Draft approval status and dependency rationale need reconciliation (M10, L02).                                                                          |
| II · Frontend/backend separation · 20–32                        | Partial         | Production topology, images, jobs and package imports separate the apps. Native web inherits DB access material (H01).                                                                                                               |
| III · Types & contracts · 37–57                                 | Partial         | Both paths, Problem schema, strict TS, Rust lint gate, two offline metadata files and drift job exist. Offline flags, typed failure handling and lint coverage have gaps (M03, M06, M07).                                            |
| IV · Security & privacy · 61–82                                 | Partial         | Secret generation, redacted configuration, scan/audit jobs, TLS and headers exist. Credentials, privilege, logging and alternate startup need attention (H01, H03, H04, M01). Authentication controls are deferred.                  |
| V · Performance, accessibility, SEO and responsiveness · 86–108 | Partial for 001 | Recorded health p95 is below budget. Axe and 320 px evidence exist. VoiceOver is open. Public Lighthouse, Web Vitals, SEO and bilingual requirements start with public routes under `specs/001-platform-foundation/spec.md:200-206`. |
| VI · Testing & evidence · 112–127                               | Partial         | Substantial Cargo, PostgreSQL, client and Playwright coverage. Missing cases and incomplete acceptance are detailed in M07, M09 and §9.                                                                                              |
| VII · Feature modules · 132–141                                 | Partial         | Health owns handlers, models and query. Single placeholder in App Router. No product tables. Core has a bidirectional dependency and broad exports (M05, L02).                                                                       |
| VIII · Reproducibility · 146–156                                | Partial         | Documented bootstrap chain, locks, images and CI builds exist. Local flags, migration discovery and configuration defaults diverge (M01, M03, M04, L01).                                                                             |
| IX · Atomic commits · 160–169                                   | Partial         | Initial artifacts separate, feature-named branch, SQLx metadata in `b274a60`, generated pair in `e313f78`. Later commits mix plan/task edits and code. Required check unenforced (H02, L03).                                         |
| X · Efficient AI workflow · 173–181                             | Partial         | One tracked Spec Kit artifact set. Stale canonical links, skill availability and automated workflow order need attention (M10, L01, L04).                                                                                            |

## 8. Findings and technical debt

Severity describes consequence. The last column identifies the specific point at which an issue blocks 002. A merge, public-release or data prerequisite does not prevent isolated visual work. **0 CRITICAL · 4 HIGH · 10 MEDIUM · 4 LOW.** The review found neither an active public database port nor a verified leak of a real credential.

### HIGH

#### H01 · Native Next.js inherits database credentials

`Makefile:26-36,61-62` exports the whole root environment to web. `.env.example:7-16` includes both DB secrets. `infra/compose.deps.yaml:3-5` publishes PostgreSQL on loopback.

Only the API should receive DB credentials. Native Next and its child processes have the connection material and a host route when deps run. This is a capability, with no evidence of a browser leak or current DB call.

**Recommended action** — Pass only web variables, clear inherited DB variables and assert their absence in a child process. Same-user host processes can still read owner files. Use isolated Compose for a hard boundary.

**Blocks 002?** **Yes for the native workflow.** No for isolated Compose.

#### H02 · Public repository and unenforced merge checks

`README.md:48-55`, `specs/001-platform-foundation/plan.md:68-72` assume a private project. `specs/001-platform-foundation/tasks.md:374-377` records public origin. [Repository](https://api.github.com/repos/NganConDev/MyPersonnalWebsite), [main](https://api.github.com/repos/NganConDev/MyPersonnalWebsite/branches/main) and [rules](https://api.github.com/repos/NganConDev/MyPersonnalWebsite/rules/branches/main) returned public, unprotected, no required checks or rules.

Owner-approved visibility and enforced `ci-ok` are needed. Further pushes are public and failed checks do not impose a branch-level merge barrier. The audit cannot establish who authorized visibility.

**Recommended action** — Reconcile visibility with the owner before publishing, review already shared material and require PR checks including `ci-ok` on main. Verify protection with a failing check. Update the record.

**Blocks 002?** **Yes before publication or merge.** No for local design.

#### H03 · Raw request paths and error causes can reach logs

`apps/api/src/core/telemetry.rs:80-96` logs raw URI paths alongside matched routes. `apps/api/src/core/error.rs:67-80,101-113` emits arbitrary cause text, even though its test checks only a sanitized body. `apps/api/tests/logging.rs:35-50` covers a successful fixed path.

Logs should keep correlation and route templates without personal input or secret-bearing causes. Unmatched path segments can contain user data. The internal branch is currently exercised in tests only.

**Recommended action** — Drop raw paths, log safe cause categories and reviewed fields, and capture logs for unmatched and forced 500 requests with synthetic sensitive markers. Check both logs and responses.

**Blocks 002?** No for visual work. Resolve before personal data or sensitive routes.

#### H04 · API inherits the database bootstrap role

`infra/compose.yaml:7-13,28-33` uses the PostgreSQL initialization user and password in the API URL. `apps/api/src/main.rs:55-81` shares that pool for migration and serving.

On a fresh volume the [official PostgreSQL image](https://github.com/docker-library/docs/blob/master/postgres/README.md#postgres_user) creates a superuser. Ordinary request handling would retain cluster-level privileges. Existing volume grants were not inspected.

**Recommended action** — Reserve bootstrap access for initialization, run migrations with bounded schema ownership and give the serving pool only the SQL privileges it needs. Verify permissions against a fresh DB before product data arrives.

**Blocks 002?** No. Required before real application data or admin access.

### MEDIUM

#### M01 · Production configuration relies on Make overrides

`Makefile:7-10,68-71` sets a safe local production address. `infra/compose.yaml:71-77`, `infra/compose.prod.yaml:16-25`, `.env.example:25-30` leave direct production merges at `http://localhost:8080` here. `apps/web/src/instrumentation.ts:2-11` tests presence only. `apps/web/src/app/page.tsx:10-16` requires an exact production string.

Production should reject insecure or invalid config. An explicit HTTP site [disables automatic HTTPS](https://caddyserver.com/docs/automatic-https). A misspelled web environment passes startup and skips the production guard. An invalid URL fails later at `apps/web/src/lib/api.ts:7-11`.

**Recommended action** — Validate scheme, port alignment, allowed app environment and API origin before serving. Reject an HTTP production site in the resolved guard and test invalid values. Keep local production defaults explicit.

**Blocks 002?** No for documented local startup. Yes before another production entry point.

#### M02 · CI triggers and permissions differ from the intended policy

`specs/001-platform-foundation/spec.md:74-75,229-231` says every push. `.github/workflows/ci.yml:5-14,35-42,100-117` implements PRs, main pushes, weekly and manual runs. Formatting lives only in the filtered web job. This follows `specs/001-platform-foundation/tasks.md:315-324`.

Unreviewed feature pushes without a PR lack that gate. PRs changing only docs can skip formatting. The [filter action](https://github.com/dorny/paths-filter#supported-workflows) documents PR read permission, omitted under [explicit GitHub permissions](https://docs.github.com/en/actions/reference/workflows-and-actions/workflow-syntax#permissions). Both observed public PR filters passed. Private operation remains unverified.

**Recommended action** — Align the trigger policy with FR-017 or record an approved change. Run repository formatting independently of the web filter. Scope PR read to `changes` and verify the intended visibility.

**Blocks 002?** No for local design. Close policy gaps before claiming full CI compliance.

#### M03 · SQLx offline compilation is only partially enforced

`.github/workflows/ci.yml:78-98` sets `SQLX_OFFLINE=true` only on Clippy. `Makefile:41-45,58-59,126-131` loads the URL for native tests and development without the flag. `apps/api/Dockerfile:5-10` and `Makefile:50-52` correctly force offline.

Normal compilation should depend only on committed metadata. [SQLx query macros](https://docs.rs/sqlx/latest/sqlx/macro.query.html#offline-mode) can consult a live DB with the URL present. Integration tests still need it at runtime.

**Recommended action** — Set offline explicitly on normal Cargo build/run/test invocations. Keep preparation and checking online. Verify an offline compile without a reachable DB and run integration tests with one.

**Blocks 002?** No. Correct before adding queries.

#### M04 · Migration-only rebuilds and future schema checks need safeguards

`apps/api/src/core/db.rs:16-17` embeds migrations. `apps/api/rust-toolchain.toml:1-4` uses stable with no tracked `apps/api/build.rs`. `.github/workflows/ci.yml:69-98` checks metadata against a fresh service with no application migration step.

[SQLx documents](https://docs.rs/sqlx/latest/sqlx/macro.migrate.html#triggering-recompilation-on-migration-changes) that incremental builds can miss new migration-only files. Schema-dependent checks will need a migrated database. Current baseline contains only `.gitkeep`.

**Recommended action** — Track the migrations directory with Cargo rerun-if-changed, apply migrations to the ephemeral DB before online preparation, and test a migration-only rebuild. Tie migration versions to owning features.

**Blocks 002?** No. Before first product migration.

#### M05 · Error handling and telemetry import one another

`apps/api/src/core/error.rs:7,79` calls telemetry for the ID. `apps/api/src/core/telemetry.rs:15,72-77` calls error for timeouts.

Principle VII requires one-way modules. The cycle couples error serialization to middleware internals even though Rust accepts the code.

**Recommended action** — Move timeout handling to router composition or move the ID accessor to a narrow leaf. Preserve ID propagation in timeout and 500 tests.

**Blocks 002?** No. Fix before expanding shared error behavior.

#### M06 · Undocumented responses can reach the success branch

`packages/api-client/src/index.ts:25-55` erases bodies to unknown and casts any defined non-Problem payload to T. A synthetic 502 JSON `{}` returned `kind=ok`. `apps/web/src/app/page.tsx:36-40` dereferences `checks.database`. No explicit upstream fetch deadline is set.

Only documented responses should reach the success branch. Unexpected JSON can crash the fallback UI. A stalled upstream may delay rendering beyond the intended degradation window.

**Recommended action** — Keep generated operation types through mapping, allow the documented readiness 503 explicitly, reject unexpected status/media or missing required data and bound fetch time. Add malformed, timeout and 502 cases.

**Blocks 002?** No for static UI. Fix before relying on shared remote-data states.

#### M07 · API type lint applies to a single adapter

`apps/web/eslint.config.mjs:9-38` bans aliases and interfaces only in `src/lib/api.ts`. In-memory lint accepted the same API-shaped alias in `src/app/page.tsx`. `specs/001-platform-foundation/quickstart.md:43` claims wider AT-07 coverage than `specs/001-platform-foundation/tasks.md:213-217`.

Generated API shapes should remain authoritative. The current rule protects one adapter, leaving feature-local copies undetected. No actual duplicate was found.

**Recommended action** — Restrict API access to reviewed adapters and generated imports. Add positive and negative lint fixtures in multiple locations and scope AT-07 honestly. Preserve normal UI prop types.

**Blocks 002?** No. Address when adding frontend data adapters.

#### M08 · Compose checks leave topology and routing gaps

`scripts/compose-exposure.mjs:15-46` checks existing known memberships and published numbers. In-memory variants with a missing DB, an extra member on data or a changed Caddy target each returned zero problems. `infra/compose.yaml:58-64,86-87` accepts any web status below 500 and probes Caddy's admin endpoint.

Guards should establish complete membership and exact mappings. Container health alone cannot prove the intended page or TLS ingress works. T041 specified a routed probe at `specs/001-platform-foundation/tasks.md:252-256`.

**Recommended action** — Assert service set, data membership, host/target/protocol tuples and absent web DB variables. Keep a routed smoke assertion and update expected 404 when the first real page ships.

**Blocks 002?** No. Strengthen before changing topology or serving public pages.

#### M09 · Production smoke and mobile UI coverage are incomplete

`e2e/playwright.config.ts:18-25` has one desktop project. `e2e/tests/smoke.spec.ts:5-16` and `e2e/tests/a11y.spec.ts:6-15` skip production. `e2e/tests/headers.spec.ts:26-45` checks headers and HTML 404 without asserting successful API status or readiness.

The production image run should prove a working API. The current suite could accept correct headers on a failing API. The desktop journey cannot establish responsive or keyboard behavior for new controls.

**Recommended action** — Assert production live and ready status and bodies, then add real mobile and desktop browser evidence, both themes, keyboard, reduced motion and manual screen-reader checks for actual 002 surfaces.

**Blocks 002?** **Yes for 002 UI acceptance.** No for starting design.

#### M10 · Spec approval and analysis are not established by the workflow

`specs/001-platform-foundation/spec.md:7` says Draft. `specs/001-platform-foundation/checklists/requirements.md:25-39` establishes planning readiness. `specs/001-platform-foundation/tasks.md:356-377` marks T058 done while VoiceOver remains open. `.specify/workflows/speckit/workflow.yml:43-80` goes from tasks to implementation.

Approval and analysis must precede implementation under `.specify/memory/constitution.md:15-16,229-231,244-256`. The bundled workflow omits analysis. The record cannot prove whether approval or analysis happened separately.

**Recommended action** — Record actual 001 approval and outstanding checks in Spec Kit. Run the existing analysis step explicitly after tasks. Require approved 002 scope before its plan or code.

**Blocks 002?** **Yes for unapproved 002 planning or implementation.** No evidence that governance requires all 001 follow-up work before specification.

### LOW

#### L01 · Run guide and command behavior have diverged

`specs/001-platform-foundation/quickstart.md:3-27` and `specs/001-platform-foundation/data-model.md:3-5` reference retired YAML. The guide describes DB plus Caddy for deps, frontend tests under `make test` and every gate under `make check`. `Makefile:34-48,64-71,101-113,126-139` contradicts these and hardcodes local port checks.

One accurate command reference should prevent false confidence. The actual targets start only DB, test Rust only, and omit E2E from check. Fresh setup needs `make env && make up`. Local `oha` is used despite T050's image wording at `specs/001-platform-foundation/tasks.md:298-302`.

**Recommended action** — Link to the generated JSON, document exact command boundaries and prerequisites, and derive preflight ports from resolved settings. Distinguish fixed local verification ports from configurable deployment settings.

**Blocks 002?** No.

#### L02 · Test dependency scope and unnecessary public surface

`apps/api/Cargo.toml:22-40` declares serde_json for runtime but direct references were found only in tests, e.g. `apps/api/tests/common/mod.rs:26-29`. `apps/api/src/core/db.rs:38-53` wraps a [cloneable sender](https://docs.rs/tokio/latest/tokio/sync/watch/struct.Sender.html) in Arc. `apps/api/src/features/health/mod.rs:3-7` re-exports all models. `apps/web/package.json:13-19` adds server-only beyond `specs/001-platform-foundation/plan.md:29-42`.

Keep dependency scopes, exports and justifications narrow. These introduce small maintenance costs. Moving a direct dependency to dev can leave it in the transitive graph.

**Recommended action** — Confirm with locked builds, move test-only usage to dev, remove the redundant outer Arc and narrow public exports where safe. Record the server-only boundary rationale.

**Blocks 002?** No.

#### L03 · Implementation and governance history are interleaved

`specs/001-platform-foundation/plan.md:131` changed with web code in `74386a5`. `specs/001-platform-foundation/tasks.md:136-156` and implementation changed together in `b274a60`. `specs/001-platform-foundation/research.md:104-108` describes Tower ID layers. `apps/api/src/core/telemetry.rs:54-77` uses custom ID and timeout functions.

IX calls for separate artifact commits. Task updates and implementation choices have become interleaved. The selected middleware works differently from the record.

**Recommended action** — Separate substantive plan changes from future code commits. Document actual middleware choices without rewriting history.

**Blocks 002?** No.

#### L04 · Agent discovery depends on the local machine

`.claude/settings.json:1-5` enables Superpowers. `.gemini/settings.json:8-11,20-23` hardcodes one user's paths. `apps/web/AGENTS.md:1-17` covers Next only. Workflow ownership in `.specify/memory/constitution.md:208-227` is absent from a root entry point.

Agent discovery is machine-dependent. Superpowers defaults can create competing files and the named frontend/browser skills were not located here. No conflicting plan was found.

**Recommended action** — Use a single short pointer to the constitution and active Spec Kit files across agents. Use portable hook discovery. Verify the intended skills or record an approved fallback before their steps.

**Blocks 002?** No architectural block. Resolve tooling at the relevant step.

### Skills, discovery and maintainability

- **Spec Kit is the only tracked planning source.** `.specify/integration.json:2-14` records Claude integration and version 1.4.4. Nine repository Spec Kit skill files include `.claude/skills/speckit-analyze/SKILL.md:2-3`. The ignored local feature pointer identifies 001. There is no 002 tree, competing Superpowers plan, root AGENTS.md or CLAUDE.md. No duplicated AGENTS/CLAUDE instructions were found.
- **Superpowers is installed for Claude.** Its local 7.0.2 cache contains TDD and verification skills. The installed files `~/.claude/plugins/cache/claude-plugins-official/superpowers/7.0.2/skills/brainstorming/SKILL.md:246` and `~/.claude/plugins/cache/claude-plugins-official/superpowers/7.0.2/skills/writing-plans/SKILL.md:16` default to separate spec and plan outputs. Constitution lines 223–227 override these defaults. Execute approved tasks only. No evidence establishes automatic prevention.
- **Impeccable is available.** Skill metadata at `~/.agents/skills/impeccable/SKILL.md:2-3` and equivalent Claude and Gemini paths is present. Product direction exists. There is no tracked DESIGN.md. The active skill catalogue and inspected local skill/plugin locations did not expose Vercel frontend skills or Agent Browser. The `agent-browser` command was absent from PATH. Playwright and axe are declared test tools. Local skill absence says nothing about other machines.
- **Efficient discovery.** Start from the active feature pointer, a scoped Git status and relevant constitution headings. Load the owning skill and files for that step only. Keep Next guidance scoped to web. Link to canonical decisions and avoid copying the same instructions into multiple files.
- **Other maintainability checks.** No clear unused entire runtime package or unreachable production subsystem was established by static inspection. The internal-error constructor currently has a test caller and the wrapper's liveness method has no web consumer. Both match specified API behavior. The status mapping is small and local. Cache mounts and thin LTO have no demonstrated performance problem. There is no basis for a shared UI package, additional datastore or service now.

## 9. Test and verification evidence

### Current local checks

Used Docker Compose v2.23.0-desktop.1 and the installed Node v24.24.0 selected from the project pin. Output below is condensed. Configuration inspection projected service names, keys, networks and ports without printing credential values.

| Check                                                                                                              | Result                                                                                                                                                                                                                                     |
| ------------------------------------------------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `git --no-optional-locks status --short --branch`, `git rev-parse HEAD`, `git log`, `git ls-files`, revision diffs | Snapshot in §2. No application, client, E2E or Caddy file changed from `30535c8` to HEAD. Infrastructure, Make and CI did change.                                                                                                          |
| `make compose-check`                                                                                               | Three `compose exposure: ok` results and `compose exposure tests: ok` for the eight cases at `scripts/compose-exposure.test.mjs:21-60`.                                                                                                    |
| `docker compose --env-file .env -f infra/compose.yaml -f infra/compose.prod.yaml config --format json`             | Resolved once with `APP_ENV=production LOG_FORMAT=json SITE_ADDRESS=localhost:8443 HTTP_PORT=8080 HTTPS_PORT=8443` from Make, once with the existing environment alone. Identical host mappings, different site addresses (M01).           |
| `docker ps -a` and `docker network ls` filtered by `label=com.docker.compose.project=platform`                     | Zero project containers and networks. `lsof -nP` showed no visible TCP listeners at 2019, 3000, 5432, 8080 or 8443. No services were started, stopped or probed live.                                                                      |
| `make -n dev-web`, `make -n up-deps`, `git check-ignore .env` and key presence check                               | Confirmed export-all and DB-only target. Ignored root file mode 0600, DB URL and password populated. No secret values recorded.                                                                                                            |
| `node --test scripts/ci-gate.test.mjs` and `node --test packages/api-client/src/index.test.ts`                     | 11/11 gate cases and 4/4 client cases passed. Script cases include expected and unexpected skips, cancellation and missing jobs.                                                                                                           |
| In-memory openapi-typescript and Prettier, plus SQL query string comparison                                        | Regenerated declarations matched after excluding the generator banner and trimming whitespace. Both SQL macro strings matched committed metadata. Rust-to-JSON drift and database-backed type checks are covered by the hosted jobs below. |
| In-memory probes with the existing fetch seam, ESLint `lintText` and Compose `check`                               | Reproduced M06–M08 without writing fixtures. A valid 503 readiness body also mapped to the intended status branch.                                                                                                                         |

**Resolved local production profile**

| Service | Network membership               | Published TCP host → container                              | Database material                                     |
| ------- | -------------------------------- | ----------------------------------------------------------- | ----------------------------------------------------- |
| caddy   | `platform_edge`                  | `127.0.0.1:8080 → 8080`, `127.0.0.1:8443 → 8443`, each once | None                                                  |
| web     | `platform_edge`                  | None                                                        | Only APP_ENV and API_INTERNAL_URL supplied by Compose |
| api     | `platform_edge`, `platform_data` | None                                                        | DATABASE_URL                                          |
| db      | `platform_data`                  | None                                                        | PostgreSQL initialization variables                   |

No unexpected mappings, shared web/DB network, host networking, privileged mode or Docker socket mount appeared. The [Compose network boundary](https://docs.docker.com/compose/how-tos/networking/) denies a direct web-to-DB service path in this topology. These project networks have no explicit `internal: true` egress restriction. The native deps override and CI's ephemeral trust-authenticated PostgreSQL service at `.github/workflows/ci.yml:69-79` separately publish 5432. Neither belongs to this production profile. No project containers were running, so live container attachments and TCP reachability could not be retested.

### GitHub-hosted evidence for this revision

Read-only GitHub API inspection found two completed `pull_request` runs for the exact SHA. Both returned success for **changes, api, web, contract, audit, secrets, stack and ci-ok**. Only failure diagnostics and artifact upload in stack were skipped. Times use run start to reported update. Cache warmth was not established.

| CI run                                                                                   | UTC interval on 2026-12-19 | Elapsed    |
| ---------------------------------------------------------------------------------------- | -------------------------- | ---------- |
| [50459758224](https://github.com/NganConDev/MyPersonnalWebsite/actions/runs/50459758224) | 07:26:23–07:30:01          | 3 min 38 s |
| [50459850629](https://github.com/NganConDev/MyPersonnalWebsite/actions/runs/50459850629) | 07:27:28–07:30:59          | 3 min 31 s |

See the [API](https://github.com/NganConDev/MyPersonnalWebsite/actions/runs/50459850629/job/155696751454), [contract](https://github.com/NganConDev/MyPersonnalWebsite/actions/runs/50459850629/job/155696751440), [stack](https://github.com/NganConDev/MyPersonnalWebsite/actions/runs/50459850629/job/155696751398) and [final check](https://github.com/NganConDev/MyPersonnalWebsite/actions/runs/50459850629/job/155697650324). This supersedes the historical statement that CI had never run at `README.md:51-53` and `specs/001-platform-foundation/acceptance.md:3-7`. Successful jobs establish the positive path. No seeded failures or branch settings were changed for this audit.

### Prior local acceptance and residual gaps

The catalogue is `specs/001-platform-foundation/quickstart.md:29-82`. The record at `specs/001-platform-foundation/acceptance.md:18-53,55-72,74-106` reports 19 local passes and five hosted scenarios pending. Its baseline was `30535c8`, with separate post-segmentation verification. Do not count it as a fresh run at HEAD.

- Previously recorded cold/warm startup took 473/94 s with base downloads cached. A later run reported 28 Rust and 19 script tests, development E2E 3/3, production requests 4/4, outage detection 52 ms and recovery 10 ms after DB health. Earlier p95 ranged from 4.03 to 8.64 ms with zero errors across the specified runs. No new performance claim is made.
- Prior production probes reported host 5432 and 3000 closed, DB name resolution failing from web and Caddy, and intended upstreams reachable. DNS evidence alone cannot establish direct-IP isolation. Current resolved networks independently support that boundary.
- **AT-06, AT-08, AT-09, AT-18 and AT-24 remain unproven as specified.** Missing are hosted stale-contract rejection, the six-fault matrix, a web-only PR skipping API, three warm runs for a median, and hosted failure/cancellation/unexpected skip behavior. Both observed runs included the API job.
- **Local evidence limits.** AT-07 is narrower than claimed (M07). T012 at `specs/001-platform-foundation/tasks.md:79-87` calls for a routed 500. `apps/api/tests/errors.rs:27-40` tests 404/405, while 500 is a response unit test. AT-20 combines fixture rollback with separately injected readiness states at `apps/api/tests/health_ready.rs:39-75`. AT-22 combines a watch-triggered in-flight test at `apps/api/tests/shutdown.rs:23-58` with a separate recorded SIGTERM. These do not demonstrate every condition together.
- **UI and security evidence.** The first frontend unit suite is the client package as planned in `specs/001-platform-foundation/research.md:159-165`. There is no web component unit suite. Axe and 320 px reflow were recorded, VoiceOver remains pending and keyboard coverage was limited to a page with no controls. Header assertions establish the checked policy values. They do not constitute the external A grade in SC-006 (`specs/001-platform-foundation/acceptance.md:89-95,117-118`).

Existing hosted results and unchanged source made full rebuilds redundant. `make contract-check` rewrites tracked artifacts, database integration changes state and the outage test stops DB. These commands were deliberately excluded from this read-only run.

## 10. Prioritized remediation backlog

| Priority and timing                                        | Action and completion evidence                                                                                                                                                                                             |
| ---------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| P0 · Before new publication or merge                       | H02, M02, M10. Settle intended visibility, align event coverage, enforce the required check, reconcile approval status and record outstanding hosted acceptance individually. A failing required check must prevent merge. |
| P0 · Before native web development                         | H01. Limit web environment and verify a spawned web process receives neither DB variable. Use the isolated profile in the meantime.                                                                                        |
| P1 · During UI verification                                | M09, L04. Confirm the active tooling and retain browser evidence at small and large widths, with both themes, keyboard, screen reader, reflow and reduced motion. Complete outstanding owner checks separately.            |
| P1 · Before extending API consumption or shipping publicly | H03, M01, M05–M08. Exercise sanitized failures, invalid configuration, client error cases, contract lint, exact topology and production route success.                                                                     |
| P1 · Before first schema or sensitive records              | H04, M03, M04. Demonstrate least privilege, reproducible offline compilation and a fresh plus incremental migration run.                                                                                                   |
| P2 · Routine maintenance                                   | L01–L03. Correct references and command claims, trim unnecessary exports and dependency scope, and keep governance changes separate.                                                                                       |

## 11. Phase 2 readiness verdict

**CONDITIONAL PASS.** The conditions concern access, approved scope and verification. No architectural rewrite is justified. This is a readiness assessment, with no new feature authorization.

| Capability                                 | Readiness and constraints                                                                                                                                                                                                                                                                                                                                                          |
| ------------------------------------------ | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Design tokens and light/dark themes        | Good fit for the existing Tailwind 4 and CSS entry point at `apps/web/src/app/globals.css:1`. Replace fixed white/neutral choices at `apps/web/src/app/layout.tsx:13-14` when approved. Ensure the first render and hydrated theme agree under nonce CSP.                                                                                                                          |
| English and Vietnamese                     | App Router can host locale segments. The current English root, text and noindex metadata are placeholders. Keep routing, translated metadata, hreflang and font coverage aligned with `PRODUCT.md:36-48,65-74`. FR-011 defers locale routing to the first public feature.                                                                                                          |
| Responsive shell and accessible components | Compose the shell on the server, adding client boundaries only to interactive elements. Keep components inside web while it is the sole consumer. Verify 320 px reflow through desktop, contrast, focus, keyboard and assistive technology under M09.                                                                                                                              |
| Public portfolio                           | Replace the placeholder, its 404/noindex policy and status-only assumptions before launch. The current [nonce strategy requires dynamic rendering](https://nextjs.org/docs/app/guides/content-security-policy#static-vs-dynamic-rendering-with-csp). Decide rendering and CSP together. Require per-page SEO, sitemap, robots, Lighthouse and Web Vitals evidence then.            |
| Future authentication and admin CMS        | The single origin and Rust feature boundary are suitable. No authentication, CMS tables or protected surfaces exist. Keep authorization, revocation, expiry, cookie policy, CSRF checks and authentication throttling in Rust under constitution lines 66–73. Resolve privilege and logging findings first. Auth provider and content authoring remain open in `PRODUCT.md:50-55`. |

The foundation can support this direction while its acceptance remains open. No new planning artifacts, application changes, infrastructure changes, installations, pushes, merges or deployments were made.
