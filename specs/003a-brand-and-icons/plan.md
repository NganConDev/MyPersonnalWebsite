# Implementation Plan: Brand and Icons

**Branch**: `003a-brand-and-icons` | **Date**: 2026-12-21 | **Spec**: [spec.md](spec.md)

## Summary

This feature adds the owner's NNK mark and a single Lucide icon system to the public site. It does
not change the palette, the type, the layouts or the security policies.

The work splits into two tracks:

- **Track I (icons)** runs now and covers:
  - the Lucide dependency and one inventory module;
  - icon and tooltip conventions;
  - icons on navigation, controls, actions, contact and project facts;
  - DESIGN.md and the preview page;
  - visual, accessibility and performance verification.
- **Track B (brand)** uses a small, deterministic script to turn the approved PNG (A1) into a
  transparent master, the monogram, the lockup and the favicon set.

Nothing is drawn, traced or vectorised.

## Technical Context

**Language/Version**: TypeScript 5 on Node 24.24.0; Next.js 16.5.3 and React 19.3.1.

**Primary Dependencies**:

- New: `lucide-react`, the only new dependency, approved and pinned exactly at install (R2).
- Reused: `sharp` 0.35.6 through Next's own dependency tree, used only by the brand script (R4).

**Storage**: Files only. The A1 source, its provenance record and the generated variants are
committed under `apps/web/src/brand/`, plus `apps/web/public/brand/`. The Dockerfile gains one `COPY`
line for `public/`. No database.

**Testing**:

- `node --test` unit tests for the inventory, provenance, the pipeline and geometry identity.
- Playwright suites for the portfolio, accessibility, visual (pinned container) and performance
  harness, plus Lighthouse 13.9.1.

**Target Platform**: The existing web container behind Caddy.

**Project Type**: Web, frontend only. No changes to `apps/api`.

**Performance Goals**:

- Public templates keep Lighthouse mobile Performance ≥ 90 and Accessibility, Best Practices and
  SEO ≥ 95, with LCP ≤ 2.5 s and CLS ≤ 0.1.
- JavaScript grows by no more than 5 KB gzip per page; all brand files together add no more than
  30 KB.
- **Lab interaction latency** stays ≤ 200 ms. This is the harness `input` metric, reported as a
  lab proxy. **Real-user INP is not measured.** Field data arrives with Insights (009).

**Constraints**:

- The nonce-based CSP stays unchanged: inline SVG, no inline `style`, no external fetches.
- Next.js file conventions are used for icons and the manifest.
- A1's geometry is never altered (FR-001).

**Scale/Scope**:

- 8 public templates in 2 languages and 2 themes.
- About 25 inventory concepts.
- 5 shell components, plus the portfolio components.

## Constitution Check

| Principle | Status |
| --- | --- |
| I Simplicity | Pass. One dependency, justified in R2. The image tool comes from Next's own dependencies (R4). There is no icon "system" beyond one re-export module and one small wrapper. |
| II Separation | Pass. Frontend only. |
| III Contracts | Pass. No API change. |
| IV Security | Pass. The SVG is sanitised to geometry only (R3), and the release check blocks unsanctioned files (FR-015). The CSP is unchanged. |
| V Performance, a11y, SEO | Pass. Budgets are rechecked on every template. Lab latency and field INP are reported separately. |
| VI Testing | Pass. Tests are written first for the inventory, the pipeline and geometry identity. All visual diffs are reviewed. |
| VII Modularity | Pass. Icons live in `features/design-system/icons`, and only that module may import `lucide-react` (enforced by lint). The brand lives in `src/brand`. |
| VIII Reproducibility | Pass. The pipeline is deterministic (fixed options, recorded hashes). Visual references are taken in the pinned container. |
| IX Atomic commits | Pass. Tasks are grouped by track and by commit. |

Re-checked after design: no violations, and Complexity Tracking is empty.

## Project Structure

```text
specs/003a-brand-and-icons/   plan.md research.md data-model.md quickstart.md contracts/
apps/web/
  src/features/design-system/icons/
    index.ts        inventory: semantic names mapped to Lucide icons (the only lucide-react import)
    Icon.tsx        wrapper defaults: size, stroke, aria-hidden, focusable=false, class "icon"
    Tip.tsx         visible tooltip for icon-only controls (aria-hidden duplicate of the name)
    icons.test.ts   the inventory matches DESIGN.md; no unlisted icons
  src/features/design-system/shell/  Shell, Navigation, Appearance, LanguageSwitch (icons added)
  src/features/portfolio/components/ ResumeLink, CopyAddress, ProfileLinks, EntryRow (icons added)
  src/brand/
    source/         A1 as supplied + provenance.json
    generated/      transparent master, monogram, lockup, contact sheet (committed)
  src/app/          icon.png, apple-icon.png, manifest.ts (icon.svg removed)
  public/brand/     masthead monogram (1x/2x/3x), 192, 512 and maskable icons
  scripts/brand.mjs        A1 → variants; --check fails if the outputs differ from the source
DESIGN.md                  brand, icon, tooltip and text-reduction sections
e2e/tests/                 portfolio suites updated; new brand.spec.ts (gated on A1)
```

**Structure Decision**: The icon module joins the design system that 002 and 003 already use. The
brand files sit outside `features` because they are an asset source, not a UI module.

## Phases (for /speckit-tasks)

1. **Icon foundation (I)**:
   - add `lucide-react` with an exact pin;
   - create the inventory module, `Icon` and the lint restriction;
   - write the tests first.
2. **Conventions (I)**: icon CSS (size and alignment tokens, forced colours), the `Tip` component
   and its Escape dismissal.
3. **Application (I)**:
   - shell: menu, language, theme;
   - actions: résumé, copy, external, back;
   - contact channels and profiles;
   - project facts;
   - status messages;
   - text reductions, each reviewed (FR-010).
4. **Documentation (I)**: DESIGN.md and the preview page with an "awaiting owner asset" state.
5. **Brand (B)**:
   - the script and its fidelity test (SC-005);
   - the masthead mark;
   - icons and the manifest;
   - a release-check rule (FR-015).
6. **Verification (I)**:
   - all suites and both visual suites, with every diff reviewed;
   - Lighthouse and the harness;
   - a manual screen-reader pass for SC-007.
7. **Owner-gated**:
   - review the legibility sheet;
   - run the SC-001 moderated check;
   - the Feature 003 TC items.

## Complexity Tracking

None.
