# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

## Stack

Frontend: Next.js, TypeScript and Tailwind CSS. Backend: Rust (Axum, Tokio, SQLx) with PostgreSQL, exposing a REST API described by OpenAPI. Infrastructure: Docker, Caddy and GitHub Actions. The full rules are in `.specify/memory/constitution.md`. The hosting provider is not decided yet.

## Product Vision

**NNK Personal Digital Platform**: one home on the web for a software and AI engineer. A public site shows the owner's work and writing. A private, owner-only workspace runs the owner's daily work: publishing, documents, activity, site health and, later, AI prompt work.

The roadmap, sitemap and module map are in `docs/roadmap.md`. Only features with an approved Spec Kit specification are built (constitution, Principle I). Everything else in this document describes direction, not approved scope.

## Users

**Primary: prospective clients and collaborators.** These are people deciding whether to hire or partner with the owner for software or AI engineering work. They arrive from a link, a referral or a search for the owner's name. They want to know quickly what the owner builds, how well and for whom, and then they want to get in touch.

**Secondary: the owner.** The owner is the only account. They use the private workspace to publish, keep documents, log daily activity and watch the platform's health.

**Tertiary: readers** of the blog and the public parts of the Knowledge Library. Writing also serves the primary audience as proof of thinking.

## Product Purpose

The owner is Nguyen Nam Khanh, taken from the git identity; the displayed name (D4) is still to be confirmed. The platform has two jobs:

1. **Public site:** turn interested visitors into client or collaboration inquiries by showing the owner's portfolio, experience, skills, education, writing and shared documents.
2. **Private workspace:** a single place where the owner runs their own work day to day.

Success means visitors who fit send inquiries, and the owner uses the workspace every day instead of scattered tools.

## Positioning

The owner works in both software engineering and AI engineering, and can take a product from idea to a shipped app with AI features. The exact differentiating claim, such as a niche, industry or kind of problem, is **undecided**. Do not invent one; ask before writing positioning copy.

## Operating Context

- Visitors judge the owner within seconds and on any device, often on a phone from a shared link.
- Clients may be international or in Vietnam, so the public site is bilingual.
- The owner works in the workspace at a desk and on a phone. It must be quick to scan and quick to log into.

## Capabilities and Constraints

**Public (English and Vietnamese, with a language switch):**
- Portfolio, experience, education and skills, résumé, contact (Feature 003, built)
- Blog: posts with rich content, images and video, categories, tags, and public view counts
- Knowledge Library: documents the owner chooses to publish, which visitors can view and download
- An optional public activity heatmap, if the owner opts in. It shows aggregate levels only
- Notification Center: a bell with announcements of newly published public content, an unread state and a history. Visitors have no account, so their read state stays in their own browser

**Private (owner only, behind authentication):**
- Overview: the workspace home. It starts (Feature 004) with the platform's real health checks and grows only as features that feed it ship
- Owner notifications: private, server-managed notices such as system alerts, never shown to visitors
- Personal CMS covering profile, experience, education, skills, projects, résumé, media, blog posts and library documents, with publishing states
- Personal Activity Tracker: daily logs, learning, reading and coding, custom categories, an original activity heatmap and historical statistics
- Insights: website analytics, API request monitoring, PostgreSQL health, infrastructure metrics, security events and content statistics, with system alerts delivered to the owner's notifications
- Monetization settings: configurable ad placements
- AI Prompt Library (future): prompts, versions, execution logs, models, token use, cost, evaluations and comparisons

**Fixed decisions:**
- There is one account, the owner's. Nobody else can register.
- Activity details, AI prompts and AI logs are private by default. The owner can optionally publish an aggregate activity heatmap, which shows one level per day and no details. Prompts and logs are never public.
- Analytics are first-party, use no cookies and are stored in aggregate. No third-party trackers. Reports show exact **page views** and **estimated unique visitors** as separate figures, and the second is always labelled as an estimate.
- Ads never appear on portfolio, résumé or contact pages, and never in the workspace. They are off by default.
- Nothing is shown before it works. Navigation hides features that are not available yet, and no screen shows placeholder metrics or controls that do nothing.
- Every feature is built as a vertical slice: approved UI/UX design, then database, Rust API, Next.js frontend and end-to-end acceptance, before the next feature starts.

**Open decisions:**
- Hosting and domain, which are settled by the production deployment feature.
- Authentication method: passkey, or a password with a one-time code.
- Where media is stored beyond the local disk.
- Whether video is self-hosted or embedded.
- Which advertising source to use: direct placements or an ad network.
- Which AI providers to use.
- Whether a library document can be shared by a private link.

## Brand Commitments

- **Mark:** the owner's NNK logo: an interlocked "NNK" monogram above the name. Its geometry is used unchanged. Variants are needed for desktop, mobile, the favicon, app icons, and light and dark themes. It has been shown as a screenshot; the vector source file is still needed.
- **Colour and type:** Bright Ocean Blue and native system typography (`DESIGN.md`).
- **Style:** Modern Editorial Minimalism.
- **Icons:** Lucide, one set used everywhere. An icon supports a label or a recognised control and never carries meaning alone.
- **Name:** Nguyen Nam Khanh, still to be confirmed (D4), including the spelling and whether to use Vietnamese diacritics.

## Evidence on Hand

The repository holds only fictional test content ("Alex Example"). **Do not fabricate** projects, clients, testimonials, metrics, employers, dates, posts, documents or activity history. Real content comes from the owner.

## Product Principles

1. **Proof over claims.** Real projects, real code and real writing persuade clients. Show the work rather than describing it with adjectives.
2. **Public and private are separate worlds.** Visitors never see or stumble into the workspace. Private data is published only by a deliberate act, item by item.
3. **Equal in both languages.** Vietnamese and English are both complete versions, and neither is an afterthought translation.
4. **One clear next step.** Every public page leads a fitting visitor toward getting in touch.
5. **Respect the reader.** No tracking cookies, no third-party trackers, and no ads that slow pages or follow people.
6. **Built for daily speed.** Workspace tools favour quick scanning and logging over showing off.
7. **Real or absent.** Every number comes from real data and every control does something. What is not built yet is not shown.

## Accessibility & Inclusion

The public site follows WCAG 2.2 AA (constitution, Principle V). The workspace follows WCAG 2.2 AA as well. Every icon-only control has an accessible name and a visible tooltip or label. Set the correct `lang` attribute for each language, and make sure Vietnamese diacritics render correctly.
