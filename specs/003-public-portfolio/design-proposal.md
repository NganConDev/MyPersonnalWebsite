# Feature 003 — Design proposal

**Impeccable brief · Public Portfolio · Approved 2026-12-21 (D4 pending)**

Applies [DESIGN.md](../../DESIGN.md) unchanged: Bright Ocean Blue, native system
type, Editorial Minimalism, Light/Dark/System, English and Vietnamese. Requirements
are in the [specification](spec.md).

## 1. Job and audience

| Visitor | Arrives from | Needs within seconds | Mode |
| --- | --- | --- | --- |
| Recruiter | Shared link, LinkedIn, job platform | Role, experience, résumé, contact | Read |
| Engineering professional | Code host, referral, writing | How the owner works: case studies, code links | Read |
| Prospective client | Referral, name search | What the owner builds, for whom, how to engage | Persuade, restrained |
| General visitor | Name search | Who this is, and a way to reach them | Read |

The site is mostly a **Read** surface with one persuasive job: one clear next step
to contact. Ambition shows as precision and restraint, not spectacle.

## 2. Outcome and proof

- **Primary action:** contact through the owner's verified channel.
- **Secondary actions:** open a case study, download the résumé.
- **Proof:** real projects with the owner's role and public links, dated roles with
  concrete contributions, and skills tied to where they were used. No metrics,
  logos, testimonials or claims unless the owner supplies and verifies them.

## 3. Selected direction

Typeset résumé meets project journal. The masthead carries the owner's name in the
Feature 002 header position. Pages are single reading columns with fine rules
between sections and dated entries set as rows, not cards. The focal moment on the
homepage is the positioning sentence, set in the page-title role and followed
immediately by the strongest project. Blue marks links, the current page and the
single primary action. There is no hero imagery unless the owner supplies a real
portrait or project screenshot.

**Anti-goals:** decorative numbering, skill bars or percentages, card grids of
equal tiles, gradients, testimonial carousels, scroll-triggered animation, stock
imagery, invented taglines and "passionate about" copy.

## 4. Sitemap and navigation

All public routes carry an explicit locale. Square brackets mark owner-defined
slugs.

```text
/                      → localized home (redirect, see D1)
/en  /vi               Home
/{l}/about             About · skills section (#skills)
/{l}/experience        Experience · education section (#education)
/{l}/projects          Projects (featured first)
/{l}/projects/[slug]   Case study (only when one exists)
/{l}/resume            Résumé: view and download
/{l}/contact           Contact and verified profiles
/sitemap.xml  /robots.txt
404                    Localized not-found
```

Excluded from the sitemap and navigation: `/dev/design-system` (development only),
the foundation status page, `/api/*` and any future private area.

**Primary navigation** (in this order): Projects · Experience · About · Résumé,
then the persistent **Contact** action styled as the single primary button. The
language switch and appearance control follow, reusing the Feature 002 header. On
narrow screens these collapse into the existing compact menu, and Contact stays
visible beside the menu button.

**Footer:** name, contact channel, verified profiles, language switch and the year
the content was last updated. No secondary sitemap.

## 5. Homepage information architecture

In reading order. A block is omitted when its content is missing.

1. **Identity.** Name in the page-title role, role line and the positioning sentence
   (owner-written). Primary action: Contact. Secondary: Résumé.
2. **Selected work.** Featured projects, up to 3 in the owner's order, as rows:
   title, one-sentence summary, role, period, then "Read case study" or public links.
   Followed by a link to all projects.
3. **Experience summary.** The most recent 2–3 roles as dated rows (title,
   organization, period), linking to Experience.
4. **About, briefly.** Two or three sentences in the owner's voice, linking to About.
5. **Next step.** One closing line and the contact action, with verified profiles.

No statistics band, logo wall or skills cloud on the homepage.

## 6. Content model (no database)

Content is version-controlled with the code, edited by the owner and checked at
build time. Feature 003 needs no new tables, APIs or services.

- **Location:** a dedicated content module in the web app, separate from components.
  One structured file per entity type, with each text field holding both languages:
  `{ en, vi }`.
- **Format (recommended):** typed data modules, so the existing type checker
  validates shape. Case-study bodies are structured fields (context, role, challenges,
  solutions, architecture, technologies, verified results) made of paragraphs and lists, not free-form markup. No new dependency is
  needed.
- **Status:** every item has `status: 'verified' | 'draft'` and per-language
  availability. Every link and social profile has `verified` and `checkedOn`.
- **Build gate:** a content check, run in `make check` and the production build,
  rejects any of the following in published content:
  - placeholder markers
  - missing required fields
  - drafts
  - unverified links
  - a language missing without an explicit omission
  - assets without alternative text or dimensions
- **Development preview:** placeholders render clearly marked in development only,
  so layouts can be reviewed before content arrives.
- **Assets:** owner-supplied images and résumé files live with the content, with
  their source and rights recorded.
- **Path to a CMS:** the schema is the contract. A later CMS or API can produce the
  same shape without changing components.

Entities: Profile, Experience, Education, Skill group, Project, Case study, Résumé,
Contact channel, Social profile (details in the [specification](spec.md#key-entities)).

## 7. Reusable component inventory

| Component | Source | Use in 003 |
| --- | --- | --- |
| Shell (skip link, header, main, footer) | 002 `shell/Shell` | **Extend:** route links instead of in-page sections, name masthead, public footer |
| Navigation (inline or compact menu) | 002 `shell/Navigation` | **Extend:** current-page state (`aria-current="page"`), Contact kept visible |
| LanguageSwitch | 002 `shell/LanguageSwitch` | Reuse. Map to the equivalent public route |
| Appearance | 002 `shell/Appearance` | Reuse unchanged |
| Container, ReadingColumn, Section | 002 `components/Layout` | Reuse |
| Heading, Caption | 002 `components/Typography` | Reuse |
| Button, TextLink | 002 `components/Actions` | Reuse: Contact (button-styled link), text links |
| Feedback | 002 `components/Feedback` | Reuse for the copy-email confirmation |
| **EntryRow** | New | One dated row for experience, education and project summaries |
| **Figure** | New | Owner media with reserved ratio, localized alt text and caption |
| **ResumeLink** | New | View and download actions with language, format, size and date |
| **ProfileLinks** | New | Contact channel and verified profiles, with copyable email |
| **CaseStudy** | New, layout only | Ordered sections from the case-study fields |
| Not-found page | New page | Localized 404 with a route home |

Shared helpers (not UI) cover localized metadata, canonical and alternate links,
share images, structured data, the sitemap and the content check.

## 8. States and ranges

- **Projects:** 1–10, 0–3 featured. Titles up to about 60 characters.
- **Roles:** 1–8. Organization names up to about 50 characters.
- **Vietnamese text:** runs about 15–30% longer.
- **Missing content:** the section and its navigation entry are hidden.
- **Résumé states:** both languages, one language (labeled) or none (hidden).
- **Media:** none (text-only layout) or present (reserved space, no layout shift).

## Required owner content and assets

Nothing below exists in the repository. All of it must come from the owner. The
development build shows marked placeholders until then.

| Item | Languages | Notes |
| --- | --- | --- |
| Name as displayed: with or without diacritics, name order | en, vi | PRODUCT.md marks it unconfirmed |
| Role line, such as "Software and AI engineer" | en, vi | Exact wording |
| Positioning sentence | en, vi | PRODUCT.md marks it undecided. Not drafted by Claude |
| Short bio (2–3 sentences) and long bio | en, vi | Owner's voice |
| Location and remote or relocation availability | en, vi | Optional |
| Experience entries: organization, title, type, dates, location, 2–5 contributions | en, vi | Employer names must be publishable |
| Education entries | en, vi | Institution, qualification, field, dates |
| Skill groups with evidence links | en, vi | No ratings |
| Projects: title, summary, role, period, technologies, links, featured order | en, vi | Only publicly shareable work |
| Case studies for featured projects: context, role, approach, outcome | en, vi | Confidentiality cleared |
| Project media: screenshots or diagrams with alt text | en, vi alt | With rights to publish |
| Résumé PDF(s) and last-updated date | per language | No phone number or home address unless intended |
| Contact channel, such as a public email address | — | Separate from private accounts if preferred |
| Social profiles: GitHub, LinkedIn, others | — | Owner confirms each URL |
| Portrait | — | Optional. With alt text |
| Share image (1200×630) | — | Optional. Text-only previews otherwise |
| Production domain | — | For canonical URLs and the sitemap |

## Product decisions

D1–D3 and D5–D9 were approved as recommended on 2026-12-21. D4 stays pending.

| # | Decision | Recommendation |
| --- | --- | --- |
| D1 | What happens to `/`, which is the foundation status page in development and 404 in production | Make `/` redirect to the visitor's saved or English home. Move the status page to `/status`, kept development- and test-only. This changes 001 routes and tests |
| D2 | Contact mechanism | Email plus verified profiles now. A form, which needs backend work, comes later |
| D3 | Résumé languages | English PDF required, Vietnamese optional and labeled when absent |
| D4 | Name display | Vietnamese pages "Nguyễn Nam Khánh", English pages "Nguyen Nam Khanh", or one form everywhere |
| D5 | Content format | Typed data modules (recommended, no dependency) or Markdown/MDX case studies, which adds a dependency |
| D6 | Missing translations | Omit the item and flag it at build (recommended) or show the other language with a label |
| D7 | Writing/blog link | Hidden until a blog feature exists (recommended) |
| D8 | Portrait | Include if supplied, or keep the site text-only |
| D9 | Production domain and canonical origin | Needed before release. Configured per environment |

## Constraints carried forward

- Constitution V budgets apply to every public page. Feature 002's preview budgets
  remain separate.
- No backend, database, authentication, CMS, analytics or AI changes.
- T032 and the screen-reader part of Feature 002's SC-004, GitHub-hosted CI and
  branch protection on `main` stay outstanding.
