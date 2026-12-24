# Feature 004 security review: ASVS 5.0 Level 2 (G001 evidence)

> **Agent-prepared evidence. This is not a sign-off.** An AI review agent wrote this file on
> 2026-12-24 from a static reading of `git diff main...HEAD` on `feat/004-auth-workspace`
> (head `77a755c`). The agent did not run tests, start a stack or touch running services. Gate
> **G001 stays with the owner.** The owner should check the findings below and the
> **Needs-owner** rows, then record a decision.

- **Scope (FR-051)**: sessions and cookies, CSRF, rate limits and lockout, session revocation,
  TOTP enrollment and verification, recovery codes, the `api owner` operator CLI, TOTP key
  handling, security event logging, database role privileges, security headers and CSP, and
  secret leakage into images.
- **Out of scope**: uncommitted test-only files in the working tree, the public portfolio, and
  dependency CVEs (those are covered by `make audit`).
- **Reference**: OWASP ASVS 5.0.0, Level 2. Rows cite chapter and section (for example V7.3 is
  Session Timeout), not individual requirement numbers.
- **Status key**: **Pass** means the code meets the requirement, with evidence. **Fail** means a
  gap that needs a code change (see the findings). **Needs-owner** means an accepted-risk,
  operational or manual decision that code alone cannot settle.
- **Paths**: `identity/` is short for `apps/api/src/features/identity/`, and `workspace/` for
  `apps/web/src/features/workspace/`.

## Summary

| Severity | Count | Findings |
|---|---|---|
| Critical | 0 | none |
| High | 0 | none |
| Medium | 3 | F1, F2, F3 |
| Low | 8 | F4–F11 |
| Info | 5 | F12–F16 |

The design is sound. Tokens are hashed. Rotation is transactional. Replay protection uses
conditional updates. Secrets are sealed with an AEAD and the key is bound into the associated
data. Events are append-only. Roles are least-privilege. No finding lets an attacker without
the owner's credentials get in. The three Medium findings are about defence in depth and
abuse resistance:

- **F1**: unthrottled writes to the security event log.
- **F2**: the CSRF synchronizer token is supplied server-side for Server Actions.
- **F3**: guessing the TOTP code after a password compromise is slowed but has no hard limit.

---

## 1. Sessions and cookies (ASVS V7.2, V7.3, V3.3)

| Requirement | Status | Evidence |
|---|---|---|
| Session tokens come from a CSPRNG, have at least 128 bits of entropy and are opaque | Pass | `identity/sessions.rs:14,30-37`: 32 bytes from `core/random.rs` |
| Only a hash of the token is stored; comparison is constant time | Pass | `identity/sessions.rs:51-67`: SHA-256 and `subtle::ct_eq`; length is checked before decoding |
| Validation is done by the backend on every request, in one statement | Pass | `identity/sessions.rs:135-156` (conditional `UPDATE … RETURNING`); `identity/extract.rs:308-346` |
| Cookies are `HttpOnly`, `SameSite=Strict`, and use `Secure` plus the `__Host-` prefix in production | Pass | `identity/sessions.rs:337-390`; `identity/mod.rs:36`; unit test `sessions.rs:474-485` |
| A duplicated cookie is refused (cookie tossing) | Pass | `identity/sessions.rs:393-410`; test `sessions.rs:488-496` |
| Idle timeout 60 min, absolute timeout 12 h, the absolute limit kept across rotation (FR-008) | Pass | `identity/sessions.rs:16-18,141-148,205-246`; `apps/api/tests/identity_sessions.rs:139,192` |
| An enrollment-only session lasts 10 minutes | Pass | `identity/sessions.rs:20,177-180`; `identity_sessions.rs:218` |
| The token is replaced at every privilege change (FR-007) | Pass | New session at the code step (`identity/routes.rs:641`); rotation at enrollment (`routes.rs:1039-1057`) and at reauthentication (`routes.rs:1469`) |
| Concurrent rotation cannot fork a session | Pass | `identity/sessions.rs:214-217`: rotation fails if the revoke changes no row |
| Sign-out ends the session on the server (FR-008) | Pass | `identity/routes.rs:722-739` |
| Revoked, expired and spent sessions are physically removed within 48 h (FR-011) | Pass | `identity/jobs.rs:57-78`; `apps/api/tests/identity_jobs.rs:60` |
| After sign-in, the return path stays same-origin under `/workspace` (FR-009) | Pass | `workspace/gate.ts:49-62`; `workspace/auth-flow.ts:44,78` |

## 2. CSRF and origin (ASVS V3.5; FR-018)

| Requirement | Status | Evidence |
|---|---|---|
| Unsafe methods require an exact `Origin`; a missing `Origin` is refused; `Sec-Fetch-Site` must be `same-origin` when sent | Pass | `identity/extract.rs:89-100,117-124`; tests `extract.rs:451-505` |
| Synchronizer token per session or challenge, stored as a hash, compared in constant time | Pass (API) | `identity/sessions.rs:73-87`; `identity/extract.rs:103-114`; `apps/api/tests/identity_csrf.rs:61,110` |
| Sign-in uses a double-submit `__Host-` cookie plus the origin check | Pass | `identity/extract.rs:165-175`; `identity/routes.rs:254-267,325-331` |
| Every state-changing request carries CSRF proof **from the client**, bound to the session | **Fail** | Server Actions fetch the token on the server: `workspace/account-actions.ts:20-26`, `workspace/enroll-actions.ts:17-24` (see **F2**). Route handlers do it correctly: `app/workspace/sign-out/route.ts:9-10`, `(shell)/settings/sessions/revoke/route.ts:21` |
| CSRF rejections are recorded (FR-028) | Pass | `identity/routes.rs:66-75`; `identity/extract.rs:324-337` |
| Recording CSRF rejections cannot be abused to flood the log | **Fail** | `identity/routes.rs:325-331`: the event is written before any throttle (see **F1**) |
| No CORS is configured, so cross-origin reads of `GET /auth/session` are impossible | Pass | No CORS layer in `apps/api/src` |

## 3. Rate limiting, lockout and anti-automation (ASVS V2.4, V6.3; FR-015)

| Requirement | Status | Evidence |
|---|---|---|
| A per-source limit (10 attempts per 15 min, IPv6 counted per /64) is reserved before credentials are checked | Pass | `identity/throttle.rs:13-14,69-97`; `identity/extract.rs:65-74`; `apps/api/tests/identity_throttle.rs:23` |
| Per-account slow-down (exponential gap capped at 60 s) plus a ceiling of 100 failures in 24 h | Pass | `identity/owner.rs:100-157`; `identity/throttle.rs:16-24`; `identity_throttle.rs:84,129` |
| The client address is taken from `X-Forwarded-For` only when the peer is a trusted proxy, and must hold exactly one value | Pass | `identity/extract.rs:30-54`; `infra/caddy/common.caddy:17-22,33-37`; `infra/compose.yaml:65` |
| Code, reauthentication and recovery-code steps use the same reservations | Pass | `identity/routes.rs:539-548` (code step) and `1425-1428` (reauthentication) |
| The challenge allows 5 attempts in 5 minutes and is single-use (FR-003) | Pass | `identity/challenge.rs:15,74-99` |
| Hashing is bounded (2 permits, 503 after 2 s) and holds no database connection | Pass | `identity/password.rs:27-29,185-225`; `identity_throttle.rs:177,205` |
| Bodies are limited to 4 KiB; over-long passwords are never hashed | Pass | `identity/routes.rs:26`; `apps/api/src/openapi.rs:29-35`; `identity/password.rs:49-52,121-129` |
| Guessing the second factor after a password compromise has a hard limit | **Needs-owner** | `identity/throttle.rs:22-24`: after the ceiling, the count resumes at 11 (see **F3**) |
| Lockout denial of service is bounded but not prevented (accepted, R6 "Honest limits") | Needs-owner | `identity/throttle.rs:6-8`; the operator can clear it with `api owner reset --throttle` (`identity/cli.rs:287-297`) |
| Same generic failure answer, with equivalent hashing work for unknown users (FR-004) | Pass | `identity/routes.rs:335-352`; `identity/password.rs:156-165,211-225`; `apps/api/tests/identity_timing.rs:23` |

## 4. Session revocation (ASVS V7.4; FR-010, FR-027)

| Requirement | Status | Evidence |
|---|---|---|
| The owner can list sessions, revoke one, and revoke all others | Pass | `identity/routes.rs:1135-1259`; `identity/sessions.rs:264-321` |
| Password change keeps the current session with a new identifier and ends the others, in one transaction | Pass | `identity/routes.rs:1659-1677` |
| Authenticator replacement ends the other sessions and replaces the recovery codes | Pass | `identity/routes.rs:1031-1038` |
| Recovery-code sign-in gives an enrollment-only session and ends the others | Pass | `identity/routes.rs:636-648`; `apps/api/tests/identity_recovery.rs:90` |
| Regenerating codes keeps the session with a new identifier and keeps the other sessions | Pass | `identity/routes.rs:1719-1734` |
| Operator resets end every session and challenge in one transaction | Pass | `identity/cli.rs:275-333`; `apps/api/tests/cli_owner.rs:263,293,312` |
| Sign-in challenges issued under the old password are cancelled when the password changes | **Fail** (Low) | `identity/routes.rs:1659-1666` does not cancel them; `identity/cli.rs:326` does (see **F6**) |

## 5. TOTP enrollment and verification (ASVS V6.5, V6.4; FR-012 to FR-014, FR-026)

| Requirement | Status | Evidence |
|---|---|---|
| RFC 6238: SHA-1, 6 digits, 30 s step, ±1 step of drift; 160-bit secrets | Pass | `identity/totp.rs:17-41`; totp-rs 6.0.0 defaults (skew 1); RFC test vectors at `totp.rs:361-365` |
| Codes are compared in constant time | Pass | totp-rs `Token::eq` uses `constant_time_eq` |
| Replay prevention: the accepted step and every earlier one are refused, atomically | Pass | `identity/totp.rs:275-293`, used inside the transaction at `identity/routes.rs:612-620,1456-1462,1020-1030` |
| A pending secret expires after 10 minutes | Pass | `identity/totp.rs:221-261,320-336` |
| The new authenticator is verified before the old secret is deleted (FR-026) | Pass | `identity/totp.rs:320-336`, called only after `use_step` at `identity/routes.rs:1020-1027` |
| Replacing an authenticator from a full session requires reauthentication within 5 minutes | Pass | `identity/routes.rs:821-839`; `apps/api/tests/identity_access_matrix.rs:46-53` |
| The secret never appears in a URL; the QR code is drawn from a no-store body | Pass | `identity/totp.rs:87-106`; `identity/routes.rs:800-817` |
| The enrollment `GET` is documented in the contract | **Fail** (Info) | `identity/routes.rs:841-886` is missing from `contracts/auth-api.md` and from the FR-016 exception list (see **F13**) |
| Operator second-factor reset: password-only enrollment window | Needs-owner | `identity/cli.rs:306-318` together with `identity/routes.rs:368-403` (see **F9**) |

## 6. Recovery codes (ASVS V6.4; FR-020 to FR-023)

| Requirement | Status | Evidence |
|---|---|---|
| 10 codes per batch, 80-bit secret, uniform Crockford base32 | Pass | `identity/recovery.rs:10-35,95-104`; tests `recovery.rs:195-227` |
| Stored only as Argon2id hashes; the lookup prefix is public | Pass | `identity/recovery.rs:108-131`; `apps/api/migrations/20261222100100_identity_recovery_codes.sql:5-15` |
| Redemption is atomic and single-use | Pass | `identity/recovery.rs:164-175`; `apps/api/tests/identity_recovery.rs:216` (100 concurrent runs) |
| A code replaces only the TOTP step and never the password | Pass | Requires a challenge, which only a correct password creates: `identity/routes.rs:513-548`; `identity_recovery.rs:62` |
| Regeneration invalidates the old batch in the same transaction | Pass | `identity/routes.rs:1719-1734`; `identity/recovery.rs:113-115` |
| Equal hashing work whether or not the lookup exists | Pass | `identity/routes.rs:583-602` |

## 7. Operator CLI `api owner` (FR-033 to FR-036)

| Requirement | Status | Evidence |
|---|---|---|
| No password argument; input from a 0600 file, stdin or a hidden prompt | Pass | `identity/cli.rs:41-57,75-120`; `apps/api/tests/cli_owner.rs:137` |
| The password-file check has no TOCTOU race | **Fail** (Low) | `identity/cli.rs:77-78,108-115`: path-based `symlink_metadata`, then a separate open (see **F10**) |
| One transaction per change, an event recorded, every session ended | Pass | `identity/cli.rs:275-333`; `cli_owner.rs:165` |
| Refuses to create a second owner (singleton index) | Pass | `apps/api/migrations/20261222100000_identity_owner_auth.sql:8`; `identity/owner.rs:48-61`; `cli_owner.rs:66,95` |
| No HTTP route exists for provisioning or reset (FR-036) | Pass | `identity/routes.rs:28-39,1089-1098`; access matrix `identity_access_matrix.rs:125` |
| The Make wrappers validate the mode | Pass | `Makefile:29-35` |

## 8. Key handling and cryptography (ASVS V11, V13.3; FR-014)

| Requirement | Status | Evidence |
|---|---|---|
| TOTP secrets are sealed with an approved AEAD (XChaCha20-Poly1305) and a random 192-bit nonce | Pass | `identity/totp.rs:148-164` |
| The associated data binds owner id and key id, so a tampered or swapped row fails closed | Pass | `identity/totp.rs:135-142,166-186`; `totp_decrypt_failed` event at `identity/routes.rs:197-208,568-574` |
| The key comes only from the environment, is 32 bytes, and the API refuses to start without it; `Debug` hides it | Pass | `apps/api/src/config.rs:56-81,230-254` |
| Key id length matches the database constraint | **Fail** (Low) | `config.rs:249` accepts up to 64 characters; the `owner_totp.key_id` CHECK allows 1–32 (`20261222100000_identity_owner_auth.sql:25`) (see **F8**) |
| Passwords use Argon2id (m=19 MiB, t=2, p=1), NFC, 12–128 characters, rehash on parameter change | Pass | `identity/password.rs:20-25,55-107,121-152` |
| Common-password blocklist of at least the top 3000 entries that match the policy | **Fail** (Low) | 1,420 entries: `identity/data/README.md`; `identity/password.rs:40-45` (see **F7**) |
| Key backup kept apart from database backups, production secret store, rotation by operator reset | Needs-owner | research R18; `.env.example:30-32`. The key is passed as a container environment variable (`infra/compose.yaml:61-62`), so `docker inspect` shows it to anyone with Docker access |

## 9. Security events and logging (ASVS V16; FR-028 to FR-032)

| Requirement | Status | Evidence |
|---|---|---|
| Event details are typed numbers and closed enums, so no secret can enter them | Pass | `identity/events.rs:105-122`; tests `events.rs:226-245`; `apps/api/tests/identity_events.rs:247` |
| Application logs hold no secret; request logs use the route template, not the raw path | Pass | `apps/api/src/core/telemetry.rs:71`; `apps/api/src/core/error.rs:164`; `apps/api/tests/logging_identity.rs:29` |
| Every FR-028 event type is recorded | **Fail** (Low) | `session_expired` is never written (`identity/events.rs:24`, no producer). The account-gap rate limit records no event (`identity/routes.rs:103-118`) (see **F4**) |
| Each event records the related session (FR-029) | **Fail** (Low) | `identity/routes.rs:1201-1203` records the acting session, not the revoked one (see **F5**) |
| Append-only for the runtime role | Pass | `apps/api/migrations/20261222090000_identity_sessions_events.sql:66-69`; `apps/api/tests/privileges.rs:22` |
| Retention: separate role, purge only, 180 days, count recorded | Pass | `20261222090000_…sql:74-88`; `identity/jobs.rs:80-120`; `privileges.rs:28,42`; `identity_jobs.rs:96` |
| Events viewable newest first with keyset paging (FR-032) | Pass | `identity/routes.rs:1300-1384`; `identity_events.rs:98,142` |
| The log cannot be flooded without authentication | **Fail** | See **F1** |

## 10. Database role privileges (FR-038 to FR-041)

| Requirement | Status | Evidence |
|---|---|---|
| Runtime role: DML only, no DDL, no ownership, no elevated attributes | Pass | `infra/db/init/10-app-role.sh:35-56,86-93`; `apps/api/tests/privileges.rs:10,16,48` |
| A separate migrator owns the schema; its credentials never reach the API | Pass | `infra/compose.yaml:32-47` (the `migrate` service only); `privileges.rs:34` |
| Login users inherit exactly one group, with `SET FALSE` on runtime and retention | Pass | `10-app-role.sh:45-56` |
| Script verifies itself, is idempotent, and upgrades volumes non-destructively | Pass | `10-app-role.sh:98-137`; `apps/api/tests/upgrade.rs:81` |
| The `SECURITY DEFINER` purge function pins `search_path` and qualifies every name | Pass | `20261222090000_…sql:74-88` |
| All SQL is parameterized (compile-time checked `sqlx::query!`) | Pass | All of `identity/*.rs`; the one dynamic query has no parameters (`identity/jobs.rs:115`) |
| Retention credentials are held by the API process | Needs-owner | `infra/compose.yaml:60` (see **F12**) |

## 11. Security headers, CSP and caching (ASVS V3.4, V14.3; FR-019)

| Requirement | Status | Evidence |
|---|---|---|
| Per-request nonce CSP with `strict-dynamic`, `object-src 'none'`, `frame-ancestors 'none'` and `form-action 'self'` | Pass | `apps/web/src/proxy.ts:19-37,112` |
| API responses get `default-src 'none'` | Pass | `infra/caddy/common.caddy:18` |
| `nosniff`, `Referrer-Policy`, `Permissions-Policy`, `X-Frame-Options: DENY`; `Server` header removed | Pass | `infra/caddy/common.caddy:5-12` |
| HSTS in production | Pass | `infra/caddy/Caddyfile.prod:11`; the preload decision is Needs-owner |
| `/auth` and `/owner` responses are `no-store` and `Pragma: no-cache`, errors included | Pass, with one gap | `identity/routes.rs:43-56`; `apps/api/tests/identity_headers.rs`. Timeout responses skip it (`apps/api/src/lib.rs:64-67`) (see **F14**) |
| Workspace pages are `private, no-store`, `Vary: Cookie` and `noindex`; dynamic; `robots.txt` disallows them | Pass | `workspace/gate.ts:39-43`; `apps/web/src/proxy.ts:107-110`; `infra/caddy/common.caddy:26-30`; `apps/web/src/app/workspace/layout.tsx:11-17`; `apps/web/src/app/robots.ts:9`; `e2e/tests/workspace-headers.spec.ts:8` |
| No `dangerouslySetInnerHTML` in the workspace | Pass | grep over `app/workspace` and `features/workspace` |

## 12. Secret leakage into images and artifacts (FR-037)

| Requirement | Status | Evidence |
|---|---|---|
| The API image holds only the binary (distroless, non-root) | Pass | `apps/api/Dockerfile:12-18` |
| The web image holds only the standalone output | Pass | `apps/web/Dockerfile` (runtime stage) |
| The release and artifact scan fails on `.env`, e2e content, test keys or development credentials | Pass | `scripts/release-scan.mjs:15-45`; `Makefile:148-154`; CI `.github/workflows/ci.yml:209` |
| `.dockerignore` excludes env files at every depth | **Fail** (Low) | Root `.dockerignore:8-9` matches only the context root; `apps/api/.dockerignore` has no `.env` entry (see **F11**) |
| Known e2e passwords are allow-listed by fingerprint only, never in images | Pass | `.gitleaksignore:3-5`; `scripts/release-scan.mjs:27-32` |
| Running `make artifact-check` and `make secrets` on the release candidate | Needs-owner | Manual or CI evidence for G001 |

---

## Findings, ranked by severity

### F1 (Medium): unauthenticated, unthrottled writes to the append-only security log

- **Where**: `apps/api/src/features/identity/routes.rs:325-331` (calls `refuse_csrf`, defined at
  `routes.rs:66-75`), before `reserve_source` at `routes.rs:332`.
- **Failure scenario**: an attacker sends `POST /api/v1/auth/sign-in` in a loop with no
  `Origin` header or a wrong token. Each request inserts one `csrf_rejected` row, with no source
  or account limit. The runtime role cannot delete events, and retention keeps them for 180
  days. Millions of rows bury real events in the owner's Security activity, grow the database,
  and cost one insert per request. The `rate_limited` event deliberately avoids this pattern by
  recording at most once per window; this path does not.
- **Fix**: on the pre-sign-in path, call `reserve_source` before recording, or record
  `csrf_rejected` at most once per source and window. A flag or counter on the
  `auth_throttle` row would do this. Keep refusing every request; only the event write needs
  the cap. Add a test that sends N bad requests and expects at most one event per source
  window.

### F2 (Medium): Server Actions supply the CSRF synchronizer token server-side

- **Where**: `apps/web/src/features/workspace/account-actions.ts:20-26` (`sessionCsrf`, used by
  `reauthenticate`, `changePassword`, `regenerateCodes` and `startReplacement`) and
  `enroll-actions.ts:17-24` (`verifyEnrollment`, `startEnrollment`).
- **What happens**: the action fetches the session's CSRF token from `GET /auth/session` and
  attaches it itself. The proof therefore no longer comes from the page the user submitted.
  For the most sensitive operations (password change, recovery-code regeneration,
  reauthentication, authenticator replacement), the synchronizer-token layer of R7 and FR-018
  does nothing. Only `SameSite=Strict`, the Rust `Origin` check and the Next.js action origin
  check remain. R7 explicitly rejected relying on the Server Actions origin check.
- **Failure scenario**: any future weakening of the origin layer turns these actions into
  CSRF-able endpoints. Examples: a reverse proxy that rewrites or drops `Origin` and gets added
  to the trusted path, `check_origin` relaxed for an integration, or a browser `Origin` bug. A
  cross-site form posting to the action would then be accepted, because the action
  manufactures the token. Route handlers do not have this weakness: they forward the form's
  `csrf` field (for example `app/workspace/sign-out/route.ts:10`).
- **Fix**: render `session.csrfToken` in a hidden `csrf` field in every account and enrollment
  form. The shell and enroll page already hold it, as at `app/workspace/enroll/page.tsx:53`. In
  each action, forward `field(form, 'csrf', 64)` and delete `sessionCsrf()`. After a rotation
  inside the same action (reauthenticate, then redirect), the next render supplies the new
  token. Add a negative test: an action posted with a missing or foreign `csrf` field returns
  403 `#csrf`.

### F3 (Medium, Needs-owner): guessing the second factor after a password compromise has no hard limit

- **Where**: `apps/api/src/features/identity/owner.rs:100-157` and `throttle.rs:16-24`
  (`AFTER_CEILING = 11`).
- **Failure scenario**: an attacker who knows the password, from phishing or reuse, uses a
  handful of source addresses to stay under 10 attempts per 15 minutes per source. They mint
  challenges and submit codes. The account gap allows about 1 attempt every 60 s. After 100
  failures, the 15-minute pause ends and the count resumes at 11. That sustains roughly 1,000
  code guesses a day. With ±1 step there are 3 valid codes in 10^6, so success is about 0.3% a
  day, or about 9% over 30 days. `password_verified_code_failed` events are recorded but
  nothing alerts the owner. NIST 800-63B caps *consecutive* failures at 100; this design
  restarts the count, so failures are slowed indefinitely but never stopped.
- **Fix options** (the owner decides):
  1. After N consecutive code-step failures that followed a correct password (for example 20),
     refuse the code step until a successful recovery-code sign-in, a successful sign-in from
     an existing session, or `api owner reset --throttle`.
  2. Do not reset the counter to 11 for code-step failures, so a second ceiling becomes a hard
     stop that needs the operator.
  3. Show a prominent "password used with wrong codes" warning on the Overview and Security
     activity.

  Option 1 or 2 also gives a strong signal to change the password. Otherwise, record the
  accepted risk in research R6.

### F4 (Low): FR-028 event gaps

- **Where**:
  - `session_expired` is defined (`identity/events.rs:24`) but never recorded. An expired
    session returns `401` silently (`identity/extract.rs:320-323`).
  - When the account gap refuses an attempt, no `rate_limited` event is written
    (`identity/routes.rs:103-118`: `let _ = client;`). `ThrottleScope::Account` is never used.
- **Failure scenario**: the owner cannot see sessions that expired on use, or an attacker
  holding the account at its gap from many sources. FR-028 requires both ("session expired on
  use", "rate limit triggered").
- **Fix**:
  1. In the `Session` extractor, when validation returns no row, look the hash up with a
     cheap `SELECT`. If the row exists, is not revoked and is past its expiry, record
     `session_expired` once. To dedupe, mark the row with a new `expired` end reason (this
     needs an enum migration) or rely on the cleanup job.
  2. In `reserve_account`, record `rate_limited` with `scope: account` on the first refusal of
     each gap, for example only when the remaining wait is at least the full gap.
  3. Extend `identity_events.rs:182` to cover both.

### F5 (Low): the revocation event names the acting session, not the revoked one

- **Where**: `identity/routes.rs:1201-1203`.
- **Failure scenario**: in Security activity, `session_revoked` points at the session that
  clicked the button. The owner cannot tell which session was ended, as FR-029 requires ("the
  related session").
- **Fix**: set `session_id` to the revoked `id`. If both ids matter, add a typed `target` field
  to `Details`.

### F6 (Low): sign-in challenges survive a password change

- **Where**: `identity/routes.rs:1659-1666`. The operator path cancels challenges
  (`identity/cli.rs:326`); the owner's own password change does not.
- **Failure scenario**: an attacker with the old password gets a challenge, then the owner
  changes the password. For up to 5 minutes, the attacker can still complete the code step,
  and a recovery code would work too. The window is short and a second factor is still needed,
  but FR-027 says the old password is invalidated.
- **Fix**: in the same transaction, run
  `UPDATE auth_challenges SET consumed_at = now() WHERE consumed_at IS NULL`. Do the same in
  `enrollment_verify` when `replacing`.

### F7 (Low): common-password list is below the ASVS L2 floor

- **Where**: `identity/data/README.md` and `identity/password.rs:40-45`: 1,420 entries.
- **Failure scenario**: ASVS 5.0 V6.2 asks for at least the top 3,000 passwords that match the
  policy. A common 12-character or longer password outside this small list is accepted.
- **Fix**: derive the list from a larger corpus (for example SecLists 1M or 10M) filtered to
  12–128 characters, so it holds at least 3,000 entries. Keep the derivation documented.
  Alternatively, the owner accepts the gap.

### F8 (Low): `TOTP_KEY_ID` validation is looser than the database

- **Where**: `apps/api/src/config.rs:249` accepts 1–64 printable characters;
  `owner_totp.key_id CHECK (char_length BETWEEN 1 AND 32)` at
  `migrations/20261222100000_identity_owner_auth.sql:25`.
- **Failure scenario**: an operator sets a 40-character key id. The API starts, but every
  enrollment fails with 500 at `store_pending`. It fails closed, but the cause is not obvious,
  and a rotation day turns into an outage.
- **Fix**: limit the key id to 32 characters in `config.rs`, and add a config test.

### F9 (Low, Needs-owner): `owner reset --second-factor` opens a password-only enrollment window

- **Where**: `identity/cli.rs:306-318` together with FR-002 (`identity/routes.rs:368-403`).
- **Failure scenario**: the operator resets the second factor because the phone was lost, but
  the password has also leaked. The attacker signs in with the password and enrolls their own
  authenticator before the owner does. This follows the spec (R18 step 3), but the runbook
  should say so.
- **Fix**: in the runbook, and as a CLI notice on stdout, say: "if the password may be known
  to anyone else, use `--all`". Optionally, have `--second-factor` print a reminder to enroll
  immediately.

### F10 (Low): password-file mode check has a TOCTOU race

- **Where**: `identity/cli.rs:77-78` and `108-115`.
- **Failure scenario**: a local user who can write to the directory replaces the checked 0600
  file with a symlink between `symlink_metadata` and `read_to_string`. The CLI then reads a
  file of the attacker's choosing as the new owner password. This needs local write access on
  the operator host, so the impact is limited.
- **Fix**: open once with `O_NOFOLLOW` (`OpenOptionsExt::custom_flags(libc::O_NOFOLLOW)`),
  check `file.metadata()` on the handle (regular file, `mode & 0o077 == 0`), then read from the
  same handle.

### F11 (Low): `.dockerignore` excludes env files only at the context root

- **Where**: root `.dockerignore:8-9` (`.env`, `.env.*`) and `apps/api/.dockerignore` (no env
  rule).
- **Failure scenario**: a developer creates `apps/web/.env.local` with real values. It enters
  the web build context and can be copied into the standalone output. `make artifact-check`
  would catch it in CI, but a local `docker build` and push would not.
- **Fix**: add `**/.env` and `**/.env.*`, plus `!**/.env.example`, to both ignore files.

### F12 (Info): the API container holds the retention credentials

- **Where**: `infra/compose.yaml:60`.
- **Note**: the retention role can only execute a function that deletes events older than 180
  days, so a compromised API process gains very little. FR-031 is met. The alternative is a
  separate one-shot retention container. The owner accepts this or schedules that work.

### F13 (Info): `GET /auth/totp/enrollment` is missing from the contract

- **Where**: `identity/routes.rs:841-886`. It is not listed in `contracts/auth-api.md` or in
  the FR-016 exception list. The access-matrix test covers it
  (`apps/api/tests/identity_access_matrix.rs:49`).
- **Fix**: add the endpoint to the contract table and to the FR-016 text.

### F14 (Info): timeout responses on `/auth` skip `no-store`

- **Where**: `apps/api/src/lib.rs:64-67`. The `no_store` layer sits inside `timeout`, so a
  timeout `Problem` response returned by the outer layer does not get `Cache-Control:
  no-store`.
- **Note**: these bodies carry no secret. Swap the layer order so `no_store` wraps `timeout`,
  which closes the gap in R19's "errors included".

### F15 (Info): production accepts an `http://` value for `SITE_ORIGIN`

- **Where**: `apps/api/src/config.rs:256-270,349-359`.
- **Note**: it fails closed, because every unsafe request is refused. Requiring `https://` when
  `APP_ENV=production` would give a clear startup error instead.

### F16 (Info): an account-gap refusal still spends a challenge attempt

- **Where**: `identity/routes.rs:540-548`. The challenge attempt is reserved before the account
  reservation.
- **Note**: while an attacker holds the gap, the owner's 5 attempts can run out on `429`s. This
  is part of the accepted lockout denial of service (R6). Reserving the account first would
  preserve the owner's attempts.

---

## Needs-owner items for G001

1. **F3**: accept the online TOTP-guessing rate or choose a hard limit.
2. **Lockout DoS (R6)**: accept the bounded denial of service (60-second gap, 15-minute
   ceiling) and the operator remedy `api owner reset --throttle`.
3. **TOTP key (R18)**: decide on the production secret store (Feature 010), set up an offline
   backup kept apart from database backups, and accept that container environment variables
   are visible through `docker inspect`.
4. **F9 runbook wording**, and the **F12** acceptance.
5. **HSTS preload**: decide whether to add `preload` once the domain is final.
6. **Release evidence**: attach `make artifact-check`, `make secrets` and `make audit` outputs
   from the release-candidate build.
7. **Native development loop**: `TRUSTED_PROXY_CIDRS=127.0.0.1/32` with the web server on
   localhost lets a local client set `X-Forwarded-For` (`.env.example:36`). This is development
   only and documented as an untrusted boundary; confirm it never reaches production
   configuration.
8. **Manual checks**: the browser back-button check after sign-out, and the owner's own
   sign-in, enrollment and recovery run-through on the production stack.
