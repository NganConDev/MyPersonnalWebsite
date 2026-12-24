# Quickstart & Validation: Platform Foundation

This is the run guide and acceptance test catalogue. Contracts and schemas are not repeated here:
see [contracts/openapi.yaml](contracts/openapi.yaml) and [data-model.md](data-model.md).

## Prerequisites

- Docker with Compose v2, Git and `make`.
- Native inner loop only: `rustup`, which reads `apps/api/rust-toolchain.toml`, and Node 24 with
  Corepack, which reads `.nvmrc` and `packageManager`.

## Commands (root `Makefile`, FR-004)

| Command | Purpose |
|---|---|
| `make env` | Create `.env` from `.env.example` with a random database password (does not overwrite) |
| `make up` / `make down` | Build and start, or stop, the full stack (db, api, web, caddy) at http://localhost:8080 |
| `make up-deps` | Start only db and caddy, for the native inner loop |
| `make dev-api` / `make dev-web` | Run the API or web natively against `up-deps` |
| `make test` | Backend unit and integration tests (needs `up-deps`) plus frontend unit tests |
| `make contract` | Regenerate `openapi.json` and `schema.d.ts` |
| `make sqlx-prepare` | Refresh `.sqlx/` offline metadata |
| `make e2e` / `make e2e-prod` | Playwright tests against `make up` / `make prod-up`. On macOS 13, set `PW_CHANNEL=chrome` (bundled Chromium is unsupported there) |
| `make prod-up` | Production-mode stack on https://localhost:8443 (HTTP 8080 redirects to it) |
| `make trust` | Export Caddy's local root CA to `.local/caddy-root.crt` for `curl --cacert` and `NODE_EXTRA_CA_CERTS` (R16). The host trust store is not modified |
| `make perf` | Performance run (see below) |
| `make check` | Every CI gate locally |

## Acceptance tests

Each test must pass with recorded command output (Principle VI). The levels are: U = Rust unit,
I = Rust integration against real Postgres, E = Playwright against the composed stack,
C = CI job, M = manual script.

| ID | Covers | Level | Pass condition |
|---|---|---|---|
| AT-01 | US1.1, SC-001 | M | Fresh clone → `make env && make up` → all 4 services `healthy`. Measured: under 10 min cold, under 2 min warm |
| AT-02 | US1.2 | E | `/status` (formerly `/`) shows readiness `ready`, fetched server-side through the generated client |
| AT-03 | US1.3, SC-005 | E+M | `docker compose stop db`: `/health/ready` returns 503 `not_ready` within 10 s, `/health/live` still returns 200, and the page shows a degraded state. After `start db`, it returns 200 within 10 s without restarting the API |
| AT-04 | US1.4, FR-006 | I | The fixture migration set applies once and in order, as `app_migrator`. Readiness shows `pending` until `api migrate` has run (amended by 004 R17) |
| AT-05 | US2.1 | I | The generated document has both paths, the 200/503 readiness responses, the `Problem` schema and the `x-request-id` header |
| AT-06 | US2.2, SC-002 | C | A field changed without `make contract` fails the `contract` job |
| AT-07 | US2.3 | C | ESLint `no-restricted-syntax` rule: no API types declared outside `packages/api-client` |
| AT-08 | US3.1, SC-002 | C | Seeded faults each fail their own gate: lint, failing test, stale `.sqlx`, stale contract, fake secret, vulnerable dependency |
| AT-09 | US3.2 | C | A web-only pull request skips the api job, while `contract`, `secrets`, `stack` and `ci-ok` run |
| AT-10 | US3.3 | C | The API Docker build succeeds with no database reachable (`SQLX_OFFLINE=true`) |
| AT-11 | US4.1, SC-006 | E | Production mode, with verification on: `http://localhost:8080` returns a 308 to `https://localhost:8443`. HSTS, CSP, `X-Content-Type-Options`, `Referrer-Policy`, `Permissions-Policy` and `frame-ancestors` are present, and `Server` is absent |
| AT-12 | US4.2, FR-014 | I | Missing `DATABASE_URL` exits non-zero naming the variable. Output never contains a secret value |
| AT-13 | US4.3 | M | `docker image inspect` and `docker history`: non-root user, no toolchain or development dependencies, no `.env` |
| AT-14 | US5.1, SC-007 | I | A response's `x-request-id` equals the ID in its log line. An invalid incoming ID is replaced |
| AT-15 | US5.2–3 | I | A forced internal error and an unknown route return `application/problem+json` with `code` and `request_id`, and no cause in the body |
| AT-16 | FR-016 | I | A log capture of a request with a body and an `Authorization` header contains neither |
| AT-17 | Principle V | E | axe finds no violations on `/status` (formerly `/`) |
| AT-18 | SC-003 | C | `ci.yml` total wall time under 15 min on a warm cache (median of 3 runs) |
| AT-19 | SC-004 | M | `make perf` p95 under 50 ms (see below) |
| AT-20 | R5 | I | A broken fixture migration makes `api migrate` exit non-zero with no retries and the failed migration rolled back; the API is not started. Readiness reports `failed` for a recorded failure and `incompatible` for a checksum mismatch or a newer database, with liveness 200. An unreachable database makes `migrate` retry until its deadline (amended by 004 R17) |
| AT-21 | R5, FR-005 | I | Readiness and problem bodies contain no `postgres://`, hostname or driver error text (asserted by pattern) |
| AT-22 | R15 | I+M | SIGTERM during an in-flight request: the request completes, the pool closes, and the process exits 0 in under 10 s (no migrator task since 004 R17) |
| AT-23 | Principle IV | M | `make prod-up`, then `docker compose ps`: only caddy publishes ports. `nc localhost 5432` and `nc localhost 8080`-to-api fail from the host |
| AT-24 | R13 | C | `ci-ok` fails when a mandatory job fails, is cancelled or is skipped unexpectedly, as shown by a seeded workflow run |

## Performance test environment

- **Stack**: `make prod-up` (release builds, JSON logs at `info`), with requests to
  `https://localhost:8443` through Caddy and the CA trusted via `make trust`.
- **Host**: the owner's development machine. Record the CPU model, cores, RAM, OS and Docker
  resource limits with each result. Nothing else heavy may be running.
- **Tool**: `oha` 1.17.0 (`cargo install oha --locked`), IPv4, verifying TLS with the exported CA. `make perf` fails on any error, any non-2xx response, or p95 ≥ 50 ms.
- **Workload**:
  - Warm-up of 10 s, results discarded.
  - Then, for each of `/api/v1/health/live` and `/api/v1/health/ready`, 2,000 requests at
    concurrency 1, followed by 2,000 at concurrency 10.
- **Pass**: p95 under 50 ms and 0 non-2xx responses for every run (SC-004).
- **Evidence**: the raw `oha` JSON summary plus the host description, attached to the pull
  request.
- **Exclusions**: none in this feature. Later features document their own workloads, as
  Principle V requires.

## Manual accessibility checks (Principle V)

On `/status` (formerly `/`), check keyboard focus order and visibility, the screen-reader reading of the status
(VoiceOver), and reflow at 320 px. Record the results in the pull request.
