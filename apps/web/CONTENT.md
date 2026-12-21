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
   `src/content/schema.ts`. Put files in `content.local/assets/` and reference them as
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

Never commit `content.local/`. `make check` fails if anything under it is tracked or
the ignore rule stops covering it.
