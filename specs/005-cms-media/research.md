# Research: Personal CMS, Media & Publishing (005)

Decisions taken under the owner's delegated 2026-12-24 authorization. Each one names the
alternative it rejects. Numbering continues the project style (R1…).

## R1 — Module split

**Decision**: Three Rust feature modules, one-way dependencies as in `docs/roadmap.md` §4:
`publishing` (state, visibility, scheduling job, slug history, the public-read predicate) →
used by `media` (MediaStore, ingest, variants, serving) and `portfolio` (entities, owner CRUD,
public read, import). `media` and `portfolio` depend on `identity` only through its public
`Session` extractor, CSRF guard and `events::record`.

**Rationale**: 006 Blog and 007 Library reuse `publishing` and `media` unchanged.
**Alternatives**: one `cms` module (rejected: 006/007 would reach into portfolio internals,
breaking Principle VII).

## R2 — Publishing model and the public predicate

**Decision**: Every publishable table carries the same columns: `state publish_state`
(`draft|scheduled|published|archived`), `visibility publish_visibility` (`private|public`),
`scheduled_at`, `published_at`, `version int`, `created_at`, `updated_at`, plus CHECKs
(`scheduled_at IS NOT NULL` iff `state='scheduled'`). Public reads go only through per-entity
views `public_<entity>` defined `WHERE state='published' AND visibility='public'`; public handlers
query views only (a unit test greps the public query modules for base-table names and fails).
Media referenced by a published item is filtered by joining `public_media`.

**Rationale**: FR-002 "enforced in SQL" with one definition per entity; a mistake in a handler
cannot read a draft because the view does not contain it.
**Alternatives**: a separate DB role with `SELECT` on views only (stronger, but a second pool
and role for one owner; recorded as a 010 hardening option); row-level security (heavier to test
with SQLx offline metadata).

## R3 — Scheduling

**Decision**: An in-process Tokio job every 20 s takes `pg_try_advisory_xact_lock(<publishing>)`
and runs one `UPDATE … SET state='published', published_at=scheduled_at, scheduled_at=NULL
WHERE state='scheduled' AND scheduled_at <= now() RETURNING …` for items that pass publish
validation (checked per row in the same transaction); invalid rows go to `draft` with
`attention` set and a `content_schedule_failed` event (FR-031). One audit event per row.
`publishing` cannot depend on `portfolio` or later modules, so the scheduler iterates registered
`Schedulable` publishers (each: table name constant, a validation callback, the audit kind) supplied
at startup by `portfolio` (and by `blog` in 006).
**Rationale**: FR-004 (≤ 1 min, once, multi-instance safe) with the roadmap's "Tokio + PG lock,
no queue" rule. Worst case latency 20 s + 60 s web cache ≤ 80 s → tightened by R6 (cache 30 s).

## R4 — Concurrency

**Decision**: Optimistic locking. Every `PUT` carries `version`; `UPDATE … WHERE id=$1 AND
version=$2` with `version = version + 1`; zero rows → `409 conflict` problem
`content-changed-elsewhere`. **Alternatives**: edit locks (stale-lock handling; YAGNI).

## R5 — Localized fields

**Decision**: Paired columns `<field>_en`, `<field>_vi` (text, nullable) and `omitted_locales
text[]` with a CHECK limiting values to `{en,vi}` and at most one. Repeated text (bio paragraphs,
contributions) uses `text[]` per locale. The case study is one `jsonb` column validated by a Rust
type with `deny_unknown_fields` and size limits (it is nested and only ever read whole).
Publish validation (FR-006) runs in Rust and returns every problem as a list.
**Alternatives**: a translation table (joins on every read, no benefit with two fixed locales);
jsonb for everything (loses SQLx type checking).

## R6 — Public rendering and cache

**Decision**: Public portfolio pages render on the server and fetch
`GET /api/v1/public/portfolio/*` through the existing internal API URL with
`next: { revalidate: 30, tags: ['portfolio'] }`. Pages are not prerendered at build (the image
build has no API); `generateStaticParams` is removed for project pages. Removal from public view
is therefore visible within 20 s (job) + 30 s (cache) < 60 s (FR-005, SC-008).
**Alternatives**: on-demand `revalidateTag` from Rust to Next (a second coupling channel; not
needed for a 1-minute target); fully dynamic `no-store` (slower TTFB, risks SC-007).

## R7 — Media ingest

**Decision**:
- Streamed multipart upload (axum `multipart` feature) to a temp file in the media volume,
  rejecting at 10 MB + 1 byte before buffering more.
- Type sniffed from magic bytes in Rust (JPEG `FF D8 FF`, PNG signature, `RIFF….WEBP`, `%PDF-`);
  the declared type and name are ignored. Anything else, including SVG, HTML and polyglots whose
  first bytes do not match, is refused (FR-016) and a `media_upload_refused` event is written.
- Images: header-only dimension read first (refuse > 8,000 px long edge or > 40 MP), then full
  decode with `image` crate `Limits` (max alloc 512 MB) and **re-encode** to strip every metadata
  block (EXIF, GPS, XMP, text chunks). EXIF orientation is applied before re-encoding. ICC profiles
  are dropped, not converted (no colour-management crate; owner images are expected to be sRGB —
  revisit only if a non-sRGB image renders wrongly). WebP variants are lossless (the `image` crate
  has no lossy WebP encoder); T043/T039 must confirm page weight and Lighthouse budgets still pass,
  otherwise switch variants to lossy JPEG or adopt a lossy WebP encoder with a plan amendment.
- Ingest dispatches on the sniffed kind with a per-kind size limit and per-route body limit, so 006
  can add `video` (50 MB, 120 s) without touching image/PDF paths. `MediaStore` gains
  `open_range` additively in 006 for HTTP Range/206. Variants: WebP at widths 320, 640,
  960, 1,280, 1,920 (never upscaled) plus the original-format master.
- PDF (amended after security review F1, F2, F9): parse with `lopdf` and **refuse** a file if
  any of these names appears as a key or value, in the parsed objects or in a raw scan of the
  bytes that decodes `#xx` escapes and skips literal strings: `/JS`, `/JavaScript`, `/Launch`,
  `/Encrypt`, `/XFA`, `/EmbeddedFile(s)`, `/FileAttachment`, `/RichMedia`, `/SubmitForm`,
  `/ImportData`, `/GoToR`, `/GoToE`. Script reachable through `/OpenAction` or `/AA` is refused
  by that check; the `/OpenAction` and `/AA` keys themselves are then **removed** everywhere (a
  `/URI` or `/GoTo` open action is not worth refusing a résumé for). Metadata removal: the
  trailer keeps only `/Root` (no `/Info`, `/ID`); every `/Type /Metadata` and `/Subtype /XML`
  stream, every `/Metadata`, `/PieceInfo` and `/Thumb` key, `/M` on annotations and `/T` and
  `/CreationDate` on markup annotations are removed (a form field's `/T` is its name and stays);
  then `prune_objects()` drops everything unreachable from `/Root`, which removes the Info
  dictionaries of earlier revisions of incrementally updated files. The saved output is scanned
  again and must still sniff as PDF. Link annotations with `/URI` actions are kept (user
  initiated). Corpus: `refused/{xfa,attachment,file-attachment-annot,richmedia,submit-form,
  import-data,gotor,gotoe,launch,hex-escaped-js}.pdf`, `accepted/{incremental,rich-metadata,
  openaction-uri}.pdf`.
- Resource limits (amended after security review F3, F12):
  - Concurrency: `media::pool::IngestPool`, a semaphore with **2 permits** (constructor
    parameter; T019 wires it from config). A request that finds no free permit gets `503 #busy`
    with `Retry-After: 5` at once, never queued, so waiting uploads do not hold memory; routes
    take the permit before buffering the body, and a permit is held until the blocking work ends
    even if the client goes away. The web client queues uploads 2 at a time (F3, frontend).
  - Images: the header check (8,000 px, 40 MP) and decoder `Limits` (512 MB) stay. Estimated
    peak per image ingest is about 0.8 GB (40 MP 16-bit decode 320 MB, orientation copy, 8-bit
    copy for the encoder, Lanczos3 f32 intermediate about 150 MB), so 2 permits ≈ 1.6 GB.
  - PDF: lopdf's per-stream inflate limit is lowered from 256 MiB to **32 MiB**, and a **32 MiB
    total** budget covers every object and cross-reference stream: a first load keeps object
    streams compressed (renamed by a load filter) and inflates each against the remaining
    budget before the real load. Content streams are never inflated (copied as is). More than
    50,000 objects is refused. Exceeding a limit is `pdf-unsafe`.
  - Container: `mem_limit: 2g` on `api` in `infra/compose.yaml`. The host has 16 GB and 8 CPUs
    and also runs Postgres with the owner's real data; 2 GB covers two worst-case ingests plus
    the base process and Argon2 (2 × 19 MiB). If an estimate is wrong, the kernel kills the
    `api` container, not Postgres.
  - Crashes: ingest runs under `spawn_blocking` with `catch_unwind`; a panic or a lost task is
    refused as `corrupt` and logged (`media_ingest_panicked`). The release profile must keep
    `panic = "unwind"`; `media/pool.rs` has a `compile_error!` for `panic = "abort"`.
- Download names (security review F7): `media::filename::sanitize_name` (stored
  `original_name`) and `pdf_download_name` (always `.pdf`) drop control and bidi characters,
  replace `" ; \ / : * ? < > |` with `_`, strip leading dots and spaces, and cap at 100
  characters — a subset of the `is_safe_file_name()` CHECK. `content_disposition()` writes
  `filename="<ASCII fallback>"; filename*=UTF-8''<RFC 8187 percent-encoding>` (RFC 6266).
- Atomicity (FR-023): files are written under `tmp/` then `rename`d into `objects/<uuid>/` only
  after the DB row commits; a startup/cron sweep removes `tmp/` entries older than 1 h and
  `objects/` directories without a row.

**New crates** (Principle I): `image` (default-features off; `jpeg`, `png`, `webp`) — decoding,
resizing and re-encoding; writing codecs by hand is not credible. `lopdf` — PDF object editing;
no PDF handling exists in std or current deps. Axum's `multipart` feature (existing crate).
**Alternatives**: shelling out to ImageMagick/exiftool (larger attack surface, new image
dependency); accepting PDFs unmodified (fails FR-017).

## R8 — MediaStore and serving

**Decision**: `trait MediaStore { put, open, delete, sweep }` with one `DiskStore` on a Docker
volume `media` mounted at `/var/lib/platform/media` in the `api` container only (FR-022). This is
the one extension point the roadmap names. Caddy routes `/media/*` and `/files/*` to `api`.
Responses: `X-Content-Type-Options: nosniff`, `Content-Security-Policy: default-src 'none';
sandbox`, `Cross-Origin-Resource-Policy: same-origin`, `Content-Disposition: inline` for images
and `attachment; filename="…"` for PDFs, `Cache-Control: public, max-age=31536000, immutable`
(URLs contain the content hash) for public media, `no-store` for owner previews at
`/api/v1/owner/media/{id}/…`. Non-public media → 404 (FR-019).
The Next.js `/media/[...path]` route and file-based résumé route are removed after the import.

## R9 — Images on public pages

**Decision**: `next/image` with a custom loader mapping requested width to the nearest variant
URL; `width`/`height` from the API so CLS stays 0. **Alternatives**: Next image optimizer
(re-processes files the API already sized; needs `remotePatterns` to self; no gain).

## R10 — Import

**Decision**: Two steps, both operator-only:
1. `pnpm --filter web content:export` (Node, reuses `src/content/load.ts`) writes
   `.local/005/export.json` from `published` + `content.local`, **never fixtures**, plus the
   referenced asset paths.
2. `docker compose run --rm api portfolio import /import/export.json` maps verified+approved →
   published/public, others → draft/private; uploads assets through the same ingest as R7; keys
   each row by `import_key` (`<type>:<slug-or-natural-key>`) with a UNIQUE index, so re-runs
   insert nothing and never update edited rows (FR-024, SC-005). Items failing validation are
   imported as drafts with the problem in the summary. SVG diagrams are not imported (FR-016);
   each is listed so the owner can upload a PNG/WebP export instead.
Test databases get fixtures via the same command with `--fixtures`, which refuses unless
`APP_ENV=test` (FR-026).
**Alternatives**: a Rust TS parser (no); a SQL seed file (would put owner content in git).

## R11 — Audit events

**Decision**: Extend `security_event_type` through an identity-owned migration
(`<ver>_identity_content_event_types.sql`, `ALTER TYPE … ADD VALUE`) with `content_published`,
`content_unpublished`, `content_scheduled`, `content_archived`, `content_restored`,
`content_deleted`, `content_schedule_failed`, `content_visibility_changed`, `media_uploaded`, `media_replaced`, `media_deleted`, `media_upload_refused`,
`content_imported`. `details` holds `{kind, id}` only (FR-028; `slug` dropped at T040 so `details` keeps closed values only). The security activity
page lists them under a "Content" filter and looks up the current title at display time
("Deleted <kind>" when the row is gone).
**Alternatives**: a second audit table (two logs to review; roadmap says one AuditEvent).

## R12 — Upload rate limit

**Decision**: Reuse identity's PostgreSQL throttle with a new scope `media_upload`
(60 per 10 min per session). **Alternatives**: in-memory limiter (lost across instances).

## R13 — Workspace uploads without JavaScript

**Decision**: Upload is a plain `multipart/form-data` form posting to a Next route handler that
streams the body to the API with the session cookie, CSRF token and Origin (the 004 forwarder
pattern); with JavaScript it shows progress via `XMLHttpRequest`. Server Actions are not used for
uploads (1 MB default body limit).

## R14 — Performance workload

**Decision**: Data volume: 1 profile, 30 experience, 10 education, 15 skill groups × 10, 50
projects with case studies, 500 media assets. Mix: 80% public portfolio reads, 15% owner list/get,
5% owner saves; 10 concurrent clients for 60 s. Targets: public and owner JSON endpoints p95 <
200 ms; media byte serving p95 < 200 ms for ≤ 500 KB variants. Uploads are a declared long
operation: p95 < 5 s for a 10 MB JPEG, timeout 30 s. Import: long operation, no p95, timeout
none (operator command, progress printed).

## R15 — Pagination

**Decision**: Owner media list uses keyset pagination (`created_at, id`), 50 per page. Portfolio
lists are bounded by validation (max 100 per type) and return whole, ordered by `position`.
