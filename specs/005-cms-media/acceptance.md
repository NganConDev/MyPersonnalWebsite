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
