# Feature Specification — Design System & Application Shell

**Feature branch** `002-design-system` · **Created** 2026-12-20 · **Status** Approved for planning

The owner approved this specification and Editorial Minimalism on 2026-12-20,
including the preference, typography, contrast and security requirements below.
Implementation and acceptance remain pending.

**Input** Apply Editorial Minimalism to the web app's design system. Let readers
navigate a responsive shell, choose English or Vietnamese and control appearance.
Let maintainers inspect every supported state in a development-only showcase.

[Product context](../../PRODUCT.md) · [Impeccable design brief](../../DESIGN.md) ·
[Constitution](../../.specify/memory/constitution.md) · [Foundation audit](../../docs/audits/001-foundation-architecture-audit.md)

**Boundary** The showcase is the only new destination. It demonstrates the future
public shell using real, translated specimen text and working in-page links. This
feature introduces no public pages, portfolio content, contact flow, authentication
or private workspace. The [foundation status page](../001-platform-foundation/spec.md)
retains its existing behavior and language under FR-011.

## User Scenarios & Testing

All four stories are required for acceptance. P1 covers the reader experience.
P2 covers the maintainer's reference. Development-only access applies throughout.

### User Story 1 — Read and navigate at any width (P1)

As a reader, I can find the main text, move between sections and return to the top
with touch, a keyboard or assistive technology.

**Why P1** A reader arriving on a phone must be able to reach the writing immediately.

**Independent test** Open the specimen in one language and appearance. Use only the
keyboard to reach the first heading, last section and footer at narrow and wide widths.

**Acceptance scenarios**

1. **Given** a new visit, **when** I press Tab and activate the skip link, **then**
   focus moves past the header to the main content and the next Tab stays in reading order.
2. **Given** a wide header, **when** I choose Components, **then** its heading receives
   focus, the section address updates and the current link is visibly and audibly identified.
3. **Given** a compact header, **when** I open the menu, **then** I can reach every
   link and preference in order. Escape closes it and restores focus to the opener.
   Choosing a section closes it and moves focus to that heading.
4. **Given** the final section, **when** I follow the footer's return link, **then**
   focus returns to the page start and I can reach the navigation again.

### User Story 2 — Keep my place across languages (P1)

As a reader, I can follow a shared link and switch languages without losing the
section I am reading or my appearance preference.

**Why P1** Both languages need a complete reading and navigation experience.

**Independent test** Open a Vietnamese section link in a fresh browser, switch to English,
reload and go Back. Inspect the page language, title, labels and focused section.

**Acceptance scenarios**

1. **Given** a Vietnamese link and an English browser, **when** the page first appears,
   **then** the title, document language, text, controls and assistive labels are Vietnamese.
2. **Given** the color section, **when** I switch languages, **then** the equivalent
   heading is in view, the address reflects the new language and the appearance is unchanged.
   Reload keeps the new language and Back restores the previous language and section.
3. **Given** either language, **when** I expand navigation and change a preference,
   **then** expanded, selected and unavailable states have meaningful localized names or
   descriptions. Language choices retain their native names.
4. **Given** a first visit to the unqualified preview, **when** I have no valid saved
   choice, **then** I reach English, regardless of browser language. After I choose
   Vietnamese and reopen the unqualified preview in the same browser, I reach Vietnamese.
5. **Given** saved Vietnamese, **when** I open an explicit English address, **then** I
   see English without changing my saved choice. Switching to Vietnamese and back to
   English saves English. Each switch preserves the equivalent path, query and section.
6. **Given** unavailable storage, **when** I switch language, **then** the explicit
   address still works on reload. A new unqualified visit defaults to English.

### User Story 3 — Choose a comfortable appearance (P1)

As a reader, I can follow my device or choose a fixed light or dark appearance.

**Why P1** The first visible page and every subsequent section should respect my choice.

**Independent test** Change device appearance before and during a visit. Try each mode,
reload, and repeat with preference storage blocked.

**Acceptance scenarios**

1. **Given** no valid saved choice, **when** I open the page on a dark device, **then**
   System is selected and the first visible frame is dark. Switching the device to light
   updates the page while System remains selected.
2. **Given** either fixed mode, **when** I change the device setting, follow a link or
   reload, **then** my chosen mode remains in effect with no flash of the opposite palette.
3. **Given** a fixed choice, **when** I return to System, **then** the current device
   appearance applies immediately and subsequent device changes take effect.
4. **Given** storage is denied, **when** I choose a mode, **then** it still works on
   the current page. A fresh visit with no readable choice starts in System.

### User Story 4 — Inspect the system safely (P2)

As a maintainer, I can compare the actual shell and reusable parts in one place
without publishing test content or requiring live business data.

**Why P2** A working reference makes inconsistent styles and missing states visible
before more pages depend on them.

**Independent test** Visit the showcase directly in development with the backend unavailable.
Compare its examples with live controls, then request the same addresses in production mode.

**Acceptance scenarios**

1. **Given** a development visit, **when** I browse the specimen, **then** I can inspect
   labeled token values and exercise the same controls used in the header and footer.
   Changing appearance updates both the examples and their displayed values.
2. **Given** reduced motion, **when** I open navigation, follow a link and change mode,
   **then** each result is immediate, with the same visible state and focus feedback.
3. **Given** any showcase address, **when** requested outside development, **then** it
   returns 404 without preview content, including on a direct visit or refresh.
4. **Given** either palette, **when** I exercise each component state and inspect each
   feedback example, **then** the label, boundary, state cue and focus indicator remain
   legible on each intended background, including when focused and selected together.

### Edge Cases

- On resize with the menu open, preserve a logical focus position. A hidden control
  cannot retain focus or remain in the tab order.
- A long heading, unbroken sample, larger text or delayed font must wrap without
  covering controls, clipping accents or causing page-wide horizontal scrolling.
- Unsupported locale paths return 404. Invalid language preferences fall back to English.
  Unknown section fragments leave the page usable
  at the top. A missing translation fails the completeness check. If encountered at
  runtime, display the English equivalent marked as English, never a raw lookup key.
- If the device reports no appearance preference, System resolves to Light. A corrupt
  saved choice behaves like a first visit.

## Requirements

### Functional Requirements

| ID | The feature must provide | Verified by |
| --- | --- | --- |
| FR-001 | Semantic tokens for both palettes, type, spacing, measure, corners and motion. Include error, success, warning, focus, border and disabled roles. The shell and specimens share the [design brief](../../DESIGN.md) roles with no component-specific color literals. | SC-001, SC-004 |
| FR-002 | A bounded set of reusable components and states as listed below, with the same appearance and behavior wherever repeated. | SC-001, SC-004 |
| FR-003 | A skip link, labeled header navigation, one main region with one page heading and ordered sections, and a footer with a return link. All destinations work. No links to private or unbuilt areas. | SC-002, SC-004 |
| FR-004 | Inline navigation when it fits and a labeled, collapsible menu when it does not. Both offer the same destinations and preferences. Expose the current section and expanded state. Support the focus behavior in Story 1. | SC-002, SC-004 |
| FR-005 | Light, Dark and System choices with an identifiable selection. Respect the first-frame, live device changes and failure behavior in Story 3. Remember a valid selection across visits in the same browser when allowed. | SC-003 |
| FR-006 | Complete English and Vietnamese versions, including page title, description, navigation, visible text, status feedback and accessible names. Declare the document language (`lang`) and reciprocal language alternatives (`hreflang`) for each version. | SC-002, SC-004 |
| FR-007 | A switch labeled with “English” and “Tiếng Việt”. Persist explicit user selections across visits when possible. Honor direct links from first display. Preserve the equivalent route, section and query on switching, reload and history navigation independently of storage. | SC-002, SC-003 |
| FR-008 | Native system sans-serif and monospace stacks in the approved roles, with no downloaded fonts or preloads, each specimen rendered in one platform face including Vietnamese letters and combining marks. Refined 2026-12-21 from self-hosted fonts. Preserve the existing Content Security Policy (CSP) and security headers. | SC-002, SC-005 |
| FR-009 | WCAG 2.2 AA across both palettes, with keyboard access, visible unobscured focus, state cues beyond color, readable contrast, reflow and no focus trap. Honor reduced motion throughout. | SC-002, SC-004 |
| FR-010 | A development-only, non-indexable showcase inside the shell. Include token names and values, bilingual type samples, interactive examples, state descriptions and short keyboard and motion guidance. Use only local sample content. | SC-001, SC-004, SC-005 |
| FR-011 | Keep showcase content and links out of production responses, navigation and discovery files. Preserve the foundation status page, production 404 at `/`, security headers and all existing checks. | SC-005 |

### Component inventory

| Family | Required examples and behavior |
| --- | --- |
| Layout | Page container, reading column, section and rule. Show short and wrapping headings. Sections are unnumbered (polish 2026-12-21). |
| Type | Page title, section heading, subheading, general paragraph, article specimen, caption and inline code with both languages represented in each role. |
| Feedback | Error, success and warning specimens with localized labels and a cue beyond color. |
| Actions | Text link, primary and secondary button. Show idle, hover, keyboard focus and press. Demonstrate disabled buttons that cannot activate, with an explanation. |
| Preferences | Language links and an appearance choice group. Expose selected and unselected states, including System's effective appearance. |
| Shell | Skip link, masthead, section links, compact menu, main content and footer. Show current and inactive links and closed and expanded navigation. |

### Key Entities

- **Reading location** — the selected language, showcase path and section in a
  shareable address. Each section has the same identifier in both languages.
- **Language preference** — English or Vietnamese, saved only after a deliberate
  selection. An explicit route takes precedence for that visit. Unqualified visits
  use the saved preference, then English. No account or browser-language detection.
- **Appearance preference** — the reader's chosen mode. The visible palette can
  change independently while System is selected. No account or server record is needed.

## Success Criteria

### Measurable Outcomes

- **SC-001** Every token family and component state in the inventory has a labeled,
  inspectable example. Comparing the live shell and its examples yields zero mismatched
  values for equivalent roles and states in either palette.
- **SC-002** At 320, 390, 768, 1,024 and 1,440 CSS px, both languages in both effective
  palettes complete the navigation and language journeys with zero dead links, lost
  sections, untranslated interface strings, clipped glyphs or horizontal page overflow.
  Verify titles, document language, alternate links and address preservation on direct
  visits and language switches. Verify saved, conflicting, invalid and blocked language
  preferences. Repeat reflow with 200% text size and unavailable fonts. Check every
  delivered family for Vietnamese glyphs and render composed and decomposed samples
  in every used weight without accidental fallback or clipped marks.
- **SC-003** All three modes pass Story 3 against both initial device settings.
  First-load and reload recordings show zero frames with the opposite palette.
  Changing the device affects only System. Invalid and unavailable storage both pass.
- **SC-004** All primary journeys can be completed by keyboard and screen reader.
  Meet WCAG 2.2 AA with zero automated violations. Verify every applicable rest,
  visited, hover, pressed, focused, current, selected, expanded, collapsed and disabled
  state, including combinations and feedback, in both palettes. Require at least
  4.5:1 for all text and 3:1 for essential indicators, control edges and focus rings.
  These project thresholds also cover large text and disabled examples.
  Standalone targets are at least 44 × 44 CSS px. Reduced motion leaves zero
  nonessential transitions or animated scrolling.
- **SC-005** Both localized development previews remain usable and marked `noindex`
  during a backend outage. All three preview addresses return 404 in test and
  production environments, with zero references in navigation or discovery files.
  The existing readiness, degraded-state, recovery, production and security checks
  continue to pass with zero external font requests, incorrect-theme flashes, new
  policy violations or weakened CSP directives.

### Evidence required for later acceptance

Record automated coverage for every scenario, including each story's primary journey
in Playwright and axe results in both languages and palettes. Retain real mobile-width
and desktop browser evidence, first-frame captures, and manual results for keyboard
order, focus, screen-reader announcements, text resizing, reflow, forced colors and
reduced motion. Record the commands, environment and outcomes with the feature.
Include state contrast measurements and visual regression comparisons.

## Assumptions

- The existing web app is the sole consumer. The foundation's application environment
  determines preview availability, including local development containers running a
  production build. No new service, account, data adapter or stored business data is needed.
- No changes to the backend, database, API contracts or generated client,
  infrastructure, workflows, quality gates or Feature 001 evidence. GitHub CI,
  branch protection and remote acceptance verification remain deferred.
- Public launch, public locale routing, indexing, search metadata and public-page
  performance evidence belong to the first public feature under constitution
  Principle V. This preview cannot serve as acceptance evidence for that launch.

### Approved decisions

- In development, `/dev/design-system` opens the preferred localized preview at
  `/en/dev/design-system` or `/vi/dev/design-system`. System is the default appearance.
- Keep the [neutral masthead, typography and palettes](../../DESIGN.md) until branding
  is established. The article specimen demonstrates the future reading role only.
