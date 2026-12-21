# Feature 003 — Content model

The content source is defined in [plan §2](plan.md#2-content-model-and-validation)
and [R2](research.md#r2-content-format)–[R3](research.md#r3-draft-safety-in-a-public-repository).
No database is involved.

## Shared types

| Type | Shape | Rule |
| --- | --- | --- |
| `Text` | `{ en?: string; vi?: string }` | Published items need both, unless the item lists the locale in `omit` |
| `Approval` | `{ status: 'verified' \| 'draft'; approvedOn?: ISODate; fixture?: true }` | Release mode requires `verified` and `approvedOn`, and rejects `fixture` |
| `Link` | `{ url: https URL; label: Text; verified: boolean; checkedOn?: ISODate }` | Release mode requires `verified` and `checkedOn` within 180 days |
| `Media` | `{ src: static import; alt: Text; width; height; rights: string; kind: 'screenshot' \| 'diagram' \| 'portrait' \| 'share' }` | Alt text required per locale (empty only for decorative media, with `decorative: true`). Size budgets per R6. SVGs must be safe |
| `Period` | `{ start: YYYY-MM; end?: YYYY-MM \| 'present' }` | `start ≤ end`. Displayed in locale format |

Every entity below also carries `Approval` and an optional `omit: Locale[]`.

## Entities

| Entity | Fields | Relationships and rules |
| --- | --- | --- |
| **Profile** (1) | `name: Text`, `role: Text`, `positioning: Text`, `bioShort: Text`, `bioLong?: Text`, `location?: Text`, `availability?: Text`, `portrait?: Media`, `shareImage?: Media` | **D4:** `name` stays draft until the owner confirms it, which blocks release |
| **Experience** (0..n) | `organization: Text`, `title: Text`, `type: 'full-time' \| 'part-time' \| 'contract' \| 'freelance' \| 'internship'`, `period`, `location?: Text`, `remote?: boolean`, `contributions: Text[]` (1–5), `skills: SkillId[]`, `projects?: ProjectSlug[]` | Sorted by `period.start`, descending |
| **Education** (0..n) | `institution: Text`, `qualification: Text`, `field?: Text`, `period`, `notes?: Text` | Order as given |
| **SkillGroup** (0..n) | `id`, `area: Text`, `skills: { id: SkillId; name: string }[]` | Each skill is referenced by at least one experience or project, otherwise it's flagged |
| **Project** (0..n) | `slug` (kebab, unique), `title: Text`, `summary: Text`, `role: Text`, `period`, `technologies: SkillId[]`, `links: Link[]`, `featured?: number` (1–3, unique), `caseStudy?: CaseStudy` | Featured projects first by number, then by `period.start` descending |
| **CaseStudy** (0..1 per project) | `overview?: { team?: Text }`, `context?: Text[]`, `architecture?: { text: Text[]; diagrams: Media[] }`, `challenges?: { challenge: Text; solution: Text }[]`, `screenshots?: Media[]`, `results?: { text: Text; verified: true; evidence: string }[]` | At least two sections. Unverified results are rejected |
| **Resume** (0..2) | `locale`, `file: asset path`, `bytes` (computed), `updatedOn: ISODate`, `filename: string`, `metadataReviewed: boolean` | An English file is required for the résumé page (D3). A Vietnamese file is optional |
| **ContactChannel** (1) | `kind: 'email'`, `address: string`, `responseTime?: Text` | Required for release |
| **SocialProfile** (0..n) | `platform: 'github' \| 'linkedin' \| …`, `link: Link` | Shown only when verified. An unverified profile in published content fails release mode |

## States

```text
content.local (draft, gitignored) ──owner approves──▶ published (verified, committed)
fixtures (fixture: true) ── test and development only, rejected in release mode
```

## Content check rules

The check runs in release mode in `make check`, the production image build and the
production server startup.

1. No `draft` items, `fixture` items or placeholder markers (`TODO`, `TBD`, `[…]`,
   `Lorem`).
2. Required fields are present. Both locales are present unless listed in `omit`.
3. All links are `https`, verified, checked within 180 days and resolving in the release-mode online check.
4. Media has alt text, dimensions, rights, approval and size within budget.
   Rasters carry no EXIF or GPS data. SVGs pass the rules in
   [plan §8](plan.md#8-image-and-media-optimization). PDFs have no active content and
   `metadataReviewed: true`.
5. Slugs are unique. References resolve. Periods are valid. Featured numbers are
   unique and within 1–3.
6. `SITE_URL` is set, the Profile name is confirmed (D4) and a contact channel
   exists.
7. Nothing under `content.local/` is tracked, the folder stays ignored, and tracked
   files contain no draft personal content ([R3](research.md#r3-draft-safety-in-a-public-repository)).
