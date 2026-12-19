# Tasks: Platform Foundation

**Input**: Design documents from `/specs/001-platform-foundation/`

**Prerequisites**: plan.md, spec.md, research.md (R1–R16), data-model.md, contracts/, quickstart.md
(AT-01 to AT-24)

**Tests**: These are required (spec FR-018, constitution Principle VI). Test tasks come before the
code they cover and MUST fail before that code is written.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: can run in parallel with the other [P] tasks of the same phase (different files, no
  incomplete dependency).
- **[USn]**: the spec user story. US1 is the local environment, US2 the contract and client, US3
  CI, US4 the production build and config, US5 logging and errors.
- `→ ATxx` gives the acceptance test from quickstart.md. `Dep:` lists dependencies that are not
  implied by the previous task in the same phase.
- **Verify** gives the commands that must pass with recorded output before the phase's
  **Commit**.

## Path Conventions

These come from the plan.md Project Structure. Rust crate: `apps/api/`. Next.js: `apps/web/`.
Generated contract and client: `packages/api-client/`. Stack tests: `e2e/`. Infrastructure:
`infra/`.

---

## Phase 1: Repository & Toolchain Setup

- [X] T001 Create root `.gitignore` covering `.env`, `.local/`, `target/`, `node_modules/`,
  `.next/`, `playwright-report/` and `test-results/`, and `.dockerignore` excluding the same plus
  `.git/` and `specs/`.
- [X] T002 [P] Create `.nvmrc` (exact Node 24 LTS version), root `package.json` (`private: true`,
  `license: "UNLICENSED"`, exact `packageManager: pnpm@x.y.z`, `engines.node`) and
  `pnpm-workspace.yaml` (`apps/web`, `packages/*`, `e2e`) (R1, R2).
- [X] T003 [P] Create `apps/api/rust-toolchain.toml` (exact stable version, with `rustfmt` and
  `clippy`), and `apps/api/Cargo.toml` (`publish = false`, no `license` field; dependencies and dev
  dependencies only from the plan's Technical Context, with sqlx features `postgres`, `runtime-tokio`,
  `tls-rustls`, `migrate`, `macros`). Create a minimal `apps/api/src/main.rs` and generate
  `apps/api/Cargo.lock`.
- [X] T004 [P] Create `.env.example` listing every variable in data-model.md § Environment
  variables (`APP_ENV`, `DATABASE_URL`, `API_BIND_ADDR`, `RUST_LOG`, `LOG_FORMAT`,
  `API_INTERNAL_URL`, `POSTGRES_PASSWORD`, `POSTGRES_USER`, `POSTGRES_DB`, `SITE_ADDRESS`,
  `HTTP_PORT`, `HTTPS_PORT`), with empty values for secrets.
- [X] T005 [P] Create `.prettierrc.json`, plus `format` and `format:check` scripts in root
  `package.json`.
- [X] T006 Create `Makefile` with `help` and `env` targets. `env` copies `.env.example` to `.env`,
  fills `POSTGRES_PASSWORD` from `openssl rand -hex 24` and refuses to overwrite an existing
  file (R8). Dep: T004.

**Verify**: `make env && test -f .env && make env` (second run is a no-op), `pnpm install`
(creates `pnpm-lock.yaml`), `cd apps/api && cargo check`.

**Commit**: `chore: set up monorepo workspace and pinned toolchains`

---

## Phase 2: Rust API Foundation (config, errors, telemetry, liveness, lifecycle)

- [X] T007 [P] [US4] Write failing unit tests in `apps/api/src/config.rs` (`#[cfg(test)]`):
  - every missing required variable is reported in one error naming all of them;
  - an invalid `LOG_FORMAT` is rejected;
  - `Secret` prints `***` in `Debug` and `Display` output. → AT-12
- [X] T008 [US4] Implement `Config::from_env()` and the `Secret` newtype in
  `apps/api/src/config.rs`, for the variables `APP_ENV`, `DATABASE_URL`, `API_BIND_ADDR`,
  `RUST_LOG` and `LOG_FORMAT` (data-model.md § Environment variables) (R8).
- [X] T009 [P] [US5] Write failing unit tests in `apps/api/src/core/error.rs`. An internal error
  becomes a 500 `application/problem+json` response with `code: internal_error`, and the body
  does not contain the cause string. → AT-15
- [X] T010 [US5] Implement `ApiError` (`thiserror`) and its `IntoResponse`, plus the `Problem`
  body, in `apps/api/src/core/error.rs`. Fields: data-model.md `Problem.type`, `Problem.title`,
  `Problem.status`, `Problem.detail`, `Problem.code`, `Problem.request_id`. Also implement the
  404 and 405 fallback handlers (R6).
- [X] T011 [P] [US1] Write a failing integration test in `apps/api/tests/health_live.rs`.
  `GET /api/v1/health/live` returns 200 with data-model.md `Liveness.status` and
  `Liveness.version`, while `DATABASE_URL` points at an unreachable port. → FR-005
- [X] T012 [P] [US5] Write failing integration tests in `apps/api/tests/errors.rs` (unknown route
  returns 404 and a wrong method returns 405, both Problem bodies, and a test-only route merged
  in the test returns 500) and in `apps/api/tests/request_id.rs`. The request-ID tests check
  that:
  - the response carries a UUID `x-request-id`;
  - a valid incoming ID is propagated;
  - an invalid incoming ID is replaced;
  - a captured log line contains the request ID but no body and no `Authorization` value.
  Log capture uses the `tracing-subscriber` test writer. → AT-14, AT-15, AT-16
- [X] T013 [US5] Implement `apps/api/src/core/telemetry.rs`: subscriber setup from `LOG_FORMAT`
  and `RUST_LOG`, `SetRequestId` and `PropagateRequestId` with UUID validation, and a
  `TraceLayer` that logs method, matched route, status and latency, with no headers or bodies
  (R7). Dep: T010.
- [X] T014 [US1] Implement `apps/api/src/lib.rs` (`AppState` and `build_app()`, with the
  `/api/v1` router, layers, fallback and a `TimeoutLayer` of 10 s) and
  `apps/api/src/features/health/{mod.rs,model.rs,routes.rs}` for the liveness route, covering
  data-model.md `Liveness.status` and `Liveness.version` (`option_env!("GIT_SHA")`, falling back
  to `dev`). Dep: T008, T013.
- [X] T015 [US4] Implement `apps/api/src/main.rs`:
  - the `serve` (default), `healthcheck [--ready]` and `openapi` (stub) subcommands, using
    `std::env::args` with no CLI crate. `healthcheck` sends a raw HTTP/1.1 GET over
    `tokio::net::TcpStream` and exits 0 only on a 200 response (no HTTP client crate);
  - SIGTERM and SIGINT handling with `with_graceful_shutdown` and a `tokio::sync::watch`
    shutdown channel (R15).

**Verify** (in `apps/api`): `cargo fmt --check && cargo clippy --all-targets -- -D warnings &&
cargo test`.

**Commit**: `feat(api): add config, problem errors, telemetry and liveness`

---

## Phase 3: PostgreSQL & Migration Infrastructure

- [X] T016 [US1] Create `infra/compose.yaml` with a `db` service only (pinned `postgres:18.x`
  tag, `pg_isready` health check, named volume, no published ports) and
  `infra/compose.deps.yaml` (publishes `127.0.0.1:5432` only). Add the `up-deps` and `down`
  targets to `Makefile`.
- [X] T017 [P] [US1] Create the fixture sets `apps/api/tests/fixtures/migrations/ok/`
  (2 ordered migrations) and `apps/api/tests/fixtures/migrations/broken/` (second migration has
  an SQL error), plus `apps/api/migrations/.gitkeep`.
- [X] T018 [P] [US1] Write failing integration tests in `apps/api/tests/migrations.rs`:
  - the `ok` set applies once and in order, and re-running it does nothing;
  - the `broken` set ends in state `failed`, the migrator does not retry, and the schema has no
    partial changes. → AT-04, AT-20
- [X] T019 [P] [US1] Write failing integration tests in `apps/api/tests/health_ready.rs`
  (`#[sqlx::test]`). Readiness returns:
  - 200 `ready` when the database is reachable and migrations are `ok`;
  - 503 while migrations are `pending` or `failed`;
  - 503 with `database: unavailable` when the database is unreachable, while liveness still
    returns 200.
  No body contains `postgres://`, a hostname or driver text. → AT-03 (API part), AT-21
- [X] T020 [P] [US1] Write failing unit tests in `apps/api/src/core/db.rs` (`tokio::time::pause`):
  - transient errors keep the state `pending`, with backoff of 1 s, 2 s, 4 s and so on, capped
    at 30 s;
  - permanent errors move to `failed`;
  - shutdown stops the retry loop. → AT-20
- [X] T021 [US1] Implement `apps/api/src/core/db.rs` (R5):
  - a lazy, bounded pool (`acquire_timeout` 2 s, `max_connections` 10, `idle_timeout`
    5 min);
  - a `MigrationState` holding data-model.md `Readiness.checks.migrations`;
  - an embedded migrator task with transient and permanent error classification, logging the
    version once at `ERROR`;
  - the shutdown-aware retry loop.
  Dep: T015.
- [X] T022 [US1] Implement the readiness route in `apps/api/src/features/health/routes.rs` and
  `model.rs`. It covers data-model.md `Readiness.status`, `Readiness.checks.database`
  (`sqlx::query!("SELECT 1")` with a 1 s timeout), `Readiness.checks.migrations` and
  `Readiness.version`, and returns 200 or 503. Implement `healthcheck --ready` in
  `apps/api/src/main.rs`.
- [X] T023 [P] [US4] Write a failing integration test in `apps/api/tests/shutdown.rs`. The test
  serves on an ephemeral port, holds a slow test-only request in flight (raw HTTP/1.1 over
  `TcpStream`) and sends the shutdown signal. The request completes, the migrator task is joined, the pool is closed, and the
  server returns within 10 s. → AT-22
- [X] T024 [US4] Complete shutdown sequencing in `apps/api/src/main.rs`: drain requests, join the
  migrator, `pool.close().await`, apply a hard 10 s deadline, then exit 0 (R15). Dep: T021.
- [X] T025 [US1] Add a `sqlx-prepare` target to `Makefile`, generate and commit
  `apps/api/.sqlx/`, and add a `test` target to `Makefile` that runs `cargo test`.

**Verify**: `make up-deps && make test`, `cd apps/api && cargo sqlx prepare --check`,
`SQLX_OFFLINE=true cargo build` with the database stopped (→ AT-10 precondition).

**Commit**: `feat(api): add bounded db pool, migrator lifecycle and readiness`

---

## Phase 4: OpenAPI & TypeScript Client Generation

- [X] T026 [P] [US2] Write a failing integration test in `apps/api/tests/openapi.rs`. The
  generated document has both health paths, readiness 200 and 503 responses, and the
  `Liveness`, `Readiness` and `Problem` schemas, with the `x-request-id` header and the
  `/api/v1` server. → AT-05
- [X] T027 [US2] Implement `apps/api/src/openapi.rs`: `utoipa` derives on health models and
  `Problem`, `#[utoipa::path]` on routes, and registration through
  `utoipa_axum::OpenApiRouter` in `lib.rs`. Wire `api openapi` in `main.rs` to print JSON with
  no server and no database (R3).
- [X] T028 [P] [US2] Create `packages/api-client/package.json` (`private`, name
  `@platform/api-client`, dependency `openapi-fetch`, dev dependency `openapi-typescript`, a
  `generate` script and a `test` script using `node --test`) and `tsconfig.json` (strict).
- [X] T029 [US2] Write a failing unit test in `packages/api-client/src/index.test.ts`
  (`node:test`). A `problem+json` response becomes a typed `Problem` error, and a network
  failure becomes an `unavailable` result. → FR-018
- [X] T030 [US2] Implement `packages/api-client/src/index.ts`, the thin wrapper:
  `createApiClient(baseUrl)` plus Problem mapping. It uses only generated types from
  `src/schema.d.ts` (R4).
- [X] T031 [US2] Add a `contract` target to `Makefile` that writes `cargo run -- openapi` output to
  `packages/api-client/openapi.json`, then runs `pnpm --filter @platform/api-client generate`,
  which writes `src/schema.d.ts`. Add a `contract-check` target: `make contract` followed by
  `git diff --exit-code packages/api-client`. Commit both generated files.
- [X] T032 [US2] Replace `specs/001-platform-foundation/contracts/openapi.yaml` with
  `specs/001-platform-foundation/contracts/README.md`, pointing to
  `packages/api-client/openapi.json` as the single authority (R3).

**Verify**: `make contract-check`, `cargo test --test openapi`,
`pnpm --filter @platform/api-client test`. Also a manual drift probe: edit a field, run
`make contract-check`, expect failure, then revert (→ AT-06 local).

**Commits**:
- `feat(contract): generate OpenAPI document and typed API client` (T026–T031)
- `docs(spec): point design contract to generated openapi.json` (T032)

---

## Phase 5: Next.js Frontend Foundation

- [X] T033 [P] [US1] Create `apps/web/package.json` with:
  - `name: "web"`, `private: true`;
  - dependencies `next`, `react`, `react-dom` and `@platform/api-client: workspace:*`;
  - dev dependencies `typescript`, `tailwindcss`, `@tailwindcss/postcss`, `eslint` and
    `eslint-config-next`;
  - the scripts `dev`, `build`, `start`, `lint` and `typecheck`.
  Also create `apps/web/tsconfig.json` (`strict`, `noUncheckedIndexedAccess`),
  `apps/web/next.config.ts` (`output: 'standalone'`, `poweredByHeader: false`),
  `apps/web/postcss.config.mjs` and `apps/web/src/app/globals.css`.
- [X] T034 [P] [US2] Create `apps/web/eslint.config.mjs` with two rules:
  - `no-restricted-imports` bans `openapi-fetch` and `**/schema` deep imports outside
    `@platform/api-client`;
  - `no-restricted-syntax` bans `TSInterfaceDeclaration` and `TSTypeAliasDeclaration` in
    `src/lib/api.ts`. → AT-07
- [X] T035 [US1] Implement `apps/web/src/lib/api.ts`, a server-only module that creates the
  client from data-model.md env `API_INTERNAL_URL` and exposes `getReadiness()`, which returns
  a readiness result or `unavailable`. Implement `apps/web/src/instrumentation.ts`, whose
  `register()` validates the required web variables (data-model.md env `APP_ENV` and
  `API_INTERNAL_URL`) at server start and fails fast naming any missing one, without printing
  values (FR-014).
- [X] T036 [US1] Implement `apps/web/src/app/layout.tsx` (`lang="en"`, metadata
  `robots: noindex` for the placeholder) and `apps/web/src/app/page.tsx` (dynamic, shows
  readiness and a degraded state, semantic and keyboard-accessible). The page is temporary and
  non-product; Impeccable direction applies with the public-site feature.
- [X] T037 [US4] Implement `apps/web/src/proxy.ts` (Next 16 renamed `middleware.ts` to `proxy.ts`): a per-request nonce CSP for HTML
  responses (R9).

**Verify**: `pnpm --filter web lint && pnpm --filter web typecheck && pnpm --filter web build`,
then `make up-deps`, `make dev-api` and `make dev-web` (add these targets to `Makefile` in this
phase). Check that the page at :3000 shows `ready`.

**Commit**: `feat(web): add Next.js app shell with readiness placeholder`

---

## Phase 6: Docker & Caddy Infrastructure

- [X] T038 [P] [US4] Create `apps/api/Dockerfile` (R10): a multi-stage build with a pinned
  `rust` builder, `SQLX_OFFLINE=true`, BuildKit cache mounts, the `GIT_SHA` build argument and a
  distroless `cc:nonroot` runtime.
- [X] T039 [P] [US4] Create `apps/web/Dockerfile` (R10): a multi-stage build on a pinned
  `node:24` slim image, a pnpm `--frozen-lockfile` filtered install, the standalone output and a
  non-root `node` user.
- [X] T040 [P] [US1] Create `infra/caddy/common.caddy` (shared `(app)` snippet: `/api/*` to
  `api:8080`, everything else to `web:3000`, security headers, `-Server`, `/api/*` CSP
  `default-src 'none'`), `infra/caddy/Caddyfile` (development, site address from data-model.md
  env `SITE_ADDRESS`, no HSTS) and `infra/caddy/Caddyfile.prod` (HSTS, explicit HTTP to HTTPS
  308 redirect that keeps non-standard ports) (R9).
- [X] T041 [US1] Extend `infra/compose.yaml` with the `api`, `web` and `caddy` services:
  - only caddy publishes a port, `8080`;
  - health checks: api `healthcheck --ready`, web a `node -e` fetch, caddy `wget --spider`
    against its own `/api/v1/health/live` route (every service, FR-012);
  - `depends_on: service_healthy`, `stop_grace_period: 15s`.
  Add the `up` and `down` targets to `Makefile`. Dep: T038–T040.
- [X] T042 [US4] Create `infra/compose.prod.yaml`: `APP_ENV=production`, `LOG_FORMAT=json`,
  `restart: unless-stopped`, the prod snippet mount, caddy ports from data-model.md env
  `HTTP_PORT` and `HTTPS_PORT` (defaults 80 and 443), and no published db or api ports. Add `prod-up` to `Makefile`
  (`SITE_ADDRESS=localhost:8443 HTTP_PORT=8080 HTTPS_PORT=8443`).
- [X] T043 [US4] Add a `trust` target to `Makefile` (R16): export Caddy's root certificate to
  `.local/caddy-root.crt` only. Verification passes it explicitly (`curl --cacert`,
  `NODE_EXTRA_CA_CERTS`), so TLS checks stay on without touching the host trust store.
  Installing it into the OS trust store needs the owner's explicit approval and is not automated.

**Verify**:
- `make env && make up` with all services `healthy` (→ AT-01), and
  `curl -fsS http://localhost:8080/api/v1/health/ready`.
- `make prod-up && make trust`, then
  `curl -fsS --cacert .local/caddy-root.crt https://localhost:8443/api/v1/health/live` (no `-k`).
- `docker compose ps`: only caddy publishes ports (→ AT-23).
- `docker stop` on the API: graceful exit 0 within 10 s (→ AT-22, manual part).
- `docker image inspect`: user is non-root (→ AT-13).

**Commit**: `feat(infra): add container images, Caddy routing and Compose stacks`

---

## Phase 7: Automated Testing & Security Verification

- [X] T044 [P] [US1] Create `e2e/package.json` (`private`, dev dependencies `@playwright/test`
  and `@axe-core/playwright`) and `e2e/playwright.config.ts` (`baseURL` from `E2E_BASE_URL`,
  Chromium, `ignoreHTTPSErrors` never set).
- [X] T045 [P] [US1] Write `e2e/tests/smoke.spec.ts` (page shows `ready` through the proxy → AT-02)
  and `e2e/tests/a11y.spec.ts` (axe finds no violations on `/` → AT-17).
- [X] T046 [P] [US1] Write `e2e/tests/degraded.spec.ts`. It runs `docker compose stop db`, then
  checks within 10 s that readiness returns 503, liveness 200 and the page shows the degraded
  state. It then runs `start db` and checks that readiness returns 200 within 10 s.
  → AT-03, SC-005
- [X] T047 [P] [US4] Write `e2e/tests/headers.spec.ts`, for production mode only, using the
  `request` fixture and a trusted CA. HTTP on 8080 returns a 308 to HTTPS on 8443, and the HSTS,
  CSP, `X-Content-Type-Options`, `Referrer-Policy`, `Permissions-Policy` and `frame-ancestors`
  headers are present, with no `Server` header. → AT-11
- [X] T048 [US1] Add `e2e` and `e2e-prod` targets to `Makefile`.
- [X] T049 [P] [US3] Create `apps/api/deny.toml` (R12): advisories, bans, a dependency license
  allowlist, and `[licenses.private] ignore = true`.
- [X] T050 [US3] Add the following targets to `Makefile`:
  - `audit`: `cargo deny check` and `pnpm audit --audit-level=high`;
  - `secrets`: a pinned `gitleaks` image running `detect` over the git history;
  - `perf`: a pinned `oha` image running the quickstart workload, writing JSON to `.local/perf/`;
  - `check`: every gate in constitution § Quality gates.

**Verify**: `make up && make e2e`, `make prod-up && make trust && make e2e-prod`, `make audit`,
`make secrets`, `make check`.

**Commits**:
- `test(e2e): add smoke, degraded, header and a11y suites` (T044–T048)
- `chore(security): add dependency audit, secret scan and check targets` (T049–T050)

---

## Phase 8: GitHub Actions CI

- [X] T051 [US3] Create `.github/workflows/ci.yml` (R13):
  - triggers on `pull_request`, `push: main` and a weekly `schedule`; `permissions: contents:
    read`; all actions pinned by SHA;
  - a `changes` job using `dorny/paths-filter`, with the `api`, `web` and shared filters, and
    forcing both flags on for push to `main` and the schedule.
- [X] T052 [US3] Add the `api` and `web` jobs to `.github/workflows/ci.yml`:
  - `api`: Postgres service, `rust-cache`, fmt, clippy, test and `cargo sqlx prepare --check`,
    with builds using `SQLX_OFFLINE=true`;
  - `web`: pnpm cache, `--frozen-lockfile`, format check, lint, typecheck, api-client tests and
    build.
- [X] T053 [US3] Add the always-run jobs to `.github/workflows/ci.yml`:
  - `contract` (`make contract-check`);
  - `secrets` (gitleaks, full history);
  - `audit`;
  - `stack`: build both images with `GIT_SHA`, `make prod-up`, `make trust`, then `make e2e`,
    `make e2e-prod` and the degraded suite. No image push (FR-019).
- [X] T054 [US3] Add a `ci-ok` job to `.github/workflows/ci.yml` (`if: always()`, `needs:` all).
  It fails on any `failure` or `cancelled` result. It also fails on `skipped`, except for `api`
  and `web` when their `changes` flag is `false` (R13). The decision lives in
  `scripts/ci-gate.mjs` (CLI `scripts/ci-gate-cli.mjs`) with `node:test` cases in
  `scripts/ci-gate.test.mjs`, replacing a desk-check. → AT-24
- [X] T055 [US3] Lint the workflow locally with a pinned `rhysd/actionlint` container image (no
  installation), using a `ci-lint` target in `Makefile`.

**Verify**: `make ci-lint` (actionlint with shellcheck, plus the `ci-ok` gate tests covering
success, failure, cancelled, expected-skip, unexpected-skip and missing-job cases).

**BLOCKED until remote**: AT-06, AT-08, AT-09, AT-18 and AT-24 need a private GitHub remote. Its
creation needs the owner's explicit authorization.

**Commit**: `ci: add path-aware workflow with fail-closed ci-ok gate`

---

## Phase 9: Documentation & Final Acceptance

- [X] T056 [P] Rewrite `README.md`: purpose, prerequisites, `make env && make up`, a link to
  `specs/001-platform-foundation/quickstart.md` for commands (no duplicate table), and a
  "Branch protection: pending GitHub remote" note.
- [X] T057 [P] Pin the base image digests in `apps/api/Dockerfile`, `apps/web/Dockerfile` and
  `infra/compose.yaml` (R10).
- [X] T058 Run every local acceptance test (AT-01 to AT-05, AT-07, AT-10 to AT-17 and AT-19 to
  AT-23), including timing AT-01 on a fresh clone, plus the manual a11y checks (quickstart §
  Manual accessibility checks). Record commands, outputs, host details and results in
  `specs/001-platform-foundation/acceptance.md`.
- [X] T059 Mark the remote-dependent tests (AT-06, AT-08, AT-09, AT-18, AT-24) as `PENDING:
  remote` in `specs/001-platform-foundation/acceptance.md`.

**Verify**: `make check` is green on a clean clone, and `git status` is clean.

**Commit**: `docs: add README and platform foundation acceptance evidence`

---

## Outstanding Acceptance (tasks done ≠ feature accepted)

Every task is implemented and verified locally. The feature is **not fully accepted** until these
are closed (evidence: [acceptance.md](acceptance.md)):

- AT-06, AT-08, AT-09, AT-18, AT-24: need CI runs on GitHub. Blocked: `origin` is **public**, and
  the push authorization required a private repository.
- Branch protection requiring `ci-ok`: not configured or verified.
- Manual VoiceOver check: pending the owner.

## Dependencies & Execution Order

### Phase Dependencies

```text
P1 ─► P2 ─► P3 ─┬─► P4 ─► P5 ─┐
                └──────────────┴─► P6 ─► P7 ─► P8 ─► P9
```

- P4 needs P3 (readiness routes exist to document).
- P5 needs P4 (the generated client).
- P6 needs P3 and P5 (both images).
- P7 needs P6 (the running stack).
- P8 needs P7 (the `make` targets CI calls).

### User Story Dependencies

- US5 (errors and logs) and US4 config: Phase 2. They block everything else.
- US1: Phases 3, 5, 6 and 7. It needs US5 and US4 config.
- US2: Phase 4. It needs the US1 health routes.
- US3: Phases 7 and 8. It needs all the `make` targets.
- US4 production: Phases 6 and 7.

### Critical Path

T001 → T003 → T008 → T013 → T014 → T015 → T021 → T022 → T027 → T031 → T035 → T036 → T041 → T042 →
T043 → T047 → T050 → T051 → T054 → T058

### Parallel Opportunities

- **P1**: T002, T003, T004 and T005.
- **P2**: tests T007, T009, T011 and T012 together, then T008 and T010 together.
- **P3**: T017, T018, T019, T020 and T023 (all tests) before T021.
- **P4**: T026 and T028.
- **P5**: T033 and T034.
- **P6**: T038, T039 and T040.
- **P7**: T044 to T047 and T049.
- **P9**: T056 and T057.

## Parallel Example: Phase 3 (US1)

```text
T017 fixtures | T018 migrations.rs | T019 health_ready.rs | T020 db.rs tests | T023 shutdown.rs
→ then T021 → T022 → T024 → T025
```

## Implementation Strategy

### MVP First

Phases 1 to 3 plus a minimal `infra/compose.yaml` give a tested API with readiness against real
Postgres. Stop and validate with `make test`.

### Incremental Delivery

Each phase ends with Verify and Commit, and `main` is never touched (work stays on
`001-platform-foundation`, with no merge).

## Notes

- Do not add dependencies beyond the plan's Technical Context. Any extra one needs a
  research.md entry first (Principle I).
- Do not add product features (FR-020).
- The CI-only tests are blocked until the private remote is authorized (T059).
