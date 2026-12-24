# Security review: `fix/004-security-review` (77a755c..fc9ef17)

Reviewer: security-reviewer agent, 2026-12-24. This was a static read of `git diff 77a755c..HEAD` in
`.worktrees/004fix`, plus the unit tests listed below. I did not run Docker, e2e or the DB-backed integration
tests. No code was edited.

## Verdict: **merge-with-follow-ups**

None of the findings is Critical, High or Medium. Every fixed finding (F1, F2, F4, F5, F6, F8, F10, F11,
F13, F14, F15, F16) closes as described, and none of them adds a regression that matters for
security. The four follow-ups below are all Low or Info.

## Commands run

```
cd apps/api && CARGO_BUILD_JOBS=4 SQLX_OFFLINE=true cargo test --lib
  -> 66 passed (1 suite)
cd apps/api && CARGO_BUILD_JOBS=4 SQLX_OFFLINE=true cargo test --lib -- totp_key_id_fits \
   production_requires_an_https the_password_file_is_checked event_keys_fit
  -> 4 passed (config F8, config F15, cli F10, throttle key test)
```

I did not run the integration tests (`identity_security_fixes`, `identity_csrf`,
`identity_sessions`, `identity_throttle`, `timeout`, `migrations`) or `csrf-source.test.ts`.
They need the isolated DB, Node, or both.

## Per-finding check

| # | Closed? | Notes |
|---|---|---|
| F1 | **Yes** (with a residual, see FU-1) | `routes.rs:70-86`. Every path still returns `ApiError::Csrf`, because the cap only gates the event write. If the cap read fails (`Err`), the event is still recorded (fail-open logging), so a DB error cannot suppress it. The key is `src:evt:csrf:<addr>` from `extract::source_key(client.ip)`. `canonical()` (`extract.rs:57-62`) folds IPv4-mapped IPv6 to IPv4, so all IPv4 clients do **not** collapse into `::ffff:0:0/64`. IPv4 is per address and IPv6 per /64. The longest key, `src:evt:csrf:ffff:ffff:ffff:ffff::/64` (37 chars), fits the `scope_key` CHECK (`LIKE 'src:%'`, ≤64). An address can never start with `evt:`, so the keys cannot collide with `reserve_source` keys. `client.ip` takes XFF only from trusted proxies, so one source cannot pick another source's key. The only events a source can suppress are its own (and those of anyone sharing its IPv4 or /64). The upsert is atomic, and `LEAST(...,2147483646)+1` prevents integer overflow. The cleanup job (`jobs.rs:72-77`) removes the rows after 24 h. |
| F2 | **Yes** | All 6 Server Action call sites and all 5 route handlers now take the token from `field(form,'csrf',64)`. A missing or empty field gives `''`. `forward-core.ts:57` then omits the header, and Rust returns `MissingToken`, which is a 403. A wrong value fails `hash_presented` / `ct_eq`, which is `WrongToken`. The forwarder never copies an incoming `x-csrf-token`, so no path accepts a missing field. Every `<form action={…}>` in `AccountForms.tsx` and `EnrollFlow.tsx` renders the hidden input. If the enroll page has no session it renders `''`, which fails closed. `verifyEnrollment`'s automatic restart (`enroll-actions.ts:55`) reuses the submitted token, not one fetched by the server. The token is generated server-side when the page renders, which is the standard synchronizer pattern. |
| F4 | **Yes** | `sessions.rs:158-190`. `DELETE … RETURNING` inside one transaction runs at most once per row: if two uses race, only one gets the row, so the event is recorded once. If the event insert fails, the transaction rolls back and the row stays. A TOCTOU with `validate_and_touch` is harmless, because an expired row can never become valid again (touch requires validity). Revoked rows (`revoked_at IS NOT NULL`, including rotated ones) are excluded. No FK points at `sessions(id)`. `app_runtime` has DELETE on `sessions` (`20261222090000…sql:39`). The response is always 401 and the body is the same, so nothing leaks. Errors are logged by kind only. Account-gap events are capped per gap end (`first_for`), at most about 1 per minute (≈1,440/day) under a sustained attack. That limit is acceptable. |
| F5 | **Yes** | `routes.rs:1242-1246` now uses `.session(id)`. The ownership check is unchanged (the 404 comes first). |
| F6 | **Yes** (with a residual race, see FU-2) | `auth_challenges` has no kind column. Its only kind is the pre-auth sign-in challenge (code step and recovery-code step). `cancel_all` sets `consumed_at`. `find` then reports the challenge as `usable=false`, and `reserve` and `consume` both require `consumed_at IS NULL`. It runs inside the password-change transaction (`routes.rs:1710`) and the replacement transaction (`routes.rs:1075-1078`). The operator reset already cancelled challenges (`cli.rs`). |
| F8 | **Yes** | `config.rs:249`: ≤32 printable characters, matching the column CHECK. Unit test passes. |
| F10 | **Yes** | `cli.rs:112-138`. `open(O_NOFOLLOW|O_NONBLOCK)`, then `fstat` on the handle, then a read from the same handle. `libc` supplies constants only. `Cargo.toml:12` sets `unsafe_code = "forbid"` and the crate builds, so no `unsafe` was added. `O_NONBLOCK` stops a FIFO from blocking before the type check. On regular files it has no effect. The read is capped at 64 KiB, and an oversized password is then rejected by policy. Unit test passes. See Info I-2 for limits. |
| F11 | **Yes** | Both ignore files now exclude `**/.env`, `**/.env.*` and `**/.local/`. In the root file, `!**/.env.example` comes after the exclusions, as required. |
| F13 | **Yes** | Docs only. |
| F14 | **Yes** | `lib.rs:69-77`. Axum applies `.layer` calls inside-out. Effective order, outermost first: request_id → trace → no_store → timeout → routes. `timeout.rs::auth_timeouts_are_no_store` exercises it through `api::layers`. |
| F15 | **Yes** | `config.rs:264-269,370-382`. `is_origin` (`config.rs:357-367`) runs first and allows only `[A-Za-z0-9-.:[]]`, so `@`, `/`, `?` and `#` are rejected. `http://127.0.0.1@evil` and `http://localhost@evil.com` fail `is_origin`. `http://localhost.evil.com` and `http://127.0.0.1.evil.com` fail the host match. `HTTP://…` and `http://LOCALHOST` are refused, which fails closed. The odd values that do pass, `http://localhost:8080:x` and `http://[::1]x`, are operator configuration. They can never equal a browser `Origin` byte for byte, so every unsafe request would be refused (fail closed). This is not abusable. See I-3. |
| F16 | **Yes** | `routes.rs:574-585`. The account is reserved before `challenge::reserve`, so a gap refusal (429) no longer spends a challenge attempt. If `challenge::reserve` loses a race after the account `Go`, one account gap is spent with no failure recorded. That is negligible and fits the accepted R6 lockout trade-off. |
| Migration | **Safe** | `20261222100200_identity_owner_fk_indexes.sql` contains two plain `CREATE INDEX` statements on tiny tables, run in the migration transaction as `app_migrator`, which owns the tables. They take a brief SHARE lock and are fine on a populated DB, including `personal002`. Neither index name exists anywhere else, including the 005 migrations. Version ordering: 20261222100200 sorts after the 004 migrations and before 005's `2026122409xxxx`. On a DB that already applied 005's migrations, sqlx's `Migrator::run` still applies the lower, unapplied version. sqlx does not enforce ordering, and the two have no dependency. `schema_state` compares sets, so readiness goes `Pending` until `api migrate` runs, as intended. |
| Modified tests | **Not weakened beyond intent** | `identity_csrf.rs`: 7→1 events (the intended F1 change). The "nothing reserved" assertion now excludes only `src:evt:%`, so source and account reservations are still asserted to be 0. `identity_sessions.rs`: the old check ("row still exists and is still past expiry") became "no row with a future expiry", now for **both** idle and absolute (previously idle only), plus a follow-up 401. That still catches any revival or extension. The "revoked row keeps `revoked_at`" check is unchanged. `identity_throttle.rs`: still exactly 1 `scope=source` event per window. Only the new account-scope events are excluded, and they are tested separately in `identity_security_fixes.rs`. |

## Follow-ups (none block the merge)

### FU-1 (Low, confirmed by reading): the F1 cap applies per /64, so a large IPv6 block can still flood the log
- **Where**: `apps/api/src/features/identity/routes.rs:71-72`
- **Scenario**: an attacker with a /48 (free from tunnel brokers) rotates through its 65,536 /64s. Each /64 writes one `csrf_rejected` per 15 minutes, which comes to about 6.3 M events a day in the append-only log. That is if the site is reachable over IPv6. This is much better than before (one event per request), but it has no global limit. `reserve_source` has the same per-/64 property, but its events are already capped to one per window per source.
- **Fix**: add a second, global cap key (for example `src:evt:csrf:all`, N events per window), and record only when both caps allow it. Optionally record one summary event ("csrf refusals suppressed") per window.

### FU-2 (Low, plausible): a challenge can still be minted with the old password during a password change
- **Where**: `routes.rs` sign-in. The password hash is read at `reserve_account` (about line 368), verified with Argon2 (about 378), and then `challenge::create` runs at about 440 without re-checking. `change_password` cancels challenges at `routes.rs:1710`.
- **Scenario**: an attacker with the old password starts a sign-in. While Argon2 runs (up to about 2 s with the queue), the owner's password change commits and cancels all challenges. The attacker's request then inserts a fresh challenge that the cancel never saw. The second factor is still required, so the impact is low. The same race exists for `owner reset` (it predates this branch).
- **Fix**: create the challenge conditionally. For example, `INSERT … SELECT … WHERE EXISTS (SELECT 1 FROM owner WHERE password_hash = $verified_hash)`, or compare a `credentials_changed_at`/generation column read at reservation.

### FU-3 (Info): F4 adds a transaction to every request that carries an invalid session cookie
- **Where**: `extract.rs:320-333`, `sessions.rs:168-190`
- Any well-formed but unknown cookie now costs BEGIN + DELETE (index lookup) + COMMIT on top of the failed UPDATE. These endpoints have no throttle, so this is a small amplification. It is cheap (a unique-index probe), but a single-statement CTE (`WITH d AS (DELETE … RETURNING id) INSERT INTO security_events … SELECT … FROM d`) would avoid the extra round trips.

### FU-4 (Info): CSRF caps are shared across the sign-in and code steps
- `refuse_csrf` at `routes.rs:561` (code step, which needs a valid challenge) uses the same `src:evt:csrf:<addr>` key as the unauthenticated sign-in path. A source can pre-spend its own window with an anonymous bad POST, which hides its later code-step CSRF refusal. It can only hide its own events. If you want the code-step refusal always visible, use a separate `kind` (`csrf2`).

## Info notes
- **I-1**: the account gap event (`first_for`) uses `window_start` = the wait's end (a future time). The cleanup job deletes it 24 h after that, and `owner reset --throttle` clears it. This is consistent.
- **I-2 (F10 limits)**: `O_NOFOLLOW` covers only the last path component, so symlinked parent directories are still followed. File ownership (`st_uid`) is not checked. An operator running the CLI as root on a file in a shared, writable directory would still accept a 0600 file owned by another user. Getting `geteuid` needs `unsafe` with `libc` (forbidden), so this stays as is unless `rustix` is adopted. The documentation should say to use a private directory.
- **I-3 (F15)**: the loopback exception is fine because `SITE_ORIGIN` is trusted configuration and an odd value fails closed. If stricter parsing is ever wanted, compare the whole origin against `^http://(localhost|127\.0\.0\.1|\[::1\])(:\d{1,5})?$`.
- **F2 functional note (not security)**: password change and reauthentication rotate the session, so the CSRF token in the page changes. Setting cookies in a Server Action refreshes the route in Next.js, so the forms should get the new token. `e2e/tests/workspace-csrf.spec.ts` should cover "change password, then regenerate codes without a reload". Not verified here.

## Still open (unchanged, owner decisions)
F3, F7, F9, F12, as listed in `security-fixes.md`.

---

## Addendum: commit 0061b9d `fix(004): concurrent correct sign-ins no longer get 429`

Verdict for this commit: **sound, and the overall verdict for the branch stays merge-with-follow-ups.**

Commands:
```
cd apps/api && CARGO_BUILD_JOBS=4 SQLX_OFFLINE=true cargo test --lib                     -> 66 passed
cd apps/api && CARGO_BUILD_JOBS=4 SQLX_OFFLINE=true cargo test --no-run --test identity_throttle -> builds (offline .sqlx metadata is consistent)
```
I did not run the DB-backed tests myself (`concurrent_reservations_with_no_gap_owed_all_go_ahead`,
`the_account_gap_is_reserved_atomically_and_returns_retry_after`). The lead reports that the second one passes.

### The gap can't be bypassed (≥5 failures)
`owner.rs` `reserve()` is a single `UPDATE … WHERE next_attempt_at <= clock_timestamp() … SET next_attempt_at = clock_timestamp() + gap`.
Under READ COMMITTED, a concurrent reservation waits on the row lock. It then re-evaluates the WHERE against the
winner's committed `next_attempt_at = T1 + gap`, where gap ≥ 1 s whenever `failed_attempts ≥ 5`. Its own `clock_timestamp()` is `T1 + ε`, with
ε being the lock wait, which is far smaller than 1 s. So the predicate is false and it gets `Wait`. Exactly one attempt is evaluated per gap. The only way a waiter wins is if
its real clock has passed the end of the gap, and that attempt is legitimate. The ceiling (`ceiling_until <= clock_timestamp()`) is
likewise compared to real time, and a ceiling of 15 min can't be skipped by ms-scale skew. The `clock_timestamp()` calls in one statement return
slightly different values, but they differ by microseconds and never cross a gap boundary.

### The new behaviour inside the zero-gap zone (Info, intended)
With `failed_attempts ≤ 4`, concurrent reservations now **all** go ahead. Before, they mostly got a 429 because of the `now()` bug. So an
attacker gets a burst of parallel password evaluations once the count is reset, which happens after a success or after 24 h of quiet. Until four
recorded failures switch the gap on, every reservation that is in flight gets evaluated. The burst is bounded by the hasher (2 permits, 503 after a 2 s
queue, and a 503 records no failure), by the per-source limit (10 per 15 min), and by the TOTP step that still has to follow. In practice that is
around ten extra guesses per reset window. This matches the documented design (no gap is owed below 5 failures), so I'm not counting it as a finding.
It is still worth a sentence in R6 "Honest limits".

### Mixing `clock_timestamp()` in reserve with `now()` in `record_failure()`
- `record_failure` is called through `fail()` on `&state.pool` (`routes.rs:166`) in **autocommit**, so its `now()` is the start of the
  statement, not the start of an older transaction. The skew is at most the statement's own row-lock wait (milliseconds).
- `next_attempt_at` set by a failure is `now() + gap(n+1)`. The matching reservation set `clock_timestamp() + gap(n)` earlier. Because
  `gap(n+1) ≥ gap(n)` and the failure happens after the Argon2 work, the value normally only moves forward. A gap is never reset to the past or skipped.
- Edge case: a failure statement starts at `t`, waits on the lock held by a reservation at `c > t`, and then overwrites with `t + gap`. That can
  only shorten the gap by `c − t`, the lock wait, in milliseconds. It can only matter at the 60 s cap, where `gap(n+1) = gap(n)`. Below the cap the doubling covers it. The same ms-scale
  shortening already existed between two concurrent `record_failure` calls. It is not exploitable: the attacker gains milliseconds per minute.
- The 24-hour reset checks (`next_attempt_at < now()/clock_timestamp() - 24h`) can disagree only within milliseconds of the 24 h boundary, which
  doesn't matter.
- **Optional hardening (Info)**: use `clock_timestamp()` in `record_failure` too, or `GREATEST(next_attempt_at, now() + gap)`, so the gap
  is monotonic by construction rather than by argument.

### The new test
`concurrent_reservations_with_no_gap_owed_all_go_ahead` makes the race happen on purpose: an admin transaction holds `FOR UPDATE`, 4 waiters queue,
the holder commits `next_attempt_at = clock_timestamp()`, and every waiter must get `Go`. This reproduces the bug as described. It does not weaken
or replace the gap test. The gap test still asserts exactly one evaluation out of 5 concurrent attempts at `failed_attempts = 8`.
