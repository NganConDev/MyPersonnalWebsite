# Phase 0 research — Feature 002

**2026-12-20** · Decisions for [the technical plan](plan.md). No unresolved
research questions. Browser and production-mode checks await implementation.

## R1. Isolate the document and reject unavailable routes early

Use separate [root layouts](https://nextjs.org/docs/app/api-reference/file-conventions/layout)
so the localized document owns its language, fonts and body. The current
layout at `apps/web/src/app/layout.tsx` in `0a47b78` fixes English, white and status metadata.
A client language patch would expose the wrong initial document. A shared layout
reading a forwarded locale header would couple every page to preview logic.

The [web image](../../apps/web/Dockerfile) sets `NODE_ENV=production` even in
[local development](../../infra/compose.yaml). Use runtime `APP_ENV`. The
[proxy](../../apps/web/src/proxy.ts) currently skips some prefetches. Match all
three preview paths explicitly, preserve the nonce path, and deny before redirect
or rendering. Repeat validation at server entry points. A late
[not-found response](https://nextjs.org/docs/app/api-reference/file-conventions/not-found)
can already have sent 200. Hiding links or relying on indexing directives also
leaves direct requests open. Keep the demo text server-side because the same
build can serve multiple environments.

## R2. Let the URL and first paint agree

Use native links, two typed [server dictionaries](https://nextjs.org/docs/app/guides/internationalization)
and validated [cookies](https://nextjs.org/docs/app/api-reference/functions/cookies).
A saved choice can inform the first response without client redirects. A temporary
same-origin redirect keeps the original search and omits a new fragment so the
browser [inherits the original](https://www.rfc-editor.org/rfc/rfc9110.html#section-10.2.2).
Browser inference would contradict the English default. Two static dictionaries
need no translation runtime.

Render the chosen appearance into the initial document, then let
[CSS resolve System](https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/At-rules/@media/prefers-color-scheme).
An effect reading local storage starts too late. A bootstrap script would add
ordering and [nonce](https://nextjs.org/docs/app/guides/content-security-policy)
work for a choice CSS can express. Avoid shared response caching and do not
trust preference values as arbitrary style, class, path or module names.

## R3. Check the actual font sources

> **Superseded 2026-12-21.** The owner replaced these faces with native system
> stacks. The fonts were removed. This record is kept for history.

Downloaded the normal variable TrueType files to temporary storage from Google
Fonts on 2026-12-20. The family metadata links below identify the source filenames
and OFL notices. No font binary or tooling was added to the repository.

| Family and metadata | Version | Weight range | Bytes | SHA-256 of the tested file |
| --- | --- | --- | --- | --- |
| [Newsreader](https://raw.githubusercontent.com/google/fonts/main/ofl/newsreader/METADATA.pb) | 1.003 | 200–800 | 451664 | `8a08d13f8a6c0d51be379a60af84f945f65369a67e509ee3c3bdcc421254d7c1` |
| [Geist](https://raw.githubusercontent.com/google/fonts/main/ofl/geist/METADATA.pb) | 1.800 | 100–900 | 169056 | `73894e0448cae90a92b6c2f8732b7bb9acb7b94c418bff559dad4a18e1de9659` |
| [JetBrains Mono](https://raw.githubusercontent.com/google/fonts/main/ofl/jetbrainsmono/METADATA.pb) | 2.211 | 100–800 | 187208 | `48715a42ec242c21e9f02692891e147d022299a52e48d5e413e1a942193ffeda` |

**Observed result for each face** — 178/178 Vietnamese letters, 8/8 combining
marks and 95/95 printable ASCII characters mapped to nonzero glyphs. A read-only
Python standard-library check inspected Unicode `cmap` formats 4 and 12, checked
glyph indices against `maxp`, and read `name` and `fvar`. To reproduce, combine
each of `aăâeêioôơuưy` with no tone or grave, acute, hook above, tilde or dot below.
Add `bcdđghklmnpqrstvx`, include both cases, normalize to NFC and check the
distinct marks from NFD separately. A character map cannot prove shaping or
baseline placement. Repeat on the final assets and inspect rendered lines.

Prefer lossless WOFF2 packaging of the verified faces and
[local font loading](https://nextjs.org/docs/app/api-reference/components/font).
Serving the uncompressed inputs would cost 807,928 bytes. Remote CSS conflicts with
self-hosting. Latin-only subsets risk losing Vietnamese marks. Keep notices,
source hashes and conversion provenance with the assets.

## R4. Use semantic CSS and native controls

Scope CSS variables to the localized root and expose only useful
[Tailwind aliases](https://tailwindcss.com/docs/theme). A separate library,
theme provider or token generator would duplicate a small inventory. Native
anchors, buttons and radio groups provide the interaction model. CSS handles
reflow, forced colors and reduced motion.

Calculated minima from [the design table](../../DESIGN.md) using linearized sRGB
relative luminance and the lighter-to-darker ratio with 0.05 added to each.
Checked text and feedback on both neutrals, on-accent text on both fills,
and boundaries and offset focus rings against both neutrals.

| Palette | Text | Feedback | Control edge | Focus |
| --- | --- | --- | --- | --- |
| Light | 5.53:1 | 6.41:1 | 3.74:1 | 7.60:1 |
| Dark | 7.82:1 | 8.33:1 | 4.65:1 | 8.66:1 |

These are palette calculations. Verify actual rendered pairs, without rounding
before comparison. The project extends [text](https://www.w3.org/WAI/WCAG22/Understanding/contrast-minimum.html)
and [non-text](https://www.w3.org/WAI/WCAG22/Understanding/non-text-contrast.html)
checks to disabled examples and uses 4.5:1 even for large text.

## R5. Separate functional checks from image comparison

Retain the [existing Chromium setup](../../e2e/playwright.config.ts), its single
worker and TLS policy. Use the existing Playwright runner for journeys, screenshots
and performance observations. [Screenshot rendering varies by host](https://playwright.dev/docs/test-snapshots).
Compare only like-for-like baselines and record browser, platform and fonts.
A single cross-OS golden would introduce false differences. No new hosted service,
component explorer or workflow changes are needed.
