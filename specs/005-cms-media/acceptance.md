# Feature 005 acceptance record

## T043 — Performance under the R14 workload

**Result: every R14 target met, in one complete run.** SC-007 (public pages within 10% of 003)
is measured separately with the 003 Lighthouse script on the final web image; it is recorded in
its own section.

**Stack:** isolated `personal004t` (HTTP `127.0.0.1:8082`), `platform-api:85a4ce8` (2 GiB
`mem_limit`, `MEDIA_INGEST_PERMITS=2`), `platform-web:85a4ce8`, PostgreSQL 18.7, behind Caddy.
**Host:** macOS 13.7.5, Intel Core i5-1038NG7, Docker 24.0.6 (6 CPUs, 3.8 GiB VM). The load
generator ran on the same host: Node 24.24.0, Playwright 1.66.1.

```sh
cd e2e && E2E_OWNER_RESET=1 CMS_PERF=1 E2E_BASE_URL=http://localhost:8082 \
  COMPOSE_PROJECT_NAME=personal004t PW_CHANNEL=chrome pnpm exec playwright test cms-perf.spec.ts
```

`e2e/tests/cms-perf.spec.ts` resets the e2e owner and the content and seeds the fixtures. It
then builds the volume through the owner API and publishes everything. Next it runs the mix:
10 clients for 60 s, 80% public portfolio and project JSON reads, 15% owner list and get
(projects, media page of 50, one project), 5% owner saves (each client saves its own project).
After the mix it measures media bytes and the upload, in the same test.

**Volume** (counted in the database after the run; R14 asks for at least this):

| Profile | Experience | Education | Skill groups | Skills | Projects with case study | Media |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 30 | 10 | 15 | 160 | 50 (of 58) | 510 |

**Run of record:** 2026-12-24 09:14:54Z – 09:16:42Z, 1 passed (1.8 min).

| Measure | n | Concurrency | p50 | p95 | Max | Target (p95) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Public JSON reads (80%) | 13,029 | 10 | 33.5 ms | **74.1 ms** | 190.2 ms | < 200 ms |
| Owner list/get (15%) | 2,443 | 10 | 21.2 ms | **45.3 ms** | 753.6 ms | < 200 ms |
| Owner saves (5%) | 815 | 10 | 28.8 ms | **53.2 ms** | 788.7 ms | < 200 ms |
| Media variant bytes (≤ 500 KB) | 1,000 | 10 | 55.9 ms | **90.8 ms** | 149.6 ms | < 200 ms |
| Upload, 10.0 MiB JPEG | 10 | 2 | 2,929 ms | **4,748 ms** | 4,748 ms | < 5 s |

- **Upload margin is small.** The JPEG is 10,482,773 bytes of random noise, generated in the
  browser so that it cannot compress. With n = 10, the p95 is the slowest upload. The previous
  run, on slightly less volume, gave 3,400 ms. The two permits of `MEDIA_INGEST_PERMITS=2` bound
  the concurrency at 2. Re-measure on the production host before release.
- The owner maxima (≈ 750–790 ms) are single outliers during the mix; their p95 stays under 55 ms.

**Earlier runs, rerun because of test-harness defects (not product results):**

1. The bulk seeding of 496 media uploads hit R12's upload limit (60 per session per 10 minutes,
   429). The seeding now runs in batches of 50, clearing the throttle between batches (test
   database only, as T091 does for Argon2).
2. The project bookkeeping paired each project with the wrong body, because results return in
   completion order. A save sent another project's slug, and the API correctly answered 422
   `slug-taken`. Each project now keeps the index of its own body.
3. The generated JPEG was 8.0 MiB, under the test's 9 MiB floor for a 10 MB upload. The canvas
   is now larger.
4. The browser tab crashed while returning the 10 MB JPEG as a number array. It is now returned
   as a data URL, checked on its own first: 10,482,773 bytes, JPEG magic `ffd8ff`.
5. Complete and green, but the volume was under R14 (134 skills, 42 case-study projects). The
   generator now creates 13 × 12 skills and 48 projects. Run 6 above is the run of record.

Runs 3 and 4 measured the mix and media and met their targets (public p95 77.4 / 69.5 ms).
Neither measured the upload, so they are not evidence.

## SC-007 — Public pages against pre-005, same session

**Result: not met in this measurement.** At the per-route LCP p95, three routes are more than
10% slower than the pre-005 web measured alongside them: `/vi` +10.5%, `/vi/contact` +12.3% and
`/vi/projects/sample-platform` +30.3%. Every constitution budget still holds on every route.
The two larger excesses come from single slow runs in the first 005 pass. `/vi` is about 5%
slower in every pass. With n = 9 per side, p95 is the slowest run, so this is a small sample.
Re-measure on the final build before deciding.

**Why same session:** the 003 and 003A tables were measured on other days. Like for like, the
script ran in alternating passes against both stacks on the same host, one pass at a time,
2026-12-24 09:44–10:20Z:

`cms1 → base1 → cms2 → base2 → cms3 → base3`

```sh
node e2e/tests/portfolio-lighthouse.mjs http://localhost:8082 <out>   # 005 (cms)
node e2e/tests/portfolio-lighthouse.mjs http://localhost:8080 <out>   # pre-005 (base)
```

| | Pre-005 (base) | 005 (cms) |
| --- | --- | --- |
| Stack | `platform` on `http://localhost:8080` | `personal004t` on `http://localhost:8082` |
| Web | `platform-web:1643a53` (an ancestor of 005, file content), no memory limit | `platform-web:b51c68a`, `mem_limit` 1 GiB |
| API | `platform-api:1643a53` | `platform-api:85a4ce8`, content from the CMS (fixtures reseeded) |
| Build / mode | production build, `APP_ENV=development` | production build, `APP_ENV=test` |
| Edge | Caddy 2.11.9, http | Caddy 2.11.9, http, 005 routes and T046 body limits |

Both sides used the same settings and host: Lighthouse 13.9.1, Chrome 159, Node 24.24.0, mobile,
simulated throttling (150 ms RTT, 1,638.4 kbps, 4× CPU), a cold profile per run, 3 runs per
route per pass. That gives 9 runs per route per side. The host was the same macOS 13.7.5 Intel
machine.

LCP in ms over the 9 pooled runs (p95 = nearest rank, which is the slowest run):

| Route | p50 base | p50 005 | Δ | p95 base | p95 005 | Δ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| `/en` | 958 | 981 | +2.4% | 1,080 | 1,052 | −2.6% |
| `/en/about` | 953 | 963 | +1.0% | 982 | 986 | +0.4% |
| `/en/experience` | 963 | 957 | −0.6% | 986 | 990 | +0.4% |
| `/en/projects` | 959 | 972 | +1.4% | 979 | 1,018 | +4.0% |
| `/en/projects/sample-platform` | 958 | 979 | +2.2% | 1,049 | 1,058 | +0.9% |
| `/en/resume` | 941 | 981 | +4.3% | 987 | 1,054 | +6.8% |
| `/en/contact` | 955 | 1,007 | +5.4% | 999 | 1,089 | +9.0% |
| `/vi` | 951 | 1,015 | +6.7% | 983 | 1,086 | **+10.5%** |
| `/vi/about` | 964 | 1,006 | +4.4% | 995 | 1,083 | +8.8% |
| `/vi/experience` | 956 | 979 | +2.4% | 989 | 1,018 | +2.9% |
| `/vi/projects` | 953 | 984 | +3.3% | 998 | 1,076 | +7.8% |
| `/vi/projects/sample-platform` | 948 | 1,001 | +5.6% | 966 | 1,259 | **+30.3%** |
| `/vi/resume` | 950 | 965 | +1.6% | 1,011 | 1,058 | +4.6% |
| `/vi/contact` | 949 | 965 | +1.7% | 994 | 1,116 | **+12.3%** |

The runs behind the three excesses (LCP ms per run, in pass order):

- `/vi/projects/sample-platform`: cms1 1,231 / 1,259 / 1,025, then cms2 and cms3 all
  951–1,007. The base passes were 935–966.
- `/vi/contact`: one 1,116 in cms1. Every other run was 943–989, with base 936–994.
- `/vi`: cms 974–1,086 in every pass, base 942–983.

**Budgets:** every route meets constitution V on its median in every pass. Performance is 93
or higher, Accessibility, Best Practices and SEO are 100, LCP is at most 1,259 ms and CLS is 0.
One single run of `/vi/projects` scored Performance 88 (its pass median was 99).

**Caveats:**

- cms1 started right after a T041 run against the same stack.
- The 005 web runs with a 1 GiB memory limit, which the base does not have.
- Both effects are plausible contributors, but neither was isolated here.

### SC-007 re-measure protocol (fixed before the run)

This protocol was committed before any re-measure run, and its result is final, whichever way
it goes.

**Amendment, before any run:** the stack changed from 7aabcbd to 448c1a8. SC-007 must measure
the code that ships, and 448c1a8 is the web that ships: it adds frontend-005c's parallel fetch
(the project listing and the project read start together; the metadata and layout reads run in
parallel). Nothing else in the protocol changed.

1. **Stacks.** 005 is `personal004t` at `platform-api:448c1a8` and `platform-web:448c1a8`, on
   `http://localhost:8082`. The api image is the same as 7aabcbd: nothing under `apps/api` or
   `packages` changed between the two. The
   base is the `platform` stack at 1643a53, on `http://localhost:8080`, read-only (page GETs
   only).
2. **Content.** Before the warm-up, the 005 content is reset and reseeded with the fixture set,
   so that both sides render the same content. That is `seedFixtures()`, through
   `E2E_SEED_FIXTURES=1` global setup, with no test run.
3. **Quiet host.** Nothing else heavy runs during the measurement: no e2e suites, no cargo runs
   and no image builds.
4. **Same script and settings as the first measurement.** `node e2e/tests/portfolio-lighthouse.mjs
   <base url> <out>`: Lighthouse 13.9.1, mobile, simulated throttling (150 ms RTT,
   1,638.4 kbps, 4× CPU), a cold profile per run, 3 runs per route per pass.
5. **Warm-up.** One pass per side, in the order cms then base. It is discarded on both sides
   equally, to reach the steady state (production serves stale-while-revalidate). Its numbers
   are reported separately, as information only.
6. **Measured passes.** Five alternating pairs: cms → base, five times. That gives 15 runs per
   route per side.
7. **Metric.** Per route, LCP p95 by nearest rank of the 15 pooled runs (the 15th of 15, the
   slowest).
   - **Pass:** every route has 005 p95 ≤ 1.10 × base p95.
   - **Not met:** any route above 1.10 × base p95. In that case the product is fixed; the method
     is not argued.
8. **No reruns or exclusions.**
   - A pass that exits non-zero is reported as it is.
   - A run with an infrastructure error (a page that fails to load) makes the measurement
     invalid, and the whole protocol is repeated from step 2, with the reason recorded.
9. **What is recorded:**
   - the conditions table (images, limits, modes, edge, host, tool versions);
   - start and end times of every pass;
   - the per-route p50 and p95 table;
   - the raw JSON.

### SC-007 re-measure result (448c1a8): not met

Run by qa-004 under the protocol above, on 2026-12-24 from 10:31:54 to 11:34:37 UTC.

- **Stack:** api and web 448c1a8 on 8082, the pre-005 baseline 1643a53 on 8080, both on the same
  host.
- **Passes:** one warm-up pass per side, then cms → base ×5, all exiting 0. The timeline is in
  `evidence/sc007-remeasure/times.txt`.
- **Analysis:** qa-004 hit its usage limit as the last pass ended, so the orchestrator ran its
  `analyse.py` over the raw results, unchanged except the input path (`{n}.json` instead of
  `{n}/lighthouse.json`, for the flat evidence layout). Those are copied into
  `evidence/sc007-remeasure/`.

**Result: 13 of 14 routes within 10% at LCP p95 (nearest rank of 15); `/en/experience` is over,
so SC-007 is not met.**

| Route | base p50 | cms p50 | Δ p50 | base p95 | cms p95 | Δ p95 |
| --- | --- | --- | --- | --- | --- | --- |
| `/en/experience` (worst) | 949 | 951 | +0.2% | 984 | 1,119 | **+13.7%** |
| `/en` | 946 | 951 | +0.5% | 988 | 1,036 | +4.9% |
| `/en/about` | 944 | 964 | +2.1% | 955 | 1,012 | +6.0% |
| `/en/projects` | 943 | 958 | +1.6% | 966 | 1,036 | +7.2% |
| `/en/projects/sample-platform` | 949 | 966 | +1.8% | 1,221 | 1,180 | −3.4% |
| `/en/resume` | 942 | 950 | +0.8% | 1,082 | 995 | −8.0% |
| `/en/contact` | 954 | 953 | −0.1% | 977 | 984 | +0.7% |
| `/vi` | 947 | 952 | +0.5% | 992 | 992 | 0.0% |
| `/vi/about` | 944 | 951 | +0.7% | 966 | 965 | −0.1% |
| `/vi/experience` | 944 | 950 | +0.6% | 964 | 994 | +3.1% |
| `/vi/projects` | 941 | 953 | +1.3% | 963 | 981 | +1.9% |
| `/vi/projects/sample-platform` | 951 | 951 | 0.0% | 1,071 | 989 | −7.7% |
| `/vi/resume` | 940 | 950 | +1.1% | 992 | 987 | −0.5% |
| `/vi/contact` | 944 | 951 | +0.7% | 966 | 973 | +0.7% |

The three routes over the limit in the first measurement (dd0b718) are now within it:

| Route | First measurement | Re-measure |
| --- | --- | --- |
| `/vi` | +10.5% | 0.0% |
| `/vi/contact` | +12.3% | +0.7% |
| `/vi/projects/sample-platform` | +30.3% | −7.7% |

The warm-up pass (information only) had every route within 10%.

**About the failing route.** `/en/experience` runs on the cms side, in ms:

| Pass | Run 1 | Run 2 | Run 3 |
| --- | --- | --- | --- |
| cms1 | 940 | 942 | 951 |
| cms2 | 951 | 1,009 | 942 |
| cms3 | 985 | 948 | 952 |
| cms4 | 940 | **1,119** | 963 |
| cms5 | 987 | 948 | 959 |

- **Where the excess is:** one run in pass cms4. Every other run of that route is 940–1,009 ms,
  and the medians match (+0.2%).
- **cms4 was slower overall:** it took 6 min 22 s against about 5 min for every other pass, which
  points to load on the host during that pass. That is an indication, not proof; the protocol
  allows no exclusions, so the run counts.

**Departures from the quiet window, disclosed:**

- The orchestrator ran two short gitleaks scans at about 11:23 UTC, during base4 (11:18–11:24).
  That could only have slowed the **baseline**, which would favour a pass.
- It pushed two branches and opened two pull requests at 11:24–11:30, during cms5 and base5.
  These were network calls; GitHub CI runs remotely.
- No build or test suite ran locally.

**Status:** SC-007 is **not met** in this measurement, and the result is final under the protocol.
It is listed for the owner's G-gate review. The recommendation is to re-measure on the production
host (Feature 010), where the dedicated environment removes host-load noise. No product cause has been identified: the medians
are equal and only one run is slow. The route was not investigated further.

#### SC-007 re-measure: additions to the record (checked by qa-004)

**Attempt 1 (invalid; step 8).**

- The warm-up cms pass ran 10:29:40–10:29:48Z and exited 1: Lighthouse got 404 on `/en`.
- **Cause:** the reseed truncates content, and the web cached the empty state for one revalidate
  window. The readiness poll checked only `/en/projects/sample-platform`.
- On the repeat reseed (10:30:27–10:30:33Z), `/en` stayed non-200 for about 33 s.
- No measured pass ran. The logs are in `evidence/sc007-remeasure/invalid-1/`.

**Readiness gate added for attempt 2 (beyond step 2, disclosed).** Before the warm-up, all 14
measured routes had to return 200, and again 35 s later. The stack was ready at 10:31:43Z.

**Commits after 448c1a8.** The shipped web is 94d32e0. The visibility fixes 9cab5a8, 9fee9bc,
8ecc689, 63f90ea and a8724a0 change only owner workspace code:

- `portfolio-admin/{actions.ts, flow.ts, flow.test.ts, components/ItemEditor.tsx, api-contract.test.ts}`;
- `admin/components/PublishPanel.tsx`, `admin/publish.ts`, `admin/admin.test.ts`.

No public path changed since 448c1a8, so this result also stands for 94d32e0.

**Conditions (step 9).**

| Item | Value |
| --- | --- |
| 005 side | `platform-api:448c1a8` (17a695d898a4), `platform-web:448c1a8` (24e6bcedba72), web `mem_limit` 1 GiB, `APP_ENV=test`, Caddy 2.11.9 over http with the T046 request-body limits, port 8082 |
| Baseline | `platform-*:1643a53`, no memory limit, `APP_ENV=development`, port 8080 |
| Host | macOS 13.7.5, Intel i5-1038NG7, Docker 24.0.6 (VM: 6 CPUs, 3.8 GiB) |
| Tools | Lighthouse 13.9.1, Chrome 159, Node 24.24.0 |
| Content | fixture reseed: 10 projects, 4 media, 2 experience entries |

## T034 — Portfolio editor workflow (e2e)

**Result: pass.** `workspace-portfolio.spec.ts` passed 9/9 on 94d32e0 and **12/12 on web dcb6473**
(the final build).

```sh
cd e2e && E2E_OWNER_RESET=1 E2E_SEED_FIXTURES=1 E2E_BASE_URL=http://localhost:8082 \
  COMPOSE_PROJECT_NAME=personal004t PW_CHANNEL=chrome pnpm exec playwright test workspace-portfolio.spec.ts
```

**Covered:**

- a bilingual draft;
- a refused publish with its problem list;
- the draft preview;
- publishing to the public site;
- the two-tab conflict;
- slug redirects;
- the unsaved-changes guard;
- scheduled publishing;
- setting a published item private, which removes it from the site within 60 s (FR-005).

**On 94d32e0 (9/9):** this was the run after the visibility fix (9cab5a8, 9fee9bc). Before that
fix the visibility change was sent as POST against a PUT route (405) and failed silently. The
private test asserts the exact visible hint, "Published but private: this item is not on the
website." (d29d7fb).

**Added for T042 (12/12 on dcb6473):**

- **C9, at 320 and 1280 (1a86928):** after a refused publish, the "Publishing refused" summary
  is visible and focused. Below 64rem the panel is opened first.
- **The sticky action bar at 320 (05ea728):** on a long editor scrolled to mid-form, the bar is
  fully in view, its bottom edge is within 1 px of the viewport bottom, and Save is clickable.

**Caveat on C9:** these two tests were written after the defect was found, and they were never
run against a build that has the defect (33df4bd). The defect itself was shown with a host
probe: at 320, after a refused publish, `details.adm-panel-details` was closed, `.adm-summary`
was not visible, and nothing had focus. At 1280 the summary was open and focused. The tests have
only been seen passing, on the fixed builds (12af41b, then dcb6473).

## T041 — Accessibility (axe, WCAG 2.2 AA) on the content pages

**Result: pass.** 8 passed (8.9 min).

- **Stack:** `personal004t` with api and web 33df4bd (api 4d4f2e87ece4, web 4f087bd86e1c), on
  `http://localhost:8082`. The fixtures were reseeded first: 10 projects and 4 assets, shown on the
  public site after 115 ms.
- **Run:** host Chrome, ending 2026-12-24 14:03Z.
- **Coverage:** every workspace page and state in EN and VI, Light and Dark, at 320, 768 and
  1,280 px. That is the 004 pages plus the 005 content pages and states.
- **Picker tiles:** a new test per language pins the exact accessible names in the library picker
  (links) and in the editor's picker dialog (buttons) (13ff306).
  - An image without alt text: `Use <file> No alt text` / `Dùng <file> Chưa có văn bản thay thế`.
  - An image with alt text: `Use <file>` / `Dùng <file>`.

```sh
cd e2e && E2E_OWNER_RESET=1 E2E_SEED_FIXTURES=1 E2E_BASE_URL=http://localhost:8082 \
  COMPOSE_PROJECT_NAME=personal004t PW_CHANNEL=chrome pnpm exec playwright test workspace-a11y.spec.ts
```

**Product defects found by T041 and fixed before this run:**

- Filter links below the 24 px target size.
- An image-row overflow at 320 px in VI.
- Picker tiles whose `aria-label` left out the visible "No alt text" (WCAG 2.5.3).

**Method note: viewport-cut targets (f01a14e, accepted).** Before axe runs, the sweep scrolls to
the bottom of the page (the 004 approach for the sticky phone bar). On the taller VI media detail
page this leaves the Save button ("Lưu thay đổi") across the top edge of the viewport, at
y = −16.8. axe reads the cut-off part as covered: `partiallyObscured`, 146.5 × 16.8. The button
itself is 146.5 × 44. In EN it sits at y = 3.3 and passes.

T041's check now handles one case differently:

- **What changes:** a target-size node that the viewport edge cuts off is scrolled fully into
  view and measured again. It counts if it still fails there.
- **What stays the same:** every other rule and every target fully in view, exactly as before.
- **Shared code:** `support.ts` is unchanged.

The run lists every node the exception cleared (10800c3). There were exactly two, both this
button:

| Selector | Page | Language | Width | Before (axe) | In view |
| --- | --- | --- | ---: | --- | --- |
| `button[value="save"]` | `/workspace/media/{id}` (delete confirm open) | vi | 320 (light) | partiallyObscured 146.5 × 16.8 | 146.5 × 44.0 |
| `button[value="save"]` | `/workspace/media/{id}` (delete confirm open) | vi | 320 (dark) | partiallyObscured 146.5 × 16.8 | 146.5 × 44.0 |

**Environmental retry.** The previous full run (10800c3) ended with 4 passed, 1 failed and
3 did not run.

- **What failed:** VI enrollment. The recovery codes were not visible within 5 s of the code
  being submitted.
- **Why:** `POST /auth/totp/enrollment/verify` took **5,432 ms** at 13:53:44Z, against 361–796 ms
  for every other enrollment verify that day. The cause of the host slowdown was not identified.
- **What was done:** the timeout was not raised, and the run was repeated once in full (above).

## T025 — Media workflow on the final build

**Result: pass.** On 33df4bd, 10 passed (5.2 min).

- **What it covers:** upload, refusal, metadata stripping, alt text, public serving, PDF download
  and view, replace, the picker and delete.
- **Under T046 N2:** a file is served only while a published, public item uses it (85ac317).
  - **Image test:** checks that a published but unused photo has `publicUrl: null`, then shows
    the photo on a live project.
  - **PDF test:** puts the PDF on the published English résumé. Its view carries the résumé's
    name (`inline; filename=…; filename*=…`, as in 003 and T039; e6dba75).
- **Under N6:** no T025 URL uses a non-canonical résumé name. The URLs come from `publicUrl`.

## T042 — Visual references for the content pages and states

**Result: pass.** On web dcb6473 (2c82d68d8194) with api 4d4f2e87ece4: 300 references, and two
comparison passes of 300/300 with 0 diffs.

**Inventory:** 25 entries in EN/VI, Light/Dark, at 320/768/1280 (design §11). That is 300
references (`e2e/tests/cms-visual.spec.ts-snapshots/`, e938c59).

- **18 pages, captured full page:** hub, projects, project-editor, project-new, experience and
  its editor, education and its editor, skills and its editor, profile, contact, resume,
  preview (project), profile-preview, media, media image detail and media PDF detail.
- **7 states, captured as named crops** (the union of the listed elements' boxes):
  - omitted-language: `main h1`, `fieldset.pf-langs`, `.adm-omitted`;
  - validation-summary: `aside.adm-panel`;
  - changed-elsewhere: `main h1`, `.adm-conflict`, `fieldset.pf-langs`;
  - upload-refused: `form:has(input[type=file])`, `.adm-uploads`;
  - delete-refused: `section#delete`;
  - picker-dialog: `dialog[open]`;
  - scheduled: `aside.adm-panel`.
- **Size:** 26 MB in all. Pages are 23.7 MB; state crops are 2.7 MB (144–504 KB per state, 12
  files each). Captured as full pages, the states had come to 16.7 MB.

**Environment:**

- the pinned Playwright image `mcr.microsoft.com/playwright@sha256:6e51ecaf…`, with Chromium
  161.0.8219.4 (r1260), linux/amd64;
- `APP_ENV=development`, threshold 0, `maxDiffPixels` 0;
- animations disabled, caret hidden;
- `time.ws-time` masked.

**Method:**

- A setup pass on the host does the following:
  - seeds the fixtures;
  - adds three projects: one with Vietnamese omitted, one draft missing its Vietnamese summary,
    and one scheduled for 2030-01-01 09:00 UTC;
  - pins every time to 3 days back, each row on its own second in a stable order (746995e).
- The container pass only reads. The state actions never write: the refused publish, the
  conflict (a stale version, answered 409), the refused upload and the picker only opening.
- Crashes: 6 Chromium launch crashes in generation, 7 in pass 1 and 2 in pass 2. Each was rerun
  once as a target, and every rerun passed (D-092-4).

**Known limitations, recorded:**

- **The editor action bar is captured in place** (c9ad1bc). A screenshot-only rule in this suite
  only, `.ds .adm-actionbar { position: static; }`, draws the bar at the end of its form.
  - **Why:** at 320 the stuck bar wraps to two lines, and its second line sat on a fractional y
    that moved 1 px between runs. In contact-vi-light-320 the bar's top border (y 796–797) and
    status line were identical. Only the button row moved, its edges going from 844/887 to
    845/888, with diffs at y 844–900 on three pages.
  - **What the references no longer show:** the stuck placement.
  - **How it is still checked:** a functional test (05ea728). At 320, mid-form, the bar is fully
    in view, its bottom edge is within 1 px of the viewport bottom, and Save is clickable.
  - **Rejected alternative:** scrolling to the page end first (3633c78) moved every sticky
    element, and painted the header over the 320 upload crop. It was reverted.
- **The time mask covers some controls.** The 004 screenshot CSS shows `time.ws-time` in a fixed
  13.5rem masked box. Where space is tight, the box covers neighbouring controls, which are not
  checked visually at these widths:
  - "New project" on projects at 320;
  - the preview bar's EN/VI toggle and "Back to editor" at 768 and 1280;
  - the omit-language checkboxes in the editors at 320.

  The 004 approach was left unchanged.
- The picker crop masks only times inside the dialog (3633c78). The editor's masks behind the
  modal painted over it, and the dialog shows no times.

**Product defects found by T042 and fixed before the references:**

- **C9:** below 64rem, a refused publish left its summary inside the collapsed panel, hidden and
  not focused (12af41b). It is pinned by two tests in `workspace-portfolio.spec.ts` (1a86928):
  the summary must be visible and focused at 320 and 1280. That file passes 12/12 on dcb6473.
- **Section nav:** the links had no spacing ("BasicsCase studyLinks"). The same reset also took
  the gap from the filter rows (6a81e34).
- **Previews:** the project and profile previews had no content gutter (dcb6473).

**Run of record (T042):**

```sh
# setup on the host, then the pinned container (Feature 002 README pattern, port forward to caddy)
cd e2e && E2E_OWNER_RESET=1 CMS_VISUAL_SETUP=1 E2E_BASE_URL=http://localhost:8082 \
  COMPOSE_PROJECT_NAME=personal004t PW_CHANNEL=chrome pnpm exec playwright test cms-visual
docker run … -e CMS_VISUAL=1 -e APP_ENV=development playwright-pinned:1.66.1-6e51ecaf \
  … playwright test cms-visual --update-snapshots=none
```

| Run | Result |
| --- | --- |
| Generation (`missing`) | 294 written, 6 launch crashes; each rerun once: 6 written |
| Pass 1 (`none`) | 293 passed, 7 launch crashes; each rerun once: 7 passed, 0 diffs |
| Pass 2 (`none`) | 298 passed, 2 launch crashes; each rerun once: 2 passed, 0 diffs |

### T042 picker flake: a composited scroller's edge alpha (root cause and fix)

**Symptom.** In pass 2 of a 300-reference run on 9d493ee, `state-picker-dialog-vi-dark-320`
differed by 199 px: one column at x = 280 (the dialog's padding edge, just inside its 1 px
border), y 56–255, RGB identical, alpha 254 against 255. Pass 1 had matched.

**Before (d2de61a, pinned container, 1 worker):** the four picker-320 references at
`--repeat-each 30`: **91 passed, 29 failed of 120** (843 s, host load 7.6 → 50).

- 25 were that column, every one exactly 199 px. vi-dark had it in 16 of 26 captures; en-dark
  failed the other way round: 9 opaque captures against a reference that had the column.
- Two committed references had the column baked in: `state-picker-dialog-en-dark-320` and
  `state-picker-dialog-vi-light-320` (7e14d82), the only 2 of 420 references (300 cms, 64
  portfolio, 56 workspace) saved as RGBA. vi-light passed 30/30 because it caught the column every
  time; en-light passed 30/30 because it never did.
- 4 were a dead click: the dialog never opened (product bug, fixed in b2826f5; see below).

**Probe** (scratch spec, same browser, context and screenshot CSS; 11 clipped frames 0–4000 ms
after `showModal()`, 3 runs per variant, every thumbnail `complete` with `naturalWidth` 320):

| Variant at 320 | Frames with the column | RGB vs base |
| --- | --- | --- |
| base | 33/33, constant within each run | — |
| `scrollbar-width: none` | 33/33 | — |
| `overflow: clip` | 0/33 | 13,045 px differ (text anti-aliasing, max Δ105) |
| `overflow: hidden` | 0/33 | 13,045–13,081 px differ |

- At 320 the dialog overflows (`scrollHeight` 912 > `clientHeight` 866; `offsetWidth` −
  `clientWidth` = 2, the border, so no scrollbar takes space). At 768 it does not (684 = 684) and
  every frame is opaque.
- **It is not a scrollbar.** Playwright's headless launch already passes `--hide-scrollbars`; the
  column's 200 px length does not follow the scroll ratio (a thumb would be ~822 px); and hiding the
  scrollbar changes nothing.
- **It is not a fade.** The column is present from the first frame to the last, so no readiness
  wait can remove it. Whether a run gets alpha 254 or 255 is decided per run.
- **Cause:** a user-scrollable `<dialog>` gets a composited scrolling-contents layer, whose
  right-edge column comes out at alpha 254 in some runs. A dialog that is not a scroller
  (`overflow: clip`) is painted without that layer: no column, and its text is rasterised on the
  other path, hence the RGB change.

**Fix (screenshot environment only):** `SCREENSHOT_CSS` in `cms-visual.spec.ts` adds
`.ds .adm-dialog { overflow: clip; }`. No threshold, mask or retry changes.

- **What the references lose:** the dialog as a scroller. The crop (282 × 868), the content and
  scroll position 0 are unchanged.
- **How scrolling is still checked:** `workspace-media.spec.ts` "picker dialog scrolls at 320"
  (320 × 568): the dialog overflows, the mouse wheel scrolls it to the end, its Close button comes
  fully into view, and the last image can be chosen.
- **References regenerated (approved):** the four `state-picker-dialog-{en,vi}-{light,dark}-320`
  on web b2826f5, committed in b5d9be0. Compared byte for byte with the old ones:
  en-light 12,209 px, en-dark 12,443 px, vi-light 12,594 px plus the 200 alpha-only px of the old
  column, vi-dark 13,041 px. Max Δ105, all at glyph edges, input corners, the drop zone's dashed
  border and the border's rounded corners. Same size (282 × 868), all opaque RGB, nothing moved.
  The team lead reviewed the old, new and diff images before the commit.
- 768 and 1280 are unaffected (no overflow): 8/8 matched with the rule before regeneration.

**Dead click (product, fixed by frontend in b2826f5).** MediaPicker portals its `<dialog>` from an
effect; a click after hydration but before that effect ran did nothing (default prevented, no
dialog). It hit 4/120 in the before run. The spec has no readiness wait for it, so the after run
is also the proof of the product fix.

**After (b2826f5):** the four picker-320 references at `--repeat-each 30`, with no readiness wait:
**120 passed, 0 failed, 0 dead clicks** (415 s; host load 21–35, median 31). Then the 12 picker
references once: 12/12, 0 diffs (68 s).

**Residual, not fully root-caused:** the original failure also had 8 px off by one RGB unit at a
thumbnail edge (x 21–23, y 440–443). It did not recur in 116 comparisons on d2de61a, nor in the
after run. In the probe, which does not wait for image decoding, two thumbnail corners took one
of two renderings per run (36 px, max Δ5, at x 30–35 / 120–125, y 311–316 / 401–406), in 3 of 9
runs and constant within each. This suggests a choice made at the first raster of the thumbnails.

**Final T042 verification on the PR head (15b8a03, 2026-12-31).** Result: **pass**, after two
test fixes, one approved regeneration of two references, and the reruns below. Every run used the
pinned image (Chromium 161.0.8219.4), threshold 0, and no masks or retries. It ran on the isolated
test stack (api and web `15b8a03`, port 8082) with the disposable e2e owner. The owner's own stack
and database were not used.

- **Full passes, on the 6c07b10 build:** two full runs of the 300 `cms-visual` references gave
  295 and 291 passed. The failures were:
  - 5 browser launch crashes on a full disk, and 5 at load 64;
  - the two `state-delete-refused-vi-{light,dark}-768` references, failing identically in both runs;
  - three hydration races in the test (below).

  The public `portfolio-visual` references passed 64/64. The web app is identical between 6c07b10
  and 15b8a03; only one API description string in `packages/api-client` changed. So the
  unaffected references were not rerun on 15b8a03; only the affected ones and every screen that
  shows images were.
- **Regenerated, cause known (C3):** `state-delete-refused-vi-{light,dark}-768`. Against the
  committed references, 53 and 52 pixels differ, all on the anti-aliased edge of the x-circle icon
  (x 38–43, y 70). The largest difference is 4 levels per channel, and nothing moved. The
  references were taken on e938c59 (2026-12-24), before the C3 correction (5bca880). The 104
  references regenerated after C3 did not include these two, which is the "two Vietnamese
  references at 768 px" noted under G001. The team lead reviewed the pixel lists before the commit.
- **Test fixes (no product change):**
  - **`openPanel`** (c46a81b): the publish panel is server-rendered open, and below 64rem it closes
    once hydrated. The test checked `open` before that, skipped its click, and the panel then
    closed before the screenshot (`state-scheduled-*-dark-320` and `state-validation-summary` at
    768). It now waits for the settled state.
  - **`state-changed-elsewhere`** (this commit): the test lowers the hidden, React-controlled
    `version` field. Done before React hydrated the form, the save went through without a
    conflict: 1280 vi-dark at load 64, and 768 vi-dark at load 36. The test now waits until
    React owns the field, then checks the lowered value stuck before it saves.
- **Runs on 15b8a03:**

  | Run | Result | Time |
  | --- | --- | --- |
  | Host setup pass | 1/1 | 19 s |
  | One-test dry run | 1/1 | 8 s |
  | Pass A over the 43 affected references | 43/43 | 121 s |
  | Pass B over the same 43 | 42/43, the conflict state at vi-dark-768 | 171 s |
  | The 12 `state-changed-elsewhere` references with the fix, twice | 12/12 and 12/12 | 36 s and 29 s |
  | `portfolio-visual` (images now served through N5's storage) | 64/64 | 2.0 min |
  | The 24 workspace media screens | 24/24 | 77 s |
  | `workspace-media.spec.ts`, with the new picker-scroll test at 320 | 11/11 | 328 s |

- **Test helper gap, not fixed here:** `freshOwner` (owner-support.ts) creates the e2e owner with
  `docker compose run api` without pinning the running image, unlike `seedFixtures`. After the
  `platform-api:dev` image had been pruned, compose built one from the working tree (6 min), and
  the first setup attempt hit its 5-minute limit. The fix is to pin the tag the same way
  `seedFixtures` does, as a follow-up.

### T042, 004 regression: the workspace references after 005

**Result: pass, after an approved rewrite.** All 57 references of `workspace-visual.spec.ts`
were compared on web dcb6473 before anything was rewritten.

- **16 sign-in references:** unchanged (they have no workspace shell).
- **40 references differed**, all reviewed region by region (T087 style) and rewritten in the
  pinned container (79798a7). The rewritten pages are account, sessions, not-found, overview and
  security, in EN/VI, Light/Dark, at 390/1440.
  - **Navigation:** the rail's "Content" group and "Settings" heading (T033). At 390 the phone bar
    is Overview · Portfolio · Media · More, and the header menu button is removed while the bar
    shows (design C2).
  - **Security activity:** the content filter ("All activity / Content") above the list, with the
    filter-row gap from 6a81e34.
    - The list is unchanged, only moved down: at 1440 it shifts 77 px (76 px for the last row,
      from a fractional offset), and at 390 it shifts 68 px.
    - The rows match exactly after the shift. The one exception is the anti-aliased bottom edge
      of the status pills, whose extents are otherwise identical.
  - **Overview:** besides the navigation, only the API version cell differs, now masked
    (0d4743f).
- **Version mask (0d4743f):**
  - **What it does:** the value is the running image tag (it read `ui004` in the 004 references
    and `33df4bd` on the first 005 run), so it would fail every new build. `workspace-visual.css`
    fixes that one cell at 8rem, right-aligned and nowrap, and masks it.
  - **What the references therefore lose:** that one cell's real alignment. Nothing else on the
    page is restyled.
  - **Maintenance:** the selector is structural (`.ws-grid > section.ws-hc:first-child .ws-kv >
    div:last-child > dd`). If a future overview change moves that section, the mask must move
    with it.
- **Comparison passes after the rewrite:** two passes, each 56/56 with 0 diffs (1 skipped is the
  setup test). There were 2 launch crashes in pass 1 and 3 in pass 2; each was rerun once and
  passed (D-092-4).

### T041 recheck on the final build

On web dcb6473: **8 passed** (8.2 min). This covers the filter rows with their new 1rem gap (axe
target size and spacing), and the section nav. The viewport-cut exception cleared the same two
nodes as before: the VI Save button on the media detail page with the delete confirm open, at
320, light and dark (146.5 × 16.8 → 146.5 × 44.0 in view).

## T047 — Final gates on the release candidate

**Stack:** personal004t with web dcb6473 (2c82d68d8194) and api 4d4f2e87ece4, 11 migrations.

### Part 1: Rust and repository gates (backend-005, at c960c24, scratch DB on 5433)

| Gate | Result |
| --- | --- |
| `cargo fmt --check` | exit 0 |
| `cargo clippy --all-targets -- -D warnings` (SQLX_OFFLINE) | exit 0 |
| `cargo test` (SQLX_OFFLINE) | 330 passed, 0 failed, 40 binaries (15:57:40–16:03:37Z) |
| `cargo sqlx prepare --check` (scratch DB on 5433) | exit 0 |
| `make contract-check` | exit 0, tree clean |
| `make audit` | cargo deny all ok; pnpm audit "No known vulnerabilities found" |
| Secrets scan | 406 commits scanned, no leaks |
| `ci-lint` | actionlint clean; node tests 30/30 |
| `compose-check` | ok ×3, tests ok |
| `web-env-check` | "no database variables" |

### Part 2: JavaScript gates and end-to-end (qa-004)

**JavaScript steps of `make check`:**

| Step | Result |
| --- | --- |
| `pnpm format:check` | **Failed at c4841a8** (exit 1); **passes at 2acdf8d** (exit 0) |
| `pnpm --filter web lint` | exit 0 |
| `pnpm -r typecheck` | exit 0 |
| `pnpm --filter @platform/api-client test` | 12/12 |
| `pnpm --filter web test` | 244/244 |
| `content:check`, `brand:check`, `icons:check` | exit 0 each |

`format:check` at c4841a8 flagged four committed files:

- `apps/api/tests/fixtures/media/manifest.json`, `README.md` and `refused/page.html`, the
  generated media upload corpus;
- `apps/web/scripts/content-export.md`.

The corpus is generated by `generate.py`, so its bytes must not be reformatted; it is now in
`.prettierignore` (3cad510). `content-export.md` was formatted (5cf5dd7). At 2acdf8d the output
is "All matched files use Prettier code style!".

**Full e2e (`make e2e` equivalent):** `cd e2e && pnpm exec playwright test`, against 8082 with
`E2E_OWNER_RESET=1` and `E2E_SEED_FIXTURES=1`, 16:09–16:53Z (44.1 min).

- **Result:** 167 passed, 23 failed, 468 skipped.
- **All 23 failures** were in `design-system-gate.spec.ts` (4) and `design-system.spec.ts` (19).
- **Cause: an environment mismatch in the run, not a product defect.**
  - The host run had no `APP_ENV`, so these two specs assumed `development`.
  - personal004t's web runs `APP_ENV=test`, where `/dev/design-system` is a 404.
  - The gate test "an incorrect environment cannot silently pass" caught it: "APP_ENV for the
    tests does not match the running stack".
  - Only these two specs read the host's `APP_ENV`. The support files read the container's
    environment, and the visual specs were skipped without their flags.
- **Targeted rerun with `APP_ENV=test`:** gate 5 passed; design-system 20 skipped by design
  ("Positive journeys require APP_ENV=development").
- **The 468 skips are all conditional:**
  - visual suites without their flags: cms 301, portfolio 64, workspace 57, design-system 25;
  - `workspace-overview` 9, which needs `E2E_STATES=1` (run below);
  - `headers` 7 and `portfolio-seo` 2, production only;
  - the three perf specs, behind their flags.
- **Workspace overview states** (`E2E_STATES=1`, personal004t only): 9 passed (18.3 s). The
  spec runs only `compose stop/start` for the db and the api. Afterwards:
  - api 675ed7b5b235 (image 4d4f2e87ece4) and db 3bff29275c1f had restarted, not been
    recreated, and were healthy;
  - web ff500e0d9f89 (image 2c82d68d8194) was untouched;
  - `/en`, `/api/v1/health/ready` and `/api/v1/health/live` all answered 200.

**Running `make e2e` against personal004t:** set `APP_ENV=test` in the host environment.

## T039 — Public no-regression on the CMS-backed site

**Result: pass, with one recorded amendment.** On web dcb6473.

- **Public e2e** (`portfolio-*` and `brand`, `APP_ENV=test`): the fixtures were reseeded first
  (10 projects, 4 assets, public after 90 ms). 101 passed, 2 skipped (production-only SEO).
- **003 public visual references** (64, in the pinned container, `DESIGN_VISUAL=1`):
  - The first comparison: 56 passed and 8 failed. The 8 were case-study, in en/vi ×
    light/dark × 390/1440.
  - The diffs were confined to the two images:
    - the architecture diagram, rows 1141–1345 at 1440;
    - the screenshot, rows 1852–2212;
    - plus the "Links" heading glyphs at 1440 (rows 2577–2602);
    - and +1 px of page height in VI at 390 (2358 → 2359).
  - **Why the images differ:** 005 serves both images through the media pipeline, so pixel
    identity is impossible.
    - The format is resampled lossless WebP variants (`/media/{id}/{sha8}/{320,640,960[,1280]}.webp`
      with a srcset); 960w is chosen at 1440.
    - Metadata is stripped.
    - The 003 references used the fixture files.
  - **Why "Links" differs:** frontend-005c found the markup from `#results` to the end of main
    byte-identical (nonces aside), with the same heading styles. The heading moves 0.234 px
    because the second image's WebP aspect ratio gives 429.06 px instead of 429.30 px. That
    crosses a whole-pixel baseline; Results stays below the boundary.
  - **frontend-005c's measurements** at 1440 on `/en/projects/sample-platform`, 8080 (1643a53,
    pre-005) vs 8082 (dcb6473):

    | Measure | 8080 (pre-005) | 8082 (dcb6473) |
    | --- | ---: | ---: |
    | Screenshots y | 1801.3125 | 1801.3125 |
    | Results y | 2446.047 | 2445.8125 (both round to 2446) |
    | Links y | 2655.531 | 2655.297 (2656 vs 2655) |
    | Second image height | 429.2969 | 429.0625 |
    | First image height | 286.703 | 286.703 |
    | Document height | 2973 | 2973 |

    The heading styles are equal: 34 px, weight 650, letter-spacing −0.51 px, line height 42.5 px.
  - **Amendment:** T039 says the 003 references stay unchanged. The amendment (2acdf8d, for owner
    review in the 005 PR) makes these 8 the only exception.
  - **Regenerated:** exactly the 8, in the pinned container (c5b8326). The other 56 are
    unchanged.
  - **Then two passes of all 64:** pass 1 was 64/64 with 0 diffs. Pass 2 was 62/64 with 2
    launch crashes (contact-vi-dark-1440, not-found-vi-dark-390); each was rerun once and
    passed with 0 diffs (D-092-4).
- **Lighthouse (SC-004):** `node e2e/tests/portfolio-lighthouse.mjs http://localhost:8082`,
  17:03–17:08Z, using Lighthouse 13.9.1, Chrome 159 and Node 24.24.0.
  - Mobile, simulated throttling, three cold runs per URL, median.
  - The self-test rejected the over-budget fixture first.
  - All 14 routes (en and vi: home, about, experience, projects, case study, résumé, contact)
    scored **100 / 100 / 100 / 100** (performance, accessibility, best practices, SEO).
  - LCP 940–968 ms, CLS 0, TBT 56–80 ms. Every budget is met: performance ≥ 90, the other
    three categories ≥ 95, LCP ≤ 2,500 ms, CLS ≤ 0.1.

## T043 rerun — Through Caddy's 11 MiB upload cap (T047)

**Result: not met.** The upload p95 was 5,483.6 ms against a target under 5 s. The other four
measures met their targets.

This was the first T043 run behind Caddy's body limits, which went live at 09:35Z, after the run
of record at 09:14Z. Under the agreed rule it was **one run, and it counts**: it started once the
1-minute load fell below 3, with no reruns.

**Stack and command:** web dcb6473 (2c82d68d8194), api 4d4f2e87ece4. The command was unchanged
from the run of record (`E2E_OWNER_RESET=1 CMS_PERF=1 … cms-perf.spec.ts`).

**Conditions:**

| | Run of record | This rerun |
| --- | --- | --- |
| Time | 09:14:54–09:16:42Z | 17:17:44–17:19:37Z |
| Load before (1 / 5 / 15 min) | not recorded | 2.71 / 4.28 / 5.12 (waited from 5.54) |
| Load after | not recorded | 7.75 / 5.86 / 5.65 |
| Other stacks | personal002, platform (idle) | personal002, platform, t177 (0–4% CPU each) |

**Container use from `docker stats`:**

- **Before:** personal004t ≤ 0.6% CPU per container; personal002-db 3.9%; platform-db 4.0%; t177
  0.3–1.9%.
- **After:** personal004t-web 22%, with the api at 547 MiB; everything else idle.

**Results:**

| Measure | n | Concurrency | p50 | p95 now | p95 in the run of record | Target (p95) |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| Public JSON reads (80%) | 13,283 | 10 | 33.2 ms | 72.0 ms | 74.1 ms | < 200 ms |
| Owner list/get (15%) | 2,490 | 10 | 21.7 ms | 45.1 ms | 45.3 ms | < 200 ms |
| Owner saves (5%) | 830 | 10 | 31.5 ms | 59.5 ms | 53.2 ms | < 200 ms |
| Media variant bytes | 1,000 | 10 | 54.7 ms | 80.3 ms | 90.8 ms | < 200 ms |
| Upload, 10.0 MiB JPEG | 10 | 2 | 3,012.3 ms | **5,483.6 ms** | 4,748 ms | < 5 s |

**The upload in detail:**

- **The cap let the files through:** all 10 uploads returned 201, and Caddy logged no 413.
- **The time is spent in the api:** its own latencies were 2,966, 2,947, 2,390, 2,436, 2,811,
  2,917, 4,285, 5,477, 3,724 and 3,503 ms. Server-side ingest dominates, not the proxy or the
  network. Ingest means decoding, stripping metadata and encoding the lossless WebP variants.
- **Load rose during the run:** the slowest uploads came last, as the 1-minute load climbed to
  7.75. The load generator shares the host's 6 CPUs.
- **The typical upload did not get slower:** the median (3.0 s) matches the run of record
  (2.9 s).
- **The margin was already thin,** as the run of record noted. With n = 10, the p95 is the
  single slowest upload, so one slow upload decides the result.

**Decision (team lead, 2026-12-25):**

- T043 stays **open**; it is not ticked.
- A production-host re-measure of the upload is a **release gate, carried to Feature 010**.
- backend-005 is profiling ingest, read-only. If a change follows, it gets exactly one new T043
  run under the same rules after it is deployed: wait for a 1-minute load below 3 (or 30
  minutes), one run, and it counts.

## T043 after the SIMD resize — Met on 9d493ee

**Result: met.** All five measures passed. The upload p95 is 1,587 ms against a target under 5 s.
Under the same rule as the rerun above, this was **one run, and it counts**: it started once the
1-minute load fell below 3, with no reruns. The run of record and the 5,483.6 ms rerun above stay
as history.

**Stack and command:** 9d493ee on personal004t, api 45ec75f345fc and web f3bc1613be27, with 12
migrations. The api includes 5f95fc0, which resizes variants with `fast_image_resize` (SIMD). The
command was unchanged from the run of record.

**Conditions:**

| | This run |
| --- | --- |
| Time | 18:32:24–18:34:05Z |
| Load before (1 / 5 / 15 min) | 2.71 / 6.08 / 9.31 (waited from 7.42 at 18:29:24Z) |
| Load after | 7.35 / 6.65 / 9.17 |

**Container use from `docker stats`:**

- **Before:** personal004t ≤ 0.9% CPU per container, except the db at 4.9%. Two other stacks'
  web containers were busy: personal002-web at 18.2% and platform-web at 18.4%. t177 was at
  0.1–0.3%.
- **After:** personal004t-api at 389 MiB; every container ≤ 2.6% CPU.

**Results:**

| Measure | n | Concurrency | p50 | p95 now | p95, 5,483.6 ms rerun | p95, run of record | Target (p95) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| Public JSON reads (80%) | 13,291 | 10 | 33.0 ms | 69.5 ms | 72.0 ms | 74.1 ms | < 200 ms |
| Owner list/get (15%) | 2,492 | 10 | 22.2 ms | 46.6 ms | 45.1 ms | 45.3 ms | < 200 ms |
| Owner saves (5%) | 831 | 10 | 32.9 ms | 54.3 ms | 59.5 ms | 53.2 ms | < 200 ms |
| Media variant bytes | 1,000 | 10 | 56.1 ms | 92.5 ms | 80.3 ms | 90.8 ms | < 200 ms |
| Upload, 10.0 MiB JPEG | 10 | 2 | 1,441 ms | **1,587 ms** | 5,483.6 ms | 4,748 ms | < 5 s |

**The upload in detail:**

- **The api's own latencies** for the ten 10 MiB uploads, all 201: 1,354, 1,388, 1,300, 1,308,
  1,320, 1,356, 1,560, 1,453, 1,533 and 1,530 ms.
- **Server-side ingest got faster:** about 1.3–1.6 s, down from 2.4–5.5 s in the previous rerun.
- **Caddy logged no 413.**

**Release gate:** re-measuring on the production host remains a **release gate carried to Feature
010** (team lead's decision). It is cheap, and SC-007 needs the production host too.

## G001 — Owner review of the delegated decisions (2026-12-25)

**Result: approved by the owner, with C3 corrected.** The owner reviewed a summary of the spec
Clarifications and C1–C14, with reference screenshots, and approved them. That includes the skill
order that follows the owner's skills list and the eight regenerated case-study references (T039
amendment).

**C3 correction.** At 1,280 px the editors stacked English and Vietnamese, although C3 and design §8
ask for them side by side.

- BilingualField now uses two columns from a 27 rem field. Long text also needs a 64 rem viewport,
  so it still stacks at 768 px.
- The publish panel's rows had lost their gap, because browsers wrap the content of `<details>` in
  one box. That box now has the gap.

**Verification**, on isolated throwaway stacks:

| Check | Result |
| --- | --- |
| Project editor at 320, 768, 1,024, 1,280 and 1,920 px (preinstalled Chromium 159) | Side by side at 1,280 with and without a 15 px scrollbar; long text stacks at 768 |
| `workspace-portfolio`, `workspace-media`, `workspace-activity-content`, `workspace-overview` | 12, 10, 1 and 9 passed |
| `workspace-a11y` (axe, WCAG 2.2 AA) | 8 passed |
| Visual references of the affected screens, pinned container | 104 regenerated; compared again on the final build with 0 diffs |

The functional and axe runs used a 28 rem threshold. The final 27 rem was checked by the layout
measurements and the visual comparison.

**Open:** 44 further references differ slightly from this build, only inside resampled images where
measured (EN, Light: at most 13 levels per channel). They cover the media list, the previews, the
picker dialog, and the image detail and project editor at 320 px. Two Vietnamese
`state-delete-refused` references at 768 px differed in one run and were not examined. The likely
cause of the image differences is the later change of resize library (5f95fc0), but it was not
confirmed. These references are left unchanged.

## G002 and G004 — Owner decisions (2026-12-25)

- **G002, dropped.** `pnpm --filter web content:export` returned 0 items of every type, so there is no
  real content to import. The owner will enter it in the workspace. The import was therefore never
  run on the owner's stack; its tests use fixtures only.
- **G004, reworded.** 004 is already merged, so its gates cannot block this merge. The gate now asks
  that this branch contains 004's security fixes. **Met on 2026-12-28:** f70799f merges
  `main` at 8728401, with #11 and #13, and its tree equals an automatic merge. `ci-ok` is green on it.

## Merge for development: deferred gates and open items (owner decision, 2026-12-29)

The owner decided to merge 005 into `main` for development before production release acceptance.
Two gates move to Feature 010 as **release gates**. Neither was performed or met for this merge,
and neither is recorded as passed.

| Gate | Status at merge | Carried to |
| --- | --- | --- |
| **G003**: manual keyboard and screen-reader pass of the editor, publish panel, media picker and upload | **Not performed.** Only the automated evidence exists: axe (WCAG 2.2 AA) on the content pages (T041) and its recheck on the final build. Automated checks do not replace the manual pass. | 010 release gate. Run on the production build before any public release. |
| **SC-007**: public pages within 10% of 003 (LCP p95) | **Not met** in the controlled re-measure on 448c1a8 (13 of 14 routes within 10%; `/en/experience` over). No product cause found. | 010 release gate. Re-measure on the production host, where host-load noise is removed. |
| T043 on the production host | Met on the development host (9d493ee); not measured on production hardware. | 010 release gate (already carried). |

`tasks.md` keeps G003 unticked with the deferral noted.

**Security findings at merge** ([security-review.md](security-review.md)): no Critical or High
finding was raised.

- **Fixed:** N1 (Medium, 0034f58 and 51d8706); N3 (Low,
  42e969d and 7146dd1); N4 (Low, the `secrets` target mounts the git common dir and fails when it
  scanned 0 commits); N6 (Info, dd2f8c5); N7 (Info, 2feb8c6: the import refuses symlinked asset
  files and directories); N5 (Info): content-addressed media files placed before their row
  ([n5-design.md](n5-design.md)), implemented in 3cb25ec, approved by security-005 in d8caf79 and
  merged into this branch in 15b8a03. F1–F14 were re-verified earlier.
- **Partly fixed, Low, open:** N2. A file is now served only while a published, public item
  uses it (327ed26, 85ac317 and 7aabcbd). Public files, résumé PDFs included, are still sent with
  `Cache-Control: public, max-age=31536000, immutable`, so a copy fetched before the item was
  unpublished can stay in a browser or intermediate cache for up to a year. A shorter lifetime for
  PDFs is the remaining fix, in a follow-up pull request before 010's release (confirmed open by
  security-005 in its N5 review, 2026-12-29).
- **Open, Info:**
  - **N5 review follow-ups I1, I3, I4 and I5** (security-review.md, d8caf79): legacy adoption
    checks only the original's hash, not the variants' (I1); a lock timeout on the update or event
    insert answers 500, not 503 (I3); a replace during adoption of a large legacy PDF may answer
    503 once (I4); the sweep's transaction length must stay below any future
    `idle_in_transaction_session_timeout` (I5, relevant to #14). I1 and I5 go into the follow-up
    pull request with N2.
  - **N8:** the runtime role has DML on base tables. A SELECT-only role for public reads is
    planned in 010.
  - **N9:** residual risk of the inline PDF view. Revisit if visitor-supplied PDFs are ever served.
  - **N10:** the web `mem_limit` is set (7146dd1); a peak-RSS check for a 40 MP ingest is still
    missing.
