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

## Pending

- **T032** — manual screen-reader, focus order, visited link, motion, forced-color,
  alt text and Vietnamese rendering checks on mobile and desktop need the owner.
  Automated equivalents pass in `e2e/tests/design-system.spec.ts`.
- **Pinned-browser timing** — repeat the budget run on the pinned Chromium once a
  host can launch it multi-process.
