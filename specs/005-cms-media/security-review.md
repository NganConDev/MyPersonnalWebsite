# Feature 005 security review: full review (T046)

> **Agent-prepared evidence. This is not a sign-off.** An AI security-review agent (security-005)
> wrote this section on 2026-12-24 for T046. It reviewed `git diff c4e8d9df..HEAD` on
> `feat/005-cms-media` (head `ebd7db5`; the last commit only touches an e2e spec). It read the
> code, ran the unit tests and the read-only audits listed under "Commands run", and sent a few
> dozen GET and unauthenticated requests to the isolated stack `personal004t`
> (`http://localhost:8082`). It wrote nothing to any database, ran no `sqlx::test` suite, and did
> not touch `personal002`. The early review (F1–F14) is kept unchanged below this section; its
> resolutions are re-checked in "Early findings re-verified".

- **Scope**: every owner route added by 005 (`/api/v1/owner/{media,portfolio,profile,contact,
  resumes,…}`, transitions, previews); the public routes (`/api/v1/public/*`, `/media/*`,
  `/files/*`) and the `public_*` views; media ingest, store, serve and sweep; the web relays
  (`forward-core.ts`, the media upload, replace and delete routes, previews, public pages and the
  data cache); the `api portfolio import` CLI; migrations `2026122409*`; Compose, Caddy and the
  Dockerfile; secrets.
- **Reference**: OWASP ASVS 5.0 L2: V1 (encoding and injection), V2 (validation and business
  logic), V5 (files), V8 (authorization), V12 (secure communication and serving headers) and V13
  (configuration).
- **Confirmed** means shown by reading the code or by running it, with the evidence given.
  **Plausible** means the failure depends on conditions this review did not reproduce.
- **Paths**: `api/` is short for `apps/api/src/features/`, `web/` for `apps/web/src/`, and `mig/`
  for `apps/api/migrations/`.

## Summary (T046)

| Severity | Count | Findings |
|---|---|---|
| Critical | 0 | none |
| High | 0 | none |
| Medium | 1 | N1 |
| Low | 3 | N2–N4 |
| Info | 6 | N5–N10 |

No finding lets anyone without the owner's `full` session read private data or change content.

- **Authorization is complete.** Every owner handler takes `Session<level::Full>`, whose
  extractor enforces Origin and the CSRF token on unsafe methods. The access-matrix test fails on
  any OpenAPI route that has no contract level.
- **Public reads are views only.** Every public read goes through a `security_barrier` view.
  Live probes found no owner-only fields (`evidence_note`, `original_name`, `import_key`,
  `attention`) in public JSON.
- **The web proxy holds.** Probes of the widened percent-escape rule in `forward-core.ts` found
  no path-traversal or SSRF bypass.
- **The import is insert-only**, and its intent guards hold.

The one Medium finding is a business-logic gap: an **edit** to an item that is already published
does not re-run the publish checks (FR-006).

## What passed (T046 evidence)

| Area | Evidence |
|---|---|
| Owner authorization (V8) | `openapi.rs:34-46` nests all 005 owner routers under `/owner`. Every handler in `api/media/routes.rs`, `api/portfolio/owner/*.rs` (including the `crud!` macro at `owner/mod.rs:610-723`) and `api/portfolio/preview.rs` takes `Session<level::Full>` (`Owner`) as an extractor before the body. `identity/extract.rs:335-347` rejects unsafe methods without Origin and token (`csrf_rejected` event). `tests/identity_access_matrix.rs:197-208` asserts that every OpenAPI `(method, path)` has a contract level, so a new route cannot be missed. The only routes outside OpenAPI are the three public byte routes in `media/serve.rs:37-42` (`lib.rs:81`). Live: `GET /api/v1/owner/media`, `/owner/projects/{id}/preview` and `/owner/profile/preview` without a session → `401`, `no-store`. `POST /api/v1/owner/media` with a forged Origin and cookie → `401`. |
| `{type}` segments | `owner/transitions.rs:43-62` maps segments to `(kind, table)` through fixed `match` arms; unknown → `404`. Table and column names in dynamic SQL are code constants (`Spec`), and values are always binds. |
| Mass assignment | Writable column lists (`owner/items.rs:85,252,334`, `projects.rs:413`, `resumes.rs:59`, `singletons.rs:210,287`, `skills.rs:152`) exclude `state`, `visibility`, `published_at`, `version`, `import_key` and `attention`. Inputs are `deny_unknown_fields`. |
| SQL injection (V1) | Media search escapes `% _ \` and binds the pattern (`media/routes.rs` `like_pattern`, `ILIKE … ESCAPE '\'`). The cursor is parsed strictly. No request value is formatted into SQL. |
| Public = views (R2, FR-002) | `public.rs` and `media/serve.rs` read only `public_*` views (grep of every `FROM`/`JOIN`). `tests/public_queries_use_views.rs` now lists `slug_history` as forbidden (F4 exemption removed). `mig/…090600` strips `results[].evidence_note` inside `public_projects`. Live: `/public/portfolio?locale=en` and all four `/public/projects/{slug}?locale=en|vi` bodies contain no `evidence_note`/`evidenceNote`, `original_name`/`originalName`, `import_key` or `attention`. The sitemap, JSON-LD and résumé page are built from these public reads (`web/app/sitemap.ts`, `seo/server.tsx`, `features/portfolio/api.ts`). |
| FR-007 on public output | Case-study media are filtered through `public_media` (`public.rs` `case_studies`/`public_media`). Profile media ids are nulled by the view (F14). Links appear only when `verified`, through a public parent. The public `evidence_url` is kept only if it starts with `https://` (`public.rs:1070-1074`), and the web filters again (`portfolio/result-evidence.ts`). |
| Old-slug 308 (FR-009) | `public.rs:1114-1134` reads `public_slug_redirects`. The `Location` is `/api/v1/public/projects/{slug}` with the slug from the database (CHECK `^[a-z0-9]+(-[a-z0-9]+)*$`, `mig/…090300:231-232`) and a locale from a two-value enum, so it is relative and cannot be an open redirect. The web parses it again with the same slug regex (`portfolio/source.ts` `slugFromLocation`). |
| Locale params | `LocaleQuery::locale` accepts only `en`/`vi` (live: `locale=fr` → `400`). Owner `PUT /resumes/{locale}` → `404` for anything else. |
| Previews | Owner-only (`Owner` extractor). Base-table reads are deliberate and documented (`preview.rs:10-17`). The `/api/v1/owner` layer forces `no-store` (`identity/routes.rs:41-56`), and previews also send `X-Robots-Tag: noindex`. The web loads them through `forward()` with `cache: 'no-store'` (`forward-core.ts`). Public reads use the data cache (`portfolio/api.ts`, tag `portfolio`), and no owner or preview read uses `next: { revalidate, tags }`, so no preview data can land in the public cache. React `cache()` is per request. |
| Web proxy (`forward-core.ts:43-56`) | The path part allows only `[A-Za-z0-9/_-]`. Percent-escapes are allowed only after `?`, and never `%2F`, `%5C` or `%00`. `..` and `//` are refused. The URL is `new URL('/api/v1'+path, internalBase)` with a leading `/`, so the host cannot change. Probe (Node 24): refused `?q=%2e%2e%2f`, `?q=%2F`, `%2F..` in the path, `/owner/../auth`, `#`, `?@evil.example`, `//evil.example/x` and `?q=%5c`; forwarded `?q=%252F`, `?q=%40evil` and `?a=%3F%23` unchanged to `http://api:8080/api/v1/owner/…` (query data only). |
| XSS (V1) | No Markdown or HTML rendering of content. The only `dangerouslySetInnerHTML` is JSON-LD, with `<` escaped (`seo/server.tsx`). Link `href`s come from `https://`-only CHECKs (`mig/…090300:93,276`). The contact address is CHECKed as `local@domain` (`:67`) before `mailto:`. The media picker `return` is validated on input with `safeReturnPath` (`media/media-flow.ts:54`), which closes F8's consumer side. |
| Media sniff and ingest (V5) | Unchanged since the early review, plus F1–F3/F9/F12 resolutions: 10 MB `SizeCap`; 8,000 px and 40 MP header checks; 512 MiB decoder `max_alloc`; full re-encode; 13 refused PDF names; `OpenAction`/`AA` stripped; 32 MiB per-stream and total inflate; 50k objects; `prune_objects`; `catch_unwind` → `corrupt`. `IngestPool` permits are taken **before** the body is read (`media/routes.rs` `upload_media`/`replace_media`: throttle → permit → `read_form`). |
| Upload rate limit (R12) | 60 per 10 min per session, reserved atomically in `auth_throttle` (`media:<session id>`) before the body is read. Only the first refusal of a window writes an event. |
| Store paths | `media/store.rs`: paths are `objects/<uuid hyphenated>/{original.<ext>|<width>.webp}` from typed values only. Staging uses a fresh `tmp/<uuid>.<random>` directory (`create_dir` fails if it exists) and `create_new` (O_EXCL) files. `Staged::drop` removes uncommitted staging. Upload names go through `sanitize_name` and are stored, never used as paths. |
| Serving headers (V12) | Live on 8082: `/files/{id}/{sha8}/x.pdf` → `attachment` with the résumé file name (RFC 6266/8187), `default-src 'none'; sandbox`, `nosniff`, `CORP: same-origin`, `X-Robots-Tag: noindex`, `X-Frame-Options: DENY`. The `/view/` variant → `inline`, `default-src 'none'; frame-ancestors 'none'`, the same other headers. Misses on `/media` and `/files` → `404`, `no-store` and the same security headers (indistinguishable). Owner raw bytes get `no-store` (the layer replaces `immutable`). |
| Inline PDF view (no sandbox) | Judged **adequate** (see N9 for the residual). The bytes are only rewritten PDFs that passed the active-content refusal. The type is exact `application/pdf` with `nosniff`, so the bytes cannot render as HTML. Chromium (PDFium/OOPIF), Firefox (pdf.js in its own principal) and Safari render PDFs outside the site's script context. `frame-ancestors 'none'` and `X-Frame-Options: DENY` block framing and clickjacking. `sandbox` stays on the download route and on every miss. |
| Deleted media | `delete_media` allows only draft or archived assets (`transition(…, Delete)`); `ON DELETE RESTRICT` → `409 usedBy`. Files go to `trash/` after the row commit; the public lookup then misses (`404`). |
| Import CLI (`api portfolio import`) | `check_intent` (`import.rs:248-256`) runs in `cli` and again in `run`: `--fixtures` needs `APP_ENV=test` (exit 7); a non-dry-run without `--fixtures` needs `--confirm-real-import`. `real_rows` (`:260-277`) refuses fixtures when any un-keyed or non-fixture-keyed row exists, inside the run's transaction. Every key a fixture run writes is rewritten into `FIXTURE_NS` (`:383-400`). Writes are insert-only: singletons use `ON CONFLICT (id) DO NOTHING`, and 0 rows becomes a reported *conflict* (`:1095-1097,1117-1121`); keyed entries that exist are skipped. `settle` updates only the row just inserted. `--dry-run` rolls back and stages no files. Asset paths accept only `Normal` components below `content/` or `local/` (`:574-585`, unit-tested). No path found to overwrite or delete existing owner data. |
| Migrations and grants | No `SECURITY DEFINER`. Both CHECK helpers pin `search_path = pg_catalog, pg_temp` (`mig/…090200:15`, `…090300:16`), and EXECUTE is revoked from PUBLIC and granted to `app_runtime` only (`…090500`). All 15 public views are `security_barrier` (`…090400`, and `…090600` keeps it). `app_runtime` gets DML on the new base tables plus SELECT on the views: the R2 posture, with the SELECT-only public role deferred to 010 (N8). |
| Config and infra (V13) | The `media` volume is mounted only in `api` (`infra/compose.yaml`). The Dockerfile pre-creates `/var/lib/platform/media` as `nonroot` (65532), so a new named volume inherits that owner. `mem_limit: 2g` and `restart: unless-stopped` are set on `api`. Caddy proxies `/media/*` and `/files/*` to the API and adds no CSP or `Content-Disposition` there. Non-production `robots.txt` is `Disallow: /` (live), and `indexable()` needs `APP_ENV=production` plus `SITE_URL`. |
| Secrets | `.gitleaksignore` has one 005 entry: `c3477d1…:Fields.tsx:linkedin-client-secret:275`. Verified a false positive: line 275 is a pair of a platform name and its message key in a platform list. gitleaks over the 135 commits `c4e8d9df..feat/005-cms-media`: no leaks (see N10 for why `make secrets` itself was not valid here). `.env.example` adds only `MEDIA_ROOT` and `MEDIA_INGEST_PERMITS`. |
| Dependencies | `make audit`: cargo-deny advisories, bans, licenses and sources ok; `pnpm audit --audit-level=high`: no known vulnerabilities. |

## Findings, ranked by severity (T046)

### N1 (Medium, confirmed by reading): editing a published or scheduled item skips the publish checks (FR-006)

- **Where**:
  - `api/portfolio/owner/mod.rs:433-452` (`update_item`) and `api/portfolio/owner/singletons.rs:50`
    (`save`): write and commit with no state check.
  - `api/media/routes.rs:901-956` (`update_media`) does the same for media alt text.
  - `api/portfolio/validation.rs` runs only from `owner/transitions.rs:236` (publish and schedule)
    and from the scheduler.
- **What happens**: FR-006 makes publishing refuse missing required fields for a non-omitted
  language, an image without alt text (unless decorative), and a result claim without evidence.
  The refusal applies only when the item *becomes* published. A `PUT` on an item that is already
  published (or scheduled) is saved and goes live within the 30 s cache, with no validation.
  `case_study.results[].evidence_url` lives in JSONB, so no DB CHECK catches a bad value either,
  unlike the link columns.
- **Failure scenario**:
  - The owner, or anyone holding a stolen `full` session, edits a published project:
    - clears a result's evidence link;
    - empties the Vietnamese title;
    - adds a screenshot that has no alt text (it is then hidden only if that medium is not public).
  - Or they edit a published image's metadata and clear its alt text.
  - Every save succeeds. The public site then shows an unevidenced claim, a page with missing
    text, or an image without alt text. These are exactly the states FR-006 and the 003 "public
    claims are evidenced" rule forbid.
- **Limits**: no XSS. A non-https `evidence_url` is dropped on output (`public.rs:1070-1074`,
  `result-evidence.ts`), and URL columns keep their `https://` CHECK. This is an integrity and
  policy bypass, not a confidentiality one.
- **Fix**:
  - In `update_item`, singleton `save` and `update_media`, after the write and before `commit`:
    when the row's state is `published` or `scheduled`, run `validation::validate(tx, kind, id)`.
    If there are problems, roll back and answer `422 invalid-input` with them (the publish
    refusal shape).
  - Independently, validate `evidence_url` with `is_https_url` on every save, as `links[].url`
    already is.
  - Add `owner_portfolio.rs` cases: a published project saved without evidence → `422` and
    unchanged; a published image whose alt text is cleared → `422`.
- **Owner**: backend.

### N2 (Low, confirmed by reading and live): unpublishing a résumé or project leaves its files public, cacheable for a year

- **Where**:
  - `mig/…090400` `public_media`: an asset's visibility is its own state, not its users'.
  - `api/media/serve.rs:33` sets `IMMUTABLE = public, max-age=31536000, immutable` on every hit,
    PDFs included.
- **What happens**: `public_resumes` drops an unpublished résumé, so the link leaves the site.
  The PDF itself stays at `/files/{id}/{sha8}/….pdf` (and `/view/…`) for as long as its medium is
  published and public. Publishing the résumé published the medium, through
  `alsoPublishMedia` (default `true`).
- **Failure scenario**:
  - The owner unpublishes the English résumé to withdraw a CV that shows a phone number and home
    district.
  - Anyone who copied or shared the link (recruiters, link previews, a mail archive) still
    downloads it.
  - Every browser or intermediary that fetched it may keep it for a year without revalidating.
  - Live: `/files/d7c8f39a-…/92b30d3a/anything.pdf` → `200`, `Cache-Control: public,
    max-age=31536000, immutable`.
  - The same holds for project screenshots after their project is unpublished.
  - FR-005 ("removed from public view within 1 minute") is met for the item but not for its
    bytes, which the owner may not expect.
- **Fix**:
  - When a résumé or project is unpublished or made private, offer (in the UI) or perform (in the
    API) the same change on media that no other public item uses. `used_by` already computes
    this.
  - Or require documents to be reachable through a public résumé: join `public_resumes` in the
    `/files` lookup.
  - Use a short cache for PDFs (for example `public, max-age=300`). Keep `immutable` for
    hash-addressed images only.
  - Name this behaviour in the media UI copy.
- **Owner**: backend (and frontend copy).

### N3 (Low, plausible): the web upload relays buffer the whole body before any authentication

- **Where**:
  - `web/features/media/upload-core.ts:56-69` (`readForm` → `request.formData()`), used by
    `app/workspace/(shell)/media/upload/route.ts` and `…/[id]/replace/route.ts`.
  - `web/proxy.ts`: the cookie gate checks only that the cookie is *present*
    (`missingCookieRedirect`).
  - `infra/caddy/common.caddy` has no `request_body max_size`, and the `web` service has no
    `mem_limit`.
- **What happens**: the API is careful: session and CSRF, then throttle, then permit, then body.
  The Next.js relay in front of it parses the entire multipart body first:
  - The `Content-Length` pre-check (`MAX_REQUEST_BYTES`, 11 MiB) is skipped when the header is
    absent (chunked).
  - Any value in a cookie named `nnk_session` / `__Host-nnk_session` (public source) passes the
    proxy gate.
  - The API's `401` comes only after the web has read everything.
- **Failure scenario**: an anonymous client opens many concurrent chunked `POST
  /workspace/media/upload` requests, each with a dummy session cookie and a 10–100 MB body. Each
  is buffered in the `web` process: Next's proxy body clone and then `formData()`. Memory grows
  until `web` slows or is OOM-killed, and the public site (served by the same `web` container)
  goes down. Not reproduced: no load test was run against the shared stack.
- **Fix**:
  - In Caddy, set `request_body { max_size 11MB }` on `/workspace/media/*` (and a small limit on
    other `/workspace/*` POSTs).
  - In `readForm`, refuse when `Content-Length` is missing or too large. Before parsing, make a
    cheap `GET /auth/session` through `forward()` and stop on non-`200`.
  - Set `mem_limit` on `web`.
  - Also confirm that Next 16's proxy body limit (`proxyClientMaxBodySize`, 10 MB by default)
    does not truncate a legitimate 10 MB upload plus multipart overhead. That is functional, but
    it shares the same fix.
- **Owner**: frontend, devops.

### N4 (Low, confirmed by running): `make secrets` reports "no leaks found" after scanning 0 commits in a worktree

- **Where**: `Makefile:119-120`. The command mounts `$(CURDIR)` only. In a git worktree, `.git` is
  a file that points to `<main>/.git/worktrees/005`, which is not mounted.
- **Evidence**: running `make secrets` in `.worktrees/005` printed `fatal: not a git repository:
  …/.git/worktrees/005`, `0 commits scanned`, then `INF no leaks found` (exit 0).
- **Failure scenario**: every 005 agent works in a worktree, so the secret gate is green without
  scanning anything. A committed credential would pass `make check`.
- **Fix**: mount `$(git rev-parse --git-common-dir)` at its own path as well (or run gitleaks
  from the main checkout with `--log-opts`). Fail the target when the scan reports `0 commits
  scanned`.
- **Owner**: devops.

### N5 (Info): replace has a window where the new hash URL serves the old bytes

`api/media/routes.rs:1060-1061` commits the row (new `sha256`) before `store.rs:247` renames the
new files into place. A request for the new `/media/{id}/{newsha8}/…` URL during that window gets
the **old** bytes with `immutable` caching for a year. The window is milliseconds and the new URL
is not yet in any rendered page, so the likelihood is very low. A failed `commit_files` (`?` at
`:1061`) also leaves the row on the new hash with old or missing files. Fix: store per hash
(`objects/<id>/<sha8>/…`) and commit files before the row, or have `serve` check that the stored
file's hash matches before answering. Owner: backend.

### N6 (Info): `/files/{id}/{sha8}/{name}` ignores the name, including decoded `/` and `..`

Live: `/files/…/92b30d3a/view/..%2F..%2Fx.pdf` → `200`, and any `*.pdf` name works
(`serve.rs:209`). The name never reaches the file system or a header (module doc, verified), so
this is not traversal. It does create unlimited URL aliases (cache keys) for one file. Optionally
answer `404` unless the name equals the canonical one (`public_resumes.filename` or
`document.pdf`). Owner: backend.

### N7 (Info): the import's `--assets` path follows symlinks

`import.rs:574-585` accepts only `Normal` components, but a symlink under `content/` or `local/`
still resolves outside the assets directory. The operator controls the input, and the bytes still
go through ingest (images and clean PDFs only), so the effect is limited to importing an
unintended valid file. Optionally `canonicalize` and check the prefix. Owner: backend.

### N8 (Info, carried from F4): the runtime role still has DML on every base table

The views are the only public read path, and that is now enforced by the list-driven static scan.
The database would still let a buggy public handler read `projects`. A SELECT-only role for
public reads remains on the 010 roadmap.

### N9 (Info): residual risk of the unsandboxed inline PDF view

The view is acceptable for current browsers (see "What passed"). The residual risks are:

- a legacy in-page PDF plugin (for example an old Acrobat NPAPI or ActiveX) would render it in
  the site's origin;
- `/URI` link annotations (allowed, owner-authored) give one-click navigation to any site from a
  page on the owner's domain.

If 007 or 010 ever serves visitor-supplied PDFs, move `/files/*` to a separate cookieless origin
first.

### N10 (Info): F3 follow-ups still open

No peak-RSS check for a 40 MP ingest was found in `e2e/tests/cms-perf.spec.ts` or the API tests.
The `web` service has no `mem_limit` (see also N3).

## Early findings re-verified (F1–F14, against `ebd7db5`)

| Finding | Status | Evidence |
|---|---|---|
| F1 PDF deny-list | Resolved | `ingest.rs:240` (13 names), `:256-258` strips `OpenAction`/`AA`; refused fixtures present; unit tests pass. |
| F2 PDF metadata | Resolved | `ingest.rs:542` `prune_objects`; `STRIPPED_KEYS`/`MARKUP_SUBTYPES`; fixtures `accepted/{incremental,rich-metadata}.pdf`. |
| F3 ingest budget | Resolved (backend), open items in N10 | Permit before the body (`routes.rs` `upload_media`/`replace_media`); permits from config (`media/mod.rs` `from_config`, `MEDIA_INGEST_PERMITS`); PDF inflate and object limits; `mem_limit: 2g`. |
| F4 views only | Resolved | `public_slug_redirects` view; `slug_history` in `CMS_005` forbidden list; project route reads the view (`public.rs:1116`). DB-role part → N8. |
| F5 refusal rendering | Resolved | `admin/upload.ts:51` `refusalFromResponse`, used by `DropZone.tsx`. |
| F6 `original_name` | Resolved | Absent from `public_media`; live public JSON has no `originalName`. |
| F7 file names | Resolved | Upload stores `sanitize_name`; documents use `pdf_download_name`; `put_resume` normalises with `pdf_download_name`; serving builds the header only through `content_disposition` (live header verified). |
| F8 `return` | Resolved | Consumer validates: `media-flow.ts:54` `safeReturnPath(…)`; `pickedHref` re-validates (`:103`). |
| F9 `#xx` escapes | Resolved | Fixture `refused/hex-escaped-js.pdf`. |
| F10 ICC | Unchanged (not security) | Profile dropped, no conversion. |
| F11 constraint swap | Resolved | Plain `DROP CONSTRAINT` (`mig/…090100:22`). |
| F12 panic | Resolved | `pool.rs:90` `catch_unwind`; refused uploads write `media_upload_refused` (`routes.rs` `refused`). |
| F13 `csrf` override | Resolved | `admin/upload.ts:120` `withoutReserved`, used at `DropZone.tsx:78`. |
| F14 profile media ids | Resolved | `public_profile` LEFT JOINs `public_media`. |

## Commands run (T046)

```
cd .worktrees/005/apps/api && cargo test --lib
  → cargo test: 149 passed (1 suite, 1.75s)
cd .worktrees/005/apps/web && node --test src/features/workspace/forward.test.ts \
    src/features/media/media-flow.test.ts src/features/media/upload-core.test.ts \
    src/features/portfolio-admin/csrf.test.ts src/features/portfolio/source.test.ts
  → tests 45, pass 45, fail 0
node <scratch fwd.mjs: forward() with a stub fetch over 12 crafted paths>
  → 9 refused, 3 forwarded (query-only escapes, same host); see "Web proxy" above
make audit  (in .worktrees/005)
  → cargo deny: advisories ok, bans ok, licenses ok, sources ok; pnpm audit: No known vulnerabilities found
make secrets  (in .worktrees/005)
  → "not a git repository …/.git/worktrees/005", "0 commits scanned", "no leaks found"  (invalid; N4)
docker run … gitleaks:v8.30.1 git /repo (main checkout, ro) --gitleaks-ignore-path …/.worktrees/005/.gitleaksignore \
    --log-opts="c4e8d9df..feat/005-cms-media"
  → 135 commits scanned, no leaks found
curl (GET, unauthenticated, http://localhost:8082, ~30 requests):
  /api/v1/public/{sitemap,portfolio?locale=en,projects/<2 slugs>?locale=en|vi,projects/Sample,projects/x?locale=fr}
  /api/v1/owner/{media,projects/<nil uuid>/preview,profile/preview}  → 401 no-store
  POST /api/v1/owner/media (forged Origin and cookie) → 401;  POST /workspace/media/upload (no cookie) → 303 sign-in
  /files/<id>/<sha8>/{anything.pdf,view/<name>.pdf,view/..%2F..%2Fx.pdf,view/X.PDF}; /media/<nil>/…; /robots.txt
```

Not run: `sqlx::test` integration suites (`owner_media`, `owner_portfolio`, `public_portfolio`,
`publication_matrix`, `identity_access_matrix`, `portfolio_import`, `media_serve`). They need the
shared database, and the lead's permission was not requested. Also not run: e2e, load tests.
No database writes.

## Owner gate

T046 evidence only. The owner decides on N1 (fix before acceptance, or accept with the UI
re-validating) and on N2 (accepted behaviour, or tie media visibility to its users), and records
the decision here.

---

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

---

# N5 fix review: `3cb25ec` on `fix/005-n5-content-addressed-media` (2026-12-30)

> Agent-prepared review (security-005). This is not a sign-off. I read the diff against parent
> `6c07b10`, `n5-design.md` (`9ec75a4`) including its "Implementation notes", and the new tests. I
> ran the media unit tests only. No `sqlx::test` suite was run here: the gate results (clippy,
> fmt, sqlx check, contract-check, 379/381, then 7/7 on rerun) are as reported by the team lead.

## Verdict

**Approve.** N5 is closed: a URL can only serve the bytes of its own row's hash, and no row names
files that are not all in place. There is no Critical, High, Medium or Low finding, only the
Info items below.

## 1. Can any URL serve bytes other than its row's hash? No (confirmed by reading)

- **Public serving** (`serve.rs` `lookup`, then `read`): one query returns the row's full
  `sha256`. The URL's 8-hex hash must equal its prefix, otherwise the answer is 404. The bytes are
  then read from `objects/<id>/<hex(row sha)>/<file>`. If a replace commits between the two steps,
  the old URL is still served from the old hash directory (kept for at least the 1 h grace), so
  the bytes still match the URL. The file name comes from the `StoredFile` enum and the id from a
  parsed `Uuid`, so the path cannot be traversed.
- **Owner raw route** (`routes.rs` `raw_media`): selects `sha256` with the row and reads by it.
- **Legacy fallback** (`store.rs:447-457`, `read_legacy`, `:322-338`):
  - It runs only when the row's hash directory **does not exist**. A hash directory that exists but
    lacks the file is a 404, with no fall-through to the flat files.
  - It serves a flat file only when the flat `original.*` hashes to the row's `sha256`. A
    mismatch is a 404, and the files are left in place and logged.
  - Tests: `legacy_flat_files_are_served_while_their_hash_matches` and
    `a_legacy_file_that_does_not_match_its_row_is_a_404`.
- **Info I1 (plausible, pre-N5 data only):** the legacy check hashes the original, not the
  variants. An asset whose files were left mixed by the old race could have a matching original
  but variants of the previous version. Such variants would be served, and adopted into the hash
  directory. This needs an old N5 race on the owner's data: the old code committed the row, then
  renamed the files. Fix (optional): during adoption, check that the flat `*.webp` set equals the
  row's `variants` widths, and refuse adoption (`legacy_left`) otherwise; or regenerate the
  variants from the verified original.
- **Info I2 (resolved):** I briefly considered a TOCTOU between the original-hash check and the
  variant read in `read_legacy`. It is harmless: the only concurrent writer is the sweep, which
  hard-links (the bytes stay the same) and then moves the flat files to trash. The worst case is a
  transient 404, never different bytes.

## 2. Replace ordering, the 503 busy path, and 409 placing nothing (confirmed)

- The order in `replace_media` is as follows:
  1. Ingest and stage without any lock.
  2. `SET LOCAL lock_timeout = '3s'`.
  3. `SELECT version … FOR UPDATE`. A 55P03 error is mapped by `locked()` to 503 `busy` with
     `Retry-After: 2`.
  4. Check the version. A 409 is returned here, before anything is placed, and the `Drop` on
     `Staged` removes the tmp directory.
  5. `place`: one rename, parents fsynced. If the hash directory already exists (A → B → A, or
     the same bytes again), its mtime is reset to now.
  6. The conditional `UPDATE`, then the event, then the commit.
- Tests: `a_version_conflict_changes_nothing` (hash directories unchanged, `tmp/` empty) and
  `a_replace_waits_for_its_row_at_most_a_few_seconds` (503 `busy`, `retry-after: 2`, row
  unchanged, `tmp/` empty). There is also `a_replace_never_serves_old_bytes_under_the_new_url`
  and the `FailingPlace` I/O-failure test.
- The declared deviation (version check under the lock **before** placing) is stricter than §2
  and correct.
- **Upload and import** place the files before the row. If the row insert fails, the hash
  directory is left without a row and the orphan rule removes it after the grace period. This
  replaces the old compensating `DELETE`, which itself could fail.
- **Delete** locks the row, deletes it, commits, then `trash(id)` moves the whole `objects/<id>/`
  (every hash) to trash. If a replace is in progress at the same time, it finds no row after
  staging and returns 404 without placing anything.
- **Info I3:** `lock_timeout` stays set for the rest of the transaction. A 55P03 error on the
  `UPDATE` or the event insert would become a 500 rather than a 503. Because the row is already
  locked, this is practically unreachable, so no change is needed.

## 3. The sweep (confirmed by reading; behaviour tests reported, not re-run)

- **Locking.**
  - The advisory lock lets only one instance sweep at a time.
  - Each asset that has a row is handled in its own transaction:
    `SELECT sha256 … FOR UPDATE SKIP LOCKED`. A replace holding the row makes the sweep skip
    that asset (`skipped_locked`).
  - The filesystem work runs while that lock is held. A placement that reuses a hash directory
    and the sweep's stale-directory check are therefore serialized. Test:
    `a_row_a_replace_holds_is_skipped`.
- **Grace periods.**
  - Orphan ids (no row) are trashed only when the id directory and every entry in it are older
    than `PLACE_GRACE`, which is 1 h, far above the 60 s upload timeout. The directory's age is
    checked again just before the move.
  - Hash directories the row does not name are trashed after the same grace.
  - A crash between placing the files and committing the row therefore leaves a young directory,
    and the sweep keeps it.
  - Tests: `a_placed_directory_without_a_row_is_kept_through_the_grace_period` and
    `hashes_the_row_does_not_name_are_trashed_after_the_grace_period`.
- **Trash.**
  - The time in a trash name stays in the second dot-separated field, so tags such as
    `.legacy` and `.<sha8>` do not break `trashed_at`.
  - Entries are removed after 48 h, and only entries whose names parse.
- **Legacy adoption never destroys the only copy (confirmed):**
  - `adopt` hard-links the flat files into `objects/<id>/.adopt-<rand>/`, fsyncs, then renames
    that directory to the hash name.
  - `trash_flat` runs only when `target.is_dir()`, and only **moves** the flat files to
    `trash/<id>.<secs>.<rand>.legacy`, kept 48 h.
  - The adopted files are hard links to the same inodes, so the bytes exist in the hash directory
    before the flat names go away.
  - If a hard link fails (for example on a filesystem without hard links), the adoption error is
    returned and the flat files are untouched.
  - An adoption directory left by a crash holds only links, and is removed after the grace
    period.
  - Flat files that don't match the row stay in place (`legacy_left`, logged, served as 404).
  - Only regular files are considered as flat files, so symlinks are skipped.
- **Info I4:** the row lock is held while `sweep_asset` hashes a legacy original and links it. On
  a large PDF this can take longer than the replace's 3 s wait, so a replace at that moment gets a
  503 `busy` and retries. This happens only once per legacy asset; acceptable.
- **Info I5:** `run_once` keeps its outer advisory-lock transaction open for the whole sweep.
  When `idle_in_transaction_session_timeout` is set for `app_runtime` (recommended in the #13
  review, L1), keep it above the longest sweep, or a long sweep is cut off mid-run. That is safe,
  since every step is idempotent, but noisy.

## 4. Declared deviations and the optional items left out

| Item | Ruling |
|---|---|
| Version check before placing (409 places nothing) | **Accept**: stricter than the design. |
| `Retry-After: 2` for a row-lock timeout, and the OpenAPI 503 text naming both causes | **Accept**. |
| No per-`(id, sha)` verdict cache for legacy reads | **Accept**. Until the first sweep adopts an asset (90 s after start, then hourly), each public legacy read hashes the original: roughly tens of ms for the largest PDF. The window is bounded and the endpoint is cacheable at the edge. It would only matter if adoption kept failing (`legacy_left`, or no hard-link support). Watch the `legacy media hash mismatch` log. |
| No `ETag` on hits | **Accept**: the URLs are immutable and content-addressed, so `ETag` adds nothing to the safety argument. |
| N2's shorter PDF cache lifetime not done | **Accept for N5**, but **N2 stays open** (Low): an unpublished PDF stays cached under `immutable` for a year. Track it as its own fix rather than closing it with N5. |

## 5. `publication_matrix` fixture change: a legitimate test update, not a weakening

- The fixture inserts rows directly, with `sha256 = id‖id` (not the digest of its
  `b"fixture bytes"`), and writes files.
- Under the old flat layout, the new legacy fallback correctly refuses them, because the
  original does not hash to the row. That is exactly why the 2 cases failed.
- Writing the files to `objects/<id>/<hex(sha)>/` is the layout production now writes. The test's
  subject (which state and visibility combinations are served) is unchanged: it still asserts
  each served and refused case.
- Hash verification of flat files is covered by the two dedicated `media_serve` legacy tests.
- Hash directories are trusted by name, without rehashing on read. This is by design: only
  `place` creates them, from the staged files of that exact ingest.

## Commands run (this review)

```
cd .worktrees/fix-n5 && git status --short                       → clean at 3cb25ec
cd apps/api && CARGO_TARGET_DIR=<repo>/apps/api/target CARGO_BUILD_JOBS=3 cargo test --lib media::
  → cargo test: 53 passed, 108 filtered out (1 suite, 34.15s)
```

I did not run the `sqlx::test` suites (`media_serve`, `media_sweep`, `owner_media`,
`publication_matrix`): those results are as reported by the team lead.
