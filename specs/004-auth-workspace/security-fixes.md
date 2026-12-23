# Feature 004 security review: fixes

Branch `fix/004-security-review`. Each finding has a regression test that failed before the fix.

- **F1** Resolution: `csrf_rejected` before any reservation is written at most once per source (/64) and 15-minute window, via an atomic `auth_throttle` upsert under the `src:evt:csrf:` prefix (no migration). Every request is still refused. Test: `identity_security_fixes::csrf_refusals_record_at_most_one_event_per_source_window`.
- **F4** Resolution: `session_expired` recorded on the first use of an expired, unrevoked session; the row is removed in the same transaction (the cleanup job would delete it a day later). Account-gap/ceiling refusals record `rate_limited` (scope `account` or `ceiling`) once per gap, keyed by the gap's end (`src:evt:account`). Tests: `an_expired_session_records_session_expired_once`, `an_account_gap_refusal_records_rate_limited_once_per_gap`.
- **F5** Resolution: `session_revoked.session_id` is the revoked session; the acting client stays in source/browser. The actor's session id is not added to `details` (data-model limits details to numbers and closed enums). Test: `session_revoked_names_the_revoked_session`.
- **F6** Resolution: password change and authenticator replacement cancel all outstanding challenges in the same transaction. Tests: `a_password_change_cancels_outstanding_challenges`, `replacing_the_authenticator_cancels_outstanding_challenges`.
- **F8** Resolution: `TOTP_KEY_ID` limited to 32 printable characters. Test: `config::tests::totp_key_id_fits_the_database_column`.
- **F10** Resolution: password file opened once with `O_NOFOLLOW|O_NONBLOCK`, type and mode checked with fstat on the handle, read from that handle. Test: `cli::tests::the_password_file_is_checked_and_read_through_one_handle`.
- **F14** Resolution: `no_store` now wraps `timeout` (`api::layers`). Test: `timeout::auth_timeouts_are_no_store`.
- **F15** Resolution: production refuses `http://` `SITE_ORIGIN` except loopback hosts (`localhost`, `127.0.0.1`, `[::1]`), because `make prod-up` takes `SITE_ORIGIN` from a development `.env` (`http://localhost:8080`). Test: `config::tests::production_requires_an_https_origin_except_loopback`.
- **F16** Resolution: second factor reserves the account before the challenge attempt. Test: `an_account_gap_refusal_keeps_the_challenge_attempts`.

- **F11** Resolution: root `.dockerignore` and `apps/api/.dockerignore` exclude `**/.env`, `**/.env.*` and `**/.local/` at every depth, keeping `.env.example` (no image copies it; kept only as a harmless template). Verified statically with a Docker-semantics pattern check (13 cases, including `apps/web/.env.local`); the same check fails on the previous files. No image was built.
- **F13** Resolution: `GET /auth/totp/enrollment` added to contracts/auth-api.md and to the FR-016 exception list. It was already in the generated OpenAPI document; regenerating `packages/api-client` produced no diff, so the contract check stays clean.
- **Additional (005 database verification)**: migration `20261222100200_identity_owner_fk_indexes.sql` indexes `sessions.owner_id` and `recovery_codes.owner_id` (plain `CREATE INDEX`, additive). Test: `migrations::owner_foreign_keys_are_indexed`.
- `.sqlx` offline metadata refreshed for every changed query; an offline (`SQLX_OFFLINE=true`) build of all targets succeeds.

Open, owner decision pending: **F7**. The only local list is the vendored SecLists derivation (1,420 entries, `identity/data/common-passwords.txt`); no list of 3,000 or more entries exists in the repository or a vendored crate, and nothing was downloaded. The owner either approves deriving a larger list (for example SecLists 1M/10M filtered to 12-128 characters, MIT licence) or accepts the gap. F3, F9 and F12 are owner decisions outside this branch.

## Integration (orchestrator, 2026-12-24)

- **D-091-1** (found by the T091 perf run): concurrent correct sign-ins could get 429 with no failures,
  because `reserve()` compared with `now()` (transaction start). Fixed in 0061b9d with
  `clock_timestamp()`; regression test `identity_throttle::concurrent_reservations_with_no_gap_owed_all_go_ahead`.
- **Independent review** of the branch: `security-fix-review.md`. Verdict: merge with follow-ups; no
  Critical, High or Medium. Merged into `feat/004-auth-workspace` as 5612064.
- **Follow-ups** (not blocking; tracked for a later fix commit):
  - FU-1 (Low): the `csrf_rejected` event cap is per IPv6 /64; add a global cap.
  - FU-2 (Low): sign-in can create a challenge with a password that a concurrent password change just
    replaced; create the challenge only if the password hash is unchanged.
  - FU-3 (Info): an invalid session cookie costs an extra transaction; could be one statement.
  - FU-4 (Info): the sign-in and code steps share one CSRF event cap key.
  - FU-5 (Info): `record_failure()` could use `GREATEST(next_attempt_at, …)` so the gap only moves
    forward by construction.
  - FU-6 (functional): `workspace-csrf.spec.ts` should cover "change password, then generate recovery
    codes without reloading".
