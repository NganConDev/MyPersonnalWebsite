# Research: Platform Foundation

Only decisions that materially affect implementation are recorded here. Exact versions are pinned
during the setup task and recorded in lockfiles and toolchain files, not here.

## R1. Monorepo tooling

- **Decision**: pnpm workspaces (`apps/web`, `packages/api-client`, `e2e`), a standalone Cargo
  crate in `apps/api`, and a root `Makefile` as the single command surface.
- **Rationale**: this meets the constitution's separate build boundaries with zero extra tools.
  `make` is already present on macOS and Linux.
- **Alternatives**:
  - Turborepo or Nx: rejected, unnecessary dependencies for two apps.
  - `just`: rejected, an extra install.
  - A Cargo workspace: rejected, YAGNI with one crate.

## R2. Node package manager

- **Decision**: pnpm, pinned through the `packageManager` field and Corepack. Install with
  `--frozen-lockfile` in CI and Docker.
- **Rationale**: strict dependency resolution, fast and workspace-native.
- **Alternatives**: npm workspaces (weaker isolation), Yarn Berry (more configuration).

## R3. OpenAPI generation

- **Decision**: `utoipa` derives plus `utoipa-axum::OpenApiRouter`, so routes and documentation
  are registered together. The `api openapi` subcommand prints the document without starting the
  server or connecting to the database. The output is written to
  `packages/api-client/openapi.json` and committed. The spec is not served at runtime, and there
  is no Swagger UI.
- **Single authority**: `packages/api-client/openapi.json` is the only authoritative contract.
  The design file `specs/001-platform-foundation/contracts/openapi.yaml` is plan-time input
  only. Once the generated file is committed, a task replaces it with a pointer README.
  Conformance is asserted by integration tests (AT-05), not by comparing two files.
- **Rationale**: registering routes and documentation in one place stops undocumented routes.
  Generating offline keeps CI cheap. A single committed artifact avoids duplicates.
- **Alternatives**:
  - Handwritten spec first: rejected by constitution Principle III.
  - `aide`: smaller ecosystem.
  - Serving a docs UI: adds a dependency and a security surface.

## R4. TypeScript client

- **Decision**: `openapi-typescript` generates `schema.d.ts` (types only), and `openapi-fetch`
  (about 6 kB, typed `fetch`) is the runtime. The thin `index.ts` wrapper adds only the base URL
  and Problem Details mapping.
- **Rationale**: the smallest typed-client option, with no generated runtime code to review. The
  wrapper is allowed under Principle III.
- **Alternatives**: orval and `@hey-api/openapi-ts` (heavier codegen and more dependencies),
  hand-written types (prohibited).
- **Drift check**: `make contract` regenerates both files, then `git diff --exit-code` runs
  over `packages/api-client`.

## R5. Database, migrations, offline compile

- **Decision**:
  - SQLx macros with committed `.sqlx/`. `SQLX_OFFLINE=true` in Docker and CI builds.
    `cargo sqlx prepare --check` runs in CI against a service container.
  - The pool is created lazily (`connect_lazy`), so the API starts while the database is down.
    It is bounded: `acquire_timeout` of 2 s, `max_connections` of 10, `idle_timeout` of 5 min.
    The pool replaces broken connections automatically on the next acquire, so recovery needs
    no restart.
  - Migrations are embedded (`sqlx::migrate!`) and run by a background startup task. SQLx's
    advisory lock makes concurrent runs safe. Each migration runs in a transaction, and
    `-- no-transaction` migrations are prohibited unless justified in a plan.
  - **Migration failure and recovery**:
    - *Transient* errors (connection refused, timeout): the state stays `pending`, and the task
      retries with exponential backoff from 1 s up to a 5 s cap. The cap keeps recovery within the 10 s readiness target (SC-005): at most a 5 s wait plus the 2 s acquire timeout.
    - *Permanent* errors (an SQL error in a migration, a checksum mismatch, or an applied
      version missing from the binary): the state becomes `failed`, which is terminal for the
      process. The error is logged once at `ERROR` with the version, and retries stop.
      Postgres rolls back the failed migration's transaction, so the schema is never
      half-applied.
    - *Recovery*: fix or add a corrective migration and redeploy. A restart re-runs the
      migrator. Readiness stays 503 and liveness 200 throughout, so the process stays up for
      diagnosis instead of restart-looping.
  - The migrations directory starts with no migrations. The migration mechanism is tested with a
    fixture migration set under `tests/`.
- **Rationale**: builds stay hermetic (Principle VIII), startup is resilient (spec edge cases),
  and no product tables are created (FR-020).
- **Alternatives**:
  - A separate migrate container or job: an extra moving part.
  - A no-op baseline migration: noise with no value.
- **Readiness logic**: ready only when `SELECT 1` succeeds within 1 s **and** the migrator
  state is `ok`. Otherwise it returns 503. Liveness never touches the database.
- **Health hygiene**: health bodies contain only the enum states and version from the data
  model. Error text, hostnames, connection strings and driver messages are never included; they
  go to logs only, with secrets redacted.
- **Compose health checks** use readiness (`api healthcheck --ready`), so `web` starts after
  migrations. Container restart policy does not depend on readiness.

## R6. Error format

- **Decision**: RFC 9457 Problem Details (`application/problem+json`), with the fields `type`,
  `title`, `status`, `detail`, plus the extensions `code` (stable, snake_case) and `request_id`.
  A single `ApiError` enum (`thiserror`) implements `IntoResponse`. Internal causes are logged
  and never returned. There is also a fallback handler for 404 and 405 responses.
- **Rationale**: an IETF standard, self-describing, and maps well to OpenAPI.
- **Alternatives**: a custom `{error:{...}}` envelope (non-standard).

## R7. Logging and request IDs

- **Decision**:
  - Request IDs use `tower-http` `SetRequestId` and `PropagateRequestId` on `x-request-id`. An
    incoming ID is accepted only if it is a valid UUID; otherwise a new UUIDv4 is generated.
  - `TraceLayer` writes one span per request with method, matched route, status and latency.
  - Log output follows `LOG_FORMAT`: `json` (production) or `pretty` (development). The level
    is set with `RUST_LOG`.
  - Bodies and headers are not logged.
- **Rationale**: correlation from browser to logs (SC-007). Validating the ID blocks log
  injection. Not logging bodies satisfies FR-016.
- **Alternatives**: OpenTelemetry export (premature, with no collector).

## R8. Configuration

- **Decision**:
  - A hand-written `Config::from_env()` uses `std::env`. It collects **all** missing or invalid
    variables and exits non-zero, naming them.
  - Secret fields use a `Secret<String>` newtype whose `Debug` and `Display` print `***`.
  - The variable list is in [data-model.md](data-model.md#environment-variables). `.env` is
    gitignored, and `make env` creates it from `.env.example` with a random local database
    password.
- **Rationale**: about 40 lines, no configuration dependency, and fails fast (FR-014).
- **Alternatives**: `config` or `figment` and `envy` (dependencies without a need).

## R9. Same-origin routing and security headers

- **Decision**:
  - Caddy routes `/api/*` to `api:8080` and everything else to `web:3000`.
  - The site address comes from `{$SITE_ADDRESS}`:
    - Development: `http://localhost:8080`.
    - Local production check: `localhost`, using Caddy's internal CA with automatic HTTP→HTTPS
      redirect.
    - Real production: the owner's domain (later).
  - Caddy sets HSTS (production only), `X-Content-Type-Options`, `Referrer-Policy`,
    `Permissions-Policy` and `frame-ancestors`, and removes `Server`. For `/api/*` it also sets
    `Content-Security-Policy: default-src 'none'`.
  - HTML pages get a **nonce-based CSP from Next.js middleware**, because Next injects inline
    scripts.
- **Rationale**: one origin removes CORS and cookie complexity later. Without nonces, the HTML
  CSP would need `'unsafe-inline'`.
- **Trade-off**: nonce CSP forces dynamic rendering. That is fine for this temporary page, and
  it is revisited with the public-site feature (hash-based CSP for static pages).

## R10. Container images

- **Decision**:
  - **api**: multi-stage build. Builder `rust:<pinned>-bookworm` with BuildKit cache mounts and
    `SQLX_OFFLINE=true`. Runtime `gcr.io/distroless/cc-debian12:nonroot`. The health check is
    the `api healthcheck` subcommand, since the image has no shell or curl.
  - **web**: multi-stage build on `node:24-<pinned>-slim`, with `output: 'standalone'` and the
    build context at the repo root filtered with `.dockerignore`. It runs as the non-root `node`
    user, and the health check is a `node -e` fetch.
  - Base images are pinned by tag in Dockerfiles. Digests are added by an update task.
- **Rationale**: small, non-root, shell-less API image, with no extra tools. Cache mounts help
  meet the CI time target.
- **Alternatives**: cargo-chef (extra tool), Alpine/musl (DNS and allocator pitfalls).

## R11. Frontend testing without extra runners

- **Decision**: unit tests use the built-in `node:test` with native TypeScript type stripping
  (Node 24). The first test covers the client wrapper's Problem Details mapping. Browser-level
  tests stay in Playwright.
- **Rationale**: no Vitest or Jest dependency. Playwright is already fixed by the constitution.
- **Revisit**: when component tests are needed (public-site feature).

## R12. Supply chain and secret hygiene

- **Decision**:
  - `cargo-deny` checks advisories, licenses and bans. The license allowlist applies to
    **dependencies only** (MIT, Apache-2.0, BSD-2/3-Clause, ISC, Unicode-3.0, Zlib). The
    project's own crate is `publish = false` with no license field, and is excluded via
    `[licenses.private] ignore = true`. `package.json` files are `"private": true`. Choosing the
    repository's own license is a separate, deferred decision.
  - `pnpm audit --audit-level=high` runs on dependencies.
  - `gitleaks` runs as a pinned container image over the full history on pull requests.
  - All GitHub Actions are pinned by commit SHA, and the workflow token is `contents: read`.
- **Rationale**: Principle IV gates at near-zero cost.

## R13. Path-aware CI with a stable required check

- **Decision**: a single `ci.yml`, triggered by `pull_request`, `push` to `main` and a weekly
  `schedule` (to catch new advisories).
  - A `changes` job (`dorny/paths-filter`, SHA-pinned) computes `api` and `web` flags.
    - `api`: `apps/api/**`.
    - `web`: `apps/web/**`, `packages/api-client/**`, `e2e/**`, `package.json`,
      `pnpm-lock.yaml`, `pnpm-workspace.yaml`, `.nvmrc`.
    - **Shared** (sets both flags): `.github/workflows/**`, `Makefile`, `infra/**`,
      `.env.example`, `.gitignore`, `.dockerignore`.
    - `push` to `main` and `schedule` force both flags on.
  - The jobs are `api`, `web`, `contract` (always), `audit`, `secrets` (always) and `stack`
    (always: build both images, `compose up`, Playwright smoke/headers/a11y).
  - A final `ci-ok` job (`if: always()`, `needs:` every job) is the **only** required status
    check. It succeeds only if:
    - `changes`, `contract`, `secrets`, `audit` and `stack` all have result `success`;
    - `api` and `web` each have result `success`, **or** `skipped` with their `changes` flag
      `false`.
    Any `failure`, `cancelled`, or unexpected `skipped` fails it.
  - **Branch protection** that requires `ci-ok` is **pending**. It is configured once a private
    GitHub remote exists, which needs owner authorization, and once the plan supports rulesets
    on private repos. Until then, the owner runs `make check` before every merge.
  - Caching uses `Swatinem/rust-cache` and the pnpm store cache.
- **Rationale**: workflow-level `paths:` filters leave required checks stuck as "pending" when
  skipped. The aggregator pattern avoids that. Contract and stack always run, as spec US3.2
  requires.
- **Alternatives**: separate workflows per app (required-check problems).

## R14. Performance measurement

- **Decision**: `oha` (an HTTP load generator) runs from a pinned container image against the
  production-like composed stack through Caddy. The environment and workload are in
  [quickstart.md](quickstart.md#performance-test-environment). It is not a CI gate, because
  shared runners are noisy. It runs manually with `make perf`, and the result is recorded in
  the pull request.
- **Rationale**: this meets Principle V's "documented workload" requirement without flaky CI.

## R15. Lifecycle: graceful shutdown and cancellation

- **Decision**:
  - SIGTERM and SIGINT trigger `axum::serve(...).with_graceful_shutdown(...)`, which stops
    accepting connections and drains in-flight requests.
  - A `tokio::sync::watch` shutdown signal is passed to the migrator task, which `select!`s on
    it and stops between retries.
  - After draining, the process awaits the task's `JoinHandle`, closes the pool
    (`pool.close().await`) and exits 0.
  - A hard deadline of 10 s applies, and Compose `stop_grace_period` is 15 s.
  - Next.js standalone handles SIGTERM natively.
- **Rationale**: clean deploys and no orphaned connections, with no extra crate (`tokio-util`'s
  `CancellationToken` is not needed for one task).

## R16. Trusted local HTTPS

- **Decision**:
  - The local production check uses Caddy's internal CA (`tls internal`) on
    `https://localhost:8443`. `make trust` copies the root certificate out of the Caddy data
    volume to `.local/caddy-root.crt` (gitignored) and installs it:
    - macOS: into the login keychain with `security add-trusted-cert`, after the owner
      confirms.
    - Linux/CI: into the NSS database with `certutil` for Chromium, and into
      `NODE_EXTRA_CA_CERTS` for Node.
  - Playwright never sets `ignoreHTTPSErrors`, and `curl` is never run with `-k`.
- **Rationale**: certificate checks stay on in every environment, without an extra tool.
- **Alternatives**: `mkcert` (extra tool), disabling verification (prohibited).
