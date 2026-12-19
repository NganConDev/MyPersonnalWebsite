# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

## Stack

Frontend: Next.js, TypeScript and Tailwind CSS. Backend: Rust (Axum, Tokio, SQLx) with PostgreSQL, exposing a REST API described by OpenAPI. Infrastructure: Docker, Caddy and GitHub Actions. The full rules are in `.specify/memory/constitution.md`. Hosting provider is not decided yet.

## Users

**Primary: prospective clients and collaborators.** These are people deciding whether to hire or partner with the owner for software or AI engineering work. They arrive from a link, a referral or a search for the owner's name. They want to know quickly what he builds, how well and for whom, and then they want to get in touch.

**Secondary: the owner himself.** He uses a private, login-only area to monitor his work (for example GitHub activity), manage his tasks and keep and share documents.

Readers of the blog are a tertiary audience. Writing also serves the primary audience as proof of thinking.

## Product Purpose

The site is a personal home on the web for a software engineer and AI engineer (owner: Nguyen Nam Khanh, taken from the git identity, to be confirmed). It has two jobs:

1. **Public site:** turn interested visitors into client or collaboration inquiries by showing his portfolio, experience, skills, education and writing.
2. **Private workspace:** a single place for the owner to run his own work day to day.

Success means visitors who fit send inquiries, and the owner actually uses the private area every day instead of scattered tools.

## Positioning

The owner works in both software engineering and AI engineering, and can take a product from idea to a shipped app with AI features. The exact differentiating claim, such as a niche, industry or kind of problem, is **undecided**. Do not invent one; ask before writing positioning copy.

## Operating Context

- Visitors judge the owner within seconds and on any device, often on a phone from a shared link.
- Clients may be international or in Vietnam, so the public site is bilingual.
- The owner uses the private area during his own work: checking repository activity, tracking tasks and managing documents.

## Capabilities and Constraints

**Public (both English and Vietnamese, with a language switch):**
- Portfolio / projects
- Work history
- Skills
- Education
- Blog / writing
- Contact / inquiry path

**Private (owner only, behind authentication):**
- Monitoring dashboard, for example GitHub activity
- Task management
- Document storage, with sharing as needed

**Open decisions:** hosting, authentication provider, where blog content is authored (Markdown/MDX or a CMS), which services the dashboard monitors beyond GitHub, and whether documents can be shared through links with people outside the site. The user answered "owner-only" for the private area, so assume no outside access until confirmed.

## Brand Commitments

None established yet. Name: Nguyen Nam Khanh (to be confirmed, including how it is spelled and whether to use Vietnamese diacritics on the site).

## Evidence on Hand

The repository holds no content yet: no project write-ups, CV, photos, testimonials, client logos or posts. **Do not fabricate** projects, clients, testimonials, metrics, employers or dates. Use clearly marked placeholders until the owner supplies real content.

## Product Principles

1. **Proof over claims.** Real projects, real code and real writing persuade clients. Show the work rather than describing it with adjectives.
2. **Public and private are separate worlds.** Visitors never see or stumble into the owner's workspace, and its tools are built for daily speed, not for show.
3. **Equal in both languages.** Vietnamese and English are both complete versions, and neither is an afterthought translation.
4. **One clear next step.** Every public page leads a fitting visitor toward getting in touch.

## Accessibility & Inclusion

No specific requirement stated. Default to WCAG 2.2 AA on the public site. Set the correct `lang` attribute for each language, and make sure Vietnamese diacritics render correctly in every font chosen.
