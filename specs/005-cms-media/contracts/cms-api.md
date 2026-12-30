# API contract: publishing, media and portfolio modules

REST endpoints under `/api/v1`, plus media byte routes. The OpenAPI document generated from Rust
is the real contract (Constitution III); this is the design it must match. Conventions (problem
types, CSRF headers on unsafe methods, `full` session level, `no-store` on owner responses) are
exactly those of [004 auth-api.md](../../004-auth-workspace/contracts/auth-api.md).

## Problem types added

| type | status | when |
|---|---|---|
| `…#content-changed-elsewhere` | 409 | `version` mismatch (R4); body has `currentVersion` |
| `…#publish-invalid` | 422 | publish/schedule validation; body `problems: [{field, locale?, code, message}]` |
| `…#in-use` | 409 | delete of a referenced item; body `usedBy: [{kind, id, title}]` |
| `…#invalid-transition` | 409 | the action is not allowed from the item's current state (e.g. delete of a published item, archive of a draft); body `state` (current state) |
| `…#invalid-input` | 422 | a field-level problem that is not a publish check (e.g. `slug-taken`); body `problems: [{field, locale?, code, message}]` like `publish-invalid` |
| `…#media-refused` | 415 / 413 | upload refused; body `reason: type \| size \| dimensions \| pdf-unsafe \| corrupt` |
| `…#not-found` | 404 | unknown id, and every non-public item on public routes |

## Public (no cookie, read-only, `GET` only)

All read only `public_*` views. `Cache-Control: public, max-age=30`.

| Endpoint | Returns |
|---|---|
| `GET /public/portfolio?locale=en\|vi` | `{profile, contact, social[], experience[], education[], skills[], featured[], projects[] (summary), resumes[], sample}` — items whose `locale` is omitted are excluded; `sample` is true when the public profile was written by a `--fixtures` import (the site labels it "Sample content"), never true when the API runs as production |
| `GET /public/projects/{slug}?locale=` | project with case study; `308` + `Location` if `slug` is in slug history; `404` otherwise |
| `GET /public/sitemap` | `[{path, updatedAt, locales[]}]` for published public projects and pages |

Media object JSON: `{id, url, width, height, alt, caption, variants: [{width, url}]}` — present only
if the asset is in `public_media`.

## Media bytes (Caddy routes `/media/*` and `/files/*` to `api`)

| Route | Behaviour |
|---|---|
| `GET /media/{id}/{sha8}/{width}.webp` · `/media/{id}/{sha8}/original.{ext}` | public images; `404` unless in `public_media` and the hash matches; headers per R8; `immutable` |
| `GET /files/{id}/{sha8}/{filename}.pdf` | public PDFs; `Content-Disposition: attachment` |

## Owner (`full` session; unsafe methods need CSRF)

| Endpoint | Notes |
|---|---|
| `GET /owner/portfolio` | overview: counts per type × state, next scheduled, items with `attention` (also used by the workspace Overview "Content" panel, design C13) |
| `GET /owner/{type}` · `POST /owner/{type}` | `type ∈ experiences, education, skill-groups, projects, social-profiles`; POST creates a draft |
| `GET /owner/{type}/{id}` · `PUT …` (`version` required) · `DELETE …` | DELETE only for draft/archived; `409 in-use` if referenced |
| `GET /owner/profile` · `PUT /owner/profile` · same for `/owner/contact` | singletons |
| `PUT /owner/{type}/order` | `{ids: [...]}` full order |
| `POST /owner/{type}/{id}/publish` · `/unpublish` · `/schedule {at}` · `/cancel-schedule` · `/archive` · `/restore` | state transitions; `422 publish-invalid`; body `{version, visibility?, alsoPublishMedia?}`; singletons (`profile`, `contact`) accept publish/unpublish only |
| `PUT /owner/{type}/{id}/visibility {visibility, version}` | |
| `GET /owner/projects/{id}/preview?locale=` | `PublicProject` shape for a project in any state, from base tables; media URLs point at the owner raw route; `no-store`, `X-Robots-Tag: noindex` |
| `GET /owner/profile/preview?locale=` | `PublicPortfolio` shape (home/portfolio) with the profile and every item in any state, built by the same shaping code as `/public/portfolio`; every project link (verified or not); media and résumé URLs are owner raw URLs; `no-store`, `X-Robots-Tag: noindex` |
| `GET /owner/resumes` · `PUT /owner/resumes/{locale}` | `{mediaId, filename, updatedOn, version}` |
| `GET /owner/media?cursor=&kind=&q=` | keyset, 50/page (R15) |
| `POST /owner/media` | `multipart/form-data`: `file`, `rights`, optional alt/caption; 10 MB limit; rate limit R12; `201` with the asset |
| `GET /owner/media/{id}` · `PUT` (metadata, `version`) · `DELETE` (`409 in-use`) | includes `usedBy[]` |
| `POST /owner/media/{id}/replace` | multipart; keeps id and usages, new hash/URLs |
| `GET /owner/media/{id}/raw/{variant}` | owner-only bytes for previews, `no-store` |

Publish/unpublish/visibility/archive/restore/delete/upload/replace write the R11 audit events.

## Amendment (T038 review, 003 parity)

Keeps 003's public behaviour now that the public pages read this API:

- `PublicResume` gains `bytes` (file size) and `viewUrl` next to `url` (download).
- `GET /files/{id}/{sha8}/view/{name}.pdf`: same lookup and the same indistinguishable 404 as
  `/files`; `Content-Disposition: inline; filename="…"; filename*=UTF-8''…` with the résumé's
  file name (as 003), `Content-Type: application/pdf`, `nosniff`,
  `X-Robots-Tag: noindex`, CSP `default-src 'none'; frame-ancestors 'none'` without `sandbox`
  (Chromium's PDF viewer fails under `sandbox`; same decision as 007 R4).
- `PublicProjectSummary` gains `links` (verified only) and `hasCaseStudy` (any case-study section
  present in that locale, counting public media only). A project without a case study is listed,
  but `/public/projects/{slug}` returns 404 and the sitemap omits it for that locale, as in 003. The
  owner preview still renders it.
- **T046 N6:** a PDF is served, on both `/files/…/{name}` and `/files/…/view/{name}`, only when the
  decoded `{name}` equals the file name of a published résumé that uses it (either locale); any
  other name gets the same 404. Résumé `url` and `viewUrl` percent-encode the name, and the owner
  `publicUrl` of a document uses that résumé name (null when no published résumé uses it).
- Skills in experiences and project summaries are `{id, name}`.
- No English fallback: a missing locale's text is `null` (lists `[]`). Parity with 003 comes from
  publish validation instead: an optional text present in one locale must be present in every
  non-omitted locale (003 rule D6), else 422 with a `missing-locale` problem. Items whose locale is
  omitted stay hidden in that locale.

## Amendment (T027b, T037, T040, 2026-12-24): what landed

- **Previews.** Two owner previews exist: `/owner/projects/{id}/preview` and
  `/owner/profile/preview` (table above). There is no generic `/owner/{type}/{id}/preview`.
- **Result evidence.** Case-study results are `{text, evidenceNote?, evidenceUrl?}` on the owner
  API (stored as `evidence_note` / `evidence_url`). Publishing needs a non-empty `evidenceNote` or
  an https `evidenceUrl`; an `evidenceUrl`, when present, must be https even with a note. Problems
  are reported on `caseStudy.results[i].evidenceUrl` with `evidence-required` or `url-not-https`.
  `evidenceNote` is owner-only: `public_projects` strips it (migration 20261224090600), and the
  public API and both previews never return it. The public result stays `{text, evidenceUrl}`.
- **Content activity.** `GET /owner/security-events` takes `group=content`: the page and its
  cursors keep only the 13 content and media event types (R11); any other value, an empty value
  or a repeated `group` is `400`. Content events carry `subject: {kind, title?}`: `kind` from
  `details.kind`; `title` looked up when the page is read (current title, at most 300
  characters), absent when the item no longer exists. `content_imported` and identity events have
  no `subject`. `details` is typed in the OpenAPI document (`count`, `retryAfterSecs`, `scope`,
  `step`, `csrf`, `recoveryCodesRemaining`, `kind`, `id`, `trigger`); R11 details carry
  `{kind, id}`, no slug.
- **Import.** `api portfolio import` is a CLI, not an endpoint: see [cli.md](cli.md).

