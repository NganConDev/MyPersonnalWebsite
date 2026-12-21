# Tasks — Design System & Application Shell

**Inputs** [Approved spec](spec.md) · [Plan](plan.md) · [State model](data-model.md) ·
[Browser contract](contracts/README.md) · [Research](research.md) · [Validation guide](quickstart.md)

**Status** Owner approved all 42 tasks for local implementation on 2026-12-20.
Work on `002-design-system`. Keep task documentation in its own commit before
code. Preserve all foundation behavior, security, tooling and gates.

## Execution rules

- Paths are repository-relative. Each task lists its immediate prerequisites after
  **After**. `[P]` marks independent files that can proceed together once ready.
  `USn.m` means scenario m in story n. Phase mappings apply to every task in that phase.
- Write the failing assertion first, record the expected failure, make it pass
  and run regression checks before committing the tests and implementation together.
  For checks expected to pass already, prove sensitivity with a controlled failing
  fixture. Never commit a broken or skipped gate. Isolate concurrent edits until each commit passes independently. Use the commands at the end.
- The commit lines define atomic boundaries. Update task status with actual commands
  and evidence only after verification. Do not change backend, database, contracts,
  generated clients, infrastructure, workflow files, CSP directives or pinned tools.

## Phase 1 — Semantic design tokens and typography

**Setup and foundation** · FR-001, FR-008, FR-009 · SC-001, SC-002, SC-004, SC-005.
Checkpoint — complete token sets and licensed, reproducible local fonts
(superseded 2026-12-21 by native system stacks; see T043).

- [X] T001 Confirm the pinned environment, clean baseline, existing status and security checks using `specs/002-design-system/quickstart.md`. Record original build identity and root assets in the local evidence log. After approval.
- [X] T002 [P] Write failing role parity, missing-token, hardcoded-color and unrounded pair-contrast tests in `apps/web/src/design-system.test.ts` against `DESIGN.md`. After T001.
- [X] T003 [P] Establish failing asset checks against R3 for missing notices, file hashes, Vietnamese NFC/NFD and printable ASCII in `apps/web/src/features/design-system/fonts/README.md`. Record how to run the offline verification. After T001.
- [X] T004 [P] Define scoped palette aliases, all feedback, focus, border and disabled roles, type, space, measure, corners and motion in `apps/web/src/features/design-system/tokens.css`. Expose needed Tailwind aliases and verify T002. After T002.
- [X] T005 [P] Package three verified self-hosted variable WOFF2 faces, license texts and provenance in `apps/web/src/features/design-system/fonts/`. Configure `fonts/index.ts` with swap, fallbacks and preloading off. Decode the actual files and pass T003. After T003.

**Commits** T002 + T004 `feat(web): define semantic design tokens` and T003 + T005
`feat(web): bundle verified editorial fonts`. T001 produces local evidence only.

## Phase 2 — Theme preference management

**US3 · P1** · FR-005, FR-008 · SC-003, SC-005.
Checkpoint — validate the state transitions in isolation. Browser proof follows in T015–T016.

- [X] T006 [US3] Test invalid, duplicate, missing and denied choices, expiration, cookie attributes, device changes and fixed overrides in `apps/web/src/design-system.test.ts`. After T004.
- [X] T007 [US3] Implement the validated cookie policy and failure-safe appearance selection in `apps/web/src/features/design-system/preferences.ts` per [data-model.md](data-model.md#stored-preferences) `Stored preferences.ds_appearance` and [data-model.md](data-model.md#appearance) `Appearance.Selected mode`. After T006.
- [X] T008 [US3] Implement [data-model.md](data-model.md#appearance) `Appearance.Effective palette` in `apps/web/src/features/design-system/tokens.css` using root attributes, color-scheme and a System media override. Prevent page color transitions. Pass mode and CSS role checks. After T007.

**Commit** T006–T008 `feat(web): resolve and persist appearance preferences`.

## Phase 3 — Internationalization and routing

**US2 and US3 · P1, US4 access guard** · FR-005–FR-008, FR-010, FR-011 · SC-002, SC-003, SC-005.
Checkpoint — exercise both explicit addresses, the unqualified entry and all denied
paths. No intermediate commit may expose a preview outside development.

- [X] T009 [P] [US2] Add failing locale precedence, explicit selection, expiry, history, duplicate search keys, encoding, invalid locale, dictionary parity, placeholder and fallback tests to `apps/web/src/design-system.test.ts`. After T008.
- [X] T010 [P] [US4] First assert the full route matrix, including the positive development control, denied requests before redirects, client navigation, HEAD, RSC, both prefetch headers and unchanged status/CSP behavior in `e2e/tests/design-system-gate.spec.ts`. After T008.
- [X] T011 [US2] Implement [data-model.md](data-model.md#stored-preferences) `Stored preferences.ds_language` in `apps/web/src/features/design-system/preferences.ts` and [data-model.md](data-model.md#reading-location) `Reading location.Locale`, `Reading location.Path`, `Reading location.Search` and `Reading location.Fragment` in `apps/web/src/features/design-system/locales/location.ts`. Add typed server dictionaries in `locales/en.ts` and `locales/vi.ts` with marked fallback text. Pass T009. After T009.
- [X] T012 [US4] Enforce development-only access before redirects and streaming in `apps/web/src/proxy.ts` and `apps/web/src/features/design-system/access.ts`. Cover prefetch exclusions, private caching and fixed same-origin redirects. Reuse nonce handling. After T010, T011.
- [X] T013 [US2] Add failing initial HTML, language, metadata, reciprocal alternates, noindex and US2.1–US2.2 and US2.4–US2.6 navigation tests in `e2e/tests/design-system.spec.ts`. Hold scripts to check the initial document. After T012.
- [X] T014 [US2] Move the unchanged status page and layout into `apps/web/src/app/(foundation)/`. Guard localized layout, page and metadata independently in `apps/web/src/app/[locale]/dev/design-system/`. Render language, appearance, fonts and translated section targets server-side. Wire real links in `apps/web/src/features/design-system/shell/LanguageSwitch.tsx` with deliberate persistence and search, fragment and focus preservation. Pass T010 and T013 using preset preferences. After T005, T013.
- [X] T015 [US3] Add failing US3.1–US3.4 tests in `e2e/tests/design-system.spec.ts` covering pre-paint markup, delayed hydration, reload, language navigation, history restoration, blocked storage, fixed choices and live device changes. After T014.
- [X] T016 [US3] Connect the localized native radio group in `apps/web/src/features/design-system/shell/Appearance.tsx` to the preview. Update the root immediately, report System changes and reconcile restored pages with no bootstrap script. Verify all current locale and US3 tests and no hydration or CSP errors. After T015.

**Commits** T009 + T011 `feat(web): define locale and translation rules`,
T010 + T012–T014 `feat(web): isolate and guard bilingual preview routes`,
T015–T016 `feat(web): connect appearance controls without theme flash`.

## Phase 4 — Accessible UI primitives

**US1 · P1 and US4 · P2** · FR-001, FR-002, FR-009 · SC-001, SC-004.
Checkpoint — activate each primitive in isolation on the guarded specimen.

- [X] T017 [US1] Add failing semantic role, tab order, visible focus, button activation, disabled, feedback, target size and reduced-motion checks in `e2e/tests/design-system.spec.ts`. After T016.
- [X] T018 [P] [US1] Implement native heading levels, caption, code, reading column, container, section and rule in `apps/web/src/features/design-system/components/Typography.tsx` and `components/Layout.tsx`. Cover long Vietnamese lines and wrapping. After T017.
- [X] T019 [P] [US4] Implement native links, two button variants and localized feedback states in `apps/web/src/features/design-system/components/Actions.tsx` and `components/Feedback.tsx`. Use semantic classes, non-color cues, forced colors and disabled explanations. After T017.
- [X] T020 [US4] Mount real keyboard-operable examples in `apps/web/src/features/design-system/showcase/Components.tsx` on the existing guarded page. Pass T017 in both palettes without introducing duplicate IDs or landmarks. After T018, T019.

**Commit** T017–T020 `feat(web): add accessible editorial primitives`.

## Phase 5 — Responsive application shell

**US1 · P1** · FR-003, FR-004, FR-006, FR-007, FR-009 · SC-002, SC-004.
Checkpoint — complete US1.1–US1.4 and US2.3 at narrow and wide widths with keyboard and touch.

- [X] T021 [US1] Write failing skip, current-link, section, footer, compact menu, Escape, resize, localized state, long-label and return-focus scenarios in `e2e/tests/design-system.spec.ts`. After T020.
- [X] T022 [P] [US1] Build the neutral masthead, skip link, margin layout, ordered main and footer in `apps/web/src/features/design-system/shell/Shell.tsx`. Keep the DOM order stable, include one main and page title and avoid private destinations. After T021.
- [X] T023 [P] [US1] Implement the in-flow disclosure, active fragment, focus restoration and resize reconciliation in `apps/web/src/features/design-system/shell/Navigation.tsx` per [data-model.md](data-model.md#transient-controls) and `contracts/README.md`. Keep native links available without scripts. After T021.
- [X] T024 [US1] Compose both preferences and the shared shell in `apps/web/src/app/[locale]/dev/design-system/page.tsx`. Tune the content breakpoint for both translations. Pass T021, direct-link and history journeys including unknown fragments. After T022, T023.

**Commit** T021–T024 `feat(web): compose the responsive bilingual shell`.

## Phase 6 — Development-only component showcase

**US4 · P2** · FR-001, FR-002, FR-006, FR-008, FR-010, FR-011 · SC-001, SC-004, SC-005.
Checkpoint — complete US4.1–US4.4, including offline backend behavior and production exclusion.

- [X] T025 [US4] Assert inventory completeness, live role parity, translations, actionable examples, keyboard guidance, motion, denial and outage behavior in `e2e/tests/design-system.spec.ts`. Use the existing Compose helper on an isolated stack and restore readiness in finally. After T024.
- [X] T026 [P] [US4] Render the bilingual type roles, future article specimen, semantic values and live palette changes in `apps/web/src/features/design-system/showcase/Specimens.tsx` and `showcase/TokenValues.tsx`. Read values from computed CSS. After T025.
- [X] T027 [P] [US4] Complete native examples, combined states, accessible guidance and translated feedback in `apps/web/src/features/design-system/showcase/Components.tsx` and `apps/web/src/features/design-system/locales/`. Keep sample data server-side. After T025.
- [X] T028 [US4] Integrate all three sections in `apps/web/src/app/[locale]/dev/design-system/page.tsx`. Pass T025, dictionary parity and the entire environment matrix with the final specimen content. After T026, T027.

**Commit** T025–T028 `feat(web): complete the development component showcase`.

## Phase 7 — Accessibility and visual regression testing

**All stories** · FR-001–FR-010 · SC-001–SC-004.
Checkpoint — keep routine browser checks unconditional in development and review
the fixed-host visual suite separately.

- [X] T029 [P] Extend `e2e/tests/design-system.spec.ts` with axe, both menu states, keyboard and touch journeys, every SC-002 viewport, text resizing, long unbroken strings, blocked fonts, forced colors and reduced motion. Prove failures with isolated negative fixtures. After T028.
- [X] T030 [P] Define `e2e/tests/design-system-visual.spec.ts` and its host manifest under `e2e/tests/design-system-visual.spec.ts-snapshots/` per `quickstart.md`. Assert all 24 named combinations and stress states before recording images. Reject host drift and missing cases. After T028.
- [X] T031 Measure every applicable interactive and combined state in `e2e/tests/design-system.spec.ts`, including feedback, focus, disabled and selected. Fail below SC-004 thresholds and verify actual delivered font faces and NFC/NFD lines at every weight. After T029.
- [ ] T032 Record manual screen-reader, focus order, visited link, motion, forced-color, alt text and Vietnamese rendering evidence for mobile and desktop in `specs/002-design-system/acceptance.md`. Record observed gaps and retest fixes. After T031.
- [X] T033 Capture, review and compare the golden files under `e2e/tests/design-system-visual.spec.ts-snapshots/` twice without updates on the pinned host. Require exact matches including 320 px, compact menu and visible focus. After T030, T032.

**Commits** T029 + T031 `test(web): verify accessible states and reflow`,
T030 + T033 `test(web): establish bilingual appearance baselines`.
T032 evidence is collected for Phase 9. Recheck goldens after performance tuning.

## Design refinement — 2026-12-21

Owner-requested after manual UI review. Bright Ocean Blue palettes and native
system type replace forest green and the bundled fonts. Supersedes T003 and T005
assets. FR-008 is updated.

- [X] T043 Replace the palette and type tokens, remove font assets and loaders, update DESIGN.md and the affected spec artifacts, keep contrast for every text and interactive state, rerun the functional, unit and gate suites, then review and regenerate all 27 visual baselines with pinned capture fonts.

**Commit** T043 `feat(web): refine the design system to bright ocean blue`.

- [X] T044 Polish after the owner's review: remove decorative section numbering and its margin column, quiet the specimen labels, keep all controls and guidance, rerun the affected suites and exclusion runs, then review, regenerate and twice verify all 27 baselines.

**Commit** T044 `style(web): remove decorative numbering and quiet specimen labels`.

## Phase 8 — Performance and security verification

**All stories** · FR-005–FR-011 · SC-002–SC-005.
Checkpoint — the same production build supports the allowed preview and denies
it outside development. Measure without opening a production route.

- [X] T034 Extend `e2e/tests/design-system-gate.spec.ts` with controlled failure probes for incorrect environment, cache headers, cookie renewal and scope, CSP deltas, prefetch, client navigation and leakage. Assert both existing foundation suites still run. After T033.
- [X] T035 Add repeatable budget checks in `e2e/tests/design-system-performance.spec.ts` using the pinned browser and Node compression. Validate the comparison with an over-budget fixture before measuring real assets. Use a separate explicit measurement flag. After T034.
- [X] T036 Rebuild using `specs/002-design-system/quickstart.md` step 2. Record the production image ID, root reference, each preview's cold and warm results, gzip deltas, font request count, transfer bytes and interaction traces in `specs/002-design-system/acceptance.md`. After T035.
- [X] T037 Inspect the waterfall and confirm zero font requests and preloads. Verify rendered system faces and Vietnamese coverage per specimen against the network capture. Repeat measurements after any change. After T036.
- [X] T038 Verify first-paint frames before hydration through live device changes and history, blocked-storage fallback and cookie expiry in `e2e/tests/design-system.spec.ts`. Run all journeys, visual comparisons and budgets on the final development build. After T037.
- [X] T039 Run the test and production denial suites in `e2e/tests/design-system-gate.spec.ts` per `quickstart.md` step 3. Include browser-driven navigation with isolated TLS trust, RSC, both prefetch headers, discovery files, no leaked preview content and zero header regressions. Preserve proof of all root and health checks. After T038.

**Commits** T034 `test(web): enforce preview access and policy boundaries`,
T035–T036 `test(web): measure production build budgets`. Any necessary tuning
gets a separate passing commit with regression proof. T037–T039 supply evidence.

## Phase 9 — Documentation and final acceptance

**All stories** · FR-001–FR-011 · SC-001–SC-005.
Checkpoint — separate measured outcomes, pending manual checks and deferred remote work.

- [X] T040 Reconcile the actual setup and commands with `specs/002-design-system/quickstart.md`. Document browsing, preferences, token use, font verification and baseline reproduction by reference. After T039.
- [X] T041 Run all local gates from `specs/002-design-system/quickstart.md` against the final revision. Compare the diff to the approved scope. Retain redacted outputs, visual comparisons and manual results in `specs/002-design-system/acceptance.md`. After T040.
- [X] T042 Map each scenario and success criterion to evidence in `specs/002-design-system/acceptance.md`, update `specs/002-design-system/tasks.md` and record failures or pending results explicitly. Leave remote acceptance, CI enforcement and branch protection deferred. After T041.

**Commit** T040–T042 `docs(acceptance): record design system verification`.
Never claim a pass without measured evidence. No push, merge or deployment.

## Dependencies and implementation strategy

The **After** references form the dependency graph. Complete the T004 and T005
foundation branches before assembling the first document. Start with the
protected bilingual reading surface through T024 as the first usable increment.
T028 completes the inventory. T042 closes local verification only when evidence
is complete. Every story is required.

| Independent journey | Acceptance mapping | Parallel work |
| --- | --- | --- |
| US1 · P1 | US1.1–US1.4 → T017–T024, T029–T033 | T022 shell and T023 disclosure |
| US2 · P1 | US2.1–US2.2, US2.4–US2.6 → T009–T014, T016. US2.3 → T021–T024 | T009 translation checks with T010 denial tests |
| US3 · P1 | US3.1–US3.4 → T006–T008, T014–T016, T038 | T006–T008 can proceed while T005 packages fonts |
| US4 · P2 | US4.1–US4.2 → T025–T028. US4.3 → T010, T012, T034, T039. US4.4 → T017–T020, T031 | T026 specimens and T027 states |

## Verification commands

Run from the repository root, following [quickstart.md](quickstart.md) for
prerequisites, the isolated project, teardown and switching stacks. Rebuild
before testing each change. Run focused checks during development and the full
applicable gates before each atomic commit. Existing scripts remain authoritative.

| Scope | Commands |
| --- | --- |
| Local gates and foundation | `make env`, `make up-deps`, `make check`, `make down` |
| Focused web checks | `corepack pnpm --filter web test`, `corepack pnpm --filter web lint`, `corepack pnpm -r typecheck`, `corepack pnpm --filter web build` |
| Allowed environment | `APP_ENV=development make up`, verify container environment per quickstart, then `APP_ENV=development make e2e` |
| Deterministic screenshots | `APP_ENV=development DESIGN_VISUAL=1 corepack pnpm --filter e2e test design-system-visual` |
| Budget measurements | `APP_ENV=development DESIGN_PERF=1 corepack pnpm --filter e2e test design-system-performance` |
| Test denial | `make down`, `APP_ENV=test make up`, `APP_ENV=test corepack pnpm --filter e2e test design-system-gate` |
| Production denial and regressions | `make down`, `make prod-up`, `make trust`, `make e2e-prod`, isolated browser pass per quickstart, `make down` |
