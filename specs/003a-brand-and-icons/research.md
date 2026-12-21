# Research: Brand and Icons

## R1 Asset intake and provenance
- **Decision**:
  - A1 is the owner-approved AI-assisted gradient PNG. It is committed byte-for-byte as
    `src/brand/source/nnk-logo.png`.
  - `provenance.json` records the original filename, the date, the SHA-256 hash, that it was
    generated with ChatGPT, and the owner's approval on 2026-12-21.
- **Rationale**: Provenance is honest and traceable. The repository is public, and the logo is
  public by design.

## R3 Processing the approved PNG
- **Decision**: one script, `apps/web/scripts/brand.mjs`, with no options. It works in three
  steps.
  1. **Master**: remove the white background with colour-to-alpha against white:
     - alpha = 1 − min(r, g, b)/255;
     - each channel is then unmixed from white.
     - Laying the result back over white reproduces the source exactly. The test checks this.
  2. **Crop**: find the empty band of rows between the monogram and the name, and cut there.
     - This gives `monogram.png` and `lockup.png`, each trimmed to its content.
  3. **Dark lockup**: map the navy name pixels to the dark theme's text colour, keeping their
     alpha.
     - The gradient monogram stays the same in both themes, provided its darkest pixels reach at
       least 3:1 against the dark surface. The script measures this and fails if they do not.
- **Rationale**: This is the simplest processing that keeps the geometry. It needs no tracing,
  no SVG and no masks.
- **Alternatives considered**:
  - Vectorising the PNG. Rejected: it would redraw the logo.
  - CSS masks. Not needed unless the contrast check fails.

## R4 Variants and favicons
- **Decision**: the script resizes with Lanczos resampling, through the copy of `sharp` that comes
  with Next. It writes:
  - the masthead monogram at 1x, 2x and 3x (`public/brand/mark-{h}.png`);
  - `app/icon.png` at 32 px and `app/apple-icon.png` at 180 px;
  - `public/brand/icon-192.png` and `icon-512.png`, plus `maskable-512.png` with the monogram
    inside the central 80 % on a `--surface` tile;
  - `generated/sheet.png`, a legibility sheet at 16, 32 and 48 px on light and dark.

  `app/manifest.ts` lists the 192, 512 and maskable icons. The old `icon.svg` is removed.

  `--check` regenerates everything in memory and compares hashes; `make check` runs it. A small
  Dockerfile line copies `public/` into the standalone image.
- **Risk**: if Next stops bundling `sharp`, the script stops with a clear message.

## R5## R5 Masthead and identity
- **Decision**:
  - The desktop masthead (≥ 768 px) shows one home link: the inline monogram plus the profile's
    display name as live text in system type.
  - On mobile, it shows the monogram alone. The link's `aria-label` is the display name, and the
    name stays in the home page's first screen.
  - The name comes from profile content, not code. The fixtures stay "Alex Example", and the owner
    sets "Nguyễn Nam Khánh" (D4) in TC01.
  - The full lockup appears only on the share image (TC09) and in the preview page specimen.
- **Rationale**: This follows the owner's Q2 = B decision.

## R6 Icon and tooltip conventions
- **Decision**:
  - Icons are sized in `em` units at the type steps: 1em in body text, 1.25em in the masthead.
    Stroke 1.75, `currentColor`, aligned with flex and the existing gap token.
  - Decorative icons get `aria-hidden="true"` and `focusable="false"`. Icons are never animated,
    and forced-colours mode uses `CanvasText`.
  - Icon-only controls are used sparingly:
    - the copy action, which changes to a visible "Copied" with a `role=status` message;
    - the external-link marker, which is not a control.
  - The Menu button keeps its visible text, because touch screens have no hover.
  - Theme and language options sit in the panel with visible text plus icons.
  - `Tip` is a visual duplicate of the accessible name, marked `aria-hidden`, so it is not
    announced twice (SC-007). It shows on `:hover` and `:focus-visible`, stays open while the
    pointer is over it, and hides on Escape through the existing Navigation key handler (WCAG
    1.4.13).
- **Rationale**: FR-008 requires that icon-only controls never depend on hover alone.

## R7 Text reductions
- **Decision**: Candidates are reviewed in implementation. Each one is listed in DESIGN.md with
  its before and after text in both languages (FR-010). Initial candidates:
  - the "(opens in a new tab)" wording on profile links becomes an external icon plus
    visually-hidden text;
  - the résumé "Download PDF, 120 KB" text becomes a download icon plus "PDF · 120 KB";
  - the project-fact labels "Role:", "Period:" and "Stack:" become icons plus visually-hidden
    labels, but only where the values are self-evident. Otherwise the labels stay.

  Primary navigation, Contact and Résumé keep their full text.

## R8 Verification
- **Decision**:
  - The visual suite is regenerated in the pinned container in two passes: after Track I, and
    after A1. Every diff is reviewed, image by image, before acceptance (SC-006).
  - axe runs in every suite at 320, 390 and 1,440 px.
  - Lighthouse runs on all public templates; the harness reports JS and CSS deltas and "lab
    interaction latency".
  - Reports and `acceptance.md` label that metric as **lab**, distinct from **field INP**, which
    is unmeasured until 009.
  - A new `brand.spec.ts` checks the masthead, the icons and the manifest.
