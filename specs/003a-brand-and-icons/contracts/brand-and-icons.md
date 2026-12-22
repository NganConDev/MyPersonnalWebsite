# Contract: Brand and Icons (UI and files)

## Public URLs (Next file conventions; no API change)

| Path | Content |
| --- | --- |
| `/icon.svg` | Removed |
| `/icon.png` (32) | Monogram on a transparent background |
| `/apple-icon.png` (180) | Monogram on the surface tile |
| `/manifest.webmanifest` | Name, short name "NNK", theme colour, 192, 512 and maskable icons |
| `/brand/*.png` | Masthead monogram at 1x, 2x and 3x, plus the app icons |

The nonce CSP does not change.

## Masthead markup

- Wide (≥ 768 px): `a.identity[href=/{locale}]` contains `img.mark[alt=""]` followed by the name
  as text.
- Compact (< 768 px): the same link, with the name visually hidden so it still names the link.

## Icon element

`<svg class="icon" aria-hidden="true" focusable="false" …>`:

- no inline `style` attribute;
- the size comes from CSS;
- the colour is `currentColor`.

An icon-only control has an `aria-label` and contains a `span.tip[aria-hidden]` holding the same
text.

## Release check addition (FR-015)

`make check` runs `node scripts/brand.mjs --check`. It fails if:

- any generated file differs from what the approved source produces; or
- the source's hash differs from `provenance.json`.
