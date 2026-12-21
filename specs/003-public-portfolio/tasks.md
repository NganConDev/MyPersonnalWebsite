# Tasks: Public Portfolio

**Input**: [spec.md](spec.md), [plan.md](plan.md), [design-proposal.md](design-proposal.md),
[data-model.md](data-model.md), [contracts/routes.md](contracts/routes.md),
[research.md](research.md), [quickstart.md](quickstart.md)

**Tests**: required and test-first (constitution VI). Each test task must fail for
the stated reason before its implementation task starts.

**Tracks**: T-tasks in Phases 1–10 are technical and use fictional fixtures only.
Track C tasks (TC01–TC10) are owner content and approvals, and they gate only the
release (TC10). No technical task depends on Track C.

**Story map**:
- US1 is the first screen (Home and About).
- US2 is work (Projects and case studies).
- US3 is background and résumé.
- US4 is contact.
- US5 is language.
- US6 is search and sharing.

**Common commands**:
- `PATH=~/.nvm/versions/node/v24.24.0/bin:$PATH`
- `PW_CHANNEL=chrome`
- `COMPOSE_PROJECT_NAME=personal002`
- `make up`
- unit tests: `corepack pnpm --filter web test`
- browser tests: `corepack pnpm --filter e2e test <spec>`
- all gates: `make check`

## Format: `[ID] [P?] [Story] Description`

## Phase 1: Content schema and publication safeguards

**Goal**: a typed, validated content source that can't leak drafts, fixtures or
unsafe assets. Maps to FR-011, FR-016, FR-017, SC-005, R2, R3, R6 and R9.

- [X] T001 Add `apps/web/content.local/` to `.gitignore` with a README stub kept outside it, at `apps/web/CONTENT.md`, which explains the owner workflow. Verify with `git check-ignore apps/web/content.local/x` and an empty `git ls-files apps/web/content.local`.
- [X] T002 [P] Write failing unit tests in `apps/web/src/content/validate.test.ts`. Cover one passing fixture plus one negative case per release rule in [data-model.md § Content check rules](data-model.md#content-check-rules) 1–7: draft, fixture, placeholder, missing locale without `omit`, unverified or stale `Link.checkedOn`, `Media.alt`/`Media.rights` missing, EXIF/GPS raster, each unsafe SVG construct from [plan §8](plan.md#8-image-and-media-optimization), PDF active content, `Resume.metadataReviewed` false, duplicate `Project.slug`, out-of-range or duplicate `Project.featured`, unresolved `Experience.skills`, invalid `Period`, missing `SITE_URL`, unconfirmed `Profile.name` (D4), and a missing `ContactChannel.address`.
- [X] T003 Implement the schema types in `apps/web/src/content/schema.ts` for every entity and shared type in [data-model.md](data-model.md): `Text`, `Approval`, `Link`, `Media`, `Period`, `Profile`, `Experience.type`, `Experience.contributions`, `Education`, `SkillGroup`, `Project.slug`, `Project.featured`, `CaseStudy.results`, `Resume.locale`, `Resume.metadataReviewed`, `ContactChannel.kind`, `SocialProfile.platform`, plus `Approval.status`, `Approval.approvedOn`, `Approval.fixture`, `Link.url`, `Link.verified`, `Link.checkedOn`, `Media.alt`, `Media.width`, `Media.height`, `Media.rights`, `Media.kind`, `Media.decorative`, `Period.start`, `Period.end`, `Experience.period`, `Experience.skills`, `Experience.projects`, `Education.institution`, `Education.qualification`, `Education.period`, `SkillGroup.skills`, `Project.technologies`, `Project.links`, `Project.caseStudy` (at least two sections per CaseStudy), `Resume.bytes`, `Resume.updatedOn`, `ContactChannel.address`, `SocialProfile.link`, all from [data-model.md](data-model.md). Depends on T002.
- [X] T004 Implement the pure validator in `apps/web/src/content/validate.ts`, with byte-level PDF and SVG scanners and EXIF and GPS detection, until T002 passes. Depends on T003.
- [X] T005 [P] Create the fictional fixture set ("Alex Example", `example.com`, generated placeholder PDF and simple diagrams, all `fixture: true`) in `apps/web/src/content/fixtures/`. It must cover the [plan §8 ranges](design-proposal.md#8-states-and-ranges): 1 and 10 projects, long Vietnamese strings, one-language résumé, a missing case study. Depends on T003.
- [X] T006 Write failing tests, then implement the loader in `apps/web/src/content/load.ts`. Production loads published only. Test loads fixtures. Development loads published, then `content.local/`, then fixtures, with visible placeholder marking. Locale omission and featured ordering follow [data-model.md](data-model.md) `Project.featured` and `Experience.period`. Depends on T004, T005.
- [X] T007 Add the `content:check` and `content:sanitize` scripts to `apps/web/package.json` and their entry in `apps/web/scripts/content.ts`. The check runs report mode by default and fails in `--release` mode. Sanitize re-encodes rasters with the installed `sharp`. Add the tracked-files check (no tracked `content.local`, ignore rule intact, no tracked drafts). Wire report mode into `make check` in the `Makefile`. Depends on T006.
- [X] T008 Write a failing release-check probe in `scripts/release-scan.test.mjs` (run by `make ci-lint`), then add the `CONTENT_RELEASE` build argument to `apps/web/Dockerfile`, which deletes `src/content/fixtures` before `next build`. Add `make release-check`, which runs the release content check, the release image build, the artifact scan of `.next/standalone` and `.next/static` for the fixture persona, fixture domains, `fixture: true` and draft paths, and the tracked-files check. Release mode also runs an online check of every published `Link.url` ([data-model.md](data-model.md)) and fails on non-2xx or 3xx responses or a timeout (spec edge case "External link failure"). Unit tests use a local stub server. The probe proves that a fixture string inside a release artifact fails, and that a dead link fails. Depends on T007.

**Checkpoint and verification**: `corepack pnpm --filter web test`, `make check` and `corepack pnpm --filter web content:check --release` must all run. The release check fails, naming only owner inputs. `make release-check` fails before the image build stage.
**Commits**: T001–T006 `feat(web): add verified content model and publication checks`. T007–T008 `build(web): gate releases on verified content and clean artifacts`.

## Phase 2: Localized routing and foundation status migration

**Goal**: the [route contract](contracts/routes.md). Maps to FR-014, FR-018, US5 and R1, R4, R11.

- [X] T009 [P] Write failing browser tests in `e2e/tests/portfolio-routing.spec.ts` for:
  - `/` → 307 to `/en`, or to the saved `site_language`, with `Cache-Control: private, no-store` and `Vary: Cookie`
  - an explicit locale beats the cookie
  - two isolated cookie jars never receive each other's redirect
  - unknown locale and unknown path return 404
  - prefetch and RSC requests get the same status
  - no `Set-Cookie` on public responses
- [X] T010 [P] Update the foundation suites to `/status` first, so they fail: `e2e/tests/smoke.spec.ts`, `a11y.spec.ts`, `degraded.spec.ts`, `headers.spec.ts` (`/status` 404 in production, `/` redirect in production) and the Feature 002 suites that treat `/` as the foundation page. In `design-system-gate.spec.ts` that's the root status, the injected-navigation start page and the header-policy baseline. In `design-system-performance.spec.ts` the root baseline becomes `/status`, so budget deltas stay against the foundation page.
- [X] T011 Move `apps/web/src/app/(foundation)/page.tsx` to `apps/web/src/app/(foundation)/status/page.tsx` unchanged, with its production 404 kept. Depends on T010.
- [X] T012 Extend `apps/web/src/features/design-system/preferences.ts` with the `site_language` key (Path `/`, same validation and attributes) and unit tests in `apps/web/src/design-system.test.ts`. Leave the `ds_language` behavior unchanged. Depends on T009.
- [X] T013 Extend `apps/web/src/proxy.ts`: the root redirect with private, no-store and `Vary: Cookie`, the public matcher, and the unchanged nonce CSP. Add `SITE_URL` to `apps/web/src/config.ts` and `config.test.ts`: optional at runtime so local production verification needs no domain, validated as an https origin when set, and required by `make release-check` (D9, FR-016). Depends on T011, T012.

**Checkpoint**: T009, T010 and the existing design-system suites pass in development. Test and production modes follow [quickstart §3 and §6](quickstart.md).
**Commit**: T009–T013 `feat(web): route the site root by locale and move status to /status`.

## Phase 3: Public application shell and navigation

**Goal**: a reusable shell for public routes. Maps to FR-003, FR-009, FR-012, US5 and SC-002.

- [ ] T014 [P] Write failing tests in `e2e/tests/portfolio-shell.spec.ts` covering:
  - skip link and masthead name from fixtures
  - primary navigation order: Projects, Experience, About, Résumé, then Contact
  - `aria-current="page"`
  - compact menu with Contact still visible
  - language switch to the equivalent route, hash and query, falling back to home when the page is omitted
  - appearance first paint
  - no-JS navigation
  - axe on the shell
- [ ] T015 Add the design-system public interface `apps/web/src/features/design-system/index.ts`. Give `shell/Shell.tsx`, `shell/Navigation.tsx` and `shell/LanguageSwitch.tsx` props for route items, the current page, masthead, footer and an always-visible primary action. Keep the preview's output pixel-identical, verified by the 27 Feature 002 references. Depends on T013.
- [ ] T016 Create the public root layout `apps/web/src/app/[locale]/(public)/layout.tsx`, reusing `tokens.css`, the appearance bootstrap and the nonce. Add the localized `not-found.tsx` and the shared copy in `apps/web/src/features/portfolio/locales/{en,vi}.ts` with parity tests. Depends on T015.

**Checkpoint**: T014, the Feature 002 visual comparison (27, zero diff) and the design-system suites pass.
**Commit**: T014–T016 `feat(web): add the public shell and navigation`.

## Phase 4: Homepage and About (US1, P1)

**Independent test**: [spec US1](spec.md#user-story-1--judge-fit-in-the-first-screen-priority-p1) on fixtures at 390 px in both languages.

- [ ] T017 [P] [US1] Write failing tests in `e2e/tests/portfolio-home.spec.ts`:
  - home block order per [design proposal §5](design-proposal.md#5-homepage-information-architecture)
  - omitted blocks leave no gaps
  - About bio and `#skills`
  - no placeholder text when the content is complete
- [ ] T018 [P] [US1] Create `EntryRow` in `apps/web/src/features/portfolio/components/EntryRow.tsx`, a dated row for roles, education and projects, using [data-model.md](data-model.md) `Period.start` and `Period.end` formatting. Add a unit test for locale date formats and "Present".
- [ ] T019 [US1] Build the home page in `apps/web/src/app/[locale]/(public)/page.tsx` from `Profile.name`, `Profile.role`, `Profile.positioning` and `Profile.bioShort` ([data-model.md](data-model.md)), with featured projects, the recent-roles summary and the closing contact. Depends on T016–T018.
- [ ] T020 [US1] Build the About page in `apps/web/src/app/[locale]/(public)/about/page.tsx` from `Profile.bioLong`, `Profile.portrait` and `SkillGroup` with evidence links, with no ratings. Depends on T019.

**Commit**: T017–T020 `feat(web): add the homepage and About page`.

## Phase 5: Experience and technical skills (US3, P1)

- [ ] T021 [P] [US3] Write failing tests in `e2e/tests/portfolio-experience.spec.ts`: reverse-chronological roles per [data-model.md](data-model.md) `Experience.period`, contributions limits per `Experience.contributions`, `#education`, and skill-to-evidence links resolving.
- [ ] T022 [US3] Build `apps/web/src/app/[locale]/(public)/experience/page.tsx` with Education. Link the skills on About to the roles and projects that demonstrate them. Depends on T018, T021.

**Commit**: T021–T022 `feat(web): add experience, education and skills`.

## Phase 6: Projects and case studies (US2, P1)

- [ ] T023 [P] [US2] Write failing tests in `e2e/tests/portfolio-projects.spec.ts`:
  - featured-first ordering per `Project.featured`
  - list fields
  - a link to a case study only when `Project.caseStudy` exists, otherwise 404
  - sections omitted when empty
  - only verified `CaseStudy.results` render
  - media has alt text and no layout shift (CLS 0 on load)
- [ ] T024 [P] [US2] Create `Figure` in `apps/web/src/features/portfolio/components/Figure.tsx`: `next/image` for rasters, `<img>` for checked SVGs, reserved dimensions, localized alt text and caption. Configure `images.formats` in `apps/web/next.config.ts` and add `outputFileTracingIncludes` for the content assets.
- [ ] T025 [US2] Build `projects/page.tsx` and `projects/[slug]/page.tsx` with the `CaseStudy` layout component in `apps/web/src/features/portfolio/components/CaseStudy.tsx`. Cover overview, context, architecture, challenges with solutions, screenshots, verified results and links ([plan §6](plan.md#6-project-case-study-structure)). Depends on T023, T024.

**Commit**: T023–T025 `feat(web): add projects and case studies`.

## Phase 7: Résumé and contact (US3, US4, P1)

- [ ] T026 [P] [US3] Write failing tests in `e2e/tests/portfolio-resume.spec.ts` for `/{l}/resume/file`:
  - only approved files are served
  - `inline` versus `attachment` with `?download=1`
  - ASCII and UTF-8 filenames
  - `application/pdf`, `nosniff`, `X-Robots-Tag: noindex` and the cache header from the [contract](contracts/routes.md)
  - Vietnamese falls back to the labeled English file (D3)
  - 404 when there is none
  - the résumé page states language, format, size and date
- [ ] T027 [US3] Implement `apps/web/src/app/[locale]/(public)/resume/file/route.ts`, `resume/page.tsx` and `ResumeLink.tsx`, reading [data-model.md](data-model.md) `Resume.locale`, `Resume.bytes`, `Resume.updatedOn` and `Resume.filename`. Depends on T026, T024.
- [ ] T028 [P] [US4] Write failing tests in `e2e/tests/portfolio-contact.spec.ts`: contact action on every page, the contact page shows the channel and response time, only verified `SocialProfile.link` entries are listed, and the email is a `mailto:` link and copyable text with `Feedback` confirmation.
- [ ] T029 [US4] Implement `contact/page.tsx` and `ProfileLinks.tsx` from `ContactChannel.address`, `ContactChannel.responseTime` and `SocialProfile.platform`, and add them to the footer. Depends on T028.

**Commit**: T026–T029 `feat(web): add résumé delivery and contact`.

## Phase 8: SEO and metadata (US6, P2)

- [ ] T030 [P] [US6] Write failing unit tests in `apps/web/src/features/portfolio/seo/seo.test.ts` (titles, descriptions, canonical, alternates with x-default `/en`, OG locale, JSON-LD from verified fields only, sitemap entries) and browser tests in `e2e/tests/portfolio-seo.spec.ts`:
  - robots by environment
  - non-production `noindex`
  - sitemap excludes `/dev`, `/status` and `/api`
  - localized 404
  - JSON-LD blocks carry the nonce
  - in production, with nothing published, every public page returns 404, the sitemap is empty and no fixture text appears
- [ ] T031 [US6] Implement `apps/web/src/features/portfolio/seo/` helpers, `generateMetadata` on every page, `apps/web/src/app/sitemap.ts` and `apps/web/src/app/robots.ts`, using `SITE_URL` or the request origin per [R7](research.md#r7-canonical-origin-and-alternates). Depends on T030, T019–T029.

**Commit**: T030–T031 `feat(web): add localized metadata, sitemap and robots`.

## Phase 9: Accessibility, responsive, visual regression and performance

- [ ] T032 [P] Add `e2e/tests/portfolio-a11y.spec.ts` to run on every template in both languages:
  - axe
  - reflow at 320, 390, 768, 1,024 and 1,440 px
  - 200% text, long-string fixtures, forced colors and reduced motion
  - contrast states (reuse the Feature 002 helper)
  - keyboard journeys
  - two-activation résumé and one-activation contact checks (SC-002)
  - a negative probe for each check
- [ ] T033 [P] Add `e2e/tests/portfolio-visual.spec.ts` with 64 named references (8 templates × en, vi × light, dark × 390, 1,440) on the pinned container with `fonts.conf`. Review the first images, regenerate deliberately and compare twice with zero diff. Recheck the 27 Feature 002 references.
- [ ] T034 Add the pinned `lighthouse` devDependency to `e2e/package.json` (R10) and `e2e/tests/portfolio-lighthouse.mjs`. Use the [plan §10](plan.md#10-testing) settings, record Lighthouse, Chrome and Node versions, and validate against an over-budget fixture first. Extend the Feature 002 performance harness to the public templates. Depends on T031.
- [ ] T035 Run the test-mode and local-production verification ([quickstart §6](quickstart.md)) and `make release-check` (it must fail, naming owner inputs only). Record the results in `specs/003-public-portfolio/acceptance.md`. Depends on T032–T034.

**Commits**: T032–T033 `test(web): verify public pages across languages, themes and widths`. T034–T035 `test(web): measure public budgets and verify exclusion`.

## Phase 10: Documentation and final acceptance

- [ ] T036 Document the `/status` move in `README.md`, `specs/001-platform-foundation/quickstart.md` and a dated note in `specs/001-platform-foundation/acceptance.md`. Document the content workflow in `apps/web/CONTENT.md`, and the release validation versus local verification in `specs/003-public-portfolio/quickstart.md`.
- [ ] T037 Run `make check`, all browser suites, both visual suites and the exclusion runs on the final revision. Map every scenario and SC-001 to SC-006 to evidence in `specs/003-public-portfolio/acceptance.md`. Mark SC-001 (moderated test), SC-003 on real content, SC-004 (screen reader) and the release gate as pending owner input. Carry forward Feature 002 T032, CI and branch protection. Depends on T035, T036.

**Commit**: T036–T037 `docs(spec): record 003-public-portfolio acceptance`.

## Track C: Owner content (parallel; gates release only)

Each item is drafted in `apps/web/content.local/`, reviewed by the owner and promoted
to `apps/web/src/content/published/` only with `approvedOn`.

- [ ] TC01 Confirm the displayed name (D4) per locale: [data-model.md](data-model.md) `Profile.name`.
- [ ] TC02 Provide `Profile.role`, `Profile.positioning`, `Profile.bioShort` and `Profile.bioLong` in both languages, written by the owner.
- [ ] TC03 Provide `Experience` and `Education` entries with publishable organization names.
- [ ] TC04 Provide `SkillGroup` entries with evidence references.
- [ ] TC05 Provide `Project` entries, featured order and `CaseStudy` content with verified results evidence.
- [ ] TC06 Provide project media with rights, run `content:sanitize` and write alt text in both languages.
- [ ] TC07 Provide résumé PDF(s), exported without metadata. Review the check's report and set `Resume.metadataReviewed`.
- [ ] TC08 Provide `ContactChannel.address` and verified `SocialProfile.link` URLs with `checkedOn`.
- [ ] TC09 Optionally provide a portrait and a 1200×630 share image. Set `SITE_URL` for the production domain (D9).
- [ ] TC10 Release gate: run `make release-check` (it must pass), Lighthouse on real content, the manual screen-reader pass per template and the moderated SC-001 check. Record them in `acceptance.md`. Depends on TC01–TC09 and T037.

## Dependencies and critical path

```text
T001 → T002 → T003 → T004 ┐
                T005 ─────┴→ T006 → T007 → T008
T009, T010 → T011, T012 → T013 → T015 → T016 → T019 → T020
                                   T018 ─┘   └→ T022 (after T021)
T016 → T024 → T025 (after T023) ; T024 → T027 (after T026) ; T016 → T029 (after T028)
T019–T029 → T031 (after T030) → T034 → T035 → T037 ← T036
Track C (TC01–TC09) ∥ all T tasks → TC10 (after T037)
```

**Critical path**: T001–T004 → T006 → T013 → T015 → T016 → T019 → T025 → T031 →
T034 → T035 → T037. The release additionally waits on TC10.

**Parallel opportunities** (17 tasks marked [P]):
- T002 and T005 once T003 starts.
- The Phase 2 tests T009 and T010.
- The per-phase test tasks: T014, T017, T021, T023, T026, T028 and T030.
- T018 and T024 alongside page work.
- T032 and T033 together.
- All of Track C.

## Implementation strategy

The MVP is Phases 1–4: safeguards, routing, shell, then Home and About on fixtures. It
is reviewable locally and never releasable without Track C. Each later phase adds an
independently testable page set. The release happens only after TC10.
