# CLI contract: portfolio import (005)

Added to the API binary (see 004 contracts/cli.md). Not reachable over HTTP.

| Command | Credentials | Behaviour | Exit codes |
|---|---|---|---|
| `api portfolio import <export.json> [--assets <dir>] [--dry-run] [--confirm-real-import]` | `DATABASE_URL` (runtime) | Imports an export made by `pnpm --filter web content:export` (R10). Verified+approved → published/public; others → draft/private. Rows keyed by `import_key`: existing keys are skipped, never updated. Assets go through the normal ingest; SVGs are listed, not imported. Prints a per-type summary (created / skipped / drafted-with-problems / refused assets). Writes one `content_imported` event | 0 done (even with drafted items); 2 export file invalid or usage error; 7 refused (below); 1 other error |
| `… --dry-run` | same | Always allowed: runs everything, prints the plan, rolls back, writes no files | as above |
| `… --confirm-real-import` | same | Required for every real import without `--fixtures`, on any database: the port of `DATABASE_URL` proves nothing (every compose stack reaches its database as `db:5432`). Checked before connecting. On the owner's stack the real import is an owner-gated step; dry-run first | 7 refused without the flag |
| `… --fixtures` | same | Needs `APP_ENV=test` (checked before connecting), and is refused when the database holds any portfolio or media row a fixture import did not create: an `import_key` outside the `fixture:` namespace, or none (made in the workspace). A fixture import writes every key as `fixture:<key>`; reruns skip them. So a mistaken `APP_ENV=test` on the owner's stack still cannot mix fixtures into real data. Does not need `--confirm-real-import` | 7 refused outside test, or with real rows present (also as a dry run) |

Field mapping worth knowing: 003 `caseStudy.results[].evidence` (a free-text note, never public)
becomes the public `evidence_url` when it is an https URL, otherwise the owner-only
`evidence_note`; either satisfies publish validation (data-model amendment 2026-12-24).

`pnpm --filter web content:export [--out <path>]` (Node, operator machine): reads `published` and
`content.local`, never `fixtures`; writes JSON plus the list of asset files. Default output
`.local/005/export.json` (gitignored). `--assets <dir>` holds `content/` and `local/`, matching the
export's two roots.

`pnpm --filter web content:export --fixtures [--out <path>]`: test stacks only; exports the
`fixtures` set alone (never with real content) for `api portfolio import --fixtures`. Default output
`.local/005/fixtures.json` (gitignored).
