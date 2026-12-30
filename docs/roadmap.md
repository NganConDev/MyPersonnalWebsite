# NNK Personal Digital Platform: roadmap

Status: **approved direction** (owner, 2026-12-21). Each feature still needs its own approved Spec
Kit specification before planning or code (constitution, Principle I). `PRODUCT.md` holds the
product context. This file holds sequence, structure and boundaries.

## 1. Roadmap

| #        | Feature                                          | Depends on           | Delivers                                                                                                                                                                                                     |
| -------- | ------------------------------------------------ | -------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| 003      | Public Portfolio (built, awaiting owner content) | 002                  | Public pages, content checks, SEO                                                                                                                                                                            |
| **003A** | **Brand and icons**                              | 003                  | NNK logo variants, favicon and app icons, Lucide icons on public pages                                                                                                                                       |
| 004      | Owner authentication and workspace shell         | 003A, security gates | Sign-in, sessions, the owner workspace shell and navigation, audit log, and a basic Overview built on the existing health endpoints (live, ready)                                                            |
| 005      | Personal CMS and media                           | 004                  | Management of profile, experience, education, skills, projects, résumé and media; publishing states; publication safety. Portfolio content moves from files to the CMS                                       |
| 006      | Blog                                             | 005                  | Posts, rich content, images and video, categories, tags, publishing, its own view counting                                                                                                                   |
| **006A** | **Notification Center**                          | 004, 006             | Public announcements of newly published content, a notification bell, unread state and history. Anonymous visitors keep read state in their own browser; owner notifications stay private and server-managed |
| 007      | Knowledge Library                                | 005                  | Documents, categories, viewer, downloads, its own view and download counting                                                                                                                                 |
| 008      | Activity Tracker                                 | 004                  | Daily logs, categories, heatmap, statistics, optional public aggregate heatmap, optional coding data from GitHub                                                                                             |
| 009      | Insights                                         | 004, 006A, 007       | Analytics, API metrics, database monitoring, infrastructure monitoring and system alerts, integrated into the workspace and delivered through the Notification Center                                        |
| 010      | Production deployment                            | 004, 009             | Domain, HTTPS, backups and verified restores, observability, the deployment procedure, production security review                                                                                            |
| 011      | Monetization                                     | 006, 009, 010        | Configurable ad placements, off by default                                                                                                                                                                   |
| 012      | AI Prompt Library                                | 004, 009             | Prompts, versions, runs, models, tokens, cost, evaluations, comparisons                                                                                                                                      |

**Status (2026-12-25):** 001 to 004, including 003A, are merged to `main`. 005 is built, in
open draft pull request [#10](https://github.com/NganConDev/MyPersonnalWebsite/pull/10). 006 and
later have no branch on GitHub yet. [The merge queue](merge-queue.md) holds the current state of each pull request.

**Recommended order:** 003A → 004 → 005 → 006 → 006A → 007 → 008 → 009 → 010 → 011 → 012.

**Delivery model: vertical slices.** Each feature ships whole before the next starts, in this order:
UI/UX design approval, database, Rust API, Next.js frontend, then end-to-end acceptance. A feature
is not "done" with a screen and no data, or with an API nobody can reach.

**Real or absent.** Navigation hides any feature that is not available yet. No screen ships
placeholder or sample metrics, and no control ships without working behaviour. The Overview in 004
shows only what the existing health endpoints report; later features add their own panels when
they ship.

- 006A follows 006 because the first public announcements are new posts. Owner notifications use
  the same center from the start; 009 adds system alerts to it.

- 008 can run in parallel after 004, because it needs no media.
- 006 and 007 each count their own views and downloads. 009 reads those counts and adds site-wide analytics and monitoring, so counting is not built twice.
- 010 must come before 011. It can move earlier if the public portfolio needs to go live before the workspace is ready. Releasing the portfolio (003 TC10) already needs a domain and HTTPS.
- 012 is last. It brings in external AI providers, secrets and the cost of every call.

**Security gates.** These come before any authenticated feature is released, which means before 004 merges to `main`:

- GitHub CI runs on every pull request:
  - format, lint and type checks
  - Rust and web tests
  - the browser suites
  - secret scanning
  - `cargo audit` or `cargo deny`, and `npm audit`
- Branch protection on `main` requires those checks to pass.
- The authentication spec has a security review covering:
  - sessions and cookies
  - CSRF protection
  - rate limits
  - revocation
  - audit logging
- Before any authenticated surface is exposed publicly, 010's production security checklist must pass.

Status on 2026-12-25: 004 merged to `main` on 2026-12-24. GitHub CI runs on every pull request, but
branch protection on `main` is off. The security review is agent-prepared, and the owner's sign-off
(G001) is open, as are the other owner gates of 004 (G002–G005).

Still carried over and pending:

- Feature 003 TC01–TC10, D4 and `SITE_URL`.
- The manual screen-reader checks.
- Feature 002 T032.
- Branch protection on `main`, which was a gate on 004 and is still off.
- Feature 004 owner gates G001–G005.
- Feature 005 release gates for 010 (owner decision, 2026-12-29: 005 merges for development first):
  - G003, the manual keyboard and screen-reader pass;
  - SC-007 on the production host, which was not met on the development host;
  - T043 on production hardware.

  The details are in `specs/005-cms-media/acceptance.md` § Merge for development.

- Security finding 005 N2 (Low, partly fixed): public files keep a one-year immutable cache
  lifetime, so a shorter lifetime for résumé PDFs is still needed before 010's release. It ships in
  a follow-up pull request with the N5 review's Info items I1 and I5.

## 2. Sitemap

Public pages (in both `/en` and `/vi`):

```
/{locale}                    Home
/{locale}/about              About
/{locale}/experience         Experience, education, skills
/{locale}/projects[/slug]    Projects, case studies
/{locale}/blog               Blog index            (006)
/{locale}/blog/{slug}        Post                  (006)
/{locale}/blog/category/{c}  Category              (006)
/{locale}/blog/tag/{t}       Tag                   (006)
/{locale}/notifications      Announcement history  (006A; the bell opens the latest)
/{locale}/library[/slug]     Public documents      (007)
/{locale}/resume             Résumé
/{locale}/contact            Contact
/media/...  /files/...       Published media and downloads only
/status  /sitemap.xml  /robots.txt  /feed.xml (006)
```

Header navigation: Work · Writing · Library · About · Contact. Résumé stays in the footer and on
About. Library is added to the header only once it has published documents.

Private workspace (`/workspace`): never in the sitemap, always `noindex`, and locked to the owner.
The workspace is available in English and Vietnamese (004).

```
/workspace/sign-in
/workspace                   Overview: health (004); drafts, activity and insights as their features ship
  /workspace/notifications   Owner notifications and history (006A)
  Content
    /workspace/posts         Posts, drafts, schedule
    /workspace/library       Documents
    /workspace/media         Media
    /workspace/portfolio     Profile, experience, education, skills, projects, résumé (005)
  Activity
    /workspace/activity      Today's log, heatmap, history, categories
  Insights
    /workspace/insights      Traffic, content, API, database, infrastructure, security
  AI
    /workspace/prompts       Prompts, runs, evaluations   (012)
  Settings
    /workspace/settings      Profile, sessions, ad placements (011), integrations
```

The workspace navigation is a side rail with a Lucide icon and a text label for each item. A
section appears in the navigation only once its feature ships.

On phones, a bottom bar holds at most four primary items: Overview, Log activity, New post and
Insights. A fifth item, **More**, opens a menu with the remaining sections and Settings. Every item
keeps a visible text label.

## 3. Architecture impact

The platform stays a modular monolith: one Rust API, one Next.js app and one PostgreSQL database.
It adds no new services, brokers, caches or datastores.

| Concern            | Direction                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   |
| ------------------ | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Business logic     | All rules, authorization and data access live in Rust feature modules under `apps/api/src/features/`. Next.js renders pages and calls the generated client only.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            |
| Route separation   | Public pages are in `app/[locale]/(public)`; the workspace is in `app/workspace`, with its own layout, no public chrome, `noindex`, and no static caching. The API is split the same way: `/api/v1/public/*` and `/api/v1/owner/*`, and the owner side denies by default.                                                                                                                                                                                                                                                                                                                                                                                   |
| Authentication     | Single owner with server-side sessions in PostgreSQL. Cookies are `HttpOnly`, `Secure` and `SameSite=Strict`, with idle and absolute expiry, revocation, CSRF protection and rate-limited sign-in (constitution, Principle IV). No sign-up route. The method is decided in 004.                                                                                                                                                                                                                                                                                                                                                                             |
| Background work    | In-process Tokio tasks for jobs such as rolling up counts, GitHub sync and cleanup, with locks held in PostgreSQL so that only one instance runs a job. No queue.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           |
| Media storage      | Uploaded files go on a disk volume behind a `MediaStore` interface in Rust. Object storage would count as a second datastore and needs a constitution amendment. Each upload's type is checked from its contents, size is limited, and metadata is stripped from images. Files are served through the API with `nosniff`, a sandbox CSP and `Content-Disposition`. SVG uploads are refused. Video is a link that only loads when clicked, or a small self-hosted MP4, decided in 006.                                                                                                                                                                       |
| Publication safety | Every publishable item has a state (draft, scheduled, published or archived) and a visibility (private or public). Public queries read only published, public rows; this is enforced in SQL and tested. Drafts and private items return 404, never 403, on public routes.                                                                                                                                                                                                                                                                                                                                                                                   |
| Analytics privacy  | First-party and cookieless. The page view collector stores only path, referrer host, country (if available) and device class. A daily salted hash removes duplicate visits and the salt is thrown away each day. IP addresses and user agents are never stored. Raw events expire after a short period and only daily rollups are kept. The owner's own visits are excluded. Reports keep two figures apart: **page views**, which is an exact count of requests, and **estimated unique visitors**, which is an approximation from the daily hash. The second is always labelled as an estimate and is never added across days as if visitors were people. |
| Monitoring         | Request metrics are captured by the existing middleware, sampled and rolled up. Database health comes from `pg_stat_*`. Container and host figures come from what the API process can read about itself. Anything more, such as Prometheus, would be new infrastructure that needs a justification.                                                                                                                                                                                                                                                                                                                                                         |
| Advertising        | Off by default, with placements configured per page type. Allowed: blog and library pages only. Never on portfolio, résumé, contact or workspace pages. Direct-sold placements come first: images and links served from our own origin. A third-party ad network would need CSP changes, a consent mechanism and its own budget check, so it requires its own spec. Ad slots reserve their space so nothing shifts on load (CLS ≤ 0.1).                                                                                                                                                                                                                     |
| AI Prompt Library  | Private by default. Provider keys come only from the environment. Calls go out from Rust with timeouts and cost limits. Logs hold prompt and response text only because the owner chose to store them, and never hold keys.                                                                                                                                                                                                                                                                                                                                                                                                                                 |
| Activity privacy   | Activity details are private by default. The owner can optionally publish a heatmap. It shows only one level per day, with no titles, notes, categories or durations, and it can be turned off at any time. AI prompts, runs and logs are always private.                                                                                                                                                                                                                                                                                                                                                                                                   |

## 4. Conceptual module map

Backend modules (Rust) each have a narrow public interface. The arrows show which module each one uses.

```
core (db, error, telemetry, timeout)       existing
health                                     existing
identity   ── owner account, sessions, audit log       existing
media      ── files, variants, MediaStore              → identity
publishing ── state, visibility, slugs, i18n fields    → identity
portfolio  ── profile, experience, education, skills, projects, résumé
                                                       → publishing, media
blog       ── posts, categories, tags                  → publishing, media
library    ── documents, categories                    → publishing, media
activity   ── entries, categories, daily aggregates    → identity
insights   ── traffic, request metrics, DB health, security events; reads blog/library counts
                                                       → identity (reads others only through their interfaces)
monetization ── placements, campaigns, impressions    → publishing, insights
prompts    ── prompts, versions, runs, evals           → identity, insights
notifications ── announcements, owner notifications, delivery → publishing, identity; insights sends alerts
```

Conceptual data relationships (no migrations until each spec is approved):

- One **Owner** has many **Sessions**. An **AuditEvent** records who did what and when, and is shared with security events.
- A **MediaAsset** (file, kind, size, dimensions, alt text per language) can be referenced by many posts and documents.
- A **Post** has localized text, a state and a visibility. It belongs to one **Category**, has many **Tags**, links to MediaAssets, and has a **ViewCount** rollup per day.
- A **Document** has localized metadata, a category and a **MediaAsset** for the file. It has view and download rollups per day.
- An **ActivityEntry** has a date, a duration or quantity, a note, and one **ActivityCategory**. The built-in categories are learning, reading and coding; the owner can add more. A **DailyActivity** rollup per day feeds the heatmap.
- A **PageView** is a raw record that expires and rolls up into **DailyTraffic** per path. A **RequestMetric** rolls up per route and status. A **SecurityEvent** records sign-in failures, rate-limit hits and rejected uploads.
- A **Placement** (page type and slot) has many **Campaigns** (creative, link, dates) and daily **Impressions**.
- An **Announcement** is created when public content is published, with localized text and a link. Visitors' read state is kept in their own browser, never on the server. An **OwnerNotification** (kind, severity, text, read time) belongs to the Owner and is never public.
- A **Prompt** has many **PromptVersions**. A version has many **Runs** (model, tokens in and out, cost, latency, result), and an **Evaluation** compares runs across versions or models.

Extension points are named only where a second implementation is foreseen. Examples are the `MediaStore` interface (disk now, object storage later) and the AI provider adapter in 012. Nothing else is abstracted ahead of need.

## 5. Previously recommended feature: 003A Brand and icons (merged)

003A merged to `main` on 2026-12-22. This section keeps its original scope for reference. The next
feature in the recommended order is 005, in draft pull request #10.

**Goal:** give the public site its identity and a consistent set of icons without changing the
approved look.

In scope:

- The owner's NNK logo, used exactly as supplied. The variants are:
  - Full logo for the desktop header.
  - Compact mark for mobile.
  - Light and dark versions that use `currentColor` or theme tokens.
  - Favicon set: SVG, a 32 px ICO or PNG, and a 180 px Apple touch icon.
  - Optionally, the mark on the share image.
- Lucide icons added as one direct dependency, `lucide-react`. It is ISC-licensed, tree-shaken, and renders inline SVG with no runtime fetch.
  - The justification goes in the plan. The alternative is copying SVGs by hand, which is harder to keep consistent.
  - One wrapper component sets size, stroke width and `aria-hidden`.
- Where icons go:
  - Navigation (header, footer, language and theme controls).
  - Actions (Résumé download, Copy address, external links, Contact).
  - Contact channels and verified profiles.
  - Project facts.
  - Icons never replace a visible label unless the control is universally recognised. Any icon-only control gets an accessible name and a tooltip.
- Logo and icon rules are added to DESIGN.md and the design-system preview page.
- Tests: the visual references are updated and reviewed; axe and contrast checks pass; Lighthouse budgets still pass; the JavaScript increase stays within the existing budget.

Out of scope: redesigning the logo, any colour or type changes, new page layouts, workspace
screens (004), and any backend, database or API change.

The specification is `specs/003a-brand-and-icons/spec.md`. The logo source is the
PNG the owner approved on 2026-12-21, used without tracing or redrawing. No vector source exists.

## 6. Open decisions

These are settled in the relevant specs:

- authentication method (004): settled, a password plus an authenticator code (TOTP)
- video hosting (006)
- whether to publish the activity heatmap (008)
- hosting and domain (010)
- advertising source (011)
- AI providers (012)
