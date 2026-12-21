# Feature Specification: Brand and Icons

**Feature Branch**: `003a-brand-and-icons` (from `003-public-portfolio` at `803b045`)

**Created**: 2026-12-21

**Status**: Approved (owner, 2026-12-21)

**Input**: User description: "Feature 003A — Brand and icons. Owner's original NNK logo with
geometry preserved; desktop and mobile branding; light/dark variants; favicon and app icons; Lucide
React icons; consistent navigation, actions, contact icons, project metadata; accessible labels and
tooltips; reduce unnecessary text without hurting usability; update DESIGN.md; visual regression,
a11y, performance validation. Vector logo source missing: identify the required asset, don't
fabricate or redesign."

Product context is in `PRODUCT.md`; sequence and boundaries are in `docs/roadmap.md`.

## Required owner asset

The owner has shown the logo only as a screenshot. The screenshot is kept as a reference outside
git in `.local/003a/nnk-logo-reference.png`. It shows an interlocked "NNK" monogram above the
name "Nguyễn Nam Khánh", dark grey on white.

A screenshot cannot serve as the source. Tracing or redrawing it would change the geometry. The
feature needs **asset A1**, the owner's original logo, supplied by the owner in one of two forms:

- an original SVG (or an AI, EPS or PDF exported to SVG without changes); or
- a high-resolution PNG with a transparent background, at least 1,024 px wide for the monogram.

A1 must include:

- the monogram on its own, and the full lockup of the monogram with the name, either as separate
  files or as separable groups;
- the outlines exactly as designed;
- any rules the owner has for clear space, minimum size and the name's typeface.

The files `LogoYTKhanh*` found outside the repository are **not** the NNK logo and are not used.

A second reference arrived on 2026-12-21: a blue-gradient version saved as
`.local/003a/nnk-logo-gradient-reference.png`. It does not qualify as A1:

- it is 1,593 × 987 px with no transparency;
- its file records chatgpt.com as its download source, so it is a re-render, not the original
  artwork.

It shows the intended colour treatment, but it is not used as an asset.

Everything in this feature except installing the mark can be built and verified before A1
arrives. Until then, the site keeps today's neutral masthead and its plain square favicon. No
placeholder mark, initials or lookalike is ever drawn.

## User Scenarios & Testing _(mandatory)_

### User Story 1 - Visitors recognise the owner's brand (Priority: P1)

A visitor opens any public page on a phone or a desktop and sees the owner's NNK mark in the
masthead, in the current light or dark theme. When they bookmark the page, add it to a phone home
screen or look at the browser tab, they see the same mark.

**Why this priority**: The mark is the one piece of identity the site still lacks. It ties every
page, tab, bookmark and shared link to the owner.

**Independent Test**: Install A1 and open every public template at 390 px and 1,440 px in both
themes. Check the masthead, the browser tab, the installed home-screen icon and the share image.

**Acceptance Scenarios**:

1. **Given** a desktop width, **When** any public page loads, **Then** the masthead shows the logo
   as supplied, and the logo links to the home page in the current language.
2. **Given** a phone width (320–480 px), **When** a page loads, **Then** the masthead shows the
   compact form defined in FR-003 without horizontal scrolling, and the logo keeps its accessible
   name.
3. **Given** the dark theme, **When** a page loads, **Then** the mark appears in the dark-theme
   variant with at least 3:1 contrast against its background, and its geometry is identical to the
   light variant.
4. **Given** a browser tab, a bookmark, an iOS or Android home-screen shortcut, or a link preview,
   **When** the site is shown there, **Then** it uses an icon made from the supplied monogram.
5. **Given** A1 has not been supplied, **When** the site is built, **Then** the masthead and icons
   stay neutral, and no drawn substitute appears.

---

### User Story 2 - Icons make actions and facts faster to scan (Priority: P2)

A recruiter scans the site and picks out actions (download the résumé, copy the address, open a
profile, change language or theme) and project facts (role, period, stack, links) faster, because
each one carries a consistent icon.

**Why this priority**: Icons speed up scanning on a text-led site. They come after the mark
because the site already works without them.

**Independent Test**: Review every public template against the icon inventory in FR-006. Check
each icon's label, accessible name, tooltip, size and alignment in both themes and at both widths.

**Acceptance Scenarios**:

1. **Given** any action in FR-006, **When** it is shown, **Then** it has its assigned icon next to
   a visible text label. Icon-only controls are limited to those listed in FR-008.
2. **Given** an icon-only control, **When** it receives keyboard focus or a pointer hovers over it,
   **Then** a tooltip shows its name, and assistive technology announces the same name.
3. **Given** a decorative icon next to text, **When** a screen reader reads the control, **Then**
   it reads the text once and does not read the icon.
4. **Given** a link that opens another site, **When** it is shown, **Then** an external-link icon
   marks it, and the accessible name says that it leads to another site.
5. **Given** the same concept on two pages, such as "Résumé", **When** both are shown, **Then**
   they use the same icon.

---

### User Story 3 - The brand and icon rules are documented (Priority: P3)

The owner, or a later feature such as the workspace, uses the mark and icons correctly by
following DESIGN.md and the design-system preview page.

**Why this priority**: These rules keep later features (004 onward) consistent. They do not change
anything visitors see today.

**Independent Test**: Read DESIGN.md and the preview page and check that they cover every item in
FR-012.

**Acceptance Scenarios**:

1. **Given** DESIGN.md, **When** a developer adds a new action, **Then** the icon inventory tells
   them which icon, size and labelling rule to use.
2. **Given** the design-system preview page, **When** it is opened, **Then** it shows the logo
   variants, or a labelled "awaiting owner asset" state, and the icon set in both themes.

### Edge Cases

- **A1 is missing or incomplete**: the site keeps the neutral masthead and favicon, and the
  release check reports the missing asset. Examples are a lockup without a separable monogram, or
  a raster file only.
- **The monogram is unreadable at 16 px**: the fine interlocked strokes may merge at small sizes.
  We do not simplify the mark ourselves. The owner either supplies a small-size version or accepts
  the monogram as it renders at that size, and the decision is recorded.
- **The name typeface**: the logo sets the name in its own typeface. The masthead does not mix
  that artwork with live system text in a way that makes the name appear twice.
- **Vietnamese diacritics in the name** (ễ, á) must stay intact in every variant.
- **Windows High Contrast and forced colours**: the mark stays visible because it follows the
  system text colour, and icons stay visible.
- **Reduced motion**: icons and the mark never animate.
- **Long Vietnamese labels** next to icons wrap cleanly at 320 px.
- **Printing**: the mark prints in black, and icons do not hide label text.

## Requirements _(mandatory)_

### Functional Requirements

**Logo and identity**

- **FR-001**: The site MUST use the owner's logo only from asset A1. Its geometry MUST NOT be
  changed: no redrawing, tracing, re-spacing, distorting or substituting another typeface. The
  only permitted transformations are uniform scaling, colour mapping to theme tokens, and cropping
  to the monogram where A1 separates it.
- **FR-002**: On widths ≥ 768 px, the masthead MUST show the A1 monogram beside "Nguyễn Nam
  Khánh" in native system type, as one link home.
- **FR-003**: On widths < 768 px, the masthead MUST show the monogram alone. Its accessible
  name MUST be the owner's name, and the name MUST appear in the first screen of the home page.
- **FR-004**: The light and dark variants MUST differ only in colour. Each MUST meet at least 3:1
  contrast against its theme background. The mark MUST follow the system colour in forced-colours
  mode.
- **FR-005**: The site MUST provide:
  - a scalable tab icon that follows the theme where browsers support it;
  - small raster fallbacks;
  - a 180 px touch icon;
  - 192 px and 512 px app icons, including a maskable version with safe padding;
  - a web app manifest naming the site.

  All of these MUST be generated from the A1 monogram. Until A1 arrives, the current neutral icon
  remains.

  The monogram's legibility MUST be checked at 16, 32 and 48 px in both themes before anyone
  proposes an alternate small-size mark. Any alternate mark comes only from the owner.

**Icons**

- **FR-006**: The site MUST use one icon family (Lucide), with one icon per concept, recorded in
  an inventory in DESIGN.md. The inventory covers at least:
  - navigation: home, work, experience, about, contact, menu, close;
  - controls: language and theme (light, dark, system);
  - actions: résumé view and download, copy address, copied, external link, back;
  - contact channels: email, verified profiles;
  - project facts: role, period, stack, links;
  - status: success, error, not found.
- **FR-007**: Icons MUST be used at the type-aligned sizes and the single stroke weight defined in
  DESIGN.md. They inherit the text colour, so they meet the same contrast as their label.
  Interactive icons meet 3:1 as non-text content.
- **FR-008**: A control MAY show only an icon when all of these hold:
  - it is in the masthead and is a universally recognised control (menu, close, theme), or it is
    a repeated per-item action such as copy;
  - it has an accessible name in the current language and a tooltip on hover and focus;
  - its purpose is clear without the tooltip, including on touch screens where hover does not
    exist. The tooltip is a supplement and never the only way to learn what the control does.

  Primary navigation labels and primary actions (Contact, Résumé) MUST keep visible text.
- **FR-009**: Icons that sit next to text MUST be hidden from assistive technology. Icons MUST
  NOT be the only way to convey a state, such as copied or error.
- **FR-010**: Text MAY be reduced only where an icon plus a shorter label keeps the same meaning
  in both languages. Each reduction MUST be listed in DESIGN.md with its before and after text.
  No information a visitor needs may be removed.
- **FR-011**: Tooltips MUST:
  - appear on hover and on keyboard focus;
  - be dismissible with Escape;
  - stay visible while the pointer is over them;
  - never hold the only copy of information;
  - be localized.

**Documentation and quality**

- **FR-012**: DESIGN.md MUST document:
  - the logo variants, clear space, minimum sizes and misuse rules;
  - the favicon and app-icon set;
  - the icon inventory, sizes, stroke weight and labelling rules;
  - the tooltip behaviour;
  - the text reductions from FR-010.

  The design-system preview page MUST show all of these in both themes.
- **FR-013**: The changes MUST keep every Feature 003 acceptance result:
  - accessibility (axe, keyboard, reflow at 320 px);
  - SC-002 activation counts;
  - performance budgets;
  - publication safeguards.
- **FR-014**: The feature MUST add no backend, database, API, authentication, CMS or
  new-product behaviour. Lucide React is the only new application dependency, and only the icons
  that are used may be shipped. It MUST NOT change the colour palette, typography, layouts,
  accessibility policies or security policies, including the nonce-based CSP.
- **FR-015**: The release check MUST fail if production would ship any of these:
  - the neutral placeholder favicon while A1 exists;
  - a missing variant listed in FR-005;
  - a logo file not derived from A1.

### Owner decisions (2026-12-21)

- **D4 / Q1**: the displayed name is **Nguyễn Nam Khánh**, with diacritics, in both languages.
- **Q2**: the desktop masthead shows the A1 monogram beside the name, which is set in native
  system type as live text. The name typeface in the logo artwork is not used in the masthead.
- **Mobile**: the masthead shows the monogram alone. The owner's name stays clearly available in
  the page content (the home page's opening, About) and in the monogram link's accessible name.
- **Full logo**: the complete lockup is kept for branding surfaces. These are the share image, the
  design-system brand specimen, and the app-icon set where it fits. Any other use is listed in
  DESIGN.md first.
- **Dependency**: Lucide React is approved as the only new application dependency. Only the icons
  that are actually used may reach the site.

### Key Entities

- **Logo asset (A1)**: the owner's original vector file. It contains a monogram and a full lockup.
  Its provenance is recorded: who supplied it and when.
- **Logo variant**: a scaled or colour-mapped output of A1. Each has a purpose (desktop, mobile,
  tab icon, touch icon, app icon, maskable, share image) and a theme.
- **Icon inventory entry**: a concept with its icon name, size, the label rule (visible, or
  icon-only with a name) and localized names.

## Success Criteria _(mandatory)_

### Measurable Outcomes

- **SC-001**: Five people who have not seen the site open the home page at 390 px. In a moderated
  check, at least 4 of the 5 name whose site it is within 5 seconds. This needs A1.
- **SC-002**: Every icon-only control has an accessible name, and tooltip coverage is 100 %.
  Automated accessibility checks report 0 violations on every public template, in both languages,
  both themes, and at 320, 390 and 1,440 px.
- **SC-003**: Every instance of an action or fact in the FR-006 inventory uses its assigned icon.
  No unlisted icon appears.
- **SC-004**: Public pages still meet the constitution's budgets:
  - Lighthouse mobile: Performance ≥ 90, Accessibility, Best Practices and SEO ≥ 95;
  - LCP ≤ 2.5 s and CLS ≤ 0.1;
  - lab interaction latency ≤ 200 ms. This is measured in the browser harness and stands in for
    INP. It is not real-user INP, which needs field data and arrives with Insights (009);
  - the code sent per page grows by no more than 5 KB compressed;
  - all brand files together add no more than 30 KB.
- **SC-005**: The geometry of the logo variants matches A1. An overlay at the same scale shows no
  differing outline, and colour is the only difference.
- **SC-006**: Every visual difference from the Feature 003 references is reviewed and approved
  before the new references are accepted. The references cover 8 templates × 2 languages ×
  2 themes × 2 widths.
- **SC-007**: Screen-reader output for the masthead, the language and theme controls, the résumé
  actions and the contact page announces each control's name exactly once.

## Assumptions

- Feature 003 is the base. Its pending owner tasks (TC01–TC10), D4 and the manual checks remain
  pending and are not part of this feature.
- The owner supplies A1. All technical work can proceed and be verified against the neutral
  fallback, and installing the mark is one last, owner-gated task.
- The workspace (004 onward) will reuse the icon inventory. This feature builds no workspace
  screens.
- The colour palette, the native system type, the layout and the motion rules stay unchanged
  (DESIGN.md).
- The share image remains owner content (Feature 003 TC09). This feature only allows the mark to
  appear on it.
