# Feature 003 — Research and decisions

Each entry gives the decision, the reason and the alternatives rejected. Inputs:
the repository state on 2026-12-21 (`proxy.ts`, `next.config.ts`, the Dockerfile,
`node_modules`), the [constitution](../../.specify/memory/constitution.md) and the
approved [spec](spec.md).

## R1. Root redirect without cross-user caching

- **Decision**: the proxy answers `/` with a 307 to `/{lang}`, using
  `Cache-Control: private, no-store` and `Vary: Cookie`. Explicit locale routes
  ignore the language cookie when choosing content.
- **Why**: the redirect depends on a per-visitor cookie. `no-store` stops any shared
  cache or CDN from serving one visitor's choice to another, and `Vary` protects
  intermediaries that ignore `no-store`. A 307 keeps the method and isn't cached
  permanently.
- **Rejected**: a 308 or 301, which browsers cache and so would pin a language;
  serving English directly at `/`, which duplicates content and complicates the
  canonical; and `Accept-Language` negotiation, which breaks the "English default,
  explicit routes win" decision.

## R2. Content format

- **Decision (D5)**: TypeScript data modules typed by the schema, with a runtime
  validator. Text fields are `{ en, vi }`. Case-study bodies are structured fields.
- **Why**: no dependency, compile-time shape checks and simple diffs.
- **Rejected**: MDX (new dependency and arbitrary components), JSON or YAML (no
  types without a schema library) and a CMS (out of scope).

## R3. Draft safety in a public repository

- **Decision**: unapproved personal content never enters git. Drafts live in
  `apps/web/content.local/` (gitignored), loaded only in development. A tracked-files
  check fails `make check` if committed content carries `draft` personal fields.
- **Why**: the GitHub repository is public, so a committed draft is published even
  if the site filters it out.
- **Rejected**: a draft status flag in committed files (leaks through git) and a
  private submodule (more tooling for one owner).

## R4. Language preference cookie

- **Decision**: a new `site_language` cookie (Path `/`) with the Feature 002
  validation and attributes. `ds_appearance` is shared. The preview's `ds_language`
  stays unchanged.
- **Why**: the preview cookie's path (`/dev/design-system`) can't reach `/`.
  Widening it would change Feature 002's approved behavior and tests.
- **Rejected**: reusing `ds_language` with a wider path, and `localStorage`, which
  the server can't read when redirecting.

## R5. Résumé delivery

- **Decision**: a route handler streams approved PDFs traced with
  `outputFileTracingIncludes`, with explicit headers ([plan §7](plan.md#7-résumé-file-delivery)).
- **Why**: the image has no `public/` copy, and a gated handler guarantees
  unapproved files are never reachable. It also gives localized filenames.
- **Rejected**: `public/` static files (served whether approved or not, and need a
  Dockerfile change) and external hosting (third-party dependency, unverified
  provenance).

## R6. Images

- **Decision**: `next/image` static imports with AVIF/WebP via the installed `sharp`
  0.35.6. SVG diagrams render as `<img>` after a safety check. Budgets: source
  raster images ≤ 1 MB each, optimized above-the-fold image ≤ 120 KB on mobile,
  share image ≤ 300 KB.
- **Why**: intrinsic dimensions prevent layout shift, and `/_next/image` is already
  excluded from the proxy and allowed by `img-src 'self'`.
- **Rejected**: `dangerouslyAllowSVG` (security) and unoptimized `<img>` for raster
  media (fails LCP on phones).
- **Implementation deviation**: content is data, so static imports would make every
  page bundle import every asset, and a release build could not drop the fixtures.
  Instead a `/media/{file}` route reads the file through `assetPath` and serves it only
  when the loaded content references it. Rasters still go through `/_next/image`
  (`next/image` with intrinsic width and height). SVG is served directly with
  `default-src 'none'; sandbox`. `/media` is excluded from the proxy so its own policy
  applies, and the asset folders are traced into the standalone output.

## R7. Canonical origin and alternates

- **Decision**: `SITE_URL` is required when `APP_ENV=production`, validated by
  `validateWebEnv` and the content check. Elsewhere canonical URLs use the verified
  request origin and pages are `noindex`. `x-default` points to `/en`.
- **Why**: D9. Development needs no domain, and `x-default` must not point at a
  redirect.
- **Rejected**: hardcoding the domain, and treating `/` as `x-default`.

## R8. Rendering with a nonce CSP

- **Decision**: public pages stay dynamically server-rendered, because the per-request
  nonce requires it. JSON-LD uses nonced data blocks.
- **Why**: the CSP must not be weakened, and static generation can't carry
  per-request nonces. Server rendering meets constitution V.
- **Rejected**: hash-based CSP for static pages (a larger change to an approved
  security policy) and `unsafe-inline`.

## R9. Fixtures

- **Decision**: one fictional persona ("Alex Example", `example.com` links, a
  generated placeholder PDF and simple drawn diagrams), marked `fixture: true`.
  Used in test, and in development as a fallback. Rejected in release mode.
- **Why**: page, visual and performance work proceeds without personal content, and
  fixtures can't be mistaken for the owner.
- **Rejected**: lorem ipsum (unrealistic lengths, especially in Vietnamese) and
  empty pages (layouts can't be reviewed).

## R10. Lighthouse budgets

- **Decision (needs approval)**: add a pinned `lighthouse` devDependency to `e2e`
  only. Run it against the production image with development access, mobile preset,
  three runs and the median, on each template in both languages.
- **Why**: constitution V states category score budgets that only Lighthouse
  produces.
- **Rejected**: the Feature 002 harness alone (no category scores) and an unpinned
  `npx` run (not reproducible).

## R11. Status page move

- **Decision**: move the page unchanged to `/status`, available in development and
  test and 404 in production. Update the foundation tests and docs.
- **Why**: D1 gives `/` to the public site, and the status page stays a non-product
  development aid.
- **Rejected**: removing the page (loses the 001 readiness view) and keeping it at
  `/` (conflicts with D1).
