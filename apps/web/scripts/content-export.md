# content:export JSON (version 1)

`pnpm --filter web content:export [--out <path>]` writes this file (default `.local/005/export.json`,
gitignored). Inputs: `src/content/published` and `apps/web/content.local/content.json` when present.
**Fixtures are never read**, and any item marked `fixture: true` is dropped. Types and field
names are `src/content/model.ts` (003) unchanged.

```jsonc
{
  "version": 1,
  "generatedAt": "2026-12-24T01:00:00.000Z",
  "types": {
    // each value is an array (profile and contact hold 0 or 1 entry)
    "profile": [],
    "contact": [],
    "social": [],
    "experience": [],
    "education": [],
    "skills": [],
    "projects": [],
    "resumes": [],
  },
  "assets": [
    {
      "root": "local",
      "file": "a.png",
      "format": "png",
      "kind": "screenshot",
      "approved": true,
      "usedBy": ["projects:alpha"],
    },
  ],
}
```

Entry: `{ "importKey", "approved", "source", "item" }`.

- `importKey` — `<type>:<key>`, the import's UNIQUE idempotency key: `profile:main`, `contact:main`,
  `social:<platform>`, `skills:<group id>`, `projects:<slug>`, `resumes:<locale>`,
  `experience:<org>-<title>-<period.start>` and `education:<institution>-<qualification>-<period.start>`
  (English text lower-cased, non-alphanumerics → `-`).
- `approved` — `status == "verified"` and `approvedOn` set and not a fixture. The import maps
  approved → published/public, everything else → draft/private. Items still pass the API's
  validation; failures import as drafts.
- `source` — `published` or `local`. If both define the same `importKey`, `published` wins.
- `item` — the 003 object as written (all fields, both languages, `omit`, nested media and links).

Asset: `root` is `content` (relative to `apps/web/src/content/`) or `local` (relative to
`apps/web/content.local/assets/`; the 003 `local/` prefix is removed). `file` uses `/` separators,
`format` is the lower-case extension (`svg` is listed but not imported, FR-016), `kind` is the media
kind or `resume`, `approved` is the media's own approval (résumés also need `metadataReviewed`),
`usedBy` lists the `importKey`s that reference it. The export lists files; it does not copy them.
Résumé `item.file` is relative to `src/content/`, as in 003.

## `--fixtures` (test stacks only)

`pnpm --filter web content:export --fixtures [--out <path>]` writes the same format (default
`.local/005/fixtures.json`) from the `fixtures` set **alone**: published and local content are not
read, and anything not marked `fixture: true` is dropped. Entries have `source: "fixtures"` and
`approved: true` (verified and dated), so the test stack publishes them. The fixture diagram is a PNG
(`fixtures/assets/architecture.png`): the API refuses SVG. A release image has no fixtures and the
command exits 1.
