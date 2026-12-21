# Feature 002 — Local validation after implementation

**Planned checks only.** Use the [foundation prerequisites](../001-platform-foundation/quickstart.md),
the pinned Node version and a separate local Compose project. Run from the
repository root. The proposed `design-system` test files will arrive with the
implementation. These steps exercise local environments only.

## 1. Existing gates and unit checks

```sh
corepack pnpm install --frozen-lockfile
make env
make up-deps
make check
make down
```

Expect all existing gates to pass. For focused work use
`corepack pnpm --filter web test`, `corepack pnpm --filter web lint` and
`corepack pnpm -r typecheck`. The web test script discovers `src/*.test.ts`.
Cover the [preference model](data-model.md), invalid input, redirect destinations,
translation parity, semantic role coverage and computed contrast thresholds.

## 2. Development and browser coverage

```sh
APP_ENV=development make up
docker compose --env-file .env -f infra/compose.yaml exec -T web printenv NODE_ENV APP_ENV
APP_ENV=development make e2e
```

Require `production` then `development` from the live web container. The ordinary
HTTP suite defaults to development when the runner's `APP_ENV` is unset, matching
the existing workflow. Require the expected 307 entry and both localized 200s
before positive tests. A 404 fails this preflight. Never infer the environment
from an unavailable preview or skip on that basis. Test mode requires an explicit
runner setting. The existing HTTPS suite always expects denial.

Open [the preview](http://localhost:8080/dev/design-system). Use the existing
`PW_CHANNEL=chrome` option if the host needs it. The tests below extend the
existing suite. Use fresh contexts for first-visit checks and the same browser
profile for return visits. Keep the original status and degraded-state checks.

| Specification coverage | Exercise and required evidence |
| --- | --- |
| Story 1, scenarios 1–4 | Navigate, skip, select and return using keyboard and touch. Resize with focus inside the open menu. Verify headings, tab order, Escape, current link and focus after each transition. |
| Story 2, scenarios 1–6 | Visit both explicit links and the unqualified entry. Save, conflict, corrupt and block the locale cookie. Switch with repeated query parameters and a fragment. Reload and use Back. Check first HTML, alternatives, titles, assistive names and identical dictionary keys. |
| Story 3, scenarios 1–4 | Exercise each mode against light and dark devices. Change device live, navigate between languages, reload and restore history. Check missing, invalid and blocked cookies. Record a cold navigation and reload with delayed scripts. Compare the initial response attribute, initial CSS palette and captured frames through hydration. |
| Story 4, scenarios 1–2 and 4 | Compare examples with shell controls, inspect actual role values, repeat with reduced motion and forced colors, and exercise the contrast matrix below. Stop only the isolated stack's API through the existing Compose helper, confirm both previews still work, and restore it in a finally block with readiness verified. |
| Story 4, scenario 3 | Verify every denied route and response mode in step 3, including attempts with preference cookies. |

Run both locales and palettes at the five [SC-002 widths](spec.md), including
a touch-enabled narrow context. Check overflow, 200% text, missing fonts and
a long Vietnamese heading. Run axe with both menu states where applicable.
Record a manual keyboard pass and screen-reader journeys on mobile and desktop
with browser, operating system, speech language and assistive technology version.
Verify meaningful alternative text for any nondecorative images.

For each interactive component force actual hover, press, focus, selection,
expanded and combined states. Check computed foreground, background, borders and
offset ring colors against SC-004. Review disabled and feedback examples. Use
visual review for visited links and any forced-color behavior the browser masks.
Save the state matrix and unrounded pass/fail results. Fail on console CSP
violations, external font requests or hydration warnings.

Inspect stored attributes, path and expiry at selection, reload and after expiry.
Test the [cookie policy](data-model.md) with HTTPS, loopback HTTP, invalid values
and denied writes. Retain only redacted evidence. Verify initial HTML with
scripts held, first painted pixels, then the frame sequence as scripts resume.
Compare root mode, computed palette and visible indicator through hydration,
after device changes in both directions and on Back. Fail any wrong frame.

### Deterministic visual evidence

On the development stack use the lockfile Chromium revision, a fixed Linux
image digest and architecture, headless mode, 1× scale, UTC, fixed browser
locale `en-US`, the pinned fontconfig in the snapshot folder, fresh profiles and no Chrome channel override.
Record those inputs in the baseline manifest. After font readiness, stable
layout and a verified palette, disable animations and hide the caret for
screenshots only. Compare the full page without masking content.

```sh
APP_ENV=development DESIGN_VISUAL=1 corepack pnpm --filter e2e test design-system-visual
```

Require 24 named baseline images covering both languages × Light, Dark and
System × both device schemes × 390×844 and 1440×900. Keep mode and device in
each name even if two images look alike. Add 320 px reflow, focused control and
open compact menu captures. Review first-run images before accepting them.
Require zero differing pixels on the matched host. Pair each changed baseline
with a reviewed diff. Missing or mismatched baselines leave acceptance pending.
Keep functional and axe checks in ordinary runs. Capture first-paint and motion
evidence separately with animations enabled.

### Production-build baseline and type evidence

Use the same standalone `next build` image from step 2, with development access
through Caddy. Never enable previews in production. Record commit, image ID,
toolchain, lockfile, OS and browser revision. Compare each preview
against the unchanged `/` status page from this image. Confirm no showcase assets
are loaded on `/` and retain its absolute sizes so baseline growth is visible.

Use Chromium at 390×844, scale 1, CPU slowdown 4×, RTT 150 ms, 1.6 Mbps down
and 750 kbps up. Run three cold contexts per route and one warm reload, with
a healthy idle stack and no parallel workers. Collect through network idle
plus two seconds before scripted menu and appearance interactions. For each
route record the median LCP, CLS and slowest interaction per run. Apply the
[budgets](plan.md) to each locale's medians and worst cold asset total.
Use lab interaction timing only as a diagnostic for future field INP.

Count each initial script and stylesheet URL once. Gzip decoded bodies at level
9 with the pinned Node runtime. Subtract the matching root totals and report
absolute and incremental bytes. Confirm zero font requests and font preloads.

Inspect rendered system faces, clipping and mark placement at every used weight
in NFC and NFD. Reject per-letter fallback or budget overruns.

## 3. Test and production exclusion

```sh
make down
APP_ENV=test make up
APP_ENV=test corepack pnpm --filter e2e test design-system-gate
make down
make prod-up
make trust
make e2e-prod
# Isolated HTTPS browser pass: verify the leaf against the exported root, then trust only its key.
LEAF=$(echo | openssl s_client -connect localhost:8443 -servername localhost \
  -CAfile .local/caddy-root.crt -verify_return_error 2>/dev/null \
  | openssl x509 -pubkey -noout | openssl pkey -pubin -outform der \
  | openssl dgst -sha256 -binary | base64)
(cd e2e && DS_TRUSTED_BROWSER=$LEAF E2E_BASE_URL=https://localhost:8443 \
  NODE_EXTRA_CA_CERTS=../.local/caddy-root.crt corepack pnpm exec playwright test design-system-gate)
make down
```

Use the [route matrix](contracts/README.md). Test mode uses HTTP, so the request
suite must also check the explicit test environment. Production uses the existing
trusted local CA with TLS verification. Disable automatic redirects when inspecting
the unqualified address. Assert exact 404 responses and no preview content for
GET, HEAD, server-component navigation and prefetch requests with each of
`purpose: prefetch` and `next-router-prefetch: 1`. Exercise browser-initiated
navigation from the current document in all environments with a test-only link
injected by the runner. Check the final status and body after client navigation
and Back/Forward. Never add a production link. Use an isolated browser profile
trusting the exported Caddy CA for the HTTPS browser pass. Keep the host trust
store untouched. Record that pass separately from request-only production tests.
Check unknown locales, query
strings, discovery files, response headers and nonce handling. Confirm no preview
fonts, examples or links load on the status or production error pages. Retain
the existing production live, ready, root and HTTPS checks.

Record commands, actual outputs, screenshots, measured sizes and remaining gaps
with the feature. Exclude cookie values and sensitive traces. Remote CI and
branch protection are outside this run.
