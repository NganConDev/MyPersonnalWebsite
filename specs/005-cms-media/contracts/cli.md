# CLI contract: portfolio import (005)

Added to the API binary (see 004 contracts/cli.md). Not reachable over HTTP.

| Command | Credentials | Behaviour | Exit codes |
|---|---|---|---|
| `api portfolio import <export.json> [--assets <dir>] [--dry-run]` | `DATABASE_URL` (runtime) | Imports an export made by `pnpm --filter web content:export` (R10). Verified+approved → published/public; others → draft/private. Rows keyed by `import_key`: existing keys are skipped, never updated. Assets go through the normal ingest; SVGs are listed, not imported. Prints a per-type summary (created / skipped / drafted-with-problems / refused assets). Writes one `content_imported` event | 0 done (even with drafted items); 2 export file invalid; 1 other error |
| `… --fixtures` | same | Allowed only when `APP_ENV=test`; otherwise exit 7 | 7 refused outside test |
| `… --i-know-this-is-the-owner-db` | same | Required when `DATABASE_URL` names port 5432 or no port (the owner's stack); checked before connecting. Running the real import on the owner's stack is an owner-gated step | 7 refused without the flag |

`pnpm --filter web content:export [--out <path>]` (Node, operator machine): reads `published` and
`content.local`, never `fixtures`; writes JSON plus the list of asset files. Default output
`.local/005/export.json` (gitignored). `--assets <dir>` holds `content/` and `local/`, matching the
export's two roots.

`pnpm --filter web content:export --fixtures [--out <path>]`: test stacks only; exports the
`fixtures` set alone (never with real content) for `api portfolio import --fixtures`. Default output
`.local/005/fixtures.json` (gitignored).
