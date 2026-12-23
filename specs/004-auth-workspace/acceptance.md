# Feature 004 acceptance evidence

Results recorded by the agent. The owner-gated items (G001–G005) are not recorded here yet.

## T091 Performance: p95 under the R16 workload

**Result: pass. Every p95 is within its target in two consecutive runs on the merged tree
(628235b). The defect found during measurement (D-091-1, below) is fixed.**

### Method

- Spec: `e2e/tests/workspace-perf.spec.ts` (opt-in, resets the e2e owner, isolated stack only).
- Workload (research.md R16):
  - 1 owner, enrolled through the API;
  - 20 live sessions (the test's own plus 19 seeded);
  - 50,000 security events (seeded);
  - at most 5 concurrent requests.
- Each sample is the wall time of one HTTP request, measured by the client on the host, through
  Caddy (`http://localhost:8082/api/v1`). The run warms up with 50 session reads and 400
  event-page reads, which walk the cursor 20,000 events deep.
- Session-checked reads: 500 (`/auth/session`) or 300 (others) requests at each concurrency,
  1 and 5.
- Argon2:
  - Password step: 12 batches of 5 concurrent requests (60 samples). The per-source throttle
    (10 per 15 min) is cleared between batches, on the test database only.
  - Reauthentication (Argon2 + TOTP): 6 requests, one per TOTP step.
- p95 is the nearest-rank value: sorted samples, index ⌈0.95·n⌉−1. The spec fails if any p95
  reaches its target.

### Environment

- Host: Intel Core i5-1038NG7 (4 cores, 8 threads), 16 GB RAM, macOS 13. Docker VM: 6 CPUs, 3.8 GiB.
  Other Compose stacks (personal002, platform, t177) were running. Load average was about 10–12
  during the runs.
- Stack: Compose project `personal004t`, images `platform-api:ui004` (sha256:cafe3bd72fa2) and
  `platform-web:ui004` (sha256:02c80028e7d1), built from feat/004-auth-workspace at 628235b
  (security fixes and the D-091-1 fix merged), `postgres:18.7-bookworm`. The `api` runs in
  development mode.
- Argon2id parameters are the production values (`password.rs`: m = 19 MiB, t = 2, p = 1).
- Command, from `e2e/`, with the personal004t variables exported
  (`COMPOSE_PROJECT_NAME=personal004t HTTP_PORT=8082 SITE_ADDRESS=http://localhost:8082
  SITE_ORIGIN=http://localhost:8082 GIT_SHA=ui004 EDGE_SUBNET=172.31.242.0/24 DB_PORT=5433`):

  ```sh
  E2E_OWNER_RESET=1 WORKSPACE_PERF=1 E2E_BASE_URL=http://localhost:8082 PW_CHANNEL=chrome \
    pnpm exec playwright test workspace-perf
  ```

### Numbers (2026-12-23, run A 22:00 UTC `1 passed (2.7m)`, run B 22:03 UTC `1 passed (3.0m)`; ms)

| Endpoint | Concurrency | n | p50 (A / B) | p95 (A / B) | max (A / B) | Target (p95) |
| --- | --- | --- | --- | --- | --- | --- |
| GET /auth/session | 1 | 500 | 6.4 / 6.1 | 9.6 / 13.1 | 17.5 / 34.2 | < 200 |
| GET /owner/account | 1 | 300 | 7.3 / 5.9 | 10.5 / 8.5 | 27.7 / 15.6 | < 200 |
| GET /owner/sessions | 1 | 300 | 8.0 / 6.5 | 11.8 / 10.2 | 17.0 / 140.9 | < 200 |
| GET /owner/security-events (newest page) | 1 | 300 | 9.7 / 6.1 | 18.3 / 8.3 | 36.9 / 14.7 | < 200 |
| GET /owner/security-events (20,000 deep) | 1 | 300 | 8.7 / 5.8 | 21.4 / 8.8 | 42.8 / 27.6 | < 200 |
| GET /auth/session | 5 | 500 | 10.5 / 8.0 | 19.8 / 12.1 | 28.9 / 18.9 | < 200 |
| GET /owner/account | 5 | 300 | 10.9 / 8.1 | 16.5 / 11.6 | 22.5 / 20.1 | < 200 |
| GET /owner/sessions | 5 | 300 | 11.6 / 9.7 | 18.1 / 14.7 | 59.8 / 23.8 | < 200 |
| GET /owner/security-events (newest page) | 5 | 300 | 11.9 / 10.3 | 20.3 / 15.8 | 43.3 / 23.1 | < 200 |
| GET /owner/security-events (20,000 deep) | 5 | 300 | 13.2 / 9.1 | 22.1 / 14.9 | 40.5 / 28.0 | < 200 |
| POST /auth/sign-in (Argon2) | 5 | 60 | 82.1 / 73.7 | 176.6 / 131.5 | 199.2 / 151.4 | < 800 |
| POST /auth/reauthenticate (Argon2 + TOTP) | 1 | 6 | 84.8 / 58.1 | 141.4 / 60.3 | 141.4 / 60.3 | < 800 |

Notes:

- No 429 and no failed request in either run. Every sample had the expected status.
- At 5 concurrent requests the password-step times include queueing behind the Argon2 semaphore.
- The reauthentication sample is small (6), because a TOTP step cannot be reused.
- The recovery-code sign-in was not measured separately. It uses the same Argon2 verify behind
  the same semaphore as the password step.
- The earlier measurement on the pre-fix image (77a755c, 21:44 UTC) was also within target. It
  gave a sign-in p95 of 573 ms at c5, and its reads ranged 8.4–21.7 ms. It is superseded by the
  runs above.

### Defect D-091-1 (fixed): concurrent valid sign-ins could be refused with 429

- **Seen:** runs 2 and 3 of 4 failed in the first Argon2 batch with `429 rate-limited`,
  `Retry-After: 1`. The password was correct, `owner.failed_attempts = 0`, `ceiling_until` was
  NULL and the source counter was at 5 of 10. Run 1 failed earlier, on a test bug (fixed: the
  spec now reads the enrollment session's CSRF token from `GET /auth/session`, as the contract
  says). A standalone script with 5 concurrent valid sign-ins after a throttle reset gave a 429
  in 1 of 3 rounds.
- **Cause:** `owner::reserve` (`apps/api/src/features/identity/owner.rs`) sets
  `next_attempt_at = now()` when no gap is owed, then requires `next_attempt_at <= now()`. In
  Postgres, `now()` is each transaction's start time. A transaction that started first but
  waited for the row lock compares against the later timestamp, finds no row and returns
  `Wait` (at least 1 s).
- **Status:** fixed in 0061b9d (`reserve()` compares with `clock_timestamp()`, with a
  deterministic regression test), merged in 5612064. Both runs above had no 429. The spec was
  not weakened: no lower concurrency, and no retry on 429.
