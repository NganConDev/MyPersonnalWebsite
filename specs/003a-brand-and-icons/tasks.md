# Tasks: Brand and Icons

**Input**: `specs/003a-brand-and-icons/` (spec, plan, research, data-model, contracts, quickstart)

**Tests**: Write the tests first. Each test must fail before its implementation and pass after.

**Commits**: One commit per checkpoint (★). Mark tasks `[X]` only after verification.

Environment: Node 24 path, `PW_CHANNEL=chrome`, `COMPOSE_PROJECT_NAME=personal002`.

## Phase 1: Setup

- [X] T001 Add `lucide-react` to `apps/web/package.json`, pinned to an exact version.
  - Record the version and the ISC licence in plan.md under Technical Context.
  - Run `pnpm install` so the lockfile updates.
- [X] T002 Copy A1 byte-for-byte to `apps/web/src/brand/source/nnk-logo.png`.
  - Write `provenance.json` with the fields defined in data-model.md under LogoSource
    (`file`, `originalName`, `sha256`, `origin`, `approvedBy`, `approvedOn`).

## Phase 2: Foundational (icon module)

- [X] T003 Write a test first in `apps/web/src/features/design-system/icons/icons.test.ts`. It checks:
  - every export maps to exactly one Lucide icon, and no icon stands for two concepts
    (data-model.md, `IconConcept.name` and `IconConcept.lucide`);
  - every `IconConcept.labelKey` exists in both `en` and `vi`;
  - `IconConcept.label` is `visible` or `icon-only`, and `icon-only` is used only for the concepts
    FR-008 allows (data-model.md, `IconConcept.label`);
  - the export list equals the inventory table in DESIGN.md.
- [X] T004 Implement `icons/index.ts` (the inventory with each `IconConcept.label` from data-model.md, and the only `lucide-react` import) and `icons/Icon.tsx`.
  - `Icon.tsx` sets `aria-hidden`, `focusable=false` and class `icon`, uses no inline style, and sets stroke 1.75.
  - Add an ESLint `no-restricted-imports` rule for `lucide-react` everywhere else, in `apps/web/eslint.config.mjs`.
- [X] T005 Add icon CSS to `apps/web/src/features/design-system/tokens.css`:
  - `em` sizing and alignment;
  - forced colours;
  - the `.tip` tooltip, shown on `:hover` and `:focus-visible`, hoverable, hidden while `[data-tips-off]` is set;
  - the visually-hidden helper.

  Escape sets `data-tips-off`, through the existing key handler in
  `features/design-system/shell/Navigation.tsx`.

★ **Checkpoint A** (T001, T003–T005): `make check` passes. Commit `feat(web): add the Lucide icon inventory and conventions`.

## Phase 3: User Story 1 — Brand (P1)

Independent test: at 390 and 1,440 px, in both themes, the masthead shows the monogram, the tab
icon and manifest are served, and the fidelity check passes.

- [X] T006 [US1] Write a test first in `apps/web/scripts/brand.test.mjs`. It checks:
  - the master laid back over white reproduces the source within one colour level on 99.9 % of
    pixels (SC-005);
  - the monogram and lockup crops do not overlap;
  - the darkest monogram pixel reaches at least 3:1 against the dark surface;
  - `--check` reports drift when an output is changed.
- [X] T007 [US1] Implement `apps/web/scripts/brand.mjs`, following research R3 and R4. It writes:
  - `src/brand/generated/`: master, monogram, lockup, lockup-dark, `sheet.png`, `manifest.json`;
  - `public/brand/`: mark 1x/2x/3x, `icon-192`, `icon-512`, `maskable-512`;
  - `src/app/icon.png` and `src/app/apple-icon.png`.

  It also removes `src/app/icon.svg`, and adds `brand` and `brand:check` scripts to
  `apps/web/package.json`. `make check` must run `brand:check`.
- [X] T008 [US1] Add `apps/web/src/app/manifest.ts`, listing the name, short name "NNK", the theme
  colour and the 192, 512 and maskable icons. In `apps/web/Dockerfile`, copy `apps/web/public`
  into the standalone image.
- [X] T009 [US1] Write a test first in `e2e/tests/brand.spec.ts`. It covers:
  - the masthead link, with `img.mark[alt=""]` plus the name;
  - the compact layout, where the name is visually hidden but still names the link;
  - `/icon.png`, `/apple-icon.png`, `/manifest.webmanifest` and `/brand/*` return 200 with the
    correct types;
  - no CSP violations;
  - both themes.
- [X] T010 [US1] Render the mark in the masthead identity link in
  `features/design-system/shell/Shell.tsx`:
  - use `srcset` at 1x, 2x and 3x, with explicit width and height;
  - add the masthead CSS in `tokens.css`;
  - leave the name as live text from the profile;
  - leave the design-system specimen page showing its existing identity.

★ **Checkpoint B** (T002, T006–T010): unit tests, `brand.spec` and the portfolio and shell suites
pass, and I check the result in the browser. Commit `feat(web): add the NNK brand mark and app icons`.

## Phase 4: User Story 2 — Icons (P2)

Independent test: every concept in the inventory appears with its assigned icon, there are 0 axe
violations, and each control's name is announced once.

- [X] T011 [US2] Write tests first in `e2e/tests/portfolio-icons.spec.ts`. It covers:
  - each inventory concept's icon on its template;
  - icon-only controls having an accessible name and a tooltip on hover and focus, with Escape hiding the tooltip;
  - decorative icons being `aria-hidden`;
  - external links being marked.
- [X] T012 [P] [US2] Add icons to the shell, in `Navigation.tsx`, `Appearance.tsx` and
  `LanguageSwitch.tsx`. The menu (with menu and close icons), the theme options and the language
  options all keep their visible text.
- [X] T013 [P] [US2] Add icons to the actions and contact, in `features/portfolio/components/ResumeLink.tsx`,
  `CopyAddress.tsx` and `ProfileLinks.tsx`, and to the contact page. Copy becomes icon-only with a
  `Tip`, and its "Copied" state stays visible.
- [X] T014 [P] [US2] Add icons to the project facts and links in `EntryRow.tsx` and the project
  pages, and to the back link and the 404 status.
- [X] T015 [US2] Apply the text reductions listed in research R7, but only where the meaning holds
  in both languages. Update `apps/web/src/i18n` messages in `en` and `vi`.

★ **Checkpoint C**: all portfolio suites pass, including axe at 320, 390 and 1,440 px.
Commit `feat(web): add icons to public navigation, actions and facts`.

## Phase 5: User Story 3 — Documentation (P3)

- [X] T016 [US3] Update DESIGN.md with:
  - a Brand section covering provenance (AI-assisted, owner-approved), the variants, clear space,
    minimum size and misuse rules;
  - the icon inventory table, which T003 checks;
  - the sizes, stroke and labelling rules;
  - the tooltip behaviour;
  - the before and after text reductions.
- [X] T017 [US3] Show the logo variants and the icon set in both themes on the design-system
  preview page (`features/design-system`).

★ **Checkpoint D**: commit `docs(design): document the NNK brand and icon system`.

## Phase 6: Verification

- [X] T018 Regenerate both visual suites in the pinned container, review every diff, and commit the
  reviewed references. Record the result in `specs/003a-brand-and-icons/acceptance.md`.
- [X] T019 Run the performance harness and Lighthouse on all public templates. Record:
  - the JavaScript and CSS deltas (JS ≤ 5 KB gzip over the 003 baseline);
  - the size of the brand files (≤ 30 KB);
  - *lab interaction latency*, kept separate from field INP, which is not measured.
- [X] T020 Bundle scan: check that only inventory icon names appear in `.next/static`. Run
  `make check`, the full development e2e suite and `make e2e-prod`.
- [X] T021 Write `acceptance.md`, mapping each scenario and SC-001 to SC-007 to evidence. Commit
  `docs(spec): record 003a-brand-and-icons acceptance`.

## Phase 8: User Story 4 — Compact header controls (P2, owner decision 2026-12-22)

- [ ] T022 [US4] Update e2e tests first: language and appearance are dropdowns (open, choose,
  Escape returns focus, outside click and focus-out close, one open at a time, no-JS language
  links) in `e2e/tests/portfolio-icons.spec.ts`, and adapt `design-system*.spec.ts`,
  `portfolio-shell.spec.ts`, `portfolio-a11y.spec.ts` and the performance harness to open the
  dropdowns.
- [ ] T023 [US4] Add the `Expand` concept (chevron-down) to the inventory, `paths.json` and the
  DESIGN.md table.
- [ ] T024 [US4] Build one `Dropdown` primitive on `<details>`/`<summary>` (works without
  JavaScript, no CSP change) with Escape, outside-click and focus-out handling in
  `features/design-system/shell/Dropdown.tsx`.
- [ ] T025 [US4] Rebuild `LanguageSwitch.tsx` and `Appearance.tsx` on it (FR-016, FR-017), keeping
  their persistence and routing; remove the wide-only tooltip options and the 1,200–1,439 px
  exception from `tokens.css`.
- [ ] T026 [US4] Update DESIGN.md (Masthead, Icons, Text reductions) and record the change.
- [ ] T027 Regenerate both visual suites, review every diff, run the performance harness, one full
  `make check`, and update `acceptance.md`.

## Phase 7: Owner-gated (not blocking)

- [ ] TC01 The owner reviews `generated/sheet.png` for legibility at 16, 32 and 48 px (FR-005).
- [ ] TC02 Moderated SC-001 check with five participants on real content.
- [ ] TC03 Manual screen-reader pass for SC-007, including both dropdowns (US4-4).

## Dependencies

- T001 → T003 → T004 → T005.
- T002 → T006 → T007 → T008, T010.
- US2 (T011–T015) needs T005. US3 needs US1 and US2. Phase 6 runs last.
- T012, T013 and T014 can run in parallel because they touch different files.
