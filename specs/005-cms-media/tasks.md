---
description: "Tasks for Feature 005: personal CMS, media and publishing"
---

# Tasks: Personal CMS, Media & Publishing

**Input**: `specs/005-cms-media/`: [spec](spec.md) (FR-001–FR-031), [plan](plan.md),
[research](research.md) (R1–R15), [data model](data-model.md), [API contract](contracts/cms-api.md),
[CLI contract](contracts/cli.md), [quickstart](quickstart.md), [design proposal](design-proposal.md)
(C1–C14, §6 shared components).

**Tests**: Required (Constitution VI). Test-first: each **Test** task is written and seen failing
before its **Impl** task. **(neg)** marks negative tests.

**Lanes** (agent ownership; one agent per lane at a time): `[DB]` database, `[BE]` backend,
`[FE]` frontend, `[QA]` qa, `[OPS]` devops, `[SEC]` security. Migrations and `.sqlx` regeneration
are serialized through the orchestrator. Integration tests run against the isolated DB
(127.0.0.1:5433), never the owner's stack.

**Format**: `- [ ] T### [P?] [US#?] [Lane] Description with path`.

---

## Phase 1: Setup

- [x] T001 [BE] Add `image` (no default features; `jpeg`, `png`, `webp`) and `lopdf` to
  `apps/api/Cargo.toml`; enable axum `multipart`. Run `cargo deny check` and `cargo audit` (R7).
- [x] T002 [P] [BE] Module skeletons `apps/api/src/features/{publishing,media,portfolio}/mod.rs`
  registered in `features/mod.rs`, files per plan § Architecture.
- [x] T003 [P] [OPS] Compose: `media` volume mounted at `/var/lib/platform/media` in `api` only
  (`infra/compose.yaml`, `compose.prod.yaml`); `MEDIA_ROOT` in `.env.example` and config; Caddy
  `handle /media/* /files/*` → api in `infra/caddy/common.caddy`; `make compose-check` passes.
- [x] T004 [P] [FE] Create `apps/web/src/features/admin/` and route folders
  `app/workspace/(shell)/{portfolio,media}/`; add design-proposal §9 icons to the icon inventory
  and run `pnpm --filter web icons`.

## Phase 2: Foundational (blocks every story)

- [x] T005 [DB] Migration `<v>_publishing_types.sql`: `publish_state`, `publish_visibility`,
  `slug_history` (DM Publishing).
- [x] T006 [DB] Migration `<v>_identity_content_event_types.sql`: add the R11 values to
  `security_event_type`; add the `EventType` variants in `identity/events.rs` and the
  `media_upload` throttle scope (R12).
- [x] T007 [BE] Test then Impl `publishing/model.rs`: State/Visibility, transition table incl.
  singleton rules and unpublish → draft keeping visibility (DM state transitions). Unit tests for
  every allowed and refused transition **(neg)**.
- [x] T008 [BE] Test then Impl `publishing/validate.rs`: Problem list; locale completeness with
  `omitted_locales`; alt-or-decorative; evidence URLs; https links (DM Validation summary).
- [x] T009 [BE] Shared optimistic-lock helper + `409 content-changed-elsewhere`, `422
  publish-invalid`, `409 in-use`, `415/413 media-refused` problem types in `core/error.rs`
  (contract § Problem types; FR-008).

## Phase 3: US1 — Publish safety (P1) 🎯 MVP core

- [x] T010 [DB] Migration `<v>_media_assets.sql` (`media_assets`, `media_usages`, publishable
  columns incl. `attention`) and `<v>_portfolio_tables.sql` (all DM Portfolio tables, joins,
  CHECKs, indexes on every FK and `position`), grants to `app_runtime`.
- [x] T011 [DB] Migration `<v>_portfolio_public_views.sql`: all `public_*` views (DM Public views),
  `SELECT` to `app_runtime`.
- [x] T012 [US1] [QA] Test (neg): publication-safety matrix integration test
  `apps/api/tests/publication_matrix.rs` — every entity × state × visibility × public endpoint;
  only published+public returned; 404 bodies identical for missing vs non-public; draft image
  inside a published project omitted (FR-002, FR-003, FR-007, SC-002).
- [x] T013 [US1] [BE] Test: static check `apps/api/tests/public_queries_use_views.rs` fails if
  `portfolio/public.rs` or `media/serve.rs` names a base table (R2).
- [x] T014 [US1] [BE] Impl `publishing/scheduler.rs` (R3, FR-004, FR-031): registered `Schedulable`
  publishers (table + validation callback; portfolio registers its tables, 006 adds posts), 20 s tick, advisory
  lock, validate per row, failed → draft + attention + `content_schedule_failed`; job-published `content_published` events carry `details.trigger = "schedule"` (006A feed). Integration
  tests: on-time publish, two concurrent runners publish once, invalid-at-time path.
- [x] T015 [US1] [BE] Impl `publishing/slugs.rs` + 308 on old slugs (FR-009); integration test.

## Phase 4: US3 — Media (P1)

- [x] T016 [US3] [QA] Build the refused-upload corpus `apps/api/tests/fixtures/media/` (plan §
  Security verification list) and the metadata samples (JPEG with GPS/EXIF, PDF with
  Author/Producer). No real personal data.
- [x] T017 [US3] [BE] Test then Impl `media/sniff.rs` (magic bytes only; SVG/HTML/polyglot refused).
- [x] T018 [US3] [BE] Test then Impl `media/ingest.rs`: streamed 10 MB cap, header-only
  dimension check, decode limits, re-encode (metadata gone), WebP variants 320–1,920 never
  upscaled; PDF Info/Metadata removal, refuse encrypted/JS PDFs (R7, FR-016, FR-017, SC-003).
- [x] T019 [US3] [BE] Impl `media/store.rs` (`MediaStore` + `DiskStore`, tmp → rename after
  commit) and `media/sweep.rs` (hourly); tests for interrupted upload leaving nothing (FR-023).
- [x] T020 [US3] [BE] Owner media API `media/routes.rs` (contract § Owner media rows): list
  (keyset R15), upload (throttle R12, events), get with `usedBy`, metadata PUT, replace (keeps
  identity, new hash), delete (`409 in-use`), raw owner bytes. Refused-upload events are written only after the `media_upload` throttle
  reservation and at most once per session per window when throttled (004 review F1); timeout
  and error responses keep `Cache-Control: no-store` (F14). Integration tests incl. 401/403
  **(neg)** (FR-027, FR-029, FR-030).
- [x] T021 [US3] [BE] Public bytes `media/serve.rs` (`/media/…`, `/files/…`): view-only lookup,
  hash match, R8 headers chosen per disposition (a header-set function keyed by inline/attachment so
  007 can add its inline PDF view route), `X-Robots-Tag: noindex` on `/files/*`; integration tests assert every header and 404 for non-public **(neg)**
  (FR-018, FR-019).
- [x] T022 [US3] [FE] Shared components §6.1 StatusBadge, §6.6 States, §6.8 UploadRow/DropZone,
  §6.5 DataTable in `features/admin/` with unit tests and EN/VI strings.
- [x] T023 [US3] [FE] Upload route handler `app/workspace/(shell)/media/upload/route.ts` streaming
  to the API with cookie, the form's own `csrf` field (never a server-fetched token — 004 review
  F2) and Origin (R13); no-JS form post works; negative test for missing/foreign token.
- [x] T024 [US3] [FE] Media library and detail pages (call `safeReturnPath(searchParams.return)` — F8; follow the admin-kit page contracts in design-review.md "Applied") (design §5.6, §5.7): grid/list, refusal copy,
  alt EN/VI, decorative, rights, usage list, replace, delete-refused state (FR-020).
- [x] T025 [US3] [QA] Playwright `e2e/tests/workspace-media.spec.ts`: upload accepted/refused,
  metadata gone on served file, headers, delete refused when used.

## Phase 5: US2 — Portfolio management (P1)

- [x] T026 [US2] [BE] `portfolio/usage.rs`: maintain `media_usages` on every save; FK-RESTRICT
  references for skills (FR-013).
- [x] T027 [US2] [BE] Owner API per entity (`profile.rs`, `social.rs`, `experience.rs`,
  `education.rs`, `skills.rs`, `projects.rs` incl. `CaseStudy` type, `resumes.rs`): CRUD with
  version, order PUT, featured 1–3 (clear `featured` on archive; swaps rely on the deferrable
  `projects_featured_key`; map PostgreSQL `23001` restrict_violation to `409 in-use`), transitions with `alsoPublishMedia`, visibility, preview, audit
  events. Integration tests per endpoint incl. conflict, in-use, singleton refusals **(neg)**
  (FR-010, FR-011, FR-012, FR-027).
- [x] T028 [US2] [BE] `GET /owner/portfolio` overview with counts, next scheduled and attention
  items (contract; design C13).
- [x] T029 [US2] [BE] `make contract` → `openapi.json` + `packages/api-client` regenerated;
  `make contract-check` passes. Commit with the client.
- [x] T030 [US2] [FE] Shared §6.3 BilingualField (container query, counters), §6.2 PublishPanel,
  §6.4 MediaPicker (dialog + no-JS link), §6.7 ActionBar/UnsavedGuard (C8), ConflictBanner,
  ValidationSummary (C9) with unit tests (FR-011, FR-015).
- [x] T031 [US2] [FE] Portfolio overview, per-type lists (move up/down C6), editors for every
  entity, profile/contact singletons, résumé page (design §5.1–§5.4, §5.8), Server Actions via the
  004 forwarder. **004 review F2**: every form renders the session CSRF token in a hidden `csrf`
  field and each action forwards `field(form, 'csrf', 64)`; actions never fetch the token
  themselves. Negative test: an action posted with a missing or foreign `csrf` → 403 `#csrf`.
- [x] T032 [US2] [FE] Shared preview route `app/workspace/(shell)/preview/[type]/[id]` (design §4, C12; 006 reuses it): public body components,
  "Preview — not public" bar, EN/VI switch, `noindex`, `no-store`, `frame-ancestors 'none'` (FR-014).
- [x] T013b [QA] Make `public_queries_use_views.rs` take a list of (file, base tables) entries so
  006/007/008 public modules are added by appending, not rewriting (008 planning). Also remove the
  `slug_history` exemption: it becomes a base table; public code uses `public_slug_redirects` (F4).
- [x] T033 [US2] [FE] Navigation: rail "Content" group and phone bar Overview · Portfolio · Media · (a `nav.test.ts` case documents C2: whichever of 006 New post / 008 Log activity lands takes a
  slot and pushes Media, then Portfolio, into More) ·
  More (C1, C2); Overview "Content" panel (C13).
- [x] T034 [US2] [QA] Playwright `e2e/tests/workspace-portfolio.spec.ts`: create bilingual
  project, publish refused with problem list, preview, publish, conflict in two tabs, slug
  redirect, unsaved guard, scheduled publish appears; a published item set private is gone from
  its public page within 60 s (FR-005).

## Phase 6: US4 — Import and public switch (P2)

- [x] T035 [US4] [BE] (old-slug 308 reads `public_slug_redirects`, never `slug_history` — F4) `portfolio/public.rs` + public routes (`/public/portfolio`,
  `/public/projects/{slug}`, `/public/sitemap`), views only; `Cache-Control: public, max-age=30`;
  integration tests (locale omission, 308 old slug).
- [x] T036 [US4] [FE] `apps/web/scripts/content-export.ts` + `content:export` script (R10);
  unit test proves fixtures are never exported.
- [x] T027b [US2] [BE][FE] Follow-up: profile/home preview (`GET /owner/profile/preview`) and its
  preview page; projects preview shipped in 5886bee.
- [x] T037 [US4] [BE] `portfolio/import.rs` + `api portfolio import` (contracts/cli.md): mapping,
  `import_key` idempotency, ingest assets, SVG listed not imported, attention on invalid items,
  `--fixtures` only in `APP_ENV=test`. Integration tests: run twice → 0 created (SC-005); edited
  rows untouched; exit 7 outside test **(neg)**.
- [x] T038 [US4] [FE] Switch `features/portfolio` data source to the public API (`revalidate: 30`,
  R6, FR-025), `next/image` variant loader (R9, FR-021), sitemap from `/public/sitemap`; remove
  `app/media/[...path]` and the file résumé route; e2e/test stack seeds fixtures via T037.
- [x] T039 [US4] [QA] Public no-regression: existing public e2e, the 003 visual references
  (unchanged — do not regenerate in 005; 006 T054 regenerates them only for its Writing header link, with the diff reviewed) and Lighthouse budgets pass on the CMS-backed site (SC-004).
  **Amendment (2026-12-25, orchestrator; owner review in the 005 PR):** the 8 case-study references
  (en/vi × light/dark × 390/1440) are regenerated in 005, as the only exception to "unchanged".
  Reason: 005 serves the case-study images through the media pipeline (metadata stripped,
  resampled lossless WebP variants with a srcset) instead of 003's fixture files, so pixel identity
  is impossible. The page is otherwise unchanged:
  - the markup from `#results` to the end of main is byte-identical (nonces aside);
  - the heading styles match;
  - the only other diff, the "Links" heading at 1440, is a 0.234 px offset from the second image's
    WebP aspect ratio (429.06 vs 429.30 px), which crosses a whole-pixel baseline.
  The other 56 references stay unchanged. Evidence: acceptance.md, T039.

## Phase 7: US5 — Audit (P3)

- [x] T040 [US5] [FE] Security activity "Content" filter with titles looked up at display (expose the lookup as `publishing::registry::describe(kind, id)` — 006A reuses it),
  "Deleted <type>" for gone rows; [BE] lookup endpoint if needed. Playwright check.

## Phase 8: Polish and gates

- [x] T041 [P] [QA] axe on every new workspace page and state, EN/VI, Light/Dark, 320/768/1,280
  (SC-006) — extend `e2e/tests/workspace-a11y.spec.ts`.
- [x] T042 [P] [QA] Visual references for new workspace pages only (design §11), pinned container.
  **Amendment (2026-12-25, orchestrator; owner review in the 005 PR):** after 5f95fc0 (variant
  resizes through `fast_image_resize`, same Lanczos3 filter), the seed re-ingests the fixture images
  with slightly different resampled pixels. On build 9d493ee, 60 of 300 references differed in both
  passes with identical pixel counts: project-editor, preview, media, media-image and
  state-picker-dialog, 12 each. Every diff is below 1% of the image and lies only inside image
  thumbnails; text, layout and UI are unchanged. Exactly those 60 may be regenerated in the pinned
  container, followed by two passes of all 300 with 0 diffs. If the 003 public visual shows the same
  class of diff, it applies to the 8 case-study references from the T039 amendment only.
  **Final verification on the PR head (15b8a03, 2026-12-31):** pass after two test hydration fixes
  and the regeneration of two C3-affected references; see [acceptance.md](acceptance.md) § T042.
- [x] T043 [QA] Perf under R14: JSON p95 < 200 ms, media bytes p95 < 200 ms, upload p95 < 5 s;
  public pages within 10% of 003 (SC-007); record in `acceptance.md`.
- [x] T044 [P] [OPS] (also: `api` `restart: unless-stopped` so a `mem_limit` kill recovers — backend-005 note; T020 must use `IngestPool`, `sanitize_name()`, `content_disposition()`; T027 normalises `resumes.filename` with `pdf_download_name()`) README runbook: media volume backup/restore, export + import procedure,
  sweep; `make artifact-check` still passes (no media or export in images); `.dockerignore`
  excludes `.local/` and nested `.env*` (004 review F11).
- [x] T045 [P] [FE] DESIGN.md: shared admin components §6 and new icons (Impeccable document step).
- [x] T046 [SEC] Security review of the 005 diff (ASVS V5, V12, V13) → `security-review.md`;
  fix confirmed findings.
- [x] T047 Full `make check` and `make e2e` against the isolated stack; record commands and output
  in `acceptance.md`.

## Owner-gated (not done by agents)

- [x] G001 Owner review of the delegated decisions (spec Clarifications, design C1–C14). Approved
  2026-12-25, with C3 corrected; see [acceptance.md](acceptance.md) § G001.
- G002 Dropped by the owner on 2026-12-25: there is no real content to import. The owner enters
  content in the workspace; see [acceptance.md](acceptance.md) § G002 and G004.
- [ ] G003 Manual keyboard + screen-reader pass of editor, publish panel, media picker, upload.
  **Deferred to Feature 010 as a release gate** (owner decision, 2026-12-29: merge for development
  first). Not performed; see [acceptance.md](acceptance.md) § Merge for development.
- [x] G004 005 contains 004's security fixes. Reworded by the owner on 2026-12-25; 004's own open
  gates stay in 004's `tasks.md`.

## Dependencies and parallelism

Setup → Foundational → US1 → (US3 ∥ US2 backend) → US2 frontend → US4 → US5 → Polish.
Parallel lanes once Phase 2 lands: `[BE]` media (T017–T021) ∥ `[FE]` shared components (T022,
T030) ∥ `[QA]` corpus and test scaffolds (T012, T016). Max three workers.

## Integration amendments (orchestrator, 2026-12-24 — from 009 planning)

- C2's phone bottom bar is superseded later by the five-cell bar (Overview · Log activity · New post ·
  Insights · More) once 008/009 ship; 005 builds its bar so cells are data-driven.
- (from 010 planning) Media deletion is deferred: T020's delete moves the object directory to
  `trash/<uuid>.<ts>/` after the row commits, and the hourly sweep removes trash older than 48 h, so a
  backup taken during a delete never references a missing file (010 backup-set contract).
- (orchestrator, T038 review) T039 expectations: SVG diagram fixtures become raster (the API refuses
  SVG by design), so the 003 project-page visual references that show a diagram are regenerated with
  review — every other 003 reference must pass unchanged. Assertions that change and why (from
  frontend-005c): portfolio-projects.spec.ts L46 (diagram src → /media/{id}/{sha8}/…webp), L97 (SVG
  request check removed), L103–107 (file-route 404s → unknown/non-public /media and /files ids 404);
  portfolio-resume.spec.ts L12 (/en/resume/file → viewUrl), L23 (?download=1 → /files URL), L28 (VI);
  grep portfolio-seo/home/a11y specs for /media/ and resume/file. Plain srcset replaces the R9
  next/image loader (deviation; Lighthouse in T039 decides).
- (QA, T039 prep be285ea; lead decision 2026-12-24) Deliberate 003 deviation: the résumé PDF is
  served with `Cache-Control: public, max-age=31536000, immutable` (003: `max-age=3600`). The
  `/files/{id}/{sha8}/…` URL carries the content hash, so a new file gets a new URL and immutable
  caching is correct; 003's stable `/resume/file` URL could not do that. portfolio-resume.spec.ts
  asserts the new header.
- (orchestrator, T044) Compose and runbook are done in 2dcb5be. The `make artifact-check` on images
  built from 005 is still open: it ran only against the 1643a53 images. It runs once in T047, which
  builds the 005 images (disk space is limited, so one build). T044 ticks when that scan is clean.
- (orchestrator, T044) artifact-check clean on platform-api:1604c17 (also tagged 0c3eb2b) and platform-web:0c3eb2b.
- (orchestrator, T039) Skills on experiences and projects follow the owner's skills list: group position,
  then skill position (public.rs and the previews). The first ordering ignored the group position, which
  interleaved groups (a backend defect qa-004 found, not a deviation). With the correct order the existing
  exact 003 assertion passes unchanged. Owner-facing rule, listed for the G001 review.
