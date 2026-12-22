# Acceptance Evidence: 001 Platform Foundation

**Recorded**: 2026-12-18, at commit `30535c8` (code) on branch `001-platform-foundation`.
**Definitions**: [quickstart.md § Acceptance tests](quickstart.md). Every result below comes from a
command that was actually run. Remote-dependent tests are `PENDING: remote`: the workflow has
not run on GitHub, because pushing these commits was not authorized during implementation.
Branch protection is not configured.

## Host

| Item     | Value                                                                    |
| -------- | ------------------------------------------------------------------------ |
| Machine  | Intel Core i5-1038NG7 @ 2.00 GHz, 4 cores / 8 threads, macOS 13.7.5      |
| Docker   | Engine 24.0.6, Compose v2.23.0-desktop.1, VM limited to 6 CPUs, 3.83 GiB |
| Browser  | Installed Google Chrome via `PW_CHANNEL=chrome` (macOS 13 is unsupported by Playwright's bundled Chromium) |
| Toolchain | Rust 1.100.1, Node 24.24.0, pnpm 10.34.10, sqlx-cli 0.9.1, cargo-deny 0.22.3, oha 1.17.0 |

## Summary

| Status            | Count | Tests                                                     |
| ----------------- | ----- | --------------------------------------------------------- |
| PASS              | 19    | AT-01–05, AT-07, AT-10–17, AT-19–23                        |
| FAIL              | 0     |                                                           |
| PENDING: remote   | 5     | AT-06, AT-08, AT-09, AT-18, AT-24 (local parts pass; see below) |

## Results

| ID    | Result | Evidence |
| ----- | ------ | -------- |
| AT-01 | PASS | Fresh `git clone`, separate Compose project, `make env && make up`: exit 0 in **94 s** with all 4 services `healthy` (warm, under 2 min). Cold: `compose build --no-cache` took **461 s**, then `up --wait` took 12 s, for **473 s** in total (under 10 min). Base-image downloads were already cached, so they are not included. `.env` was created with mode `600`. |
| AT-02 | PASS | `make e2e` smoke: `/` shows `Ready` through Caddy. `GET /api/v1/health/ready` returned `{"status":"ready","checks":{"database":"ok","migrations":"ok"},"version":"30535c8"}` |
| AT-03 | PASS | `make e2e` degraded suite: readiness reported the outage **1016 ms** after `stop db`, liveness stayed 200, and the page showed the degraded state. It recovered **7 ms** after the database became healthy. API part: `health_ready.rs` |
| AT-04 | PASS | `migrations.rs::ok_set_applies_once_and_in_order`, `health_ready.rs::not_ready_while_migrations_pending_or_failed` |
| AT-05 | PASS | `openapi.rs` (4 tests): both paths, 200/503, the `Problem` schema with closed enums, `x-request-id`, server prefix `/api/v1` |
| AT-06 | PENDING: remote | Local equivalent passes: `make contract-check` passed when clean, failed after a field was edited without `make contract`, and passed again after the revert |
| AT-07 | PASS | `pnpm --filter web lint` (max-warnings 0). A probe that declared an API type alias in `apps/web` was rejected by `no-restricted-syntax`, and a deep schema import by `no-restricted-imports` |
| AT-08 | PENDING: remote | Local gates were each shown to fail on a seeded fault: contract drift (`contract-check`), and a planted `ghp_` token (gitleaks: `leaks found: 1`). The full seeded-fault matrix needs CI runs |
| AT-09 | PENDING: remote | Path filters in `ci.yml`. Gate logic for a skipped `api` with `api=false` is covered by `scripts/ci-gate.test.mjs` |
| AT-10 | PASS | The `--no-cache` image build ran with `SQLX_OFFLINE=true` and no database reachable from the builder: exit 0. Native `SQLX_OFFLINE` build with the database stopped also passed (Phase 3) |
| AT-11 | PASS | `make e2e-prod` 4/4 with TLS verified (`NODE_EXTRA_CA_CERTS`): `http://localhost:8080/` returns **308** to `https://localhost:8443/`. HSTS `max-age=31536000; includeSubDomains`, CSP (nonce on HTML, `default-src 'none'` on the API), nosniff, Referrer-Policy, Permissions-Policy and X-Frame-Options are all present; `Server` is absent. Production `/` returns **404**. `curl` without the CA fails (exit 60), so verification is really on |
| AT-12 | PASS | `docker run platform-api serve` printed `invalid configuration: missing required variables: APP_ENV, DATABASE_URL` and exited 2. With a URL containing a secret and an invalid `LOG_FORMAT`, the secret appeared in the output 0 times. `config.rs` unit tests |
| AT-13 | PASS | api: user `nonroot:nonroot`, 31.0 MB, 0 cargo/rustc layers in `docker history`. web: user `node`, `/app` is 37 MB, no `.env`, no pnpm, and none of typescript, eslint, tailwindcss, prettier, openapi-typescript or Playwright is present |
| AT-14 | PASS | `request_id.rs` (3 tests), `logging.rs` |
| AT-15 | PASS | `errors.rs` (404, 405), `core::error::tests::internal_error_hides_its_cause`, `openapi.rs::every_error_response_is_problem_json` |
| AT-16 | PASS | `logging.rs::log_line_has_request_id_but_no_body_or_credentials` |
| AT-17 | PASS | `make e2e` axe: 0 violations on `/` |
| AT-18 | PENDING: remote | Needs three warm-cache GitHub runs. Local proxy: `make check` on a clean clone took 173 s |
| AT-19 | PASS | `make perf` (below): every p95 is under 50 ms, with 0 errors and 0 non-2xx responses |
| AT-20 | PASS | `migrations.rs::broken_migration_fails_terminally_and_rolls_back` (`fixture_b` absent and only version 1 recorded). `core::db` tests: transient errors back off 1, 2, 4, then 5 s (capped) and recover; permanent errors are terminal; shutdown stops the retry loop |
| AT-21 | PASS | `health_ready.rs::assert_no_internals` on the readiness body when the database is unreachable (no `postgres://`, hostname or driver text) |
| AT-22 | PASS | `shutdown.rs`. Manual: `docker stop` (SIGTERM) on the production API exited **0** in **0.26 s**, logging `shutdown signal received; draining requests`, then `shutdown complete` |
| AT-23 | PASS | Re-verified after network segmentation (see § Production exposure). Resolved production config: only `caddy` has ports (`127.0.0.1:8080`, `127.0.0.1:8443`, each once). Runtime: from the host, 5432 and 3000 are closed; `db` is attached only to `platform_data`; from `web` and `caddy`, `db` does not resolve. `make compose-check` guards this in `make check` and CI |
| AT-24 | PENDING: remote | Local gate logic passes: `node --test scripts/ci-gate.test.mjs` 11/11 (success, expected skip, unexpected skip, failure, cancelled, failed `changes`, missing job, empty `needs`). `actionlint` 1.7.12 is clean |

## Production exposure (re-verified 2026-12-19)

The Compose files don't use `!override`, which Compose 2.23 doesn't support. Production only adds
the HTTPS mapping; HTTP comes from the base file. Both bind `${CADDY_PUBLISH_HOST:-127.0.0.1}`.

- `docker compose ... -f infra/compose.prod.yaml config --format json` resolves to: `caddy`
  ports `[127.0.0.1:8080->8080, 127.0.0.1:8443->8443]`; `api`, `web` and `db` have no ports.
- Networks: `db` is on `data`; `api` is on `data` and `edge`; `web` and `caddy` are on `edge`.
- Probes from inside the running production containers: `web -> db:5432` gives ENOTFOUND,
  `caddy -> db:5432` gives bad address, and `web -> api:8080`, `caddy -> api:8080` and
  `caddy -> web:3000` are reachable (intended).
- Regression check: `scripts/compose-exposure.mjs` with 8 `node:test` cases. `make compose-check`
  checks the resolved dev, deps and production configs; it runs in `make check` and in the CI
  `stack` job. A probe override that published `api` on `0.0.0.0:8081` and attached `db` to
  `edge` made it fail with 3 findings (exit 1).
- After the change: `make e2e-prod` 4/4, `make e2e` 3/3 (outage seen at 52 ms, recovery 10 ms
  after the database was healthy), and `make check` exit 0 (28 Rust tests, 19 script tests,
  cargo-deny, pnpm audit and gitleaks all clean).

## Performance (AT-19)

`make prod-up && make trust && make perf`: production images behind Caddy over HTTPS, IPv4, TLS
verified with the exported CA. Each run is a 10 s warm-up, then 2 000 requests.

| Endpoint                | Concurrency | p50     | p95     | p99      | Requests/s | Errors |
| ----------------------- | ----------- | ------- | ------- | -------- | ---------- | ------ |
| `/api/v1/health/live`   | 1           | 2.92 ms | 4.03 ms | 4.74 ms  | 340        | 0      |
| `/api/v1/health/live`   | 10          | 3.71 ms | 7.02 ms | 10.56 ms | 2 371      | 0      |
| `/api/v1/health/ready`  | 1           | 2.92 ms | 4.39 ms | 5.51 ms  | 320        | 0      |
| `/api/v1/health/ready`  | 10          | 5.12 ms | 8.64 ms | 13.65 ms | 1 741      | 0      |

Budget: p95 under 50 ms. An earlier run on the same host, measured while other containers were
active, had a worst p95 of 14.59 ms.

## Manual accessibility checks (Principle V)

| Check | Result |
| ----- | ------ |
| Keyboard focus order and visibility | N/A: the status page has no focusable elements. Tab never leaves `body` (scripted with Playwright and Chrome) |
| Reflow at 320 px | PASS: `scrollWidth` 320 equals `clientWidth` 320, with no horizontal scrolling |
| Screen-reader reading (VoiceOver) | **PENDING: owner**. This needs a person. The accessibility tree reads: `main` → heading "Platform status" (h1) → description → term/definition pairs (API readiness: Ready, Database: ok, Migrations: ok, Version) |

## Quality gates (`make check`)

Run on a clean clone at `30535c8`, with exit 0 in 173 s and `git status` clean afterwards:

- Prettier clean; `cargo fmt --check` clean; clippy with `-D warnings` clean.
- 28 Rust tests passed, 0 failed. `cargo sqlx prepare --check` OK.
- web lint (max-warnings 0) and typecheck OK; api-client 4/4 tests pass; `contract-check` OK.
- `cargo deny check`: advisories, bans, licenses and sources all OK. `pnpm audit --audit-level=high`: no known vulnerabilities.
- gitleaks v8.30.1 over the full history: no leaks.
- `actionlint` 1.7.12 (with shellcheck) clean; ci-gate 11/11.

## Deviations from the plan (recorded)

- **Migration retry cap 5 s, not 30 s** (research R5, data-model). This keeps recovery inside the
  10 s readiness target.
- **`make trust` exports the CA only.** The owner did not approve installing a local CA into the
  host trust store, so checks pass the CA explicitly (`curl --cacert`, `NODE_EXTRA_CA_CERTS`,
  `oha --cacert`). TLS verification is never disabled.
- **The status page returns 404 in production** (`notFound()` when `APP_ENV=production`). This is
  access control, not just `noindex`.
- **SC-006** is asserted with deterministic header checks in `e2e/tests/headers.spec.ts`, not an
  external scanner grade.
- **Port conflicts**: `make up` and `make prod-up` name the process holding a port and the
  variable to override. Caddy binds `127.0.0.1` by default (`CADDY_PUBLISH_HOST`).
- **Next.js 16** renames `middleware.ts` to `proxy.ts` (T037).
- **No Vercel skills were available.** Frontend work followed Next.js's bundled documentation.

## Later change (2026-12-21, Feature 003)

The foundation status page moved from `/` to `/status` (Feature 003 R11, commit `0452e34`). `/`
now redirects with a 307 to the public site in `/en` or `/vi`, sent with
`Cache-Control: private, no-store` and `Vary: Cookie`. The status page still returns 404 in
production. The foundation suites (smoke, a11y, degraded, headers) now target `/status` and
pass in development and in local production. The acceptance results above refer to the page by
its earlier path.
