# Feature 005 security review: early review (before the DB-backed work)

> **Agent-prepared evidence. This is not a sign-off.** An AI security-review agent wrote this file
> on 2026-12-24. It read `git diff 77a755c..HEAD -- apps/` on `feat/005-cms-media` (through
> `1c1256e`, plus T003 `8014c4e`: `config.rs`, Caddy media routes, the compose volume). It ran the
> unit tests listed under "Commands run". It started no stack and touched no database. This is an
> **early** review. Handlers, `MediaStore`, serving and the owner pages are not written yet, so
> several items below are requirements on code that does not exist yet. The full review of the
> diff before acceptance (plan § Security verification plan) is still due.

- **Scope**: migrations `2026122409*.sql` (grants, `public_*` views, CHECKs, the widened
  `auth_throttle` check); `media/{sniff,ingest}.rs`; `publishing/*`; `core/error.rs` problem
  types; `apps/web/src/features/admin/*`; `apps/web/scripts/content-export.ts`; T003 config and
  Caddy.
- **Reference**: OWASP ASVS 5.0 L2 (V1 encoding, V2 validation, V5 files, V8 authorization, V13
  configuration), research R2, R7 and R8, and the 004 review (F2 CSRF).
- **Confirmed** means shown by reading the code or by running it, with the evidence given.
  **Plausible** means a failure that depends on code not written yet, or on input not yet tested.
- **Paths**: `media/` is short for `apps/api/src/features/media/`, `admin/` for
  `apps/web/src/features/admin/`, and `mig/` for `apps/api/migrations/`.

## Summary

| Severity | Count | Findings |
|---|---|---|
| Critical | 0 | none |
| High | 0 | none |
| Medium | 4 | F1–F4 |
| Low | 4 | F5–F8 |
| Info | 6 | F9–F14 |

The foundations are good. Type sniffing is strict and prefix-only. Images are always re-encoded,
so EXIF, GPS, XMP, tEXt and ICC cannot survive and polyglots are destroyed. Dimensions are
checked from the header before any decode. Encrypted PDFs are refused. The public views project
only public columns, and child rows appear only through a public parent. Every admin POST form
carries the `csrf` hidden field. No admin component uses `dangerouslySetInnerHTML`.

The Medium findings are about the PDF path and resource limits:

- **F1**: the PDF deny-list misses several kinds of active content.
- **F2**: PDF metadata removal is incomplete.
- **F3**: ingest has no concurrency or memory budget.
- **F4**: the "views only" rule is checked by a narrow text scan, and `slug_history` is exempt.

## What passed (evidence)

| Area | Evidence |
|---|---|
| Sniffing (FR-016) | `media/sniff.rs:30-42` matches signatures only at offset 0. SVG, HTML, BOM-prefixed and whitespace-prefixed inputs are refused (`sniff.rs:59-77`). The declared type and name are never read. |
| Image metadata | `media/ingest.rs:144-178`: full decode then re-encode (JPEG, PNG or lossless WebP). No metadata, ICC profile or EXIF is copied to the encoder. Tests `jpeg_is_reencoded…` (no APP1), `png_text_chunk_is_dropped` and the corpus `mustNotSurvive` markers pass. |
| Polyglots | The re-encode means the stored bytes never contain the trailing HTML. `ingest.rs:127` also refuses JPEGs that have no EOI marker. |
| Decompression bombs (images) | Header-only `into_dimensions` and `check_dimensions` (8,000 px and 40 MP) run before decoding (`ingest.rs:132-135`). The decoder runs with `Limits` (`ingest.rs:137-149`). The corpus `bomb-*.png` files are refused. |
| Size | `SizeCap` rejects at `MAX_BYTES + 1` (`ingest.rs:45-52`). `ingest` checks the size again (`ingest.rs:88`). |
| Encrypted PDF | Refused by the raw `/Encrypt` scan and also by `is_encrypted`/`was_encrypted` (`ingest.rs:261-267`). |
| Public views (R2) | `mig/20261224090400…sql`: every view is `security_barrier`, filters on `published` and `public`, and leaves out `state`, `visibility`, `scheduled_at`, `version`, `import_key` and `attention`. Links and skills are reachable only through a public parent. `public_resumes` requires a public document medium. Social and project links require `verified`. |
| CHECKs | URLs must match `^https://` (`mig/…090300:93,272`). Slug format, lengths, enum sets and the scheduled/published invariants are enforced. Each media `kind` must agree with its `content_type` (`mig/…090200:39-42`). |
| `auth_throttle` widening | `mig/…090100:22-24`. The dropped constraint name matches PostgreSQL's automatic name for the inline check in `20261222100000…sql:50`. All throttle queries use an exact `scope_key` (`identity/throttle.rs:71,87,104`), and the purge job filters by time only (`identity/jobs.rs:73`). Media rows therefore cannot count towards any sign-in scope. |
| Problem types | `core/error.rs`: the new bodies are owner-only (`409` changed or in use, `422`, `413`/`415`). `ensure_version_matched` → `404` when the row is gone is acceptable on owner endpoints. Matching the public 404s is checked by `tests/publication_matrix.rs:299,366-388`. |
| CSRF on admin forms (004 F2) | A hidden `csrf` field is on every POST: `DataTable.tsx:111`, `PublishPanel.tsx:109` (shared by the main form and the per-action forms at `:157,:325`), and `DropZone.tsx:121` (no-JS form) and `:93` (XHR). `ConflictBanner.tsx:48` uses GET (reload) and correctly carries no CSRF field. |
| XSS sinks | No `dangerouslySetInnerHTML` or `innerHTML` in `admin/`. Problem messages, refusal parameters and labels render as React text. `PublishPanel.tsx:153` opens the public link with `rel="noreferrer"`. |
| Content export | `scripts/content-export.ts` writes to `.local/005/` by default. Both `.local/` and `apps/web/content.local/` are gitignored (`.gitignore:5,8`). |
| T003 | `MEDIA_ROOT` must be an absolute path with no NUL byte (`config.rs`). The volume is mounted only in the `api` container. Caddy adds no CSP or `Content-Disposition` on `/media/*` and `/files/*`, so the API's sandbox CSP is not overridden. |

## Findings, ranked by severity

### F1 (Medium, confirmed by reading): the PDF active-content deny-list is incomplete

- **Where**: `media/ingest.rs:233` (`UNSAFE_NAMES = [JS, JavaScript, Launch, Encrypt]`),
  `:237-258`, `:260-272`.
- **What happens**: only those four names are refused. A PDF can also carry:
  - **XFA forms** (`/AcroForm << /XFA … >>`). XFA scripts live inside an XML stream as
    `<script contentType="application/x-javascript">`, so the dictionaries contain no `/JS` or
    `/JavaScript` name.
  - **Embedded files**: `/EmbeddedFiles` name tree, `/EmbeddedFile` streams, `/FileAttachment`
    annotations.
  - Other actions: `/RichMedia`, `/SubmitForm`, `/ImportData`, `/GoToR`, `/GoToE`.
  - Automatic `/URI` actions under `/OpenAction` or `/AA`.
- **Failure scenario**: the owner uploads a résumé that an online "PDF editor" produced as an XFA
  form with script, or with a hidden attachment such as `invoice.html` or an `.exe`. Every check
  passes, and the file is served as `/files/…/cv.pdf` from the owner's own domain. A recruiter who
  opens it in Acrobat runs the script, or is offered the attachment, with the site's trust behind
  it. `Content-Disposition: attachment` does not help, because the risk is in the desktop viewer.
- **Fix**: switch to refusing (or removing) document-level automation:
  - Refuse any of `/XFA`, `/EmbeddedFile`, `/EmbeddedFiles`, `/FileAttachment`, `/RichMedia`,
    `/SubmitForm`, `/ImportData`, `/GoToR`, `/GoToE` and `/Launch` (key or value).
  - Remove `/OpenAction` and `/AA` from the catalog and from pages. Alternatively, refuse them
    unless the action is `/GoTo`.
  - Add corpus fixtures `refused/xfa.pdf`, `refused/attachment.pdf` and
    `refused/openaction-uri.pdf`.

### F2 (Medium, confirmed by reading): PDF metadata removal is incomplete

- **Where**: `media/ingest.rs:274-314`.
- **What happens**: the code deletes only the trailer `/Info`, objects typed `/Metadata`, and
  `/Metadata` keys. Everything else lopdf loaded is written back by `save_to`:
  - **Orphaned objects**: in an incrementally updated PDF, the earlier revision's Info dictionary
    can have a different object number from the current one. lopdf merges the xref sections, so
    the old dictionary is loaded and saved even though nothing references it.
  - **`/PieceInfo`**: Illustrator, InDesign and Photoshop private data, sometimes the whole
    source document.
  - **Annotation authors**: `/T`, plus `/M` and `/CreationDate`.
  - **XMP packets** stored as `/Subtype /XML` streams without `/Type /Metadata`.
  - **`/Thumb`** page thumbnails.
- **Failure scenario**: the owner exports a résumé from Word, then edits it in Acrobat. The first
  revision's `/Author (Nguyen …)`, `/Creator`, the full name of the Windows account and a file path
  remain as an unreferenced object in the published file. FR-017 says metadata is stripped. The
  existing fixture `accepted/metadata.pdf` has a single revision, so the test does not cover this.
- **Fix**:
  - Call `doc.prune_objects()` after the deletions, so unreferenced objects are not saved.
  - Remove `/PieceInfo` everywhere. Remove `/T`, `/M` and `/CreationDate` from annotations, or
    refuse annotations with authors. Remove `/Thumb`. Drop streams with `/Subtype /XML`.
  - Add a fixture with an incremental update whose first-revision Info dictionary has a different
    object id. Assert that the author string is absent from the stored bytes.

### F3 (Medium, plausible): ingest has no concurrency or memory budget

- **Where**:
  - `media/ingest.rs:24,137-155,204-228`: `max_alloc` limits only the decoder. `to_rgb8`,
    `to_rgba8`, `clone` and the Lanczos3 resize intermediates are allocated outside it.
  - `ingest.rs:264` uses `Document::load_mem` with lopdf's default limit of 256 MiB per stream.
    There is no total limit across streams or objects.
  - `admin/components/DropZone.tsx:103-117` starts up to 20 XHR uploads at once.
  - The `api` service in `infra/compose.yaml` has no `mem_limit`.
- **Failure scenario**: the owner drags 20 large photos (about 40 MP each) onto the drop zone. The
  20 requests arrive together, and each runs `ingest` in `spawn_blocking`. A rough estimate for
  each upload:
  - the decoded image: up to 320 MB for RGBA16, 160 MB for RGBA8;
  - an 8-bit copy for the WebP or JPEG master;
  - an f32 resize buffer of about 150 MB for the 1,920-px variant.

  That totals 0.5–1 GB per upload, so 20 uploads can exhaust the host's memory. A PDF made of
  several object streams, each inflating to about 256 MiB, does the same in a single upload. The
  OOM killer can then stop Postgres, which shares the host and holds the owner's real data.
  Uploads need a `full` owner session, so this is a self-inflicted outage or an outage after an
  account takeover. It is still reachable through normal use.
- **Fix**:
  - Wrap `ingest` in a `tokio::sync::Semaphore` with 1–2 permits. Answer `503 #busy` with
    `Retry-After` when all permits are taken, as the Argon2 semaphore does in
    `identity/password.rs`.
  - Load PDFs with `LoadOptions::with_max_decompressed_size(32 MiB)`, and refuse documents with
    more than about 50k objects.
  - Queue client uploads with a concurrency of 2.
  - Set `mem_limit` on `api` in Compose.
  - Add a perf check that ingests a 40 MP PNG and asserts peak RSS.

### F4 (Medium, plausible): "public reads use views only" has narrow enforcement, and `slug_history` is exempt

- **Where**:
  - `tests/public_queries_use_views.rs:14-35`: the scan covers `PUBLIC_MODULES` only (the
    `portfolio/public` and `media/serve` modules), and `slug_history` is left out on purpose.
  - `mig/20261224090000…sql:18`, `…090200:65` and `…090300:332-336`: `app_runtime` has full DML
    on every base table. R2 deferred a SELECT-only role to 010.
- **Failure scenario A**: a public handler calls a shared helper, such as
  `portfolio::repo::project_by_slug`, that lives outside the two scanned paths and reads
  `projects`. The scan passes, the database allows the query, and a draft or private project is
  served. The matrix test catches this only for the routes and states it covers.
- **Failure scenario B**: the FR-009 308 redirect looks up `slug_history` (a base table) by the
  old slug and redirects to the item's current slug without checking that the item is public. A
  visitor with an old link to a project that is now private gets a 308 to the new slug. That
  leaks the item's existence and its new name, so the 404s are no longer indistinguishable.
- **Fix**:
  - Add a `public_slug_redirects` view (`slug_history` joined to `public_projects`, exposing only
    `old_slug → slug`), and remove the exemption.
  - Widen the scan to every file the public router reaches, or to the whole crate with an
    allow-list of owner modules.
  - Add matrix cases for an old slug whose target is draft, private or archived (expect 404,
    with a body identical to an unknown slug).
  - Keep the 010 dedicated-role hardening on the roadmap.

### F5 (Low, confirmed by running): upload refusal rendering throws on real API problem bodies

- **Where**: `admin/components/DropZone.tsx:87-89`, `admin/upload.ts:8-31`, and
  `UploadRow.tsx:62`.
- **What happens**:
  - The client reads `body.code` as the refusal code. The API's problem body has
    `code: "media_refused"` with `reason: "type" | "size" | "dimensions" | "pdf-unsafe" |
    "corrupt"` (`core/error.rs:221-245`, `contracts/cms-api.md:15`). A rate limit sends
    `code: "rate_limited"`.
  - Neither value is in `KEY`, so `refusalMessage` calls `fill(undefined, …)` and throws.
  - The two sides also disagree on the set of codes. `dimensions`, `pdf-unsafe` and `corrupt`
    have no copy on the client. `svg`, `edge` and `storage` are never sent by the API.
- **Evidence**: run with Node 24 on `refusalMessage({code: 'media_refused'}, adminCopy('en'))`
  and on `{code: 'rate_limited'}`. Both threw
  `TypeError: Cannot read properties of undefined (reading 'replace')`.
- **Failure scenario**: once the DropZone posts straight to the API (or to a relay that passes the
  body through), every server-side refusal crashes `UploadRow`. The owner gets no explanation for
  a refused PDF with JavaScript. The error boundary can also hide the other uploads' states.
- **Fix**:
  - Map from `reason` when `code === 'media_refused'`, and from `rate_limited` to `rate`.
  - Add copy for `dimensions`, `pdf-unsafe` and `corrupt`.
  - Make `refusalMessage` fall back to `refuseUnknown` for any unknown code.
  - Add a unit test that feeds the exact problem bodies from `error.rs`.

### F6 (Low, confirmed by reading): `public_media` exposes `original_name`

- **Where**: `mig/20261224090400…sql:10`.
- **Failure scenario**: the owner uploads `CCCD-front-2024.jpg` or `cv-draft-for-company-X.pdf`.
  The local file name is then readable by anyone through the public media API, even when the
  image is only used as a decorative picture. Data-model § Media says the name is "sanitized, used
  for PDF download name", but the public image path does not need it.
- **Fix**: drop `original_name` from `public_media`. For downloads, serve the owner-set résumé
  `filename` (`public_resumes`) or a slug.

### F7 (Low, plausible): download file names allow header parameter injection

- **Where**: `mig/…090300:289` (`resumes.filename`: at most 100 characters, `\.pdf$`) and
  `publishing/validate.rs:148-160` (trim and suffix only). `media_assets.original_name` has only
  a length CHECK (`mig/…090200:14`).
- **Failure scenario**: a file name such as `cv"; filename*=UTF-8''cv.html; x=".pdf` passes both
  checks. If the serve code later builds `Content-Disposition: attachment; filename="{name}"`, the
  injected `filename*` wins in browsers. The PDF then downloads as `cv.html`, or as any extension
  the attacker chose. A name containing CR or LF makes `HeaderValue` fail and the response is a
  500. The values are owner-controlled, so the risk is low, but import data (R10) also lands here.
- **Fix**: limit both columns to a safe character set, for example `^[A-Za-z0-9._ -]{1,96}\.pdf$`
  for résumés, in the CHECK and in `validate.rs`. Strip control characters, `"`, `\`, `;` and `/`
  from `original_name` on ingest. Build the header with an RFC 6266 or RFC 8187 encoder.

### F8 (Low, plausible): the `pickerHref` open-redirect guard is on the link builder, not the consumer

- **Where**: `admin/table.ts:30-35`.
- **What happens**: the guard checks `return` when the link is built. An attacker does not use
  the builder; they send the owner
  `/workspace/media?pick=x&return=https://evil.example/phish` directly. Whatever page reads
  `return` (not written yet) must validate it again.
- **Fix**: share one `safeReturn(r)` helper between the builder and the media page or action that
  reads `return`. It should:
  - resolve with `new URL(r, origin)`;
  - require the same origin and a pathname starting with `/workspace/`;
  - reject backslashes and control characters, including `\t`, which the builder's regex misses;
  - fall back to `/workspace/media`.

  Add a test that feeds the consumer `//evil`, `/\evil`, `https://evil` and `/workspace/../x`.

### F9 (Info): the raw PDF name scan does not decode `#xx` escapes

`media/ingest.rs:237-247` does not catch `/J#53` or `/JavaScr#69pt`. The parsed-object check
(`:268`) does catch them, because lopdf decodes `#xx` in names (`lopdf parser/mod.rs:179-190`).
The raw scan is defence in depth only. Either decode `#xx` in the scan, or note in a comment that
the scan is best-effort. Add a fixture with a hex-escaped `/JavaScript` to pin the parsed path.

### F10 (Info): ICC profiles are dropped without conversion, unlike R7

R7 says "ICC kept only as sRGB conversion". `ingest.rs:5-6` drops the profile, which is a
colour-accuracy problem for Display-P3 or Adobe RGB photos, not a security one. Either convert
to sRGB before encoding, or update R7 to say the profile is dropped.

### F11 (Info): make the `auth_throttle` constraint swap fail loudly

`mig/…090100:22` uses `DROP CONSTRAINT IF EXISTS`. If the constraint name were ever different,
the old `src:` check would stay and every `media:` insert would fail (an upload outage, or a
bypass if the caller swallows the error). The name is correct today. Use a plain `DROP
CONSTRAINT`, or add an integration test that inserts a `media:<uuid>` key.

### F12 (Info): keep panic unwind for lopdf and image

lopdf and the decoders may panic on hostile input. The release profile uses unwind
(`Cargo.toml` `[profile.release]` has no `panic = "abort"`). When T019 or T020 wires up
`spawn_blocking`, map `JoinError` to `MediaRefusal::Corrupt`, with a `media_upload_refused`
event, and keep unwind.

### F13 (Info): caller-supplied fields can overwrite `csrf`

At `admin/components/DropZone.tsx:93-94`, `extra` is applied after `csrf` with `form.set`, so an
`extra.csrf` replaces the token. At `PublishPanel.tsx:110-112`, `hidden` can add a second `csrf`
input. Both are only reachable through a programming error. Skip or refuse the `csrf` key in
both places.

### F14 (Info): `public_profile` exposes media ids without checking they are public

`public_profile.portrait_id` and `share_image_id` (`mig/…090400:15`) are returned even when the
medium is private. The bytes stay protected by the `public_media` join and the 404, so this
leaks ids only. You could `LEFT JOIN public_media` and null them, as `public_resumes` already
does for documents.

## Requirements for code not yet written (temp files, path traversal, serving)

`media/store.rs` is a one-line stub, so these items could not be reviewed. They are recorded here
for T019–T021:

1. Build storage paths only from the asset `uuid`, the variant width and a fixed extension. Never
   use `original_name`, the URL `{filename}` segment or any client value.
   `/files/{id}/{sha8}/{filename}.pdf` must look up by `id` and `sha8` only.
2. Create temp files under `MEDIA_ROOT/tmp` with `O_EXCL` and random names. Never use
   `/tmp/<name>`. Delete the temp file on every refusal path, as the plan's corpus "nothing left
   on disk" check requires.
3. Check CSRF and the session before reading the multipart body. The `csrf` part comes first in
   both DropZone paths, which helps, but the server must still not buffer a 10 MB body for an
   unauthenticated caller.
4. Set R8 headers on every media response, including 404s and `HEAD`: `nosniff`, sandbox CSP,
   CORP and the disposition.

## Commands run

```
cd .worktrees/005/apps/api && cargo test --lib -- media:: publishing:: core::error
  → cargo test: 38 passed, 62 filtered out (1 suite, 0.84s)
cd .worktrees/005/apps/web && node --experimental-strip-types -e '<refusalMessage probe>'
  → {"code":"media_refused","reason":"type"} => THROWS Cannot read properties of undefined (reading 'replace')
  → {"code":"rate_limited"} => THROWS Cannot read properties of undefined (reading 'replace')
```

No Docker, no database, no migrations. `make audit` and `make secrets` were not run in this early
review.

## Resolutions (recorded by the orchestrator)

| Finding | Status | Where |
|---|---|---|
| F4 | DB part resolved: `public_slug_redirects` view (only old slug → slug of a public project) | adca213. Open: remove the `slug_history` exemption from `public_queries_use_views.rs` (T013b) and make the public project route read `public_slug_redirects` (T035) |
| F6 | Resolved: `public_media` no longer exposes `original_name` | adca213 |
| F7 | DB half resolved: `is_safe_file_name()` CHECK on `media_assets.original_name` (≤ 100) and `resumes.filename` (`.pdf`, case-sensitive) | adca213. Backend half (sanitizer + RFC 6266 encoder): backend-005 |
| F11 | Resolved: plain `DROP CONSTRAINT auth_throttle_scope_key_check` (fails loudly) | adca213 |
| F14 | Resolved in the view: `public_profile` nulls non-public `portrait_id`/`share_image_id`; case-study media ids stay an API filter (FR-007) | adca213 |
| F5 | Resolved: `refusalFromResponse()` reads the API shape (`media_refused` + `reason`, 429, 503 `busy`, 413); `refusalMessage` never throws; code list matches `core/error.rs` | ca947c1 |
| F8 | Builder side resolved: `safeReturnPath()` in `admin/table.ts`, used by `pickerHref`. Open: T024 media page and editor save action must call it on input | ca947c1 |
| F13 | Resolved: `withoutReserved()` drops any `csrf` key from `DropZone.extra` / `PublishPanel.hidden`; token rendered last | ca947c1 |
| F1 | Resolved (backend): refused names now include `/XFA`, `/EmbeddedFile(s)`, `/FileAttachment`, `/RichMedia`, `/SubmitForm`, `/ImportData`, `/GoToR`, `/GoToE` (plus `/JS`, `/JavaScript`, `/Launch`, `/Encrypt`); `/OpenAction` and `/AA` are removed after the script check. Fixtures `refused/{xfa,attachment,file-attachment-annot,richmedia,submit-form,import-data,gotor,gotoe,launch}.pdf`, `accepted/openaction-uri.pdf` | 5172e07 |
| F2 | Resolved: trailer keeps only `/Root`; `/Metadata` and `/Subtype /XML` streams, `/PieceInfo`, `/Thumb`, annotation `/M` and markup `/T` `/CreationDate` removed; `prune_objects()` drops earlier-revision Info. Fixtures `accepted/{incremental,rich-metadata}.pdf` | 5172e07 |
| F3 | Backend resolved: `media::pool::IngestPool` (2 permits, immediate `503 #busy`, `Retry-After: 5`); PDF inflate limits 32 MiB per stream and 32 MiB total, 50k-object cap (fixtures `refused/objstm-{bomb,total}.pdf`); `mem_limit: 2g` on `api` (R7). Open: T019/T020 must call the pool (permit before buffering the body) and wire the permit count from config; perf check asserting peak RSS for a 40 MP PNG not added | 5172e07 |
| F7 | Backend half resolved: `media::filename::{sanitize_name, pdf_download_name}` (outputs always satisfy `is_safe_file_name()`) and `content_disposition()` (ASCII `filename` + RFC 8187 `filename*`). Open: upload route must store `sanitize_name(original)`; `publishing/validate.rs` should normalise `resumes.filename` with `pdf_download_name` or reject what the CHECK refuses; serving must build the header only with `content_disposition()` | 5172e07 |
| F9 | Resolved: raw scan decodes `#xx` and skips literal strings; fixture `refused/hex-escaped-js.pdf` pins both the raw and parsed paths | 5172e07 |
| F12 | Resolved in the helper: `IngestPermit::ingest` runs under `spawn_blocking` + `catch_unwind`, panic or `JoinError` → `corrupt` with a `media_ingest_panicked` log; `compile_error!` if built with `panic = "abort"`. Open: the route writes the `media_upload_refused` event | 5172e07 |
