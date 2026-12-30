# N5 fix design: content-addressed media storage

> **Agent-prepared design. This is not a sign-off.** The security reviewer (security-005) wrote
> this on 2026-12-27 for T046 finding N5 (`security-review.md`). No code is changed here; an
> implementing backend agent owns the change and its tests. The paths assume
> `apps/api/src/features/media/`.

## Problem (N5, restated)

`replace_media` commits the row with the new `sha256` and only then renames the new files over
`objects/<id>/` (`routes.rs` replace, `store.rs` `commit`). This causes two failures:

1. **Old bytes under the new URL.** Between the commit and the rename, a request for the new URL
   `/media/<id>/<newsha8>/…` passes the lookup, because the row already has the new hash. It then
   reads the old files and serves them with `Cache-Control: immutable` for a year.
2. **Row ahead of its files.** If `commit_files` fails after the commit, the row stays on the new
   hash while its files are old or missing.

The root cause is that the file path does not depend on the hash, and the row changes before the
files are in place.

## Design

### 1. Layout: one directory per content hash

```text
objects/<uuid>/<sha256-hex-64>/original.<ext>
objects/<uuid>/<sha256-hex-64>/<width>.webp
```

- The full 64-hex SHA-256 of the master (`Ingested::sha256`, which is `digest(&master)`) names the
  directory. URLs keep `sha8`.
- `StoredFile` paths become `(id, sha256, file)`. `MediaStore::read(id, sha, file)` replaces
  `read(id, file)`. No client value reaches the path: the id comes from a parsed UUID and the hash
  from the row.
- **Readers**: `serve.rs` (`image` and `pdf`) and the owner `raw_media`. They already require the
  URL's `sha8` to match the row's hash, and now read `objects/<id>/<row.sha256>/…`. The bytes
  served are therefore always the bytes of the hash the row names, which removes failure 1.

### 2. Write order: files first, then the row

**Upload** (`upload_media`, and the import's `insert_asset` path):

1. Stage into `tmp/<uuid>.<random>/`. This is unchanged (`create_dir`, `create_new`, fsync).
2. `place(staged, id, sha)`: rename the staged directory to `objects/<id>/<sha>/`. Create
   `objects/<id>/` first, then fsync `objects/<id>/` and `objects/`.
3. Insert the row and the event, then commit.
4. If step 3 fails, leave the placed directory for the sweep (§4). Removing it inline is optional
   and best effort.

**Replace** (`replace_media`):

1. Run the throttle, permit, form and ingest steps as today, then stage with no database lock
   held.
2. `BEGIN`, then `SELECT version, sha256 FROM media_assets WHERE id = $1 FOR UPDATE`. A missing
   row is `404`, and a version mismatch is `409 currentVersion`. Both roll back, and the staged
   directory is dropped.
3. `place(staged, id, newsha)`:
   - If `objects/<id>/<newsha>/` does not exist, rename into it.
   - If it already exists (identical bytes again, or A→B→A within the grace period), drop the
     staged copy, keep the existing directory, and **bump its mtime to now** (`File::set_times`
     or `filetime`), so the sweep's age rule cannot remove it straight after (§4).
   - Placement is file-system work under a row lock. It is only a rename, so it is cheap.
4. `UPDATE … SET sha256 = $new, … , version = version + 1`, the `media_replaced` event, then
   `COMMIT`.
5. The old hash directory is **not** removed inline. The sweep moves it to `trash/` after the grace
   period (§4). Requests that already read the old hash, and backups, still find it.

**Delete** is unchanged: commit the row deletion, then move the whole `objects/<id>/` (every hash)
to `trash/`.

### 3. Crash atomicity

| Crash or failure point | State | Visible effect | Recovery |
|---|---|---|---|
| During staging | `tmp/<…>` partial | none | sweep: `tmp/` older than 1 h |
| After `place`, before the row commit (upload) | `objects/<id>/<sha>/` with no row | none (no row, so the lookup misses) | sweep: orphan id after the grace period |
| After `place`, before the commit (replace), or `409`, or a DB error | new hash directory, row on the old hash | none: the old URL still serves the old bytes | sweep: hash ≠ row hash, after the grace period |
| After the commit | the row names a complete directory | new URL serves the new bytes, old URL `404` | the old hash directory goes to trash later |
| `place` fails (I/O) | row unchanged | `500`, the old URL keeps working | staging dropped |

The row never names a hash whose directory is incomplete, because a directory rename is atomic.
That closes both halves of N5. The only remaining gap is a lost fsync on power loss after the
commit. Placing the files and fsyncing the parents before the commit closes it too.

### 4. Sweep (version 2)

The current orphan rule ("files after the row, list the directories before the query") no longer
holds, because files now come first. The new rules:

- **Grace period**: any `objects/` directory younger than `PLACE_GRACE = 1 h` (well above the
  60 s upload timeout) is never touched. Age is the directory's mtime, which `rename` keeps from
  staging and §2 step 3 bumps on reuse. Re-read the mtime just before acting.
- **Orphan id** (`objects/<id>/` and no row): move to `trash/` once every entry in it is older
  than the grace period.
- **Stale hash**, per id with a row, in one short transaction:
  `SELECT sha256 FROM media_assets WHERE id = $1 FOR UPDATE SKIP LOCKED`. If the row is skipped
  (a replace holds it), leave the id for the next run. Otherwise move each `objects/<id>/<h>/`
  with `h ≠ sha256` and older than the grace period to `trash/`, then commit. The row lock
  serializes the sweep with step 2 of the replace, so a directory being reused cannot be removed
  between the sweep's check and the replace's commit.
- **Legacy flat files**: see §5.
- **Trash names**: `trash/<id>.<secs>.<random>` (whole asset) and
  `trash/<id>.<secs>.<random>.<sha8>` (one hash). Keep `<secs>` as the second dot-separated field
  so that `sweep_trash`'s parser (`split('.').nth(1)`) still works. Add a test for both forms.
  The 48 h retention is unchanged.
- The sweep keeps its single-instance `pg_try_advisory_xact_lock`. Each per-id `FOR UPDATE SKIP
  LOCKED` runs in its own short transaction. No transaction holds a row lock across file-system
  work longer than one rename.

### 5. Compatibility with the existing layout (nothing destructive)

Stacks that already hold media, including the owner's real `personal002`, have
`objects/<id>/original.<ext>` and `<width>.webp` directly under the id directory.

- **Read fallback (immediate, safe)**: when `objects/<id>/<sha>/` is absent and flat files exist,
  read the flat `original.<ext>`, compute its SHA-256, and serve it (and its variants) only if the
  hash equals the row's `sha256`. Otherwise answer `404` and log
  `legacy media hash mismatch`. The legacy writer committed the original and its variants in one
  directory rename, so a matching original vouches for its siblings. Hashing a file of at most
  10 MB on each legacy read is acceptable for the short time before adoption. Optionally cache the
  verdict per `(id, sha)` in memory.
- **Lazy adoption (in the sweep, idempotent)**: for each id with flat files and a row:
  1. Hash the flat `original.<ext>`.
  2. If it equals the row's hash, create `objects/<id>/.adopt-<random>/`, **hard-link** every
     flat file into it, fsync, and rename it to `objects/<id>/<sha>/`. If that directory exists,
     discard the temporary one.
  3. Only after the hash directory exists, move the flat files to
     `trash/<id>.<secs>.<random>.legacy` (48 h retention). Never delete them outright.
  4. On a hash mismatch, leave the files untouched and log. The read fallback then returns `404`,
     which fails closed.
- Hard links keep both paths readable during adoption, so no request sees a gap.
- A replace of a legacy asset writes the new hash directory. The row moves to the new hash, so
  the old flat files can never be served for it (the fallback checks the hash). Adoption then
  finds a mismatch and moves the flat files to trash as stale. This is safe, because the hash
  that matches the row is the one in the new directory.
- No database migration is needed: `sha256` is already stored. The fallback stays until 010
  confirms that every stack has adopted. Count the remaining flat files in the sweep log.

### 6. Cache and serving headers

- Hit: unchanged, `public, max-age=31536000, immutable`. The URL is now truly
  content-addressed, so immutability is sound.
- Miss, legacy mismatch or a missing directory: unchanged, `404`, `no-store`, and the same
  security headers.
- Optional: `ETag: "<sha256-hex>"` on hits.
- For PDFs, see N2: prefer `public, max-age=300` over `immutable`, so that withdrawing a résumé
  takes effect.
- Owner raw: still `no-store` (the `/owner` layer), and it reads the row's hash directory.

### 7. Timeouts (L1-style)

- The replace holds a row lock across `place`, which is a rename. Run it in `spawn_blocking` and
  set `SET LOCAL lock_timeout = '3s'` before the `FOR UPDATE`. On SQLSTATE `55P03`, answer
  `503 #busy` with `Retry-After`, and drop the staging. This way a stuck sweep or an operator
  session cannot hold a replace, or the pool, indefinitely.
- The sweep's per-id transactions use `SKIP LOCKED`, so they never wait.
- Never hold the media row lock while ingesting (CPU) or staging (writes): both happen before the
  `BEGIN`.

## Tests required

**Store (unit, temp directory)**

- `stage` then `place` yields `objects/<id>/<sha>/{original.*, *.webp}`, and the parents are
  fsynced. `place` onto an existing hash directory reuses it and bumps its mtime.
- `read(id, sha, file)` returns the file. A wrong hash returns `None`. The path is built only from
  the typed id, hash and file.
- The trash-name parser handles both name forms, and the 48 h retention works.

**Replace race (`media_serve.rs` or `owner_media.rs`, `sqlx::test`, isolated stack)**

- Hold the replace just before its commit, for example with `LOCK TABLE security_events IN SHARE
  MODE` as in `identity_races.rs`, after the files are placed.
  - Meanwhile: the new URL is `404`, and the old URL serves the old bytes with matching
    `sha256`.
  - After the release: the new URL serves the new bytes, and the old URL is `404`.
- A version conflict on replace leaves the row unchanged and the old URL serving. The new hash
  directory remains until a sweep (with the grace period set to 0) moves it to trash.
- Inject a `MediaStore` whose `place` fails: `500`, the row unchanged, the old URL serving.
- A → B → A replaces with a sweep run between them: the final hash A is served, and nothing in use
  is trashed.
- A sweep concurrent with a replace: the `SKIP LOCKED` path leaves that id alone, with no error.

**Crash simulation**

- A hash directory without a row and younger than the grace period is kept. After the grace
  period it is trashed.
- An orphan `tmp/` entry older than 1 h is removed (existing test).

**Legacy**

- A fixture asset in the flat layout, with its row, is served correctly through the fallback,
  including variants and the PDF download.
- Adoption moves it into the hash directory through hard links, and the flat files go to trash.
  A second adoption run changes nothing.
- A flat file whose hash does not match the row: `404`, the file untouched, a log line.
- A replace of a legacy asset gives a new hash directory, and adoption later moves the stale flat
  files to trash.

**Regression**

- `public_queries_use_views.rs` still passes (serving reads only the views).
- The import (`portfolio_import.rs`) uses the same `place` path. A dry run writes no file.
- The delete flow moves every hash directory of the id to trash.
- The headers on hits, misses and the owner raw route are unchanged (`media_serve.rs`).

## Implementation notes (2026-12-29, branch `fix/005-n5-content-addressed-media`)

- Implemented as designed in `media/store.rs` (`place`, `read(id, sha, file)`, `sweep_orphan`,
  `sweep_asset`), `media/sweep.rs` (v2: `Ages`, `Report`, per-id `FOR UPDATE SKIP LOCKED`),
  `media/routes.rs` (upload and replace place before the row; raw reads the row's hash),
  `media/serve.rs` (reads the row's hash) and `portfolio/import.rs` (stage and place before the
  row; a dry run writes nothing).
- One deviation, stricter than §2: the replace checks the version under the row lock **before**
  placing, so a `409` places nothing (the staged copy is dropped). The "new hash directory remains
  until a sweep" case still arises from a database error after the placement, and the sweep handles
  it by the grace rule.
- Retry-After on a row lock timeout (`lock_timeout = 3s`, SQLSTATE 55P03) is 2 s, as for the other
  `503 #busy` answers. The OpenAPI 503 description of `replaceMedia` names both causes.
- Not done (optional in the design): the per-`(id, sha)` verdict cache for legacy reads, `ETag` on
  hits, and N2's shorter cache lifetime for PDFs.
