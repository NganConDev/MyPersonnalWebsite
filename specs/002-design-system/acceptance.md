# Feature 002 — Acceptance evidence

Local evidence only. Remote acceptance, CI enforcement and branch protection stay
deferred.

## Phase 8 — Production-build budgets (T035, T036)

**Build.** Standalone `next build` (Next 16.5.3, React 19.3.1) web image
`sha256:976754cb61fc…`, tagged `platform-web:b480bf4-ocean`. It was built from
the working tree whose application code was committed unchanged as `9ed545d`. It
runs with `NODE_ENV=production` and `APP_ENV=development` behind Caddy on
`http://localhost:8080`. Lockfile SHA-256 prefix `687e02863483702e`.

**Measurement.** `DESIGN_PERF=1 PW_CHANNEL=chrome pnpm --filter e2e test
design-system-performance`, run on macOS 13.7.5, Chrome 159.0.8154.112 and Node
24.24.0. The profile is 390×844 with touch, CPU 4× slowdown, 150 ms RTT, 1.6 Mbps
down and 750 kbps up. Three cold contexts per route plus one warm reload. Assets
were collected through network idle plus 2 s, followed by a scripted menu and
appearance change.

The pinned Chromium 161 container crashes when Playwright launches a normal
multi-process browser (LinuxKit renderer-fork fault, three attempts). Its
single-process workaround would not represent real timing. The budget comparison
itself was validated against an over-budget fixture in the same spec.

| Route | JS gzip | CSS gzip | Fonts (requests + preloads) | Median LCP | Median CLS | Median slowest input | Cold transfer | Warm transfer |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `/` (foundation) | 136,545 B | 2,178 B | 0 | 488 ms | 0 | — | 146,616 B | 3,761 B |
| `/en/dev/design-system` | 138,857 B | 5,332 B | 0 | 688 ms | 0 | 152 ms | 156,493 B | 7,492 B |
| `/vi/dev/design-system` | 138,857 B | 5,332 B | 0 | 700 ms | 0 | 168 ms | 157,034 B | 8,045 B |

| Budget | Limit | Result |
| --- | ---: | ---: |
| Additional JavaScript | 15 KiB | +2,312 B, pass |
| Additional CSS | 10 KiB | +3,154 B, pass |
| Font requests and preloads | 0 | 0, pass |
| CLS | 0.1 | 0, pass |
| LCP | 2.5 s | 0.70 s, pass |
| Lab input response | 200 ms | 168 ms, pass |

The foundation page loads no showcase assets. Its absolute sizes above are the
comparison baseline. Field INP stays unmeasured until public traffic exists.

### Rerun on the final development build (T037, T038)

Image `platform-web:1158e5e-t038` adds the history fix below. It adds 12 B of
gzip JS. Across four budget runs the per-run slowest input ranged from 144 to
176 ms, apart from one 208 ms median on the English preview in a single run. The
next two consecutive runs passed every budget. Treat lab input timing as a
diagnostic, as the plan states. Zero font requests and preloads held on every
run. Each type specimen renders from one platform face
(`interactive pairs and Vietnamese glyphs`). All 27 visual baselines matched
with zero differing pixels.

**Defect found and fixed.** After Back or Forward, the page rendered the correct
saved appearance, but Chrome's form-state restoration re-checked the radio
selected before leaving. `no-store` rules out the back/forward cache, so every
history step re-renders. The radios now opt out with `autocomplete="off"`.
Regression test: `history and cookie expiry keep the current appearance`, which
also proves that an expired cookie falls back to System.

## Phase 8 — Exclusion in test and production (T039)

All denial checks use the same web image as development, built from `8acc78b`
with `NODE_ENV=production`.

| Environment | Command | Result |
| --- | --- | --- |
| Development | `pnpm --filter e2e test design-system-gate` | 6 passed |
| Test (`APP_ENV=test make up`) | `APP_ENV=test … design-system-gate` | 5 passed, 1 skipped (development-only cookie test) |
| Production requests (`make prod-up`, `make trust`) | `make e2e-prod` | 10 passed, 50 skipped (development-only suites) |
| Production browser (isolated HTTPS trust) | quickstart step 3 | 1 passed |

In test mode `/` and both health checks return 200. `/dev/design-system` and the
localized previews return 404. Every environment checked GET, HEAD, RSC,
`purpose: prefetch` and `next-router-prefetch: 1`. The checks also covered
injected browser navigation with Back and Forward, unknown locales, query
strings, discovery files, an unchanged CSP and security headers with a fresh
nonce, no caching and no preview content in any denial. The foundation suites
(smoke, a11y, headers, degraded) still pass in development and production.

## Phase 9 — Final local gates (T041)

Final revision: the web image is `platform-web:882285d`, and the documentation
commit follows it.

- `make check` on `make up-deps` passes every gate. That covers Prettier, Rust
  format and clippy, all backend tests, the sqlx check, web lint, typecheck,
  api-client and web unit tests, the contract check, cargo-deny and pnpm audit
  ("No known vulnerabilities"), the secrets scan ("no leaks found"), CI lint, and
  the Compose and web environment checks.
- The full browser suite on the development stack shows 29 passed and 31 skipped.
  The skips are production-only, pinned-visual and explicit-measurement runs.
- The visual comparison on the pinned image matched all 27 references with zero
  differing pixels.
- The diff against `main` touches only `apps/web`, `e2e`, `DESIGN.md`, `README.md`
  and `specs/002-design-system`. The backend, database, API contracts,
  infrastructure and workflows are unchanged.

## Owner's manual UI review (2026-12-21)

The owner reviewed the rendered preview by hand and gave two rounds of visual
feedback:

1. The forest-green, serif direction looked too AI-generated. The owner asked for a
   familiar, bright direction: Bright Ocean Blue with native system type (T043).
2. On the refined preview, the owner asked to remove decorative section numbers,
   badges, labels and filler while keeping every control (T044).

The owner reported no screen-reader, focus-order, visited-link, forced-color or
alt-text results. T032 and the screen-reader part of SC-004 stay pending.

## Final polish (T044)

- Removed the decorative `01 / 02 / 03` numbering and the margin column that only
  held it. Section headings, the page title and the masthead now share one left edge.
- Specimen role labels use secondary text instead of the accent, which is now
  reserved for links, the current state and the primary action.
- Kept all navigation, preferences, examples and the keyboard, motion and
  disabled-state guidance (FR-010).
- Reran on image `platform-web:polish`:
  - Web unit tests: 8 passed.
  - Accessibility, reflow, locale, theme and gate suites: 25 passed.
  - Test mode: 5 passed, 1 skipped.
  - Production requests: 10 passed.
  - Production gate with the isolated HTTPS browser: 5 passed.
- Reviewed and regenerated all 27 visual references. Two consecutive comparisons
  matched every reference with zero differing pixels.
- The performance evidence above predates this CSS-only removal and is kept as
  recorded, including the 208 ms outlier and the browser limitation.

## Traceability (T042)

| Scenario or criterion | Evidence | Status |
| --- | --- | --- |
| US1.1–US1.4 skip link, sections, compact menu, return link | `design-system.spec.ts` `skip, section, return, menu focus and resize`, `target size, stable menu…` | Pass |
| US2.1, US2.4, US2.5 first display, unqualified entry, explicit routes | `design-system.spec.ts` `locales render before script…`, `choice persists without overriding direct routes…`; `design-system-gate.spec.ts` eligibility (307 entry) | Pass |
| US2.2, US2.3 equivalent section and preferences in the menu | `design-system.spec.ts` `choice persists…`, `target size, stable menu and synchronized palette controls` | Pass |
| US2.6 unavailable storage | `design-system.spec.ts` `language links survive unavailable storage` | Pass |
| US3.1–US3.3 first frame, live device changes, return to System | `design-system.spec.ts` `first paint, hydration and live choices` (light and dark), `history and cookie expiry…` | Pass |
| US3.4 storage denied | `design-system.spec.ts` `storage failure leaves appearance usable on the page` | Pass |
| US4.1 inspect the specimen | `design-system.spec.ts` `showcase inventory tracks real roles and survives an API outage` | Pass |
| US4.2 reduced motion | `design-system.spec.ts` `forced colors, long content, enlarged text and blocked fonts` | Pass |
| US4.3 denial outside development | `design-system-gate.spec.ts` in development, test and production, including the HTTPS browser pass | Pass |
| US4.4 every component state in both palettes | `design-system.spec.ts` `interactive pairs and Vietnamese glyphs` (light and dark), `primitives have usable states…` | Pass |
| SC-001 inventory labeled and complete | `design-system.spec.ts` inventory test with 18 roles; the web unit test checks role parity with DESIGN.md | Pass |
| SC-002 reflow at 320–1,440 px in both languages and modes (rerun after T044) | `design-system.spec.ts` `bilingual reflow` (4 combinations), 200% text and long strings; `design-system-visual.spec.ts` 27 references | Pass |
| SC-003 appearance in all modes from both device settings | `design-system.spec.ts` first-paint tests and the history and expiry test | Pass |
| SC-004 keyboard and screen reader, contrast | Keyboard, axe and contrast-state tests pass | **Partial** — the manual screen-reader pass (T032) is pending |
| SC-005 development only, noindex, production unchanged | `design-system-gate.spec.ts` all environments; `design-system-performance.spec.ts` budgets; foundation suites pass | Pass |

## Pending

- **T032** — manual screen-reader, focus order, visited link, motion, forced-color,
  alt text and Vietnamese rendering checks on mobile and desktop need the owner.
  Automated equivalents pass in `e2e/tests/design-system.spec.ts`.
- **Remote acceptance, CI enforcement and branch protection** — deferred by the
  owner. Nothing was pushed.
- **Pinned-browser timing** — repeat the budget run on the pinned Chromium once a
  host can launch it multi-process.
