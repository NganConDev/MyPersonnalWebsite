# Feature 004 acceptance evidence

Results recorded by the agent. The owner-gated items (G001–G005) are not recorded here yet.

## T091 Performance: p95 under the R16 workload

**Result: every p95 is within its target. One defect is open (D-091-1, below). It made 2 of 4
runs fail before the Argon2 measurements finished, so T091 must be re-run after the fix.**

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
  Other Compose stacks (personal002, platform, t177) were running. Load average was about 10–13
  during the run.
- Stack: Compose project `personal004t`, images `platform-api:ui004` (sha256:5da72789a4d3) and
  `platform-web:ui004`, `postgres:18.7-bookworm`. The images are built from feat/004-auth-workspace
  at 77a755c (0ab4012 changes only the web brand mark). The `api` runs in development mode.
- Argon2id parameters are the production values (`password.rs`: m = 19 MiB, t = 2, p = 1).
- Command, from `e2e/`, with the personal004t variables exported
  (`COMPOSE_PROJECT_NAME=personal004t HTTP_PORT=8082 SITE_ADDRESS=http://localhost:8082
  SITE_ORIGIN=http://localhost:8082 GIT_SHA=ui004 EDGE_SUBNET=172.31.242.0/24 DB_PORT=5433`):

  ```sh
  E2E_OWNER_RESET=1 WORKSPACE_PERF=1 E2E_BASE_URL=http://localhost:8082 PW_CHANNEL=chrome \
    pnpm exec playwright test workspace-perf
  ```

### Numbers (2026-12-23 21:44 UTC, `1 passed (2.8m)`; ms)

| Endpoint | Concurrency | n | p50 | p95 | max | Target (p95) |
| --- | --- | --- | --- | --- | --- | --- |
| GET /auth/session | 1 | 500 | 5.4 | 8.6 | 59.8 | < 200 |
| GET /owner/account | 1 | 300 | 5.8 | 8.4 | 44.5 | < 200 |
| GET /owner/sessions | 1 | 300 | 5.6 | 9.0 | 18.1 | < 200 |
| GET /owner/security-events (newest page) | 1 | 300 | 6.3 | 10.0 | 15.3 | < 200 |
| GET /owner/security-events (20,000 deep) | 1 | 300 | 7.1 | 11.3 | 220.9 | < 200 |
| GET /auth/session | 5 | 500 | 8.9 | 13.6 | 17.5 | < 200 |
| GET /owner/account | 5 | 300 | 8.5 | 13.0 | 39.3 | < 200 |
| GET /owner/sessions | 5 | 300 | 9.9 | 13.7 | 35.0 | < 200 |
| GET /owner/security-events (newest page) | 5 | 300 | 12.1 | 21.7 | 31.2 | < 200 |
| GET /owner/security-events (20,000 deep) | 5 | 300 | 11.2 | 15.7 | 22.3 | < 200 |
| POST /auth/sign-in (Argon2) | 5 | 60 | 107.1 | 573.0 | 943.1 | < 800 |
| POST /auth/reauthenticate (Argon2 + TOTP) | 1 | 6 | 118.2 | 183.4 | 183.4 | < 800 |

Notes:

- At 5 concurrent requests the password-step p95 (573 ms) includes queueing behind the Argon2
  semaphore. The single max of 943 ms is one sample in 60, on a loaded host.
- The reauthentication sample is small (6), because a TOTP step cannot be reused.
- The recovery-code sign-in was not measured separately. It uses the same Argon2 verify behind
  the same semaphore as the password step.

### Open defect D-091-1: concurrent valid sign-ins can be refused with 429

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
- **Status:** reported to the orchestrator for a backend fix with a regression test. The spec
  is not weakened: no lower concurrency, and no retry on 429. After the fix, re-run this section
  and replace the numbers.
