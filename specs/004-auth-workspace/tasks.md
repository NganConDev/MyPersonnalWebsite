---
description: "Tasks for Feature 004: authentication, database security and the owner workspace"
---

# Tasks: Authentication, Database Security & Owner Workspace

**Input**: The documents in `specs/004-auth-workspace/`: [spec](spec.md), [plan](plan.md),
[research](research.md) (R1–R19), [data model](data-model.md), [API contract](contracts/auth-api.md),
[CLI contract](contracts/cli.md), [quickstart](quickstart.md), [design proposal](design-proposal.md).

**Tests**: Required (Constitution VI, FR-050). Work test-first: each **Test** task is written and
seen failing before its **Impl** task. Negative tests are marked **(neg)**. Plan § Security
verification groups A–I are cited as `[V:A]` and so on.

**Field citations** take the form `DM owner.username`, meaning data-model.md `owner.username`. The
implementing task cites every field it creates or enforces.

**Migrations**: every file goes in `apps/api/migrations/` and is named
`<version>_identity_<description>.sql` (plan § Migrations). After each migration, regenerate
`.sqlx/` and keep T015–T017 passing.

**Format**: `- [ ] T### [P?] [US#?] Description with path`.

---

## Phase 1: Setup

- [X] T001 Add the ten R15 crates to `apps/api/Cargo.toml` with minimal features: `argon2`,
  `totp-rs`, `chacha20poly1305`, `sha2`, `subtle`, `rand`, `qrcode` (no default features),
  `rpassword`, `unicode-normalization`, and the sqlx `time` feature. Pin them in `Cargo.lock`, and
  run `cargo deny check` (`apps/api/deny.toml`) and `cargo audit` until both pass.
- [X] T002 [P] Add the new variable names to `.env.example` (data-model.md § Environment
  variables). Make `make env` in `Makefile` generate their secret values, including 32 random bytes
  for `TOTP_ENCRYPTION_KEY`.
- [X] T003 [P] Create the module skeleton `apps/api/src/features/identity/mod.rs`, registered in
  `apps/api/src/features/mod.rs`, with the submodules from plan § Architecture.
- [X] T004 [P] Create `apps/web/src/features/workspace/` (with `locales/en.ts` and `locales/vi.ts`)
  and the route group `apps/web/src/app/workspace/`.
- [X] T005 [P] Add the design-proposal §6 icons to
  `apps/web/src/features/design-system/icons/inventory.ts`, then run `pnpm --filter web icons`.
  `icons:check` must pass.

---

## Phase 2: Foundational (blocks every story)

### 2a. Configuration, failing closed in every environment (FR-014, R18)

- [X] T006 Test (neg) `[V:D]`: in `apps/api/src/config.rs`, startup is refused in **every**
  environment when `TOTP_ENCRYPTION_KEY` is missing, is not base64 or is not 32 bytes, or when
  `TOTP_KEY_ID` is empty. In production it is also refused when `SITE_ORIGIN` or
  `TRUSTED_PROXY_CIDRS` is empty. Errors never print the key.
- [X] T007 Impl: the new `Config` fields in `apps/api/src/config.rs`, with the key held in `Secret`.

### 2b. Migration lifecycle (R17)

- [X] T008 Test (neg) `[V:B]`: in `apps/api/tests/migrations.rs`, `api migrate` applies migrations
  once and in order, and exits 6 with "run make db-roles" on an un-upgraded volume (contracts/cli.md).
- [X] T009 Test (neg) `[V:B]`: in `apps/api/tests/health_ready.rs`, readiness returns 200 only for a
  compatible schema. It returns 503 with `migrations: pending`, `failed` (a row with
  `success = false`) or `incompatible` (a changed checksum, or an unknown newer version). Liveness
  stays 200 in every case.
- [X] T010 Impl: the `migrate` subcommand in `apps/api/src/main.rs`. Remove the in-process migrator
  from `serve` (`apps/api/src/core/db.rs`, `apps/api/src/lib.rs`). Readiness compares
  `_sqlx_migrations` with the embedded set and maps the result to the four states. Add
  `incompatible` to the readiness enum in `apps/api/src/features/health/`.
- [X] T011 Update `apps/api/tests/shutdown.rs` (no migrator task, AT-22). Move the retry-policy unit
  tests to `migrate`'s connection retry in `apps/api/src/core/db.rs`.
- [X] T012 Add the one-shot `migrate` service to `infra/compose.yaml`, with `api` depending on it
  through `service_completed_successfully`. `make up` stays the single command. Make `make dev-api`
  run `api migrate` first, in `Makefile`.
- [X] T013 In the api job of `.github/workflows/ci.yml`: run the role-init script, then
  `api migrate`, then `cargo test`, then `cargo sqlx prepare --check -- --all-targets`.
- [X] T014 Regenerate `packages/api-client/openapi.json` and `src/schema.d.ts` (`make contract`) for
  the readiness enum. Commit them with T010.

### 2c. Database roles and the foundational schema (US8 foundation, R10)

These tasks create the `sessions` and `security_events` tables before any SQLx query uses them
(I1).

- [X] T015 Test (neg) `[V:E]`: a catalog-driven privilege suite in `apps/api/tests/privileges.rs`
  that iterates over **every** table and function in `public`, so later tables are covered
  automatically. Connected as each login user:
  - **Runtime**: `CREATE`, `ALTER` and `DROP`, `CREATE ROLE`, `CREATE` in `public`,
    `ALTER … OWNER` and `TRUNCATE` on any table are refused; `UPDATE`, `DELETE` and `TRIGGER` on
    `security_events` are refused; the grants match data-model.md § Role privileges exactly.
  - **Retention**: every table privilege is refused, and the only executable function is the purge,
    which deletes only rows older than 180 days and returns the count.
  - **Migrator**: migrations apply.
- [X] T016 Test (neg) `[V:E]`: catalog assertions in `apps/api/tests/privileges.rs`:
  - the purge function is `SECURITY DEFINER`, with
    `proconfig = {search_path=pg_catalog, pg_temp}`, owner `app_migrator`, no `EXECUTE` for PUBLIC,
    and `EXECUTE` only for `app_retention`;
  - no login user owns an object;
  - no role has SUPERUSER, CREATEROLE, CREATEDB, REPLICATION or BYPASSRLS.
- [X] T017 Test `[V:E]`: in `apps/api/tests/upgrade.rs`, build a pre-004 volume from `main`'s
  `infra/db/init/10-app-role.sh`, with canary rows and an existing `_sqlx_migrations`. Run the
  upgrade twice and assert that row counts, checksums and history are unchanged, that the second
  run changes nothing, and that T015 and T016 pass against the result (SC-006).
- [X] T018 Impl: extend `infra/db/init/10-app-role.sh`:
  - create the group roles and login users, with membership;
  - transfer ownership with per-object `ALTER … OWNER`;
  - `REVOKE CREATE`;
  - finish with a verification query that fails the step.

  It stays idempotent and serves both init and `make db-roles`.
- [X] T019 Impl: migration `apps/api/migrations/<v>_identity_sessions_events.sql`:
  - **`sessions`**, with DM `sessions.id`, `sessions.token_hash`, `sessions.csrf_hash`,
    `sessions.level`, `sessions.created_at`, `sessions.last_seen_at`, `sessions.idle_expires_at`,
    `sessions.absolute_expires_at`, `sessions.reauthenticated_at`, `sessions.rotated_from`,
    `sessions.browser`, `sessions.source`, `sessions.revoked_at` and `sessions.revoked_reason`.
  - **`security_events`**, with DM `security_events.id`, `security_events.occurred_at`,
    `security_events.event_type`, `security_events.outcome`, `security_events.session_id`,
    `security_events.source`, `security_events.browser` and `security_events.details`, and the
    index on `(occurred_at DESC, id DESC)`.
  - The runtime grants, the explicit `REVOKE UPDATE, DELETE, TRUNCATE, REFERENCES, TRIGGER` on
    events, and the hardened `purge_expired_security_events()` (R10).

  `sessions` has no owner foreign key yet; T047 adds it.
- [X] T020 Wire the credentials in `infra/compose.yaml`, `infra/compose.prod.yaml` and the CI
  service: the migrator URL for `migrate`, the runtime URL for `api`, and `RETENTION_DATABASE_URL`
  for the retention pool.
- [X] T021 Record the Feature 001 amendments:
  - a dated note in `specs/001-platform-foundation/spec.md` (US1.4);
  - AT-04, AT-20 and AT-22 in `specs/001-platform-foundation/quickstart.md`;
  - `make up`, `make db-roles` and the old-volume steps in `README.md`.

### 2d. Shared security primitives (after 2c)

- [X] T022 [P] Test (neg) `[V:A]`: tokens in `apps/api/src/features/identity/sessions.rs` are 32
  bytes from the OS random source; only the SHA-256 hash is stored (DM `sessions.token_hash`,
  `sessions.csrf_hash`); comparison is constant-time.
- [X] T023 [P] Test (neg) `[V:A,C]`: client address in `apps/api/src/features/identity/extract.rs`:
  - one `X-Forwarded-For` from a trusted peer is used;
  - from an untrusted peer the header is ignored;
  - several or malformed values from a trusted peer are refused;
  - IPv6 is reduced to its /64.
- [X] T024 [P] Test (neg) `[V:C]`: the CSRF and Origin guard in
  `apps/api/src/features/identity/extract.rs` refuses each of these:
  - a missing or wrong token;
  - another session's token;
  - a missing or foreign `Origin`;
  - `Sec-Fetch-Site` other than `same-origin`.

  It returns `403 #csrf` and a `csrf_rejected` event.
- [X] T025 [P] Test `[V:A]`: in `apps/api/src/features/identity/events.rs`, every event variant
  serializes without a secret, and the scanner finds none of the known secret values.
- [X] T026 Impl: the token helpers, client-address resolver, CSRF and Origin guard, and the
  `Session<Level>` extractor (`challenge`, `enrollment`, `full`, `recent`) in
  `apps/api/src/features/identity/{sessions.rs,extract.rs}`.
  - Hash into DM `sessions.token_hash` and `sessions.csrf_hash`, and read DM `sessions.level`.
  - Validate and touch the session in one conditional update (R3) over DM `sessions.revoked_at`,
    `sessions.idle_expires_at`, `sessions.absolute_expires_at` and `sessions.last_seen_at`.
  - Store DM `sessions.source` as the resolved address, and DM `sessions.browser` as the summary
    (R13), truncated to the data-model limit.
- [X] T027 Impl: the typed event writer in `apps/api/src/features/identity/events.rs`, using DM
  `security_events.event_type`, `security_events.outcome` and `security_events.details` (typed, no
  secret fields), and DM `security_events.session_id`, `security_events.source` and
  `security_events.browser`.
- [X] T028 Test (neg) `[V:G]`: in `apps/api/tests/logging.rs`, the tracing output of every flow
  holds no `Cookie`, `Set-Cookie`, `X-CSRF-Token`, password, code, setup key or recovery code. It
  is extended by each story as flows land.
- [X] T029 In `infra/caddy/common.caddy`, set `header_up X-Forwarded-For {remote_host}` on both
  proxies, with no `trusted_proxies`. Keep the `api` and `web` ports unpublished in
  `infra/compose.prod.yaml`.
  - Verified at runtime 2026-12-22: a sign-in through Caddy with `X-Forwarded-For: 6.6.6.6`
    recorded the peer Caddy saw (`172.31.241.1`), never the client value. A stack whose edge
    network predates the pinned `EDGE_SUBNET` records Caddy's own address (fails closed) until
    its networks are recreated (`.env.example` note).
- [X] T030 [P] Test (neg) `[V:F]`: in `apps/web/src/features/workspace/forward.test.ts`, the
  forwarder relays `Set-Cookie` byte for byte, drops a missing `Origin` (never fills one in), strips
  client `X-Forwarded-*`, uses `cache: 'no-store'`, and never reads cookie values.
- [X] T031 Impl: `apps/web/src/features/workspace/forward.ts`, server-only, on
  `@platform/api-client`.
- [X] T032 [P] Test (neg) `[V:C]`: in `e2e/tests/workspace-headers.spec.ts`, every `/workspace/*`
  response has `Cache-Control: private, no-store`, `Vary: Cookie` and
  `X-Robots-Tag: noindex, nofollow`, and `sitemap.xml` lists no `/workspace` URL.
- [X] T033 Impl: the headers and the missing-cookie redirect in `apps/web/src/proxy.ts`. Set
  `dynamic = 'force-dynamic'` and `revalidate = 0` in `apps/web/src/app/workspace/layout.tsx`.

**Checkpoint**: the roles, the foundational tables and the primitives exist, and T015–T017 pass.

---

## Phase 3: US8 — Database credentials are separated (P1), completed

**Independent test**: T015–T017 pass on fresh and upgraded databases, and the retention job works
with its own pool.

- [X] T034 [US8] Test (neg) `[V:E]`: in `apps/api/tests/identity_jobs.rs`:
  - the daily job deletes only sessions dead for more than 24 hours, so removal takes at most 48
    hours (FR-011). Challenge and throttle rows join when T047 creates their tables, and T047
    extends this test;
  - the purge runs only through the retention pool and records `retention_purge` with the count;
  - a purge failure does not affect readiness;
  - the advisory lock blocks a second concurrent run.
- [X] T035 [US8] Impl: `apps/api/src/features/identity/jobs.rs`, with a retention pool of 1
  connection and `min_connections = 0`, started from `serve`. Tables added later (T047, T082) join
  its cleanup in their own tasks.

---

## Phase 4: US1 — Owner signs in and out (P1) 🎯 MVP, with US2

> **Implementation note (2026-12-22)**: the MVP needs two pieces scheduled in US6. Enrollment
> verify issues recovery codes, so the `recovery_codes` table (T077) and code generation and
> hashing (from T078) land with T057. Local testing needs provisioning, so `owner create` (from
> T079, with its T076 cases) lands before the MVP checkpoint. `owner reset` and the recovery
> sign-in path stay in US6.
> Done 2026-12-22: `api owner create`, `make owner-create` and the T076 create cases
> (`apps/api/tests/cli_owner.rs`); the `recovery_codes` migration landed with T047.

**Independent test**: sign in with password and code, reach the Overview, sign out, and find the
old cookie refused.

Tests first:

- [X] T036 [P] [US1] Test (neg) `[V:A]`: in `apps/api/src/features/identity/password.rs`:
  - 11 characters is refused, 12 and 128 accepted, and 129 refused without hashing;
  - common passwords are refused case-insensitively;
  - input is NFC-normalized;
  - Argon2id runs with m = 19 MiB, t = 2, p = 1, and a hash is upgraded when the parameters change.
- [X] T037 [P] [US1] Test (neg) `[V:A]`: in `apps/api/src/features/identity/totp.rs`:
  - steps −1, 0 and +1 are accepted and ±2 refused;
  - the AEAD round-trips;
  - a tampered ciphertext, wrong key, unknown key id or wrong owner in the associated data each
    fail closed.
- [X] T038 [P] [US1] Test (neg) `[V:A]`: in `apps/api/src/features/identity/throttle.rs`, the gap
  sequence, the 60-second cap, the 100-failure ceiling within 24 hours, and the source window.
- [X] T039 [US1] Test (neg) `[V:B]`: in `apps/api/tests/identity_signin.rs`:
  - an unknown user, wrong password, wrong code, reused code, earlier step or expired challenge each
    return an identical 401 body;
  - a correct password plus code gives a full session with a new token, and the challenge is
    consumed;
  - a 6th attempt is refused;
  - a challenge cookie grants nothing else (FR-003).
- [X] T040 [US1] Test `[V:B]` (FR-004 evidence, not proof): in
  `apps/api/tests/identity_timing.rs`, in a controlled test environment, run 50 comparable attempts
  for each failure kind (unknown user, wrong password). Assert that the medians are within 20% of
  each other, that every path runs exactly one Argon2 verification (by instrumented count), and
  that the bodies are byte-identical. A failure is a regression signal.
- [X] T041 [US1] Test (neg) `[V:B]`: replay in `apps/api/tests/identity_signin.rs`. Two concurrent
  submissions of one code give at most one success, and an earlier step is refused (DM
  `owner_totp.last_used_step`).
- [X] T042 [US1] Test (neg) `[V:B]`: in `apps/api/tests/identity_sessions.rs`:
  - idle and absolute expiry, using controlled time, take effect immediately;
  - sign-out ends the session server-side, and the old cookie gets 401;
  - a pre-sign-in identifier is refused;
  - rotation keeps DM `sessions.absolute_expires_at`;
  - a request racing a revocation cannot revive it;
  - two concurrent rotations cannot both succeed (SC-003).
- [X] T043 [US1] Test (neg) `[V:C]`: in `apps/api/tests/identity_throttle.rs`:
  - with 50 parallel sign-ins from one source, at most 10 are evaluated;
  - the 11th gets 429 with `Retry-After`, its credentials are not checked, and one event is
    recorded;
  - the account gap is reserved atomically;
  - the ceiling triggers and is recorded;
  - another source is still evaluated, and a delay is still possible, as documented (SC-007).
- [X] T044 [US1] Test (neg) `[V:C]`: resource exhaustion in `apps/api/tests/identity_throttle.rs`:
  - with a pool of 1, hashing never holds the connection, and `GET /health/ready` still succeeds;
  - a saturated semaphore returns 503 with `Retry-After` and `hash_capacity_exceeded`;
  - a 5 KiB body returns 413;
  - a 10,000-character password is refused without hashing;
  - nothing sleeps.
- [X] T045 [US1] Test (neg) `[V:C]`: in `apps/api/tests/identity_csrf.rs`, the pre-sign-in
  double-submit token and the challenge token are enforced on `POST /auth/sign-in` and
  `POST /auth/second-factor`, with every case in T024. In `apps/api/tests/identity_headers.rs`,
  every `/auth/*` and `/owner/*` response, including 4xx and 5xx, has `Cache-Control: no-store` and
  `Pragma: no-cache`.
- [X] T046 [P] [US1] Test (neg) `[V:F,H]`: in `e2e/tests/workspace-signin.spec.ts`:
  - only same-origin `/workspace` return paths are honoured;
  - the message is generic for every failure;
  - sign-in works without JavaScript;
  - the back button after sign-out shows no content;
  - a cross-origin post is refused by Rust.

  The TOTP code comes from a test-only seeded secret.

Then implementation:

- [X] T047 [US1] Migration `apps/api/migrations/<v>_identity_owner_auth.sql`:
  - **`owner`**, with DM `owner.id`, `owner.owner_singleton`, `owner.username`,
    `owner.password_hash`, `owner.password_changed_at`, `owner.failed_attempts`,
    `owner.next_attempt_at`, `owner.ceiling_until` and `owner.created_at`.
  - **`owner_totp`**, with DM `owner_totp.owner_id`, `owner_totp.state` (partial unique indexes),
    `owner_totp.secret_ciphertext`, `owner_totp.nonce`, `owner_totp.key_id`,
    `owner_totp.last_used_step`, `owner_totp.created_at` and `owner_totp.verified_at`.
  - **`auth_challenges`**, with DM `auth_challenges.id`, `auth_challenges.token_hash`,
    `auth_challenges.csrf_hash`, `auth_challenges.attempts`, `auth_challenges.expires_at`,
    `auth_challenges.consumed_at`, `auth_challenges.source` and `auth_challenges.browser`.
  - **`auth_throttle`**, with DM `auth_throttle.scope_key`, `auth_throttle.window_start`,
    `auth_throttle.attempts` and `auth_throttle.blocked_until`.
  - The runtime grants. Extend the T035 cleanup, and its T034 test, to challenges and throttle
    rows.
- [X] T048 [US1] Impl: in `apps/api/src/features/identity/password.rs`, Argon2id over DM
  `owner.password_hash`, the policy, the bundled SecLists blocklist with its licence, NFC, the dummy
  hash, and `spawn_blocking` behind a 2-permit semaphore with a 2-second wait.
- [X] T049 [US1] Impl: in `apps/api/src/features/identity/totp.rs`, the verifier, the AEAD over DM
  `owner_totp.secret_ciphertext`, `owner_totp.nonce` and `owner_totp.key_id`, and the replay-safe
  update of DM `owner_totp.last_used_step`.
- [X] T050 [US1] Impl: in `apps/api/src/features/identity/throttle.rs`:
  - reservations over DM `auth_throttle.scope_key`, `auth_throttle.attempts` and
    `auth_throttle.blocked_until`;
  - the account gap and ceiling over DM `owner.failed_attempts`, `owner.next_attempt_at` and
    `owner.ceiling_until`;
  - the challenge reservation over DM `auth_challenges.attempts`, `auth_challenges.expires_at` and
    `auth_challenges.consumed_at`;
  - short statements only.
- [X] T051 [US1] Impl: in `apps/api/src/features/identity/routes.rs`, `GET /auth/csrf`,
  `POST /auth/sign-in`, `POST /auth/second-factor` (TOTP), `POST /auth/sign-out` and
  `GET /auth/session`, per contracts/auth-api.md, with the cookies listed there. Add the
  `no-store` layer and the 4 KiB body limit.
- [X] T052 [US1] Regenerate the contract and client (`make contract`). Commit them with T051.
- [X] T053 [US1] Impl: `apps/web/src/app/workspace/sign-in/page.tsx`, with `OtpField`,
  `TextField` and `PasswordField` in `apps/web/src/features/workspace/components/`, and Server
  Actions in `apps/web/src/features/workspace/actions/auth.ts` (design-proposal §5.1).
- [X] T054 [US1] Impl: in `apps/web/src/app/workspace/layout.tsx`, the authoritative check through
  `GET /auth/session`: redirect a missing session, and send an enrollment-only session to
  enrollment (FR-017, FR-002, FR-009).

---

## Phase 5: US2 — First sign-in requires TOTP enrollment (P1)

- [X] T055 [P] [US2] Test (neg) `[V:B]`: in `apps/api/tests/identity_access_matrix.rs`, every
  OpenAPI route at the levels none, challenge, enrollment, full and recent is allowed only at its
  contract level. Only the four FR-016 endpoints accept an enrollment-only session (SC-002).
- [X] T056 [US2] Test (neg) `[V:B]`: in `apps/api/tests/identity_enroll.rs`:
  - a pending secret expires after 10 minutes (DM `owner_totp.created_at`, `owner_totp.state`);
  - a wrong code does not verify;
  - verifying rotates the session to full (DM `sessions.level`) and issues 10 codes;
  - the setup key appears only in the `no-store` body;
  - an enrollment session expires after 10 minutes.
- [X] T057 [US2] Impl: `POST /auth/totp/enrollment` and `…/verify`, with the QR matrix, in
  `apps/api/src/features/identity/{routes.rs,totp.rs}`. Promote DM `owner_totp.state` and set DM
  `owner_totp.verified_at`. Regenerate the contract.
- [X] T058 [US2] Impl: `apps/web/src/app/workspace/enroll/page.tsx`, with `Enrollment`: an inline
  SVG QR, the grouped key with copy, verify, and the recovery-code sheet with its confirmation. It
  works without JavaScript (design-proposal §5.1a).
- [X] T059 [US2] Test `[V:H]`: in `e2e/tests/workspace-enroll.spec.ts`, the journey with and without
  JavaScript, and every workspace URL redirects to enrollment until it is verified.

---

## Phase 5A: Workspace design refinement (W1–W8, approved 2026-12-23)

Presentation only: authentication, CSRF, session, MFA and no-JavaScript behaviour stay as built and
tested in Phases 4–5. Design: DESIGN.md § Owner workspace and design-proposal §3–§8.

- [X] T093 [P] Test (neg): in `apps/web/src/features/workspace/time.test.ts`, `ZonedTime`
  formatting: a valid IANA zone gives its short label ("GMT+7"); an invalid, empty or oversized
  `ws_tz` value falls back to UTC labelled "UTC"; the `<time datetime>` value is ISO UTC (FR-052).
  In `nav.test.ts`: only working modules are listed, the bottom bar appears only with three or more
  primary modules, and `ws_sidebar` accepts only `expanded`/`collapsed` (W3, W4).
- [X] T094 Impl: the workspace layer in `apps/web/src/features/workspace/workspace.css` (Chrome,
  Sunken, card and control shapes, alerts, pills, fields, stepper) on the shared tokens; the new
  icons in the inventory (`pnpm --filter web icons`, DESIGN.md table) (W1, W2, W7).
- [X] T095 Impl: `AuthLayout` (back link, compact dropdowns, centred card) and the refined sign-in,
  code, enrollment (two steps) and recovery-code screens; the password show/hide icon button;
  pending, error and info states; W8 copy in en and vi. No-JavaScript journeys unchanged (W6, W8).
- [X] T096 Impl: `ZonedTime` and `features/workspace/time.ts`; a small client script that stores
  the browser's zone in `ws_tz`, validated again on the server; the preference route
  `app/workspace/preferences/{sidebar,timezone}/route.ts` (same-origin POST, 303 back, safe return
  path) (W4, W5).
- [X] T097 Run the workspace e2e (T046, T059) and the headers spec against an isolated compose
  project with its own database volume; the owner's account is never reset.

## Phase 6: US3 — Workspace shell and real Overview (P1)

- [X] T060 [P] [US3] Test (neg): in `apps/web/src/features/workspace/overview-state.test.ts`, the
  mapping to the states loading, healthy, degraded, unavailable and unknown:
  - degraded is tested for each reported reason: database unavailable, migrations pending, failed
    and incompatible;
  - an absent API is never a database outage;
  - an unparseable body is unknown;
  - earlier values are never current.
- [X] T061 [US3] Impl: `apps/web/src/features/workspace/overview-state.ts`, and the Overview page
  `apps/web/src/app/workspace/(shell)/page.tsx` with `HealthCard`s, the `SecurityPanel` (session
  data only), skeletons and refresh (UX1, FR-053).
- [X] T062 [US3] Impl: `WorkspaceShell` (collapsible `Sidebar`, `NavSheet`, `BottomBar` shown
  with three or more working primary modules) and `AccountMenu` in
  `apps/web/src/features/workspace/shell/`, reusing the 003A `Appearance` and `LanguageSwitch`
  (which gains a `workspace` scope for `ws_language`); `AccountMenu` is a native disclosure, so
  the signed-in name and Sign out work without JavaScript; collapsed items keep accessible names
  and tooltips (FR-042, FR-044, W3, W4).
- [X] T063 [US3] Test infrastructure (test-only, isolated): `e2e/support/health-proxy.ts` forwards
  every request to the real API except `GET /health/*`, which it answers with the scripted state:
  - live and ready (healthy);
  - each not-ready reason;
  - no response (unavailable);
  - an unparseable body (unknown);
  - a delayed response (loading).

  Wire it through `e2e/compose.states.yaml`, which points web's `API_INTERNAL_URL` at the proxy.
  Authentication is never stubbed, and nothing is added under `apps/`.
- [X] T064 [US3] Test `[V:H]`: in `e2e/tests/workspace-overview.spec.ts`:
  - **isolated stack** (its own compose project and database volume): healthy; after
    `docker compose stop db`, and again after stopping `api`, only the outage message (the session
    check needs both, so no workspace content renders);
  - **through the T063 proxy**: unknown, loading, no answer (API not responding, database
    unknown), and degraded for pending, failed and incompatible;
  - navigation shows exactly the working modules at 320, 768 and 1,280 px (sheet or bottom bar on
    phones, collapsed and expanded sidebar), with no horizontal scroll (SC-008, SC-010).

---

## Phase 7: US4 — Session management (P2)

- [X] T065 [US4] Test (neg) `[V:B]`: in `apps/api/tests/identity_sessions.rs`:
  - the current session is listed first;
  - a revoked session's next request gets 401;
  - revoke-others keeps only the current session;
  - revoking the current session clears its cookie;
  - unknown ids return 404;
  - CSRF is enforced on DELETE and POST.

  Check DM `sessions.revoked_at` and `sessions.revoked_reason`.
- [X] T066 [US4] Impl: `GET /owner/sessions`, `DELETE /owner/sessions/{id}` and
  `POST /owner/sessions/revoke-others` in `apps/api/src/features/identity/routes.rs`, setting DM
  `sessions.revoked_reason`. Regenerate the contract.
- [X] T067 [US4] Impl: `apps/web/src/app/workspace/(shell)/settings/sessions/page.tsx`, with
  `DataRows` and `InlineConfirm` (UX2).
- [X] T068 [US4] Test `[V:H]`: in `e2e/tests/workspace-sessions.spec.ts`, revoke from a second
  context; the revoked context is sent to sign-in.

---

## Phase 8: US5 — Security-sensitive account changes (P2)

- [X] T069 [US5] Test (neg) `[V:B]`: in `apps/api/tests/identity_account.rs`:
  - `recent` endpoints return 403 `#reauthentication-required` without reauthentication, or after
    5 minutes (DM `sessions.reauthenticated_at`);
  - a wrong reauthentication returns the generic 401 and counts toward the throttle;
  - reauthentication rotates the token (DM `sessions.rotated_from`).
- [X] T070 [US5] Test (neg) `[V:B]`: in `apps/api/tests/identity_account.rs`, one test per FR-027
  row:
  - password change, authenticator replacement and recovery-code regeneration have their session
    effects and refuse the old credentials;
  - a policy violation returns 422 and changes nothing;
  - the old authenticator works until the new one is verified;
  - DM `owner.password_changed_at` is updated.
- [X] T071 [US5] Impl: `POST /auth/reauthenticate`, `GET /owner/account`,
  `PUT /owner/account/password`, authenticator replacement at level `recent`, and
  `POST /owner/account/recovery-codes`, each with its FR-027 effects in one transaction, in
  `apps/api/src/features/identity/routes.rs`. Set DM `sessions.reauthenticated_at`,
  `sessions.rotated_from` and `owner.password_changed_at`. Regenerate the contract.
- [X] T072 [US5] Impl: `apps/web/src/app/workspace/(shell)/settings/account/page.tsx`, with
  `ReauthPanel` (design-proposal §5.1b and §5.3).
- [X] T073 [US5] Test `[V:H]`: in `e2e/tests/workspace-account.spec.ts`, change the password with
  reauthentication; a second context is signed out; the old password fails.

---

## Phase 9: US6 — Provisioning, recovery codes and operator reset (P2)

- [X] T074 [P] [US6] Test (neg) `[V:A]`: in `apps/api/src/features/identity/recovery.rs`, the codes
  are 20 Crockford base32 characters, the secret part has 80 bits of entropy (the lookup is not
  counted), lookups do not collide among unused codes, and only hashes are stored.
- [X] T075 [US6] Test (neg) `[V:B]`: in `apps/api/tests/identity_recovery.rs`:
  - a recovery code is accepted only after the password step (FR-021);
  - it gives an enrollment-level session and revokes the others;
  - reuse is refused;
  - 100 runs of concurrent redemption give at most one success each (SC-004);
  - regeneration replaces the whole batch atomically.
- [X] T076 [US6] Test (neg) `[V:B]`: in `apps/api/tests/cli_owner.rs`:
  - `owner create` makes one owner with no TOTP;
  - a second run exits 3;
  - two concurrent runs create one owner (DM `owner.owner_singleton`);
  - a failure partway through rolls back;
  - a username outside the DM `owner.username` rule exits 4;
  - the password comes from a 0600 file, stdin or a prompt, and a 0644 file is refused;
  - there is no `--password` flag;
  - output and logs hold no secret;
  - each reset mode has its exact effects;
  - `--throttle` clears only the counters.
- [X] T077 [US6] Impl: migration `apps/api/migrations/<v>_identity_recovery_codes.sql`, with DM
  `recovery_codes.id`, `recovery_codes.owner_id`, `recovery_codes.lookup`,
  `recovery_codes.secret_hash`, `recovery_codes.batch_id`, `recovery_codes.created_at` and
  `recovery_codes.used_at`, plus the runtime grants.
- [X] T078 [US6] Impl: in `apps/api/src/features/identity/recovery.rs`:
  - generate codes over DM `recovery_codes.lookup`;
  - hash the secret into DM `recovery_codes.secret_hash`;
  - redeem atomically through DM `recovery_codes.used_at`;
  - replace batches by DM `recovery_codes.batch_id`;
  - add the recovery path in `POST /auth/second-factor`.
- [X] T079 [US6] Impl: `owner create` (enforcing DM `owner.owner_singleton` and `owner.username`)
  and `owner reset` in `apps/api/src/features/identity/cli.rs`,
  wired into `apps/api/src/main.rs`, with a `make owner-create` target in `Makefile`
  (contracts/cli.md).
- [X] T080 [US6] Impl: the "Use a recovery code" path in
  `apps/web/src/app/workspace/sign-in/page.tsx`, followed by enrollment.
- [X] T081 [US6] Test `[V:H]`: in `e2e/tests/workspace-recovery.spec.ts`, a recovery-code sign-in
  forces enrollment, and the code then fails. Sign-up, provisioning and reset routes all return 404.

---

## Phase 10: US7 — Security activity (P3)

- [X] T082 [US7] Test (neg) `[V:B,G]`: in `apps/api/tests/identity_events.rs`:
  - every FR-028 type and every extra type in data-model.md is recorded once by its trigger;
  - keyset paging over DM `security_events.occurred_at` and `security_events.id` is stable, and
    `limit` is at most 50;
  - stored events, logs and recorded URLs contain none of the suite's secrets (SC-005).
- [X] T083 [US7] Impl: `GET /owner/security-events` in
  `apps/api/src/features/identity/routes.rs`, with keyset paging over DM
  `security_events.occurred_at` and `security_events.id`. Regenerate the contract.
- [X] T084 [US7] Impl: `apps/web/src/app/workspace/(shell)/settings/security/page.tsx`, with
  `DataRows`, `Pager`, and empty and error states (design-proposal §5.5).
- [X] T085 [US7] Test `[V:H]` (C1): in `e2e/tests/workspace-security.spec.ts`:
  - on a fresh owner, after the sign-in events are filtered out, the empty state appears;
  - triggering a failed sign-in, a sign-in, a revocation and a password change lists them newest
    first, with a type and outcome text on each;
  - more than 25 events page through Older and Newer with no duplicates or gaps;
  - no secret text appears.

---

## Phase 11: Polish and cross-cutting

- [X] T086 [P] Test `[V:H]`: in `e2e/tests/workspace-a11y.spec.ts`, axe on every page and state, in
  EN and VI, Light and Dark, at 320, 768 and 1,280 px (SC-009, SC-010).
- [X] T087 [P] Test `[V:H]`: in `e2e/tests/workspace-visual.spec.ts`, visual references for every
  page. The public references and Lighthouse budgets are unchanged.
- [X] T088 [P] Test `[V:G]`: the release-artifact check in `Makefile` (`release-check`) and
  `.github/workflows/ci.yml`. The `api` and `web` images contain none of:
  - `.env` files;
  - test keys or seeded TOTP secrets;
  - fixtures;
  - `e2e/` content, including `health-proxy`;
  - `compose.states.yaml`;
  - development credentials;
  - test-only routes.

  Gitleaks covers the new paths.
- [X] T089 [P] Add the workspace section and new icons to `DESIGN.md` (Impeccable document step).
  Done with the 2026-12-23 refinement (W1–W8); re-check it against the shipped pages at T092.
- [X] T090 [P] Add an operator runbook to `README.md`: provisioning, reset modes and `--throttle`,
  key backup, restore and loss (R18), and the old-volume upgrade.
- [X] T091 Measure p95 under the R16 workload (< 200 ms for session endpoints, < 800 ms for Argon2
  endpoints) and record it in `specs/004-auth-workspace/acceptance.md`.
- [ ] T092 Run `make check` and `make e2e` in full, and record the commands and their output in
  `specs/004-auth-workspace/acceptance.md`.

---

## Phase 12: Owner-gated (block the merge to `main`; not done by the agent)

- [ ] G001 Security review against the ASVS checklist, recorded in
  `specs/004-auth-workspace/acceptance.md`: sessions and cookies, CSRF, rate limits, revocation,
  TOTP and recovery, key handling, audit logging and database privileges (FR-051).
- [ ] G002 GitHub CI runs every required check on the pull request.
- [ ] G003 Branch protection on `main` requires `ci-ok`. This needs the repository-visibility
  decision.
- [ ] G004 Manual keyboard and screen-reader pass of the workspace (SC-009).
- [ ] G005 Moderated SC-001 check: phone sign-in in under 30 seconds.
- Carried forward unchanged, outside 004: Feature 003 TC01–TC10, D4 and `SITE_URL`; 003A
  TC01–TC03; Feature 002 T032; the earlier screen-reader checks.

---

## Dependencies

- **Phase order**: Setup (T001–T005), then 2a, then 2b, then 2c, then 2d, then US8 (T034–T035),
  then US1, then US2, then the design refinement (Phase 5A, T093–T097). After it, US3, US4 and US7
  can run in parallel. US5 comes after US4, and US6
  after US2. Then Polish, then the gates.
- **Schema before queries**:
  - T019 (`sessions`, `security_events`) comes before T026, T027, T034 and T035;
  - T047 (`owner`, `owner_totp`, `auth_challenges`, `auth_throttle`) comes before T048–T051;
  - T077 (`recovery_codes`) comes before T078.

  Each migration comes after T018, which creates the roles its grants name. T013 runs every
  migration in CI before `sqlx prepare --check`.
- **Test before impl**:
  - T006→T007; T008/T009→T010; T015–T017→T018/T019; T022–T025→T026/T027; T030→T031; T032→T033;
  - T034→T035;
  - T036–T046→T047–T054;
  - T055/T056→T057; T093→T094–T096; T060→T061; T063→T064;
  - T065→T066; T069/T070→T071; T074–T076→T077–T079; T082→T083; T085 after T084.
- Each contract change is committed with its regenerated client: T014, T052, T057, T066, T071 and
  T083.

## Parallel examples

- **2d**: T022–T025, then T030 and T032.
- **US1**: T036–T038 alongside T046.
- **After US2**: US3 (T060–T064), US4 (T065–T068) and US7 (T082–T085).
- **Polish**: T086–T090.

## Implementation strategy

1. **MVP**: Setup, Foundational, US8, US1 and US2 give sign-in with a required TOTP on separated
   roles. Validate with quickstart §1–§3 steps 1–3.
2. Then US3, US4, US5, US6, US7 and Polish.
3. Commit after each task or test-and-impl pair. Never push, merge or deploy without the owner's
   approval.

## Security traceability (requirement → impl → negative test)

| Requirement | Impl | Negative test |
|---|---|---|
| FR-001/002 single owner, TOTP required | T051, T057, T079 | T055, T056, T076, T081 |
| FR-003 bounded challenge | T050, T051 | T039 |
| FR-004 generic errors, equivalent work | T048, T051 | T039, T040, T046, T069 |
| FR-005 password policy and hashing | T048 | T036 |
| FR-006/007 token, cookie, rotation | T026, T051 | T022, T042 |
| FR-008 expiry; FR-011 immediate invalidity, ≤ 48 h removal | T026, T035 | T042, T034 |
| FR-009 return path | T054 | T046 |
| FR-010 session management | T066 | T065, T068 |
| FR-012/013 TOTP and replay | T049 | T037, T041 |
| FR-014 encrypted secret, fail closed everywhere | T007, T049 | T006, T037, T056 |
| FR-015 throttling and resources (bounded denial of service) | T048, T050 | T038, T043, T044 |
| FR-016/017 deny by default (API and pages) | T026, T054 | T055, T046 |
| FR-018 CSRF and origin | T026, T051 | T024, T045, T065, T046 |
| FR-019 no caching or indexing | T033, T051 | T032, T045, T046 |
| FR-020–023 recovery codes | T077, T078 | T074, T075 |
| FR-024–027 reauthentication and revocation table | T071 | T069, T070, T076 |
| FR-028/029/032 events and logs | T027, T083 | T025, T028, T082, T085 |
| FR-030 append-only for runtime | T019 | T015 |
| FR-031 retention | T019, T035 | T015, T016, T034 |
| FR-033–036 provisioning and reset | T079 | T076, T081 |
| FR-037 no development or test artifacts in release | T088 | T088 |
| FR-038–041 roles, upgrade, privilege suite | T018–T020 | T015–T017 |
| FR-042–044, FR-046–048 workspace UI | T058, T061, T062, T067, T072, T084, T094–T096 | T064, T086, T087 |
| FR-045 Overview and migration states | T010, T061 | T009, T060, T064 |
| FR-052 zoned times | T096 | T093 |
| FR-053 live data only, hidden modules | T061, T062, T094–T096 | T060, T064, T093 |
| FR-049 contract | T014, T052 and the other regenerations | CI drift check (T013) |
| FR-050 tests per story | every phase | e2e per story: T046, T059, T064, T068, T073, T081, T085 (US8 has no UI; T015–T017) |
| FR-051 merge gates | — | G001–G003 |
| R1 forwarding; R6 address trust | T029, T031 | T023, T030 |
| R17 migration lifecycle | T010, T012, T013 | T008, T009 |

## Field coverage (data-model.md → implementing task)

- **owner.\***: T047. Behaviour in T048 (`password_hash`), T050 (`failed_attempts`,
  `next_attempt_at`, `ceiling_until`), T071 (`password_changed_at`) and T079 (`owner_singleton`,
  `username`).
- **owner_totp.\***: T047. Behaviour in T049 (`secret_ciphertext`, `nonce`, `key_id`,
  `last_used_step`) and T057 (`state`, `verified_at`).
- **recovery_codes.\***: T077, with behaviour in T078.
- **auth_challenges.\***: T047, with behaviour in T050.
- **sessions.\***: T019. Behaviour in T026, T066 (`revoked_reason`) and T071 (`reauthenticated_at`,
  `rotated_from`).
- **auth_throttle.\***: T047, with behaviour in T050.
- **security_events.\***: T019, with behaviour in T027 and T083.
