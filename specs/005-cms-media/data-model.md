# Data Model: Personal CMS, Media & Publishing (005)

All tables are in `public`, created by migrations named `<version>_<module>_<description>.sql`
(004 R17). Grants: `app_runtime` gets `SELECT, INSERT, UPDATE, DELETE` on owner tables and
`SELECT` on `public_*` views; no new roles. Every migration is additive.

## Shared types (publishing)

```text
publish_state       ENUM draft | scheduled | published | archived
publish_visibility  ENUM private | public
```

**Publishable columns** (on every publishable table):

| Column | Type | Rule |
|---|---|---|
| state | publish_state | default `draft` |
| visibility | publish_visibility | default `private` |
| scheduled_at | timestamptz NULL | NOT NULL iff state = scheduled |
| published_at | timestamptz NULL | set when first published; kept on unpublish |
| version | int | starts 1, +1 per update (R4) |
| created_at, updated_at | timestamptz | |
| import_key | text NULL UNIQUE | set only by the import (R10) |
| omitted_locales | text[] | ⊆ {en, vi}, at most one; not on resumes |
| attention | jsonb | `[]` or a list of `{field, locale?, code, message}` from a failed schedule or the import (FR-031); cleared on successful publish |

**State transitions** (validated in Rust, `publishing::transition`):

```text
draft ──publish──▶ published ──unpublish──▶ draft          (visibility kept)
draft ──schedule─▶ scheduled ──(job, time reached, valid)──▶ published
                   scheduled ──(job, invalid)──▶ draft + attention (FR-031)
scheduled ──cancel──▶ draft          published/draft ──archive──▶ archived
archived ──restore──▶ draft          draft/archived ──delete──▶ (row removed, if unreferenced)
```
Publish and schedule run publish validation (FR-006) first; failure returns all problems.
Visibility changes freely; only `published ∧ public` is visible. Singletons (profile, contact)
allow only publish/unpublish. Skills, project links and case studies have no state of their own;
they follow their skill group or project. Publishing may also publish the draft images the item
uses (`alsoPublishMedia`, default true), validated the same way.

## Media (module `media`)

**media_assets** (publishable)

| Column | Type | Rule |
|---|---|---|
| id | uuid PK | |
| kind | `media_kind` ENUM image \| document | 006 adds `video` with `ALTER TYPE … ADD VALUE` |
| content_type | text | image/jpeg, image/png, image/webp, application/pdf |
| bytes | bigint | ≤ 10 MB |
| width, height | int NULL | images only; long edge ≤ 8,000 |
| sha256 | bytea(32) | content hash of master; in public URLs |
| original_name | text | owner-only (not in `public_media`); sanitized on ingest; CHECK `is_safe_file_name` (below) |
| alt_en, alt_vi | text NULL | ≤ 300 chars |
| decorative | bool | images only; true ⇒ alt not required |
| caption_en, caption_vi | text NULL | ≤ 300 |
| rights | text | ≤ 200, required |
| variants | int[] | WebP widths produced |

**media_usages** — `(media_id → media_assets ON DELETE RESTRICT, owner_kind text, owner_id uuid,
field text)`, PK over all four. Maintained by `portfolio` on every save; blocks deletes (FR-013)
and lists "used in" (FR-020).

## Publishing (module `publishing`)

**slug_history** — `(kind text, old_slug text, item_id uuid, changed_at)`, PK `(kind, old_slug)`.
Public lookups by an old slug return a 308 to the current slug (FR-009). Public code reads only
`public_slug_redirects`, never this table, so an old slug of a non-public project gets the same 404
as an unknown slug.

## Portfolio (module `portfolio`) — all publishable

| Table | Fields (localized fields are `_en`/`_vi` pairs) |
|---|---|
| **profile** (single row, `id = 1` CHECK) | name, role, positioning (≤ 160), bio_short (≤ 300), bio_long text[] (≤ 6 × 1,200), location, availability, name_confirmed bool, portrait_id → media, share_image_id → media |
| **contact_channel** (single row) | address (email, ≤ 254), response_time |
| **social_profiles** | platform ENUM github \| linkedin \| gitlab \| mastodon \| website, url (https only), label, verified bool, checked_on date, position |
| **experiences** | organization, title, kind ENUM full-time \| part-time \| contract \| freelance \| internship, start_month, end_month NULL (= present), location, remote bool, contributions text[] (1–5 × ≤ 400), position |
| **education** | institution, qualification, field, start_month, end_month, notes, position |
| **skill_groups** | area, position |
| **skills** | group_id → skill_groups, name (≤ 60, not localized), position; referenced by `experience_skills`, `project_skills` (FK RESTRICT) |
| **projects** | slug (UNIQUE, kebab-case ≤ 80), title, summary (≤ 300), role, start_month, end_month, featured smallint NULL UNIQUE CHECK 1–3, position, case_study jsonb (R5) |
| **project_links** | project_id, url (https), label, verified bool, checked_on, position |
| **resumes** | locale (UNIQUE), media_id → media (kind = document), updated_on date, filename (`is_safe_file_name`, ≥ 5 chars, ends in lowercase `.pdf`) |

Join tables: `experience_skills(experience_id, skill_id)`, `project_skills(project_id, skill_id)`,
`experience_projects(experience_id, project_id)`.

**case_study jsonb** (validated by `portfolio::CaseStudy`): `overview.team`, `context[]`,
`architecture{text[], diagrams[media_id]}`, `challenges[{challenge, solution}]`,
`screenshots[media_id]`, `results[{text, evidence_url}]`; each text `{en?, vi?}`; ≤ 64 KB.
Every media id in it is mirrored into `media_usages`.

## Public views

`public_media` (not `original_name`), `public_profile` (`portrait_id`/`share_image_id` are NULL
unless the asset is in `public_media`; `is_sample` = `import_key LIKE 'fixture:%'`, a boolean, never the key), `public_contact_channel`, `public_social_profiles` (also
`verified`), `public_experiences`, `public_education`, `public_skill_groups`, `public_projects`,
`public_project_links` (also `verified`, parent project public), `public_resumes` (resume and its
media both public, media kind = document). Each is `WHERE state = 'published' AND visibility =
'public'` plus the stated extra conditions. Public JSON omits media ids whose asset is not in
`public_media` (FR-007).

Children have no state of their own, so four more views expose them only through a public parent
(a draft, private, scheduled or archived parent hides its children):

| View | Rows |
|---|---|
| `public_skills` | skills whose group is in `public_skill_groups` |
| `public_experience_skills` | joins whose experience is in `public_experiences` and skill in `public_skills` |
| `public_project_skills` | joins whose project is in `public_projects` and skill in `public_skills` |
| `public_experience_projects` | joins whose experience is in `public_experiences` and project in `public_projects` |
| `public_slug_redirects` | `(old_slug, slug)`: project `slug_history` rows whose project is in `public_projects`, excluding an old slug that is the current one again |

All 15 views are `security_barrier`, owned by `app_migrator`, and `SELECT`-only for
`app_runtime`. They never expose the owner-only columns `state`, `visibility`, `scheduled_at`,
`version`, `import_key`, `attention` or `created_at`. Media ids inside `public_projects.case_study`
are not filtered by the view, so FR-007 filtering of those stays the API's job.

**Resolved in the migrations** (verified on PostgreSQL 18, T005/T006/T010/T011):
- `projects.featured`: `CONSTRAINT projects_featured_key UNIQUE (featured) DEFERRABLE INITIALLY
  IMMEDIATE`, so one `UPDATE` can swap slots (1↔2). It cannot be an `ON CONFLICT` arbiter. The
  uniqueness covers every row whatever its state, so a draft or archived project keeps its slot
  until the API clears `featured`.
- Completeness rules (both locales, 1–5 contributions, alt text) are checked at publish
  (§ Validation summary), not by CHECKs. CHECKs enforce only maximum lengths and counts, the
  formats, and the publishable invariants.
- Months are `date` with `EXTRACT(day) = 1` and `end_month >= start_month`. Singletons allow only
  `id = 1` and `state ∈ {draft, published}`.
- Deleting a referenced media asset, skill or project raises SQLSTATE `23001` (restrict_violation),
  not `23503`. The API maps `23001` to `409 in-use`.
- `auth_throttle.scope_key` accepts `src:%` or `media:%` (≤ 64 chars) for the R12 `media_upload`
  scope. The old CHECK is removed with a plain `DROP CONSTRAINT auth_throttle_scope_key_check`, so
  a wrong name fails the migration (security review F11).
- `is_safe_file_name(text)` (security review F7) guards `media_assets.original_name` and
  `resumes.filename`, matching the Rust sanitizer `media::filename`: 1–100 characters; no control
  characters (C0, DEL, C1); no bidi embeddings or isolates (U+202A–202E, U+2066–2069); none of
  `" ; \ / : * ? < > |`; no leading dot or space; no trailing space. Unicode letters are allowed.
  The function is `IMMUTABLE` with a fixed `search_path`, and its EXECUTE right is public, which
  CHECK evaluation needs.

## Audit (module `identity`, extended)

`security_event_type` gains the values listed in research R11. `details = {kind, id, slug?}`.

## Validation summary (publish)

- Both locales present for every required field unless that locale is omitted.
- Referenced images: alt in each non-omitted locale or `decorative`.
- Case-study results: `evidence_url` present (https).
- Projects: 1–3 featured unique; slug format; links https.
- Résumé: media kind document; filename ends `.pdf`.

## Amendment (2026-12-24, import of 003 content): result evidence

003 required every published result to carry an evidence note (`results[].evidence`, free text,
validate.ts rule 5) and never showed it publicly. 005 keeps that rule and adds an optional public
link: `results[{text, evidence_note?, evidence_url?}]`. Publishing requires `evidence_note` (non-empty)
or `evidence_url` (https). `evidence_note` is owner-only: it never appears in public views, the public
API or the preview. The public result shows `evidence_url` as a link when present. The import maps
003 `evidence` to `evidence_url` when it is an https URL, otherwise to `evidence_note`.
