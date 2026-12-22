# Implementation Plan: Authentication, Database Security & Owner Workspace

**Branch**: `feat/004-auth-workspace` | **Date**: 2026-12-22 | **Spec**: [spec.md](spec.md)

**Input**: The approved [spec.md](spec.md) and [design-proposal.md](design-proposal.md).

**Status**: Approved (owner, 2026-12-22) with refinements 1–7, which are folded into
[research.md](research.md) R1, R3, R6, R8, R10, R11, R15 and R17–R19.

## Summary

Feature 004 adds an `identity` module to the Rust API. It covers:

- one owner;
- Argon2id passwords;
- required TOTP, with the secret encrypted under a separately supplied key;
- hashed, single-use recovery codes;
- PostgreSQL-backed sessions with idle and absolute expiry and rotation;
- a synchronizer CSRF token plus an Origin check;
- PostgreSQL-backed rate limiting;
- append-only security events.

Migrations leave the API process. They run as a one-shot `api migrate` step with migrator
credentials. The API runs with runtime credentials that cannot change the schema or rewrite events.
A narrow retention role purges events after 180 days through a single definer function.

Next.js gains a separate `/workspace` route group. It renders each page only after Rust confirms the
session, and forwards forms through Server Actions, so they work without JavaScript. Choices are
justified in [research.md](research.md) (R1–R16) against OWASP ASVS 5.0 and NIST SP 800-63B
Revision 4 (AAL2).

## Technical Context

**Language/Version**: Rust (pinned in `apps/api/rust-toolchain.toml`, edition 2024); TypeScript 5.9
in strict mode on Node 24.

**Primary Dependencies**: Axum 0.8, SQLx 0.9 (offline), utoipa 6, Next.js 16.5 and React 19.3.
Ten crates are added, all listed and justified in R15. No npm packages are added.

**Storage**: PostgreSQL 18.7. It adds 7 tables, 3 group roles and 1 definer function. See
[data-model.md](data-model.md).

**Testing**:
- `cargo test`: unit tests, plus integration tests against a real PostgreSQL, including the
  privilege suite.
- Playwright: journeys and axe, in both languages and both palettes.
- Visual references.

**Target Platform**: Linux containers (Docker Compose) behind Caddy.

**Project Type**: Web application in a monorepo: `apps/api`, `apps/web` and
`packages/api-client`.

**Performance Goals**: Session-checked endpoints p95 < 200 ms. Endpoints that run Argon2 p95
< 800 ms. Workload as in R16.

**Constraints**:
- No new service or datastore.
- No custom cryptography.
- No secrets in arguments, logs, URLs or images.
- Works without JavaScript.
- WCAG 2.2 AA from 320 px.

**Scale/Scope**: 1 owner, at most 20 sessions, at most 50,000 events within retention, 7 workspace
pages.

## Constitution Check

*Pre-research: PASS. Post-design: PASS (re-checked after Phase 1).*

| Principle | Assessment |
|---|---|
| I. Simplicity | One module, no new services, rate limiting in PostgreSQL. Ten crates, each justified in R15 with the rejected alternative. No key-rotation machinery (YAGNI) |
| II. Separation | Every authentication and authorization decision is made in Rust. Next.js forwards and renders only. No database access from the web app |
| III. Contracts | New endpoints are generated into OpenAPI and the client is regenerated. SQLx macros run offline. Problem types are enumerated |
| IV. Security | Deny by default. `HttpOnly`, `Secure` and `SameSite=Strict` cookies. Idle and absolute expiry. Revocation, CSRF protection and rate limiting. Secrets come from the environment only. The secret scan and dependency audits are extended to the new crates |
| V. Performance and accessibility | p95 targets declared (R16). Keyset pagination. Public pages untouched. WCAG 2.2 AA on the workspace |
| VI. Testing | Unit, real-database integration, privilege and Playwright tests for every story (§ Security verification) |
| VII. Modules | `features/identity` owns its routes, queries, migrations and events. `health` stays untouched apart from the migration-status source |
| VIII. Reproducible | Migrations versioned. `make up` runs `migrate` and then `api`. `make db-roles` upgrades old volumes. All configuration comes from environment variables |
| IX. Commits | Spec, plan and tasks committed separately. Each contract change committed with its regenerated client |

No violations. Complexity Tracking is empty.

## Architecture

```text
Browser ──HTTPS──▶ Caddy ─┬─ /api/*  ──────────────▶ api (Rust)  ── runtime pool ──▶ PostgreSQL
                          └─ /*  ──▶ web (Next.js) ──internal──▶ api    ── retention pool (1 conn)
                                     │ Server Actions forward cookie, CSRF token, Origin, client address
one-shot:  migrate (api migrate, migrator credentials) ── must finish before api starts
operator:  docker compose run --rm api owner create | owner reset
```

**Backend layout** (`apps/api/src/features/identity/`):

| File | Contents |
|---|---|
| `routes.rs` | Handlers and utoipa paths |
| `extract.rs` | `Session<Level>` extractor, CSRF and Origin guard, client address |
| `password.rs` | Argon2id, policy, blocklist |
| `totp.rs` | `totp-rs` wrapper, AEAD encryption, replay guard |
| `recovery.rs` | Generating and redeeming recovery codes |
| `sessions.rs` | Creating, rotating, expiring and revoking sessions |
| `throttle.rs` | Rate limits and account slow-down |
| `events.rs` | Typed security events and their writer |
| `cli.rs` | `owner create` and `owner reset` |
| `jobs.rs` | Daily cleanup and retention |

**Migrations**: one shared SQLx migrator in `apps/api/migrations/` (R17). Each migration file is
named for its owning module: `<version>_identity_<description>.sql`. The identity module owns its
files by that name, and no other module edits them. One migrator keeps a single total order and a
single `_sqlx_migrations` history.

Constitution compatibility:
- VII ("each module owns its … migrations") is met by ownership through the file name.
- VIII ("schema changes go through versioned SQLx migrations") is met by the single migrator.
- III (offline SQLx, `prepare --check`) is unchanged.

No amendment is needed.

**Frontend layout** (`apps/web/src/`):

| Path | Contents |
|---|---|
| `app/workspace/` | `sign-in`, `enroll`, `(shell)/page.tsx` (Overview), `(shell)/settings/{account,sessions,security}` |
| `features/workspace/` | AuthLayout, WorkspaceShell (Sidebar, NavSheet, BottomBar), AccountMenu, HealthCard and SecurityPanel, Alert and StatusPill, fields (Text, Password, Otp), Enrollment and Stepper, ReauthPanel, InlineConfirm, DataRows and Pager, ZonedTime, locales (en, vi), Server Actions and route handlers, and the API forwarder |
| `features/workspace/workspace.css` | The DESIGN.md workspace layer (Modern SaaS Minimalism, W1–W8) on the shared tokens |

Design refinement (2026-12-23, W1–W8) changes presentation only: no API, schema, session, CSRF or
MFA change. New cookies are preferences, not credentials: `ws_sidebar` (`expanded`|`collapsed`) and
`ws_tz` (an IANA zone validated with `Intl.supportedValuesOf('timeZone')` on the server), both
`SameSite=Lax`, `Path=/workspace`, one year.

## Authentication lifecycle

1. **Provision**: on the server, `api owner create`, in one transaction. The owner starts with no
   TOTP.
2. **Sign-in, step 1**: `GET /auth/csrf`, then `POST /auth/sign-in`. The source block is checked
   before anything else, then the account wait. The password is verified with Argon2id, against a
   dummy hash for an unknown username.
   - A failure returns the generic 401, increments the counters and records an event.
   - With no verified TOTP, an enrollment session (10 minutes) starts and the owner goes to
     `/workspace/enroll`.
   - Otherwise a challenge starts: 5 minutes and 5 attempts.
3. **Sign-in, step 2**: `POST /auth/second-factor`.
   - A TOTP code goes through the replay-safe conditional update. Success starts a full session with
     a new token and consumes the challenge.
   - A recovery code is redeemed atomically. Success starts an enrollment session, revokes every
     other session and records an event.
4. **Enrollment**:
   1. `POST /auth/totp/enrollment` creates a pending secret, encrypted at rest.
   2. The page shows the QR code and setup key.
   3. `…/verify` verifies a code. In one transaction it promotes the secret to verified, issues 10
      recovery codes (replacing any older batch), applies FR-027 and rotates the session to full.
5. **In use**: on every request the session is looked up by its token hash, both expiry times are
   checked, `last_seen_at` is refreshed at most once a minute, and the CSRF token and Origin are
   checked on unsafe methods.
6. **Sensitive change**:
   1. `POST /auth/reauthenticate` checks the password and a code, then rotates the token and sets
      `reauthenticated_at`.
   2. Within 5 minutes the owner can change the password, replace the authenticator or regenerate
      recovery codes. The FR-027 effects run in the same transaction.
7. **End**: sign-out, revocation, idle expiry, absolute expiry or an operator reset. The daily job
   deletes dead rows after 24 hours and purges events older than 180 days through the retention role.

## Database privilege migration

| Step | Fresh volume | Existing 001–003A volume |
|---|---|---|
| Roles | The init script creates `app_migrator`, `app_runtime` and `app_retention`, plus three login users | `make db-roles` (extended, idempotent) creates any that are missing |
| Ownership | The migrator owns the database and the `public` schema from the start | One transaction moves the database, schema and every object in `public` (including `_sqlx_migrations`) from `platform_app` to the migrator, using per-object `ALTER … OWNER` |
| Privileges | Migrations grant explicitly to the group roles | The same, after `CREATE` is revoked from runtime and PUBLIC |
| Verification | The step fails if the runtime role owns anything or can `CREATE` | The same. The data and the migration history are unchanged (row counts and checksums compared) |
| Runtime | The API connects as runtime and no longer migrates | `make up` now runs the `migrate` service before `api` |

It drops nothing, truncates nothing and rewrites no rows. Running it again changes nothing.

**Migration lifecycle** (R17):
- `make up` stays the one command: `db` (healthy), then `migrate` (one-shot), then `api`, `web` and
  `caddy`.
- A failed migration stops `api` from starting.
- Readiness independently returns 503 unless the schema is *compatible*. The four states are
  applied, pending, failed and incompatible.
- CI runs `api migrate` before `cargo test` and `cargo sqlx prepare --check`.
- The 001 documentation and the AT-04, AT-20 and AT-22 tests are updated, with a dated amendment
  note.
- The constitution is unchanged.

**Audit immutability** (R10): events are append-only for the runtime role; the retention role
removes only events older than 180 days, through a fixed, hardened `SECURITY DEFINER` function. The
schema owner and the superuser keep full rights. That is stated, not hidden.

## Security verification plan

Each group's letter is used in `tasks.md`.

**A. Unit tests** (Rust):
- Password policy and blocklist; NFC normalization.
- Argon2 parameters and rehashing.
- TOTP window and step arithmetic.
- AEAD round trip, a tampered ciphertext, a wrong key id and a missing key.
- Recovery-code format and entropy.
- Rate-limit maths and IPv6 /64 reduction.
- Client-address resolution with trusted and untrusted proxies.
- Browser summary.
- Every event variant serialized and scanned for secrets.

**B. Integration tests** (real PostgreSQL, one per endpoint and rule):
- Each acceptance scenario US1–US8.
- The access matrix, which enumerates every route in the OpenAPI document at each level
  (none, challenge, enrollment, full, recent).
- CSRF: missing token, wrong token and foreign `Origin` on every unsafe route.
- Replay: the same step, an earlier step, and two concurrent submissions.
- Recovery codes: 100 concurrent redemption races (SC-004).
- Regeneration invalidates the old batch.
- The FR-027 table, one test per row.
- Expiry, using controlled time: idle, absolute, challenge and enrollment.
- Rate limits: source block, account wait and the 100-failure ceiling.
- Provisioning: a second run, two concurrent runs and a rollback partway through.
- Reset modes, including `--throttle`.
- Sessions: rotation keeps the original absolute expiry; a request racing a revocation cannot revive
  it; two concurrent rotations cannot both succeed.

**C. Request-boundary tests** (refinements 2 and 6):
- CSRF on the pre-sign-in, challenge, enrollment and full-session forms: missing token, wrong token,
  a token from another session, a foreign `Origin`, a missing `Origin`, and `Sec-Fetch-Site:
  cross-site`.
- A spoofed `X-Forwarded-For` sent directly to the API from an untrusted peer is ignored. One sent
  through Caddy is overwritten (e2e). Multiple values from a trusted peer are refused.
- Concurrency: 50 parallel sign-ins against one source and one account. At most the allowed number
  are evaluated.
- Resource exhaustion: a flood of sign-ins does not starve the pool. Health and session reads stay
  under target while the hash semaphore returns `503`. Oversized bodies and 10,000-character
  passwords are rejected without hashing. No connection is held during hashing (a pool-of-1 test).
- Cache headers on every `/auth`, `/owner` and `/workspace` response, including errors.

**D. Key handling** (R18): a missing key, malformed key, wrong key and unknown key id each fail
closed. A restore with the correct key works.

**E. Privilege suite** (fresh and upgraded databases), connected as each login user:
- Runtime: `CREATE/ALTER/DROP TABLE`, `CREATE ROLE`, `UPDATE`, `DELETE`, `TRUNCATE` or `TRIGGER`
  on `security_events`, and `ALTER … OWNER`, are all refused.
- Retention: everything except the purge function is refused, including any direct `SELECT`,
  `DELETE`, `UPDATE` or `TRUNCATE`. The purge deletes only rows older than 180 days. The function's
  `search_path`, owner and `EXECUTE` grants are asserted from the catalog.
- Migrator: migrations apply.
- Upgrade: a pre-004 volume fixture, built from `main`'s init script with canary rows, is upgraded,
  checked for intact data and run a second time to prove idempotence.

**F. Forwarding** (Next.js, refinement 6):
- `Set-Cookie` is relayed unchanged.
- A missing browser `Origin` is dropped, never filled in.
- Client `X-Forwarded-*` values are stripped.
- `no-store` fetches.
- Every Server Action's authorization still fails in Rust when the forwarder is bypassed or given
  forged input.

**G. Logs and artifacts**:
- The captured tracing output of the whole suite is scanned for known secret values.
- The release image is checked for `.env` files, fixtures, test keys and development credentials.
- The existing gitleaks secret scan covers new paths.

**H. Browser tests** (Playwright):
- Sign-in with TOTP, generated in the test from a seeded secret held only in the test environment.
- Enrollment, including the no-JavaScript path.
- Recovery-code sign-in, then re-enrollment.
- Revoking a session from a second browser context.
- Password change with reauthentication.
- Every Overview state:
  - **Healthy and degraded (database unavailable)**: stop the real containers.
  - **Unavailable, unknown, loading, and each degraded migration state** (pending, failed,
    incompatible): an isolated health-only proxy in `e2e/support/`. It forwards every request to the
    real API except `/health/*`, so authentication is never bypassed.
  - The proxy runs only under a test compose override in `e2e/`, and the release-artifact check
    proves it is in no image.
- axe on every page in EN and VI, Light and Dark, at 320, 768 and 1,280 px.
- Visual references.
- The back button after sign-out shows no workspace content.

**I. Manual and recorded** (acceptance.md):
- Keyboard and screen-reader pass.
- The security review required by FR-051: sessions, cookies, CSRF, rate limits, revocation, TOTP and
  recovery, audit logging, each checked against an ASVS checklist.
- The CI and branch-protection gates.

## Project Structure

### Documentation (this feature)

```text
specs/004-auth-workspace/
├── spec.md  design-proposal.md  plan.md  research.md  data-model.md  quickstart.md
├── contracts/  auth-api.md  cli.md
├── checklists/requirements.md
└── tasks.md            (next: /speckit-tasks)
```

### Source Code (repository root)

```text
apps/api/src/features/identity/     new module (see Architecture)
apps/api/src/core/db.rs             migrator removed from serve; readiness reads _sqlx_migrations
apps/api/src/main.rs                + migrate, owner create, owner reset
apps/api/migrations/                identity tables, grants, purge function
apps/api/tests/                     identity_*.rs, privileges.rs, upgrade.rs
apps/web/src/app/workspace/         pages
apps/web/src/features/workspace/    shell, components, locales, actions
apps/web/src/proxy.ts               workspace redirect, noindex, no-store
packages/api-client/                regenerated openapi.json and schema
infra/db/init/10-app-role.sh        three group roles and login users; upgrade path
infra/compose*.yaml, Makefile, .env.example   migrate service, new environment variables, db-roles, owner-create
e2e/                                workspace journeys, axe, visual references
```

**Structure Decision**: This keeps the existing monorepo layout. 004 adds one backend feature
module and one frontend feature module, as Constitution VII requires.

## Complexity Tracking

No constitution violations to justify.
