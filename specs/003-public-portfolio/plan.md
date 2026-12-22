# Implementation Plan: Public Portfolio

**Branch**: `003-public-portfolio` | **Date**: 2026-12-21 | **Spec**: [spec.md](spec.md)
**Input**: [spec.md](spec.md), [design-proposal.md](design-proposal.md), [DESIGN.md](../../DESIGN.md)

**Status**: approved 2026-12-21, including R10 and `apps/web/content.local/`. D4 pending.

## Summary

Build the bilingual public portfolio in the existing Next.js app, reusing the
Feature 002 design system. Pages render on the server from a typed, owner-verified
content source in the web app, with no database, API or backend change.

A content check blocks any production release that contains drafts, fixtures,
placeholders, missing translations or unverified links. Development and tests use
clearly fictional fixtures, so page work never waits for personal content. The
foundation status page moves from `/` to `/status`, which now redirects
per visitor to a localized home.

## Technical Context

**Language/Version**: TypeScript (strict) on Node 24.24, Next 16.5.3, React 19.3.1
**Primary Dependencies**: existing only. Next metadata routes, `next/image` with the
already-installed `sharp`, Tailwind and the Feature 002 design system. One test-only
addition is proposed for decision: Lighthouse ([R10](research.md#r10-lighthouse-budgets)).
**Storage**: version-controlled content modules and assets in `apps/web`, plus a
gitignored local overlay for drafts. No database.
**Testing**: `node --test` unit tests, Playwright with axe, the pinned visual
container from Feature 002, the Feature 002 performance harness, and Lighthouse for
the constitution's public budgets.
**Target Platform**: standalone Next server behind Caddy (Docker Compose). Hosting
undecided.
**Project Type**: web application (frontend module only).
**Performance Goals**: constitution V. Lighthouse mobile Performance ≥ 90,
Accessibility, SEO and Best Practices ≥ 95, LCP ≤ 2.5 s, CLS ≤ 0.1, INP ≤ 200 ms on
every public template in both languages.
**Constraints**: the nonce CSP and security headers stay unweakened. No new runtime
dependency. Explicit locales win. Redirects are never shared-cached. A production
release needs `SITE_URL`. Development and test do not.
**Scale/Scope**: 7 page templates plus 404, 2 locales, 1–10 projects, 1–8 roles.

## Constitution Check

| Principle | How the plan complies |
| --- | --- |
| I Simplicity | Typed data modules and existing components. No CMS, MDX or new framework |
| II Separation | No Rust, PostgreSQL, OpenAPI or infrastructure change. Next only renders and serves owner files |
| III Type safety | The content schema is TypeScript types plus a runtime validator. No `any` |
| IV Security & privacy | The nonce CSP is unchanged. No personal data in logs. Drafts and unapproved personal content are never committed or shipped ([R3](research.md#r3-draft-safety-in-a-public-repository)). Résumé and media are served with safe headers |
| V Performance, a11y, SEO | Server-rendered pages with per-page metadata, `lang`, `hreflang`, canonical and sitemap. WCAG 2.2 AA. Budgets measured per template |
| VI Testing | Test-first unit, browser, visual and performance checks, with negative fixtures for every content-check rule |
| VII Modules | New `features/portfolio` module. The design system exposes a narrow public index. Content is a separate module |
| VIII Reproducible | Pinned visual container and Node. Content check in `make check` |
| IX Atomic commits | Commits per phase, as listed in tasks |
| X Token efficiency | Reuse the Feature 002 harnesses and docs by reference |

**Gate**: passes. The only new tool is the test-only Lighthouse package, justified in
[Complexity Tracking](#complexity-tracking).

## 1. Localized route structure

Details are in [contracts/routes.md](contracts/routes.md).

- **Public pages:** `/{locale}`, `/{locale}/about`, `/{locale}/experience`,
  `/{locale}/projects`, `/{locale}/projects/{slug}`, `/{locale}/resume` and
  `/{locale}/contact`, with `locale ∈ {en, vi}`. Files and assets are served from
  `/{locale}/resume/file` and `/_next/*`.
- **Root redirect:** `/` returns a 307 to `/{lang}`. The language comes from the
  validated `site_language` cookie, otherwise English. The response carries
  `Cache-Control: private, no-store` and `Vary: Cookie`. Explicit `/{locale}/…`
  routes never read the cookie to choose content.
- **Language switch:** links to the equivalent route and saves the choice to
  `site_language` (Path `/`, `SameSite=Lax`, 365 days, `Secure` on HTTPS). The
  Feature 002 preview keeps its own `ds_language` cookie. `ds_appearance` is shared.
- **Unknown routes:** an unknown locale, slug or path returns a localized 404, with
  English for unknown locales.
- **Moved status page:** `/status` is the foundation status page, available in
  development and test. It returns 404 in production and is excluded from the
  sitemap and robots allowances.
- The proxy matcher gains the root and public routes. The CSP logic stays as is.

## 2. Content model and validation

Details are in [data-model.md](data-model.md).

- **Layout:** `apps/web/src/content/` holds the schema (types), validator, loader,
  fictional fixtures and published content. `apps/web/content.local/` is a
  gitignored draft overlay.
- **Loader by environment:**
  - Production loads published content only.
  - Test loads fixtures.
  - Development loads published content, then the overlay when it exists, then
    fixtures for anything still missing. Placeholders are marked visibly.
- **Content check:** `pnpm --filter web content:check --release` runs in `make check`
  as a report and is enforced by a release image build (`CONTENT_RELEASE=1`), which
  fails on any error. The production runtime only ever loads verified published
  content, so drafts and fixtures can't appear. Pages without published content
  return 404, and local `make prod-up` keeps working before owner content exists.
  Release mode fails when any of the following holds:
  - a draft or fixture item
  - a placeholder marker
  - a missing required field or a missing per-locale value without an explicit
    omission
  - an unverified or malformed link
  - an asset without alternative text, dimensions, rights or approval
  - an unsafe SVG
  - a missing `SITE_URL`
  - unconfirmed identity (D4)
- **Release block:** until the owner supplies and approves identity content, a
  release build fails by design. Development, test and local production mode are
  unaffected.

### Local production verification vs release validation

| | Local production verification | Release validation |
| --- | --- | --- |
| Command | `make prod-up`, then the production suites | `make release-check` |
| Image | standard build, fixtures present but never loaded in production | `CONTENT_RELEASE=1` build. Fixtures are deleted before `next build` |
| Content | published only. Unpublished pages return 404 | published only. Every rule must pass |
| Domain | not required | `SITE_URL` required |
| Fails when | foundation or exclusion suites fail | any content-check rule fails, or the artifact scan finds fixtures, drafts or `content.local` traces |

`make release-check` runs:
1. `content:check --release`, with all rules, including D4 and `SITE_URL`.
2. The release image build.
3. An artifact scan of `.next/standalone` and `.next/static` for the fixture persona,
   fixture domains, the `fixture: true` marker and draft paths.
4. The tracked-files check.

It is the only path to a releasable image.

## 3. Reusable component architecture

- `features/design-system` gains `index.ts`, its narrow public interface. `Shell`
  and `Navigation` gain props for route items, the current page, the masthead and the
  footer. The preview uses the same props, so it keeps working unchanged.
- `features/portfolio/components` adds the proposal's new components: `EntryRow`,
  `Figure`, `ResumeLink`, `ProfileLinks`, `CaseStudy` and `NotFound`. Each uses
  semantic tokens only.
- `features/portfolio/seo` holds pure functions for metadata, alternates, JSON-LD
  and sitemap entries.
- Pages in `app/[locale]/(public)/…` share one root layout that reuses
  `tokens.css`, the appearance bootstrap and the nonce.

## 4. Homepage and public page layouts

These follow the [design proposal](design-proposal.md) sections 4–5 exactly. Every
page uses the masthead with the owner's name, the reading column, sections divided
by fine rules, dated entries as rows, and a closing contact line.

- **Contact:** one primary action in the header and footer.
- **Skills:** a section of About (`#skills`).
- **Education:** a section of Experience (`#education`).
- **Missing content:** omitted blocks collapse cleanly, with no gaps.

## 5. Design system integration

There are no new palette or type tokens. New roles are added only if a component
cannot be expressed with the existing ones; none are expected. Public pages reuse
the following without change:
- light, dark and system appearance, with the first-paint guarantee
- reduced motion and forced colors
- the contrast-state tests
- the compact menu

## 6. Project case-study structure

A case study has ordered, optional sections:
1. Overview, with role, period, team size and technologies.
2. Context and problem.
3. Architecture, with diagrams.
4. Challenges and solutions, as pairs.
5. Screenshots.
6. Verified results.
7. Links.

Results publish only with `verified: true` and an evidence note. Sections without
content are omitted. Technologies link to skills.

## 7. Résumé file delivery

- **Storage:** approved PDFs live in `apps/web/src/content/assets/resume/`. They are
  traced into the standalone build with `outputFileTracingIncludes`. There is no
  `public/` copy, so unapproved files can never be served.
- **Route:** `GET /{locale}/resume/file[?download=1]` streams the approved file for
  the locale, or the labeled English fallback (D3). It returns 404 when none is
  approved.
- **Metadata check:** release mode rejects a PDF containing `/JavaScript`, `/JS`,
  `/OpenAction`, `/Launch`, `/EmbeddedFile`, `/RichMedia`, `/AcroForm` or `/XFA`. It
  lists the Info and XMP fields (Author, Creator, Producer, Title, Subject,
  Keywords, dates) so the owner can confirm them. The résumé record needs
  `metadataReviewed: true`. Compressed object streams can hide fields, so the owner
  exports with metadata removal, and the attestation records that.
- **Headers:**
  - `Content-Type: application/pdf`
  - `Content-Disposition`, `inline` or `attachment` with an ASCII filename plus a
    UTF-8 `filename*` such as `Nguyen-Nam-Khanh-Resume-en.pdf`
  - `Cache-Control: public, max-age=3600`
  - `X-Content-Type-Options: nosniff`
- **Page:** the résumé page shows language, format, size and last update from
  content metadata. Size is computed by the content check.

## 8. Image and media optimization

- Raster media uses static imports with `next/image`. Intrinsic dimensions prevent
  layout shift. `sizes` follows the reading column, AVIF and WebP are enabled,
  quality is 75, and only the homepage's first image is marked `priority`.
- **Raster intake:** `content:sanitize` re-encodes owner images with the installed
  `sharp`, which drops EXIF, GPS, XMP and ICC metadata except sRGB. Release mode
  rejects any published raster that still carries EXIF or GPS data.
- **SVG diagrams:** static imports rendered as plain `<img>`, which never runs
  scripts. Release mode rejects `<script>`, `on*` attributes, `javascript:` or
  `data:` URLs, `<foreignObject>`, `<iframe>`, `<embed>`, `<object>`, `<!DOCTYPE>`
  and `<!ENTITY>`, non-fragment `href` or `xlink:href`, `@import` and external
  `url()`.
- Media assets have an approved size budget per file (decided in research R6).
  Share images are 1200×630 static files, otherwise omitted.

## 9. SEO, sitemap and metadata

- **Per page:** a localized title template (`{page} · {name}`), description,
  canonical, `alternates.languages` (en, vi, x-default → `/en`), Open Graph and
  Twitter cards. The `og:locale` is `en_US` or `vi_VN`.
- **Structured data:** JSON-LD `Person` and `ProfilePage` on About and Home, and
  `CreativeWork` on case studies, from verified fields only. Data blocks carry the
  nonce.
- **Sitemap:** `app/sitemap.ts` lists published routes for both locales with
  alternates and `lastModified` from content.
- **Robots:** in production `app/robots.ts` allows the public routes and disallows
  `/dev/`, `/status` and `/api/`. Every non-production environment disallows all
  and adds `noindex`.
- **Origin:** canonical URLs use `SITE_URL`, which is required in production and
  validated by `validateWebEnv`. Development and test fall back to the request's
  verified origin, which is always noindexed.

## 10. Testing

| Layer | Scope |
| --- | --- |
| Unit (`node --test`) | Content validator: one passing fixture and one failing fixture per rule. Locale resolution, metadata and alternates, sitemap, résumé filenames and headers, SVG safety |
| Browser journeys (`portfolio.spec.ts`) | Every story in both languages with fixtures. Keyboard, skip link, compact menu, contact on every page, résumé view and download, language switch to the equivalent route, no-JS rendering, axe on every template, reflow at 320/390/768/1,024/1,440 px, 200% text, forced colors, reduced motion |
| SEO (`portfolio-seo.spec.ts`) | Canonical, hreflang, OG, JSON-LD, sitemap, robots by environment, localized 404, root redirect headers. Cross-user cache probe: two cookie jars never receive each other's redirect |
| Theme | Reuse the Feature 002 first-paint and history checks on the public layout |
| Visual | Pinned container. 8 templates × en, vi × light, dark × 390, 1,440 = 64 references, using fixture content. Zero-diff, compared twice |
| Performance | The Feature 002 harness (CWV, gzip deltas, zero font requests). Lighthouse, pinned in `e2e`, runs against the production-built image on its development stack, so fixtures render. Settings: mobile form factor, simulated throttling (150 ms RTT, 1,638 kbps, 4× CPU), cold, three runs, median, installed Chrome. Lighthouse, Chrome and Node versions are recorded. Repeated on release content at the release gate |
| Content check | Release mode against fixtures (must fail) and against the published set |

## 11. Privacy and content-publication safeguards

- **Public repository:** unapproved personal content is never committed. Drafts
  live only in the gitignored `apps/web/content.local/`. `make check` runs a
  tracked-files check. It fails if `git ls-files` lists anything under
  `content.local/`, if `git check-ignore` stops covering that folder, or if tracked
  content contains `status: 'draft'` personal fields or unapproved assets.
- **Fixtures:** use an obviously fictional persona, marked `fixture: true`, in
  `apps/web/src/content/fixtures/`. The loader never reads them in production. They
  are deleted from release builds and caught by the artifact scan. Metadata, sitemap
  and share images are built from the loaded content set, so fixtures can't reach
  them in production.
- **Approval records:** every personal field, file, portrait, contact detail and
  social profile carries `approvedOn`. Links also carry `verified` and `checkedOn`.
- **Résumé privacy:** the owner reviews the PDF before approval. No phone number or
  home address unless intended. Metadata is stripped where possible, which is a
  manual step.
- **Cache isolation:** public HTML carries a per-request nonce and stays `private`.
  Only the `/` redirect varies by cookie (`private, no-store`, `Vary: Cookie`). The
  server sets no cookies. A browser test checks two isolated cookie jars and
  confirms no shared-cache headers on any HTML response.
- **Unchanged:** no analytics, no third-party embeds, no external requests and no
  personal data in logs.

## 12. Foundation route regression

- **Move:** `(foundation)/page.tsx` moves to `/status`. Behavior, layout, readiness
  adapter and production 404 are unchanged.
- **Tests:** update `smoke`, `a11y`, `degraded` and `headers` to `/status`. Add
  tests for:
  - `/` → 307 to the localized home in every environment, with private and no-store
    headers
  - `/status` → 404 in production
  - health endpoints unchanged
- **Gate tests:** `design-system-gate` changes its root expectation to the redirect.
- **Documentation:** record the route change in the Feature 001 quickstart and
  README, with a dated note in `specs/001-platform-foundation/acceptance.md`.

## Delivery sequence

**Track T (technical)** runs on fixtures and never blocks on personal content:
1. Foundation route move.
2. Content schema and check.
3. Shell extension.
4. Components.
5. Pages.
6. SEO.
7. Résumé route.
8. Tests.
9. Visual and performance.

**Track C (content)** is owner intake into `content.local/`, then approval and
promotion to published content. It runs in parallel.

**Release gate:** track C is complete, D4 is confirmed and `SITE_URL` is set. Then
the release-mode content check, Lighthouse on real content and the manual
screen-reader pass.

## Project Structure

### Documentation (this feature)

```text
specs/003-public-portfolio/
├── spec.md · design-proposal.md · plan.md · research.md
├── data-model.md · quickstart.md
├── contracts/routes.md
└── checklists/requirements.md
```

### Source Code (repository root)

```text
apps/web/
├── content.local/                 gitignored drafts (owner only)
└── src/
    ├── app/
    │   ├── (foundation)/status/   moved status page
    │   ├── [locale]/(public)/     layout, pages, not-found, resume/file route
    │   ├── [locale]/dev/…         unchanged preview
    │   ├── sitemap.ts · robots.ts
    ├── content/                   schema, validate, load, fixtures, published, assets/
    ├── features/design-system/    + index.ts, Shell/Navigation props
    ├── features/portfolio/        components/, seo/, locales/
    └── proxy.ts                   + root redirect, public matcher
e2e/tests/                         portfolio*.spec.ts, updated foundation specs
```

**Structure Decision**: a frontend-only feature module plus a content module, in the
existing web application.

## Complexity Tracking

| Addition | Why needed | Simpler alternative rejected because |
| --- | --- | --- |
| `CONTENT_RELEASE` build argument in `apps/web/Dockerfile` and a `make release-check` target | Releasable images must provably exclude fixtures, while development and test images need them | Separate fixture images would duplicate the build |
| `lighthouse` as an e2e devDependency, pinned and test-only | Constitution V defines public budgets as Lighthouse scores | The Feature 002 harness measures CWV but not Lighthouse category scores |
| Gitignored draft overlay | The repository is public, so committed drafts would publish personal data | Status flags alone would still commit the text |
