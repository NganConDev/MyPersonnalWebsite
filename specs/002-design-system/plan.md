# Implementation Plan — Design System & Application Shell

**Branch** `002-design-system` · **Date** 2026-12-20 · **Status** Approved for task breakdown

The owner approved the architecture, preference policy, fonts, semantic palettes,
performance budgets and dependency choices on 2026-12-20. Runtime evidence remains pending.

**Input** [Approved specification](spec.md) at `0a47b78` and [Impeccable design brief](../../DESIGN.md).

## Summary

Build one bilingual, development-only reading surface inside the existing web app.
Use the real shell and components for the specimen. Render the document, language
and initial appearance on the server. Keep native links, landmarks and form controls
usable with minimal client interaction. Leave the foundation status page independent.

## Technical Context

| Concern | Decision |
| --- | --- |
| Platform | Existing Next.js 16.5.3 App Router, React 19.3.1, strict TypeScript 5.9, Tailwind CSS 4.3.5, Node 24.24.0 and pnpm 10.34.10. |
| Scope | One unqualified entry, two localized documents, three appearance modes, two effective palettes, one feature module. |
| Storage | Two small first-party preference cookies. No accounts, domain records, API adapters, remote fonts or external translation services. |
| Testing | Existing Node test runner, Playwright Chromium and axe. Real browser, manual assistive technology and visual evidence also required. |
| Release | No launch. No changes to Rust, PostgreSQL, contracts, generated clients, infrastructure, workflows, branch protection or security policy. Remote verification remains deferred. |

## Constitution Check

**Before Phase 0 — pass.** The owner approved a bounded frontend feature. The
[constitution](../../.specify/memory/constitution.md) allows this within the fixed
stack. No new service, package, data access, public route or exception is required.
[Research](research.md) covers layout isolation, preference rendering under CSP,
font delivery and visual checks. Existing acceptance gaps remain open.

**After Phase 1 — pass for planning.** No constitutional exception is requested.

| Principles | Review |
| --- | --- |
| I, VII | One feature in the existing web app. Reuse HTML, CSS, framework APIs and installed test tools. Extract shared code only after another feature needs it. |
| II, III | Strict TypeScript, server rendering and browser preferences only. No business logic, API endpoint, backend persistence, database access or contract changes. API workload and latency targets stay unchanged. |
| IV | Same-origin fonts, runtime access checks, validated preferences, nonce CSP and current headers. No new credentials or secrets. |
| V, VI | WCAG 2.2 AA, English and Vietnamese, responsive journeys and browser evidence in [quickstart](quickstart.md). No public route. Constitution V budgets remain mandatory at public launch. |
| VIII, IX | Pinned toolchain and local containers stay intact. The spec is committed separately. Plans and tasks require their own review. All existing gates remain in force before merge. |
| X | [Product](../../PRODUCT.md), [design](../../DESIGN.md), [specification](spec.md) and this Spec Kit plan retain distinct responsibilities. |

## Project Structure

### Documentation

| Artifact | Owns |
| --- | --- |
| [research.md](research.md) | Phase 0 evidence, alternatives and font fingerprints |
| [data-model.md](data-model.md) | Preference validation, lifetime, transitions and location |
| [contracts/README.md](contracts/README.md) | Browser routes, shell semantics and accessibility behavior |
| [quickstart.md](quickstart.md) | Future test commands, scenario coverage and evidence |

### Source layout

```text
apps/web/src/
├── app/
│   ├── globals.css
│   ├── (foundation)/{layout,page}.tsx
│   └── [locale]/dev/design-system/{layout,page}.tsx
├── features/design-system/
│   ├── tokens.css
│   ├── fonts/                 local faces, loader and license notices
│   ├── preferences.ts         pure parsing and selection rules
│   ├── locales/               typed English and Vietnamese dictionaries
│   ├── components/            type, layout, links, buttons and feedback
│   ├── shell/                 header, disclosure, preferences and footer
│   └── showcase/              server specimens and interactive examples
├── design-system.test.ts      discovered by the existing web test script
└── proxy.ts                   existing nonce handling and preview routing
e2e/tests/
├── design-system.spec.ts
├── design-system-gate.spec.ts
└── design-system-visual.spec.ts
```

Paths describe future changes only. Routes compose the feature. The shell
uses its components and preferences. Examples consume those same parts.
Components never import the showcase. Keep `globals.css` for the existing base
styles and import it from each root. Move the current status layout and page
together into the URL-neutral group, adjusting only relative imports. Keep its
metadata, readiness adapter, test identifiers, status copy and production 404.

## Architecture

### Routing, rendering and access

- Extend the existing proxy with explicit matchers for the three preview paths
  that cover prefetch headers too. Keep existing exclusions and handling elsewhere.
  Reuse the nonce and CSP response path for every outcome. Before redirects,
  return an empty 404 unless runtime `APP_ENV` is development. Enforce this for
  direct requests, browser navigation, client transitions and prefetches. Resolve the
  unqualified entry in the proxy with a fixed same-origin destination. It needs
  no page or API handler.
- Guard the localized root, page and metadata independently before reading
  dictionaries or rendering. Await request-bound rendering, validate the locale
  against a closed set and fail closed with `notFound()` before any streaming
  boundary. Avoid static export, cached preview HTML, early loading fallbacks
  and prefetch-dependent authorization. See [R1](research.md).
- The new root emits `html` language, appearance and font classes in the first
  response. Generate translated metadata and reciprocal links server-side.
  Keep specimens and dictionary imports server-only. Pass small strings and
  initial choices to interactive components. A single image can contain generic
  client assets. Do not embed sample copy, route lists or dictionaries in them.

### Tokens, typography and reusable components

- Use scoped CSS custom properties for palette values, then semantic aliases for
  text, surfaces, interaction, feedback, borders and disabled states. Define type,
  space, measure, radius, focus and motion scales alongside them. Bind Tailwind
  utilities with `@theme inline` where useful. Resolve all roles through the
  [approved design table](../../DESIGN.md). Test for missing roles and literal
  colors outside the palette. Read resolved specimen values from computed CSS
  after palette changes so the showcase cannot drift from the actual tokens.
- Package [the checked TrueType sources](research.md) for `next/font/local`,
  using normal variable WOFF2, `display: swap`, route-scoped classes and measured
  fallbacks. Disable preload by default. Enable it for Geist or Newsreader only
  where a cold trace proves initial viewport use and a benefit. Never preload
  mono. Verify the actual WOFF2 glyphs, rendering, licenses and network bytes.
  Commit reviewed assets, notices, hashes and provenance during implementation. The
  standalone image already copies built static assets. No runtime download,
  remote stylesheet, inline style attribute or extra Docker copy is required.
- Use native headings at the document's actual levels, anchors for movement,
  buttons for actions, a fieldset of radios for mode and text-backed feedback.
  Style small, explicit variants with classes. Forward native labels, focus and
  disabled behavior. Use scoped styles for states, printed examples and controls.
  Do not introduce a generic polymorphic framework, icon kit or new form system.

### Server and client boundaries

| Server owns | Browser enhancement |
| --- | --- |
| Document, translated content, neutral masthead, skip link, reading column and footer | Disclosure state, Escape, resize focus recovery, current fragment and focus after navigation |
| Preference defaults, initial radio value and same-origin locale links | Persist deliberate choices, update appearance immediately, preserve search and fragment on language changes |
| Sections, tokens, type samples and control descriptions | Live resolved token readouts and interactive states using the real controls |

Keep client boundaries at the controls. Pass server-rendered children to the
interactive navigation where useful. No app-wide state provider. Use CSS for
layout, palette resolution and reduced motion. No theme bootstrap script,
post-mount theme replacement or hydration-warning suppression.

### Appearance and internationalization

Use the [state model](data-model.md) as the single preference contract. Apply
its 365-day policy only to validated explicit choices. A route locale overrides
the saved language for that visit. The defaults are English and System.
Await incoming cookies at request time. Apply fixed modes to the document root
and synchronize `color-scheme`. System starts with Light defaults and a dark
media override, including before hydration. Only update the textual System
indicator from the device listener. Choosing a mode changes the root attribute
synchronously and attempts to persist it. Keep backgrounds and text out of
theme transitions. A blocked write leaves the current page functional. Verify
the initial document and first paint, every captured frame through hydration,
then live device changes in all three modes under the unchanged nonce CSP.

Use a typed key set and two explicitly mapped dictionary imports. Check key and
placeholder parity, accessible labels and bilingual samples. Use ordinary
document links between locales, preserving the current search and fragment
without routing through the unqualified entry. Save only direct user choices.
No browser-language inference or redirects on unrelated paths. Avoid a
client-only translation pass and loading both message catalogs in the browser.

### Shell, showcase and accessibility

Follow the [interaction contract](contracts/README.md). Keep one navigation
region in document order. Collapse to an in-flow disclosure when translated
labels and controls no longer fit. Start testing the switch at 64 rem, adjust
to the longer translation, and let labels wrap at text zoom. Keep links
available without scripting. Move the margin label above headings on narrow
screens. Use a visible focus ring, native tab order, localized state cues,
forced-color support and immediate feedback under reduced motion.

The preview is the only consumer. Its three sections demonstrate the inventory
from the spec, including future article typography, every feedback role and
combined interaction states. Use local copy, no readiness calls and no fake
portfolio or private destinations. Run the [validation matrix](quickstart.md)
against the production-built local container. Compare actual state pairs in
both palettes alongside axe, real-device manual checks and reviewed screenshots.

## Performance and dependencies

**Approved local budgets** — use the production-build comparison and fixed
browser profile in the [validation guide](quickstart.md). Results remain pending.

| Measure | Target and method |
| --- | --- |
| Initial browser code | At most 15 KiB additional JavaScript and 10 KiB additional CSS, gzip. Compare unique initial response bodies against `/` from the same build using identical compression. Record raw totals and the difference. |
| Fonts | At most 384 KiB combined WOFF2 transfer on a cold preview, at most two font preloads and zero font requests from the foundation page. Confirm warm-cache reuse. |
| Reading stability | CLS ≤ 0.1 and mobile lab LCP ≤ 2.5 s. Inspect delayed-font reflow, theme filmstrips and interaction traces. Keep input response within 200 ms in the lab. Field INP remains unmeasured until public traffic exists. |

No new runtime, npm, Rust, test or infrastructure dependency is approved.
Use a pinned, one-time offline WOFF2 encoder if matching verified web fonts are
unavailable. Record its version with the assets. Keep conversion out of normal
builds. Recheck coverage, notices and measurements before accepting the files.

## Risks and approval boundary

| Risk | Resolution required during implementation |
| --- | --- |
| Moving the root or proxy changes the status page, CSP or 404 behavior | Exercise direct, prefetched and streamed requests in all three environments and rerun the existing status and TLS suites. |
| A compressed face loses marks, exceeds budget or shifts lines | Compare the delivered files with R3, inspect Vietnamese at every weight and record cold/warm transfer and layout measurements. |
| Preference storage is blocked or browser history restores stale state | Verify first paint with scripts delayed, blocked writes, direct links, Back and Forward. |
| Screenshot differences obscure real regressions | Pin the baseline host, review initial images, retain before/after evidence and record manual screen-reader results. |

Run `/speckit-tasks` and explicitly run `/speckit-analyze` after the separate
plan commit. Resolve all critical and high findings before implementation.
Plan approval does not authorize application changes or remote operations.
