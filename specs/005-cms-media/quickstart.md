# Quickstart: validating Feature 005

Prerequisites: Node 24 on PATH; the isolated test stack `personal004t` (HTTP 8082, DB 5433) as in
the 004 runbook. **Never** run these against `personal002` (the owner's real account).

## 1. Backend

```sh
SQLX_OFFLINE=false DATABASE_URL=postgres://…@127.0.0.1:5433/… cargo test -p api   # unit + integration
make contract-check
```
Expected: publication-safety matrix, upload corpus and metadata-stripping tests pass.

## 2. Publish safety (US1)

1. Sign in at http://localhost:8082/workspace (e2e owner).
2. Create a project → draft. `curl -i localhost:8082/api/v1/public/projects/<slug>` → `404`.
3. Publish + public → `200`; set private → within 60 s the public page is `404`.
4. Schedule 1 minute ahead → appears publicly within 60 s after the time.

## 3. Media (US3)

Upload `e2e/fixtures/media/` corpus (see plan §Security verification): only JPEG/PNG/WebP/PDF
accepted; `exiftool` on the served file shows no GPS/EXIF; response headers include `nosniff`
and `sandbox`.

## 4. Import (US4)

```sh
pnpm --filter web content:export --out .local/005/export.json
# Dry run: always allowed, prints the plan, writes nothing.
docker compose … run --rm -v "$PWD/.local/005:/import:ro" \
  api portfolio import /import/export.json --assets /import --dry-run
# Real run: needs --confirm-real-import on every database (the port proves nothing).
docker compose … run --rm -v "$PWD/.local/005:/import:ro" \
  api portfolio import /import/export.json --assets /import --confirm-real-import   # twice
```

Expected: the second run reports 0 created. Public visual suite and Lighthouse budgets pass
unchanged. Details and exit codes: [contracts/cli.md](contracts/cli.md).

- **Media directory.** Imported files are written to `MEDIA_ROOT` (default
  `/var/lib/platform/media`, where Compose mounts the stack's `media` volume). Run the import
  inside the stack (`docker compose run … api`) so the files land where that stack's API serves
  them; outside a container, set `MEDIA_ROOT` to the directory the running API uses.
- **Fixtures (test stacks only).** `content:export --fixtures` then `portfolio import --fixtures`
  with `APP_ENV=test` on that one container. It refuses (exit 7) a database holding any portfolio
  or media row a fixture import did not create, so start from an empty content database (the
  e2e content reset). Fixture keys are `fixture:<key>`; reruns skip them.
- **Owner's stack.** The real import on `personal002` is an owner-gated step: dry run first.

## 5. Acceptance gates

`make check`, `make e2e`, the workspace visual + a11y suites, and the perf script under the R14
workload; record outputs in `acceptance.md`.
