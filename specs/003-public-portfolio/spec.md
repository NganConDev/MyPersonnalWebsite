# Feature Specification: Public Portfolio

**Feature Branch**: `003-public-portfolio`
**Created**: 2026-12-21
**Status**: Approved 2026-12-21. D4 (displayed identity) is pending owner confirmation
**Input**: User description: "Feature 003 — Public Portfolio. Personal branding,
homepage, About, experience and education, skills, featured projects, project case
studies, resume viewing and download, contact and verified social links, SEO with
localized metadata, Open Graph, sitemap and canonical URLs, and responsive,
accessible public navigation. Reuse the Feature 002 design system. No invented
personal information."

Related: [PRODUCT.md](../../PRODUCT.md) · [DESIGN.md](../../DESIGN.md) ·
[Constitution](../../.specify/memory/constitution.md) ·
[Design proposal](design-proposal.md) · [Feature 002](../002-design-system/spec.md)

## Context

This is the first public surface of the site. Visitors decide within seconds, often
on a phone from a shared link, whether the owner can do the work they need. The
site persuades with proof: real projects, real history and a direct way to get in
touch. Every fact on it comes from the owner. Where content is missing, the site
says nothing rather than guessing.

Feature 002 established the visual system: Bright Ocean Blue semantic tokens,
native system type, Editorial Minimalism, Light/Dark/System appearance and
complete English and Vietnamese versions. Feature 003 reuses that system without
changing its palette or type.

Out of scope: authentication, the private workspace, a content management system,
blog authoring or listing, analytics, AI features, contact forms, backend or
database changes, hosting and deployment.

## User Scenarios & Testing *(mandatory)*

### User Story 1 — Judge fit in the first screen (Priority: P1)

A recruiter or prospective client opens a shared link on a phone. The first screen
shows who the owner is, what they do, the strongest proof and how to get in touch.

**Why this priority**: Most visitors decide here. Without it no other page is seen.

**Independent Test**: Open the homepage on a 390 px phone in each language and both
device appearances. Name, role, positioning statement, at least one route into the
work and the contact action are readable without scrolling past the first screen
plus one scroll.

**Acceptance Scenarios**:

1. **Given** a first visit to the site root, **when** the page appears, **then** it
   shows the owner's name, role and positioning in the visitor's resolved language,
   with no placeholder text.
2. **Given** the homepage, **when** the visitor scans it, **then** they reach the
   featured projects, a short experience summary and the contact action in that order.
3. **Given** a homepage link shared in a chat app, **when** it unfurls, **then** the
   preview shows the localized title, description and a share image.

---

### User Story 2 — Inspect real work (Priority: P1)

An engineering lead wants evidence of how the owner thinks. They open a featured
project and read a case study: the problem, the owner's role, the decisions and
trade-offs, the result, and links to the code or live product where public.

**Why this priority**: Proof over claims is the product's first principle.

**Independent Test**: From the homepage, open each featured project. Every case study
shows the required fields, and every outbound link resolves.

**Acceptance Scenarios**:

1. **Given** the projects page, **when** it loads, **then** featured projects appear
   first in the owner's chosen order, each with a title, one-sentence summary, role,
   period and technologies.
2. **Given** a case study, **when** it is read, **then** it shows context, the owner's
   role, approach, outcome and public links, and omits any section without
   owner-provided content.
3. **Given** a project without a case study, **when** it is listed, **then** it links
   only to its public destinations and never to an empty page.
4. **Given** a screenshot or diagram, **when** it is shown, **then** it has
   meaningful alternative text in the page language and does not shift the layout.

---

### User Story 3 — Review background and download the résumé (Priority: P1)

A recruiter checks experience, education and skills, then downloads a résumé to
share internally.

**Why this priority**: It is the recruiter's primary task and a common hiring
requirement.

**Independent Test**: From any page, reach the résumé in at most two activations,
view it in the browser and download it with a meaningful filename.

**Acceptance Scenarios**:

1. **Given** the experience page, **when** it loads, **then** roles appear in reverse
   chronological order with organization, title, dates, location or remote status,
   and concrete contributions.
2. **Given** the education section, **when** it loads, **then** it shows each
   institution, qualification and period exactly as the owner provided.
3. **Given** the skills section of About, **when** it loads, **then** skills are grouped by
   area and each group points to the projects or roles that demonstrate it. There are
   no percentage bars or self-ratings.
4. **Given** the résumé action, **when** it is used, **then** the visitor can view and
   download the document. The page states the document's language, format, size
   and last update.
5. **Given** a résumé exists in only one language, **when** the other language is
   active, **then** the action states which language the document is in.

---

### User Story 4 — Get in touch through a verified channel (Priority: P1)

A visitor who is convinced wants to contact the owner and trust that the channel is
genuine.

**Why this priority**: One clear next step on every page is a product principle.

**Independent Test**: From every public page, the contact action is reachable by
keyboard and opens the owner's chosen channel. Each social profile link resolves to
a profile that links back to the site or is confirmed by the owner.

**Acceptance Scenarios**:

1. **Given** any public page, **when** the visitor looks for contact, **then** a
   contact action is present in the navigation or footer and at the end of the main
   content.
2. **Given** the contact page, **when** it loads, **then** it shows the owner's
   preferred channel, the expected response time if provided, and the verified
   social profiles with their platform names.
3. **Given** a social link, **when** it is listed, **then** it has been marked
   verified by the owner, and unverified profiles are not shown.
4. **Given** the email address, **when** it is shown, **then** it can be copied as
   text and opened as a mail link.

---

### User Story 5 — Read the same site in either language (Priority: P2)

A Vietnamese-speaking or English-speaking visitor reads the whole site in their
language, and switches without losing their place.

**Why this priority**: Equal languages are a product principle, and both client
groups are expected.

**Independent Test**: Visit every public route in both languages, switch on each
page and confirm the equivalent page opens with matching metadata.

**Acceptance Scenarios**:

1. **Given** any public page, **when** the language is switched, **then** the
   equivalent page in the other language opens at the same section.
2. **Given** content that the owner has not translated, **when** the other language
   is active, **then** the page does not publish machine-translated text. The item is
   omitted, and the omission is reported in the content check.
3. **Given** any public page, **when** inspected, **then** the language, the
   alternate language versions and the canonical address are declared.

---

### User Story 6 — Find the site through search and links (Priority: P2)

A visitor searches for the owner's name or follows a link from a profile, and
search engines can index every public page in both languages.

**Why this priority**: Discoverability makes the rest of the work visible.

**Independent Test**: Validate the sitemap, robots rules, canonical and alternate
links, structured data and share metadata for every public route.

**Acceptance Scenarios**:

1. **Given** the sitemap, **when** it is read, **then** it lists every public page in
   both languages with alternates, and excludes development, status and private
   addresses.
2. **Given** any public page, **when** inspected, **then** it has a unique localized
   title and description, a canonical address and share metadata.
3. **Given** a page that does not exist, **when** it is requested, **then** a localized
   not-found page with a route home is returned with a 404 status.

### Edge Cases

- **Missing owner content.** A section with no owner content is omitted from the
  page, the navigation and the sitemap. It never shows placeholder text in a
  production build. The development build shows clearly marked placeholders.
- **Single featured project.** The homepage and projects page still read as complete
  with one project and with ten.
- **Long names and titles.** Vietnamese names with diacritics, long organization
  names and long project titles wrap at 320 px without overflow or clipping.
- **Résumé unavailable.** The action is omitted. No link to a missing file is shown.
- **External link failure.** An outbound link that stops resolving fails the content
  check before release.
- **Dates.** Current roles show "Present" in both languages. Dates use the active
  language's conventions.
- **No JavaScript.** All content, navigation, language links and the résumé remain
  usable. Only the appearance control may need script.
- **Shared link previews.** If no share image is provided, the preview falls back to
  title and description only.

## Requirements *(mandatory)*

### Functional Requirements

| ID | Requirement |
| --- | --- |
| FR-001 | Provide public pages for Home, About (including skills), Experience (including education), Projects, each project case study, Résumé and Contact, plus a localized not-found page. Pages and sections without owner content are omitted. |
| FR-002 | Show a consistent personal identity on every page: the owner's name as provided, role and a short positioning line. Use no invented logo or slogan. |
| FR-003 | Provide primary navigation to every published page, a skip link, the language switch, the appearance control and a persistent contact action. Collapse navigation on narrow screens using the Feature 002 behavior. |
| FR-004 | List projects with featured ones first in the owner's order. Show title, summary, role, period, technologies and public links. Link to a case study only when one exists. |
| FR-005 | Present case studies with context, role, approach, outcome and links. Owner-approved media has localized alternative text and reserved dimensions. |
| FR-006 | Present experience in reverse chronological order and education as provided. Present skills grouped by area and linked to their evidence. Use no self-ratings. |
| FR-007 | Let visitors view and download a résumé, with its language, format, size and last update shown. Support one document per language, or one document labeled with its language. |
| FR-008 | Provide a contact page and action using the owner's preferred channel. List only social profiles the owner has marked verified. Do not add contact forms or third-party embeds. |
| FR-009 | Provide complete English and Vietnamese versions of every page and all metadata. Switch to the equivalent page. Never publish machine-translated owner content. Reuse the Feature 002 language and appearance preferences. |
| FR-010 | Give every page a unique localized title, description, canonical address, language alternates (including a default), share metadata and person or project structured data where content exists. Provide a sitemap and robots rules that exclude non-public routes. |
| FR-011 | Keep all facts in a single owner-maintained, version-controlled content source with an explicit verification status. Reject a production build if published content contains placeholders, missing required fields, unverified links or a missing translation without an explicit omission. |
| FR-012 | Reuse Feature 002 tokens and components. Add components only for needs those cannot meet. Avoid decorative numbering, rating bars, gradients, ornamental cards and non-essential animation. |
| FR-014 | Explicit locale addresses always take precedence over a saved language preference. Any locale redirect varies only on that preference, is never stored by shared caches and never mixes one visitor's preference into another's response. |
| FR-015 | Case studies support architecture diagrams, screenshots, technologies, challenges, solutions and results. Results publish only when the owner has verified them. |
| FR-016 | Development and tests run without a production domain. A production release build fails unless a site origin is configured. |
| FR-017 | Personal information, résumé files, portraits, contact details and social profiles publish only after owner approval, recorded in the content source. Drafts may exist locally but never appear in a production build. |
| FR-018 | Move the foundation status page from `/` to `/status`, available in development and test only. Update its regression tests and document the route change. |
| FR-013 | Keep the Feature 002 design-system preview development-only, and keep the private workspace path unexposed. Preserve existing security headers, CSP and health endpoints. |

### Key Entities

- **Profile** — name per language, role, positioning line, short and long biography,
  location or remote availability, portrait (optional), share image.
- **Experience** — organization, title, employment type, start and end dates or
  current, location or remote, contributions, related skills and projects.
- **Education** — institution, qualification, field, dates, optional notes.
- **Skill group** — area name and skills. Each skill references the experience or
  projects that demonstrate it.
- **Project** — title, summary, role, period, technologies, featured flag and
  order, public links, optional case study.
- **Case study** — belongs to one project. Context, role, approach, outcome, media
  with localized alternative text.
- **Résumé** — file per language or one labeled file, format, size, last update.
- **Contact channel and social profile** — type, address or URL, display label,
  verified flag and verification date.
- **Content status** — for every item: owner-verified or draft, and per-language
  availability. Drafts never publish.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001** A first-time visitor on a 390 px phone identifies the owner's name, role
  and contact action within 5 seconds in 4 of 5 moderated tries, in each language.
- **SC-002** The résumé can be viewed and downloaded from any page in at most two
  activations. Contact is reachable from every page in one activation.
- **SC-003** Every public page in both languages meets the constitution's public
  budgets on mobile lab runs: Performance ≥ 90, Accessibility ≥ 95, SEO ≥ 95 and
  Best Practices ≥ 95, with LCP ≤ 2.5 s, CLS ≤ 0.1 and INP ≤ 200 ms.
- **SC-004** Every public page passes WCAG 2.2 AA automated checks with zero
  violations, keyboard journeys and reflow from 320 px to 1,440 px. A manual
  screen-reader pass covers each page template.
- **SC-005** 100% of published facts trace to an owner-verified content entry. A
  production build containing a placeholder, an unverified link or an untranslated
  published item fails.
- **SC-006** The sitemap, canonical, alternate and share metadata validate for 100%
  of public routes. No development, status or private address is discoverable.

## Approved decisions (2026-12-21)

- **D1:** `/` redirects to the saved language, otherwise English. The status page moves
  to `/status` (FR-018).
- **D2:** contact is email plus verified profiles. No form.
- **D3:** an English résumé is required. A Vietnamese résumé is optional and labeled
  when absent.
- **D5:** content is typed data modules with structured case-study fields.
- **D6:** missing translations omit the item and are flagged by the content check.
- **D7:** no writing or blog link until a blog feature exists.
- **D8:** include a portrait only if the owner supplies and approves it.
- **D9:** the production domain is required before release, not for development.
- **D4 pending:** the displayed name form. Until the owner confirms it, identity fields
  stay draft and are never published.

## Assumptions

- Visitors arrive mostly on phones from shared links, and both Vietnamese and
  international clients are expected (PRODUCT.md).
- Contact uses a direct channel the owner chooses, such as email. A contact form
  needs backend work and is a later feature.
- Content lives with the code, edited by the owner through version control. No
  database or CMS.
- Hosting, the production domain and deployment stay undecided. Canonical
  addresses use a configured site origin.
- The writing and blog section in PRODUCT.md is out of scope. Navigation does not
  show it until a later feature delivers it.
- Feature 002's deferred items carry forward: manual screen-reader verification
  (T032, SC-004), GitHub-hosted CI and branch protection on `main`.

## Dependencies

- Owner-provided content and assets, listed in the
  [design proposal](design-proposal.md#required-owner-content-and-assets).
- Owner decisions listed in the
  [design proposal](design-proposal.md#unresolved-product-decisions).
