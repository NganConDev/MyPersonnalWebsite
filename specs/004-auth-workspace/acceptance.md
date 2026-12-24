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

## T092 Full gate run (2026-12-24, tree 44cb57b plus the fixes recorded below)

**Result: green; T092 ticked.** Every `make check` step passes. The full e2e suite passes after one test fix. The public visual references were regenerated with approval (D-092-1, D-092-2) and passed two separate passes, 89 of 89 at 0 diffs; one environmental launch crash in pass 1 was rerun once on its own (D-092-4). The workspace visual references pass 56 of 56 after the shared repaint refactor.

Environment: everything ran by hand. `make check` and `make test` default to the owner's stack (port 5432), so neither target was used. Database steps ran against the isolated stack `personal004t`: DB 127.0.0.1:5433, HTTP 8082, web image sha256:4283bd15d63b, API image sha256:cafe3bd72fa2. Logs are in the QA scratchpad (`gates/NN-*.log`).

### make check steps

| # | Command | Result |
| - | ------- | ------ |
| 1 | `pnpm format:check` | Before 44cb57b: exit 1. All 1,260 flagged files were under `.worktrees/` (nested checkouts excluded by git, not by Prettier). After 44cb57b (adds `.worktrees/` to .prettierignore): exit 0, "All matched files use Prettier code style!" |
| 2 | `cd apps/api && cargo fmt --check` | exit 0 |
| 3 | `SQLX_OFFLINE=true cargo clippy --all-targets -- -D warnings` | exit 0 |
| 4 | `cargo test` (DATABASE_URL at 5433, admin URL, `scripts/psql-shim` on PATH) | exit 0, **178 passed, 0 failed, 0 ignored** |
| 5 | `cargo sqlx prepare --check -- --all-targets` (5433) | exit 0 |
| 6 | `pnpm --filter web lint` (`--max-warnings 0`) | exit 0 |
| 7 | `pnpm -r typecheck` | exit 0 (api-client, e2e, web) |
| 8 | `pnpm --filter @platform/api-client test` | exit 0, fail 0 |
| 9 | `pnpm --filter web test` | exit 0, fail 0 |
| 10 | `pnpm --filter web content:check`, `brand:check`, `icons:check` | exit 0; content 0 errors and 0 notes in all three groups; "brand: outputs match the approved source"; "icons: paths.json and LUCIDE-LICENSE match the inventory" |
| 11 | `make contract-check` | exit 0; no drift in packages/api-client |
| 12 | `make audit` | exit 0; cargo deny "advisories ok, bans ok, licenses ok, sources ok"; pnpm audit "No known vulnerabilities found" |
| 13 | `make secrets` | First run: exit 2, 273 commits, 2 findings: the disposable e2e password in `apps/api/tests/identity_security_fixes.rs:309` (34c76e0), and a 005-only platform-name list in `Fields.tsx:275` (c3477d1, not in 004). The lead allowlisted both by exact fingerprint. On the next run, the allowlist comment matched the rule itself (1 finding), so the lead amended the comment (now 44cb57b). Final: exit 0, **277 commits scanned, no leaks found** |
| 14 | `make ci-lint` | exit 0 (actionlint; script tests fail 0) |
| 15 | `make compose-check` | exit 0, "compose exposure: ok" ×3, "compose exposure tests: ok" |
| 16 | `make web-env-check` | exit 0, "web env: no database variables" |

### End-to-end suite on personal004t

`cd e2e && E2E_OWNER_RESET=1 E2E_BASE_URL=http://localhost:8082 PW_CHANNEL=chrome pnpm exec playwright test`, with the personal004t environment exported (02:50–03:16 UTC):
**162 passed, 1 failed, 166 skipped (26.1m).**

- **Failed:** `design-system.spec.ts:207` "primitives have usable states, actions and cues". Strict-mode violation: `getByText('Warning', { exact: true })` in the components section matched the status cue `<strong class="warning">` and also the new `<code>Warning</code>` in the icon inventory. 0d7ea0c (004 T001–T005) added that workspace icon to the inventory. This is a test defect, not a product bug. Fix: the loop checks the same three cue labels inside `.feedback`, the element that renders the status cues; nothing is removed or relaxed. After the fix: that test 1 passed; `design-system.spec.ts` 19 passed (1.1m).
- **Skipped by design (opt-in or production-only):**
  - visual suites: workspace-visual 57, portfolio-visual 64, design-system-visual 25
  - production-only: headers 7, portfolio-seo 2
  - explicit measurements: design-system-performance 1 (`DESIGN_PERF=1`) and workspace-perf 1 (T091, recorded above)
  - workspace-overview 9 (needs `E2E_STATES=1`)
- **workspace-overview with states:** `E2E_OWNER_RESET=1 E2E_STATES=1 … playwright test workspace-overview` gave **9 passed (20.3s)**.
- workspace-csrf, including FU-6, passed within the full run.
- The workspace visual references passed twice at T087 (56/56 at 0 diffs). After the repaint helper moved to `support.ts` (below), a fresh host setup (1 passed) and one container pass gave **56 passed, 1 skipped (1.6m), 0 diffs, no crash**; no workspace reference changed.

### Public visual references (pinned container)

Runner: pinned Playwright image, network `personal004t_edge`, port 8082 forwarded to caddy, `DESIGN_VISUAL=1 APP_ENV=development`, `playwright test design-system-visual portfolio-visual`.

**First run against the committed references** (`--update-snapshots=none`): **80 failed, 9 passed (4.3m)**. 78 were screenshot diffs, 2 were Chromium launch crashes (`en-dark-dark-390`, `home-vi-light-390`). A targeted rerun of those two (`-g`, `--update-snapshots=none`) didn't crash, and both failed on the same diffs as their neighbours.

Before regeneration, a script compared every pixel of every failing image with its reference, any channel counting as a difference.

- **D-092-1 portfolio header mark (approved; 56 references changed; the 8 résumé pages have no header and pass).**
  - Cause: ba5de54, the fix for D-087-4, changed the public layout's srcSet from `mark-56.png 2x, …` to `mark-28.png 1x, …`. At DPR 1 Chromium now draws the 28-px file instead of downscaling the 56-px file. That is the intended effect.
  - Mark box per width (approved): 1440: x 108–176, y 21–48; 390: x 16–84, y 20–47. The mark sits one row lower at 1440. The box first reported, "y 20–47" for both widths, was a reporting error, and the script caught it.
  - Result: 55 of 56 images differ only inside that box (1,456–1,470 px each, max delta 25–31). `case-study-vi-light-390` also differed in 33 px (delta ≤2) at the top and bottom rounded corners of the "Sample dashboard" figure (y 1500–1503, 1721–1724). That is first-raster anti-aliasing variance (as in D-087-5) and is unrelated to the mark. The repaint below addresses it.
- **D-092-2 design-system specimen (approved; 24 references changed).**
  - The icon inventory specimen now lists the 004 workspace icons (Overview … Info), added by 0d7ea0c and 5aadb21.
  - Result: on all 24 images, every row above the specimen is byte-identical (en 1440: rows 0–5058; vi 1440: 0–4999; en 390: 0–5113; vi 390: 0–5129), and so is the footer after it (45/158/127 rows). Only the specimen band grew: about 430 px at 1440 and 775 px at 390.
  - **These references were stale from 0d7ea0c (2026-12-22 15:13 +0700) until this regeneration.** design-system-visual is opt-in, so no gate run between then and now exercised it.
  - Correction notes: none needed on this branch. The only green record, `specs/003a-brand-and-icons/acceptance.md` ("design-system-visual (Feature 002): 25 of 25 match"), was written at aa94a4d (12:02 +0700, an ancestor of 0d7ea0c) and was true when recorded. No 004 record claimed design-system-visual green. Not searched: feat/005 and nested worktrees.
- **Capture method (approved, b3).** The D-087-5 forced full repaint moved unchanged from `workspace-visual.spec.ts` into `forceRepaint(page)` in `e2e/tests/support.ts`. All three visual specs now call it just before every screenshot: workspace 1 call, portfolio 1, design-system 4. Each spec header records this. It changes capture only, not product rendering, and thresholds stay at 0.

**Regeneration** (`--update-snapshots=changed`): 89 passed (3.7m), no crash. It rewrote exactly 80 references: 56 portfolio and 24 design-system. None of the résumé pages or the 3 stress captures changed. The same script, run on new versus committed references, gave the same result as above. Reviewed: header crops at 1440 and 390, the case-study figure corners, and the vi-dark-1440 specimen with its footer.

**Verification** (`--update-snapshots=none`, unchanged references, no retries):

| Pass | Result |
| ---- | ------ |
| 1 | 88 passed at 0 diffs, 1 failed: `portfolio-visual not-found-vi-light-390` crashed at launch (D-092-4) after 80 ms, before any page loaded, so no comparison ran. As approved, only that test was rerun once (`-g not-found-vi-light-390`): **1 passed (8.1s)**, 0 diffs. Pass 1 total: **89 of 89 at 0 diffs** |
| 2 | **89 passed (2.2m)**, 0 diffs, no crash |

### D-092-4 Environmental Chromium launch crash (recorded, not fixed)

- **Signature:** `Received signal 11 SI_KERNEL`, "Possibly a General Protection Fault". Frame #0 is always `chrome-headless-shell+0x3ed3349`, often with #3 `+0x3586185`. Only the usual dbus/ALSA warnings come before it.
- **When:** inside `chromium.launch()`, before `newContext`, so no spec code (including `forceRepaint`) has run.
- **Rate:** 6 in 1,142 per-test launches across every container run with logs: 3 in T087 workspace runs before its commit, 2 in the first public run (before any spec change), 1 in public pass 1.
- **Environment:** native x86_64 host (no emulation); Docker VM linuxkit 6.4.16, 6 CPUs, 3.8 GiB. Chromium 161.0.8219.4 r1260 headless shell with `--single-process --no-zygote --disable-dev-shm-usage`.
- **Time-boxed launch-only test** (300 cycles of launch → newContext → newPage → close, no navigation, in the pinned container; host settings unchanged):

  | Flags | Startup crashes | Renderer crashed at `newPage` |
  | ----- | --------------- | ----------------------------- |
  | current: `--disable-dev-shm-usage --no-zygote --single-process` | 1 / 300 (frame `+0x3ed3349`) | 0 |
  | without `--single-process` | 0 | 283 / 300 |
  | `--renderer-process-limit=1` instead of `--single-process` | 0 | 287 / 300 |

  Without single-process mode the renderer fails to start on this host, as the specs' comment says. The current flags are the only working configuration, so the test was inconclusive and the flags are unchanged.
- **Rule applied:** a crashed test produced no evidence, so it doesn't count as a pass. Only that test is rerun, once, with `--update-snapshots=none`. Every reference must show 0 diffs in two separate passes, and a second crash in the targeted rerun stops the gate. The root cause inside Chromium is unknown.

### Stack side effect found during the run (D-092-3)

`degraded.spec.ts:37` runs `compose('up', '-d', '--wait', 'db')` through `support.ts`, which passes only `-f infra/compose.yaml`. The stack's `db` was created with `infra/compose.deps.yaml`, which publishes `127.0.0.1:${DB_PORT}:5432`. Because the configuration differs, `up` recreates the container without the published port; the named volume is kept. Plain `stop` and `start` (degraded.spec.ts:25 and 34, workspace-overview.spec.ts) don't recreate anything. Restored after the run with `docker compose --env-file .env -f infra/compose.yaml -f infra/compose.deps.yaml -f e2e/compose.states.yaml up -d --no-deps --wait db` (personal004t environment, `DB_PORT=5433`). Checks: ports `127.0.0.1:5433->5432`, volume `personal004t_db-data` kept, owner `e2e.owner` and 4 migrations present, `pg_isready -h 127.0.0.1 -p 5433` reports accepting connections, readiness 200. A separate follow-up commit fixes the spec.

### T089 re-check (DESIGN.md against the shipped pages)

Mechanical check only: all 49 icon names in the shipped inventory (`apps/web/src/features/design-system/icons/inventory.ts`) appear in DESIGN.md, which has an "Owner workspace: Modern SaaS Minimalism" section. The 56 workspace references reviewed at T087 match that direction. A full design review of DESIGN.md's prose against the pages is a ui-ux review and wasn't part of this gate run.
