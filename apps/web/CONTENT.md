# Portfolio content workflow

The repository is public. Anything committed is published, even if the site never
shows it. See `specs/003-public-portfolio/plan.md` §2 and §11.

| Place                                                    | What                                                        | Committed                                | Loaded                                                 |
| -------------------------------------------------------- | ----------------------------------------------------------- | ---------------------------------------- | ------------------------------------------------------ |
| `content.local/content.json` and `content.local/assets/` | Owner drafts and unapproved files                           | Never (gitignored, excluded from images) | Native development only (`make dev-web`)               |
| `src/content/fixtures/`                                  | Fictional "Alex Example" persona, marked `fixture: true`    | Yes                                      | Development and test only. Deleted from release images |
| `src/content/published/` and `src/content/assets/`       | Owner-approved content (`status: 'verified'`, `approvedOn`) | Yes, after approval                      | Every environment. The only source in production       |

## Draft to published

1. Write drafts in `content.local/content.json`. It has the shape of `ContentSet` in
   `src/content/model.ts`. Put files in `content.local/assets/` and reference them as
   `local/<name>`.
2. Run `corepack pnpm --filter web content:sanitize <image>` on every raster image. It
   re-encodes the image and drops EXIF, GPS and XMP metadata.
3. Export résumé PDFs with document metadata removed. Then run
   `corepack pnpm --filter web content:check` and review the reported PDF fields.
4. When the owner approves an item, move it into `src/content/published/index.ts`
   with `status: 'verified'` and `approvedOn`. Move its files into `src/content/assets/`.
5. `corepack pnpm --filter web content:check --release` must pass before release.
   `make release-check` runs it with the online link check, the release image build and
   the artifact scan.

## Rules the check enforces

- Every published item needs `status: 'verified'` and `approvedOn`, and must not carry
  `fixture: true`.
- Links need `verified: true` and a `checkedOn` date within 180 days. In production,
  unverified links, media and results are dropped.
- The displayed name must be confirmed (`nameConfirmed: true`, decision D4).
- Media need alt text in both languages (or `decorative`), rights and intrinsic size.
  Budgets: raster images 1 MB, the share image 300 KB, SVG 200 KB.
- SVG must not contain scripts, event handlers, external references or `url()` outside `#`.
- Résumé PDFs must stay under 2 MB and contain no active content. Filenames use ASCII
  letters, digits, `.`, `-` and `_`. An English résumé is required whenever any résumé
  is published (D3). The check lists the PDF's metadata fields (author, software,
  dates) for review, and the owner sets `metadataReviewed: true` after reviewing them.
- A release needs `SITE_URL`, the https origin of the production site.

## Local verification versus release validation

- `make prod-up` checks locally that production shows nothing it should not. With no
  published content every public page returns 404, the sitemap is empty and robots
  disallows all. It proves exclusion, not readiness.
- `make release-check` validates a release. It runs the release content check with the
  online link check, then builds a `CONTENT_RELEASE=1` image (fixtures deleted, content
  re-checked inside the build) and scans that image for fixture or draft traces. It must
  pass before any deployment.

How the site serves content: `/media/<file>` serves only images the loaded content
references. Rasters go through `/_next/image`, and SVG is sent with a sandboxing CSP.
`/{locale}/resume/file` serves the approved PDF with `noindex`.

Never commit `content.local/`. `make check` fails if anything under it is tracked or
the ignore rule stops covering it.
