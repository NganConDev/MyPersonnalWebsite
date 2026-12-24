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
