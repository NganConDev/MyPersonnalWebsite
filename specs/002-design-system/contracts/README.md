# Feature 002 — Web interface contract

[Specification](../spec.md) · [State rules](../data-model.md) · [Visual roles](../../../DESIGN.md)

This contract covers browser-visible behavior. No REST, OpenAPI, generated-client
or backend change is proposed.

## Route matrix

| Address | Development | Test | Production |
| --- | --- | --- | --- |
| `/` | Existing status | Existing status | Existing 404 |
| `/dev/design-system` | Temporary 307 to the selected localized path | 404 | 404 |
| `/en/dev/design-system` | 200, English | 404 | 404 |
| `/vi/dev/design-system` | 200, Vietnamese | 404 | 404 |
| Unsupported locale at the same path | 404 | 404 | 404 |

- Check runtime eligibility before preference resolution, redirects, metadata,
  streaming or example loading. Apply the same exclusion to GET, HEAD, clicked
  links, client transitions, refresh, server-component requests and both prefetch
  header variants. Denials never set preference cookies. Outside development no
  localized redirect, preview body, link, sample data or preview metadata may escape.
- Return a private, non-cacheable response for the entry and personalized preview.
  Keep the nonce CSP and Caddy headers. Emit `noindex, nofollow` and no discovery
  entries. Localized documents have the correct initial `lang`, translated title
  and description, and reciprocal English and Vietnamese `hreflang` links using
  the corresponding fixed paths. No production domain is assumed.
- A switch from `/en/dev/design-system?sample=1&sample=2#color` leads to
  `/vi/dev/design-system?sample=1&sample=2#color` and focuses the Vietnamese
  heading. Use first-party destinations only. No unrestricted return URL.

## Interaction contract

| Surface | Observable result |
| --- | --- |
| Skip and return | First Tab reveals a skip link. Enter moves focus to main. Footer return focuses the page start. Neither target adds a permanent tab stop. |
| Document | One header, labeled navigation, one main, one page title heading, ordered section headings and a footer. Preserve reading order when the margin label moves. |
| Navigation | Ordinary section anchors update the fragment and move focus. Expose the active destination with an underline and `aria-current=location`. Tab follows DOM order. |
| Compact menu | A named button controls an in-flow region and exposes its expanded state. Enter or Space toggles. Escape closes and returns focus. Selection closes and focuses the target. No focus trap or focus on hidden content after resize. |
| Language | Real links named English and Tiếng Việt with their own language attributes. Mark the current language. The active document remains authoritative even with cookies blocked. |
| Appearance | Native radio group with a localized legend. Arrow keys change selection. Keep System identifiable while reporting the effective palette. No page reload on change. |
| Examples | Native links navigate and buttons act. Disabled buttons cannot fire. Examples do not add a second main or duplicate IDs. Errors, warnings and successes have text cues. A static specimen does not trigger live announcements. |

## Rendering contract

The localized shell and examples share the same components, semantic roles and
state labels. Show the resolved token values alongside translated names. Inspect
each applicable interaction state from [the brief](../../../DESIGN.md) on its real
background. Preserve focus in forced colors, remove nonessential transitions for
reduced motion, and keep everything readable with the selected fonts blocked.
The header remains usable during a backend outage.
