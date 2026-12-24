# Feature 004 acceptance evidence

Results recorded by the agent. The owner-gated items (G001–G005) are not recorded here yet.

## T087 Visual references for every workspace page

**Result: pass. All 56 references (7 pages × EN/VI × Light/Dark × 390/1440) matched in two
consecutive full passes, at threshold 0 with zero allowed pixels. Public references and Lighthouse
budgets are unchanged.**

### Method and environment

- Spec: `e2e/tests/workspace-visual.spec.ts`, using the Feature 002 screenshot profile.
  - Pinned image `mcr.microsoft.com/playwright@sha256:6e51ecaf…`, Chromium 161.0.8219.4 r1260,
    amd64, `fonts.conf`.
  - Comparison: `threshold: 0`, `maxDiffPixels: 0`.
  - Masks: only `time.ws-time` (live session and health times), each in a fixed-width box.
  - Reproduction and the 1-hour session window:
    `e2e/tests/workspace-visual.spec.ts-snapshots/README.md`.
- Stack: `personal004t`, web `platform-web:ui004` (sha256:4283bd15d63b), built from
  feat/004-auth-workspace at ba5de54 plus the uncommitted T087 web edits: the not-found `<main>`
  and the tz chip `nowrap`.
- Setup at 2026-12-24 02:33 UTC: `1 passed (34.6s)`.
- Regenerate (`--update-snapshots=changed`): `56 passed (1.9m)`, 26 rewritten. Every changed image
  was reviewed by sampling across pages, languages, modes and widths.
- Pass 1 (`--update-snapshots=none`): `56 passed (1.5m)`.
- Pass 2: `56 passed (1.9m)`. Both passes had 0 diffs.
- The brand mark is also checked functionally on every page:
  - visible and `complete`;
  - natural size 79×32 (auth card) or 59×24 (shell);
  - `currentSrc` is `mark-32.png` or `mark-24.png` at DPR 1;
  - rendered box, ±0.5 px: card 79×32 at 390 and 83.94×34 at 1440; shell header 54.08×22 at 390;
    rail 62.69×25.5 at 1440.

### What made the references unstable, and how each cause was resolved

- **D-087-1 (fixed in 6ba7071).** The overview's "or after N min idle" read 59 or 60. The API
  renews the idle expiry at most once a minute, and the page used `Math.round`. It now uses
  `Math.ceil`.
- **The screenshot CSS never applied (fixed in the spec).** Playwright's `stylePath` injects an
  inline `<style>`, which the page's CSP refuses silently. So the fixed-width mask boxes were not
  in effect. The CSS is now applied as a constructed stylesheet (`adoptedStyleSheets`), and the CSP
  stays as served.
- **D-087-2, logo varying between launches: resolved by D-087-4 (ba5de54, root cause).**
  - Symptom: 1,523–1,858 px diffs, ≤16 levels, inside the mark box only.
  - Hypotheses rejected:
    - non-integer scaling: it still varied at native 79×32;
    - capture-time style injection: rarer without it, but still seen;
    - GPU vs software raster: it still varied with `--disable-gpu`;
    - colour management: the PNGs are untagged RGBA, with no iCCP or gAMA chunk.
  - Root cause: the SSR preload `<link rel="preload" as="image" imageSrcSet="… 2x, … 3x">` had no
    1x candidate. At DPR 1 the browser preloaded the 2x file, and sometimes showed it downscaled.
    In 40 launches, 36 used `mark-32.png` (one pixel hash) and 4 used `mark-64.png` (the other
    hash); the hash matched the file exactly. The not-found page always showed the 2x file.
  - Fix: every density `srcSet` lists its 1x file explicitly, with a unit test (ba5de54). This
    also covers the public header.
- **Tolerance considered and withdrawn.** A per-pixel `threshold: 0.02` was tried and failed its
  own negative control on `overview-en-light-1440`:
  - a 1 px card shift was caught (12,163 px);
  - a one-digit change beside a masked time was caught (69 px);
  - a one-step token colour change (`--ds-light-muted` #4b5d78 → #4c5e79) **passed**.
  The tolerance was withdrawn, and the threshold stays 0.
- **D-087-5, card-edge anti-aliasing noise: resolved in the capture.**
  - Symptom: 43–48 px, 1–3 levels, only on anti-aliased rounded borders of `.ws-card`; mostly at
    1440, once at 390.
  - Over 20 launches, the full-page hash came out in 3 variants with identical geometry, and the
    rail mark was always the 1x file.
  - Attempts, 20 fresh launches each, unless noted:

    | Attempt | Variants | Outcome |
    | --- | --- | --- |
    | Baseline | 3 | — |
    | `--disable-gpu` | 3 | Rejected |
    | Viewport resized to full height, capture without `fullPage` | 3 | Rejected |
    | `contain: paint` on `.ws-main` | 2 | Rejected |
    | Whole-pixel geometry snap in `workspace.css` (`round(…, 1px)` on sidebar width and main padding) | 1/20 as a prototype; in the product, passes still failed (3, then 2) | Reverted |
    | **Forced full repaint before capture** (no-op layout toggle, then two animation frames) | **1/20 on overview vi/light/1440 and sessions vi/light/390** | **Adopted** |
    | Raster flags `--num-raster-threads=1 --disable-partial-raster`, without the repaint | 1/20 on both pages, same hashes | Not needed |

  - Conclusion: the first raster after load varies between launches (multi-threaded or partial
    raster). A full repaint before capture makes it deterministic. This changes the capture only,
    not the product rendering.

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
