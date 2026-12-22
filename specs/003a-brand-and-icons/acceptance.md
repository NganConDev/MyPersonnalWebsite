# Acceptance: 003a-brand-and-icons

Recorded 2026-12-22 on branch `003a-brand-and-icons`. Measurements use fixture content
(`APP_ENV=development`) behind Caddy on `http://localhost:8080`, unless a row says otherwise.
Host: macOS 13.7.5, Intel Core i5-1038NG7. Chrome 159.0.8154.112, Node 24.24.0, Lighthouse
13.9.1.

## Scenarios

| Scenario | Result | Evidence |
| --- | --- | --- |
| US1-1 Desktop masthead shows the mark and links home | Pass | `brand.spec.ts` masthead tests at 1,440 px, en and vi, light and dark: the link is named after the owner and the mark has empty alt text |
| US1-2 Phone masthead shows the compact form without scrolling | Pass | `brand.spec.ts` at 390 px: mark only, name visually hidden but still in the accessible name. Visual references at 390 px. No horizontal overflow at 320 px (`design-system.spec.ts`, enlarged text) |
| US1-3 Dark theme mark | Pass, with a note | The mark is the approved gradient in both themes; geometry is identical because there is one file. Median contrast is 5.04:1 on the light canvas and 3.38:1 on the dark canvas. The darkest stops reach 2.21:1 on dark; logos are exempt from WCAG contrast, and the name beside the mark carries the identity |
| US1-4 Tab, bookmark, home screen and link preview icons | Pass for tab, bookmark and home screen | `icon.png` (32), `apple-icon.png` (180), manifest icons 192, 512 and maskable 512, all from the monogram (`brand.spec.ts`). The share image for link previews waits for `SITE_URL` (Feature 003, D-items) |
| US2-1 Each FR-006 action has its icon and a visible label | Pass | `portfolio-icons.spec.ts` (8 tests). Icon-only controls are the copy button and the wide theme options only, as `inventory.ts` `iconOnly` lists |
| US2-2 Icon-only controls show a tooltip on hover and focus | Pass | `portfolio-icons.spec.ts`: tooltip on hover and on keyboard focus, hidden by Escape, same text as the accessible name |
| US2-3 Decorative icons are not read | Pass | Every icon is `aria-hidden="true"` and `focusable="false"` (`Icon`); axe reports no violations |
| US2-4 External links are marked | Pass | Profile links and footer profiles carry the External icon and hidden text "(external site)" / "(trang bên ngoài)" |
| US2-5 One icon per concept across pages | Pass | `icons.test.ts`: one Lucide name per concept, and `paths.json` holds exactly the inventory |
| US3-1 DESIGN.md tells a developer which icon and rule to use | Pass | DESIGN.md "Brand", "Icons", "Icon inventory" and "Text reductions"; `icons.test.ts` fails if the table and the inventory disagree |
| US3-2 Preview shows the logo variants and the icon set in both themes | Pass | `/en/dev/design-system`: full logo on the light and dark canvases and all 25 icons. Screenshots in the Feature 002 visual references |

## Success criteria

| Criterion | Result | Evidence |
| --- | --- | --- |
| SC-001 Moderated recognition check | **Pending owner (TC02)** | Needs five participants and real content |
| SC-002 Accessible names, tooltips, axe | Pass | Accessible names and tooltips: `portfolio-icons.spec.ts`. Axe: 0 violations across the dev e2e suite (all public templates, both languages, both themes, 320, 390 and 1,440 px). Lighthouse Accessibility 100 on every template |
| SC-003 Every inventory concept uses its icon, and no unlisted icon appears | Pass | `icons.test.ts`; `paths.json` is generated from the inventory and `make check` runs `icons:check`, which compares `paths.json` and `LUCIDE-LICENSE` byte for byte; two builds give identical bytes (`icons.test.ts`). Lucide's licence (ISC, plus MIT for Feather-derived icons) is copied verbatim beside the data. The client bundle contains no Lucide code (`grep -ril lucide .next/static` finds nothing) |
| SC-004 Budgets | Pass | Tables below. Lab input latency passed on a quiet host at `1528f0a` |
| SC-005 Master reproduces A1 within two levels | Pass | `brand.test.ts`: 405,544 of 405,544 ink pixels and 1,166,747 of 1,166,747 paper pixels within two levels. Crop bands: monogram 1,340 × 545, name 1,327 × 165 from the source |
| SC-006 Visual differences reviewed | Pass | See "Visual regression" |
| SC-007 Screen-reader output | **Pending owner (TC03)** | Automated checks cover names and hidden decorations; a manual VoiceOver and TalkBack pass is still needed |

## Performance (SC-004)

### Bytes

Feature 002 harness (`DESIGN_PERF=1 pnpm --filter e2e test design-system-performance`): 390 × 844
with touch, 4× CPU, 150 ms RTT, 1.6 Mbps down, three cold runs. Deltas are against `/status`.

| Route | JS gzip Δ, 003 | JS gzip Δ, 003A | Growth | CSS gzip Δ, 003 | CSS gzip Δ, 003A | Growth |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Public pages, en and vi | 2,016 B | 2,164 B | +148 B | 3,593 B | 4,059 B | +466 B |
| `/en/contact`, `/vi/contact` | 2,573 B | 2,893 B | +320 B | 3,593 B | 4,059 B | +466 B |
| `/en/dev/design-system`, `/vi/…` | 2,639 B | 2,803 B | +164 B | 3,593 B | 4,059 B | +466 B |

The first measurement found Lucide's client `Icon` component in the bundle (+1.2 KB per page),
because the per-icon modules import it. `scripts/icons.mjs` now copies the path data into
`paths.json`, and no app module imports `lucide-react` (commit `1b296df`).

Brand files fetched by a public page: one mark (`mark-28.png` 3,325 B at 1×, `mark-56.png`
8,769 B at 2×, `mark-84.png` 15,637 B at 3×) plus `icon.png` 1,119 B. At most 16.8 KB, within
30 KB. Home-screen icons (`icon-192` 13,056 B, `icon-512` 57,844 B, `maskable-512` 40,125 B,
`apple-icon` 10,476 B) load only when a visitor installs a shortcut. The full lockups (79,795 B
and 75,158 B) appear only on the design-system preview.

### Lighthouse

`node e2e/tests/portfolio-lighthouse.mjs http://localhost:8080`: mobile, simulated throttling,
three cold runs per URL, median. The budget self-test rejected an over-budget fixture first.

| Route | Perf | A11y | BP | SEO | LCP | CLS | TBT (context) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `/en` | 99 | 100 | 100 | 100 | 945 ms | 0 | 122 ms |
| `/en/about` | 99 | 100 | 100 | 100 | 947 ms | 0 | 120 ms |
| `/en/experience` | 99 | 100 | 100 | 100 | 937 ms | 0 | 114 ms |
| `/en/projects` | 99 | 100 | 100 | 100 | 945 ms | 0 | 124 ms |
| `/en/projects/sample-platform` | 100 | 100 | 100 | 100 | 944 ms | 0 | 61 ms |
| `/en/resume` | 99 | 100 | 100 | 100 | 977 ms | 0 | 135 ms |
| `/en/contact` | 100 | 100 | 100 | 100 | 948 ms | 0 | 58 ms |
| `/vi` | 99 | 100 | 100 | 100 | 951 ms | 0 | 135 ms |
| `/vi/about` | 99 | 100 | 100 | 100 | 936 ms | 0 | 124 ms |
| `/vi/experience` | 100 | 100 | 100 | 100 | 939 ms | 0 | 63 ms |
| `/vi/projects` | 100 | 100 | 100 | 100 | 941 ms | 0 | 68 ms |
| `/vi/projects/sample-platform` | 100 | 100 | 100 | 100 | 937 ms | 0 | 62 ms |
| `/vi/resume` | 99 | 100 | 100 | 100 | 943 ms | 0 | 124 ms |
| `/vi/contact` | 100 | 100 | 100 | 100 | 940 ms | 0 | 62 ms |

This run used the build before `1b296df`, which only removed client code.

### Lab interaction latency

This is lab interaction latency: the slowest event while opening the compact menu, choosing Dark
and closing it, at 4× CPU. It stands in for INP and is not real-user INP. INP needs field data,
which arrives with Insights (009).

- Harness run on the build before `1b296df`, host load average 10 falling to 8: pass. Medians
  136–184 ms on every route; LCP medians 636–724 ms; CLS 0.
- Harness runs on `1b296df`, host load average 8–19: over 200 ms on most routes, including the
  unchanged design-system preview.
- A/B probe, same script, back to back, 5 cold runs, median:

  | Route | Feature 003 (`803b045`), load 8 | 003A (`1b296df`), load 6 | 003A (`1b296df`), load 14 |
  | --- | ---: | ---: | ---: |
  | `/en` | 296 ms | 216 ms | 272 ms |
  | `/en/contact` | 232 ms | 208 ms | 256 ms |
  | `/en/projects/sample-platform` | 248 ms | 232 ms | 256 ms |
  | `/vi` | 248 ms | 208 ms | 232 ms |

Feature 003 is no faster than 003A under the same conditions, so 003A adds no measurable latency.
While other work kept the host's load above 5, neither build held 200 ms.

**Quiet-host rerun at `1528f0a`** (load average 3.6 at the start, 6.6 at the end): the harness
passes with no violations.

| Route | Median slowest input | Median LCP | CLS |
| --- | ---: | ---: | ---: |
| `/status` | 0 ms | 532 ms | 0 |
| `/en/dev/design-system`, `/vi/…` | 160 ms, 144 ms | 760 ms, 744 ms | 0 |
| `/en`, `/en/about`, `/en/experience`, `/en/projects` | 152–160 ms | 664–676 ms | 0 |
| `/en/projects/sample-platform`, `/en/resume`, `/en/contact` | 152–160 ms | 652–696 ms | 0 |
| `/vi`, `/vi/about`, `/vi/experience`, `/vi/projects` | 152–184 ms | 676–704 ms | 0 |
| `/vi/projects/sample-platform`, `/vi/resume`, `/vi/contact` | 160–176 ms | 652–680 ms | 0 |

Feature 003's acceptance recorded 144–168 ms on the same routes. The same run measured JS deltas
unchanged (2,164 B, contact 2,893 B) and CSS 4,091 B (+32 B for the masthead fit rule).
Real-user INP remains unmeasured until Insights (009).

## Visual regression (SC-006)

Both suites were regenerated in the pinned container (`.local/003/visual.sh`,
`.local/002/visual.sh`). Every changed image was reviewed by its changed region and size, and the
templates that grew were compared side by side.

- `portfolio-visual`: 64 of 64 match the new references (8 templates × 2 languages × 2 themes ×
  2 widths).
- `design-system-visual` (Feature 002): 25 of 25 match.
- Expected changes: the masthead mark and name, icons, the 44 px icon-only copy button (contact
  pages are 5 px taller), and the brand and icon specimen on the preview (about 1,000 px taller).
- Two regressions found in review and fixed before the references were accepted: icon-bearing
  paragraphs and terms grew each line (up to 63 px per project list), and the compact menu
  button's text touched its border in Vietnamese.

The pinned container sometimes crashes at browser launch or times out under host load. Such tests
were rerun individually and passed. One reference, `resume-vi-dark-1440`, had been captured during
a heavily loaded run: its logo mark differed from every later render by resampling noise (1,314
pixels, all inside the mark). It was recaptured and matches on repeated runs (`eeb93e9`).

After the masthead fit change (`0d2fc8a`), the 32 references at 1,440 px were rechecked without
updating and match; the rule applies only between 1,200 and 1,439 px, which no reference covers.

## Masthead fit with the owner's name

With "Nguyễn Nam Khánh", the desktop masthead fits on one row from 1,200 px (`0d2fc8a`). Between
1,200 and 1,439 px its gaps tighten from 24 to 16 px and the language group hides its decorative
icon; the language names stay visible. Phone layouts and 1,440 px and wider are unchanged. The
narrowest case, English at 1,200 px, has about 11 px to spare. `portfolio-icons.spec.ts` injects
the full name and checks one row and no horizontal scroll at 1,200, 1,280 and 1,439 px in both
languages.

## Gates

| Gate | Result |
| --- | --- |
| Unit tests (`pnpm --filter web test`) | 55 of 55 pass at `1528f0a` |
| `make check` | Full run passes at `1528f0a` (exit 0), including `format:check`. The AI tooling files that failed Prettier earlier are now formatted and committed (`baed167`) |
| Dev e2e | Full suite: 121 passed, 99 skipped (production-only and opt-in suites) at `1b296df`. After the later changes: `portfolio-icons`, `brand`, `portfolio-shell` and `design-system` specs, 38 + 28 tests, all pass |
| Production e2e (`make prod-up`, `make trust`, `make e2e-prod`) | 19 passed, 201 skipped (dev-only suites), over verified TLS at `https://localhost:8443`, at `1b296df` |

## Safeguards

- No backend, database, API contract or infrastructure change. No new dependency besides
  `lucide-react` 1.94.0 (approved, pinned, ISC); the image tool is Next's own `sharp`.
- The logo is the owner-approved A1, copied byte for byte (`sourceSha256` in the brand manifest);
  its geometry is not traced or redrawn.
- Nothing was pushed, merged or deployed. The local CA was exported to `.local/caddy-root.crt` and
  passed explicitly; the host trust store is untouched.

## Pending owner

- TC01: review `apps/web/src/brand/generated/sheet.png` at 16, 32 and 48 px. At 16 px the
  monogram's diagonals merge; FR-005 allows an alternate mark only after this review.
- TC02: SC-001 moderated check.
- TC03: screen-reader pass for SC-007.
