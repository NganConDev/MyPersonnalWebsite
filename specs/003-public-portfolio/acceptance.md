# Feature 003 — Acceptance evidence

Local evidence only, on fictional fixture content ("Alex Example"). Owner content
(TC01–TC10), D4, the manual screen-reader pass, remote acceptance, GitHub CI and
branch protection stay pending.

## Phase 9 — Accessibility, responsive and visual (T032, T033)

**Accessibility** (`portfolio-a11y`, 23 tests, all pass). These cover all 8 templates
(Home, About, Experience, Projects, case study, Résumé, Contact, 404) in both languages:

- Reflow at 320, 390, 768, 1,024 and 1,440 px, in light and dark.
- axe (WCAG 2.0–2.2 A/AA tags) at 390 and 1,440 px.
- Text and control contrast at rest, on hover and on focus, in both themes.
- 200% text with long Vietnamese strings, forced colors and reduced motion at 320 px.
- A keyboard journey with a visible focus ring on every stop.
- SC-002: the résumé downloads in two activations and Contact opens in one, from
  every page at 390 and 1,440 px.
- A negative probe confirms that contrast, overflow, axe and focus each fail on a
  broken state.

Defects found and fixed:

- The hovered and focused masthead Contact action had blue text on a blue background.
- On phones the résumé took three activations; the footer now links to it.

**Visual** (`portfolio-visual`). 64 references: 8 templates × en, vi × light, dark ×
390, 1,440, on the pinned Playwright container (Chromium 1260 with `fonts.conf`). The
first images were reviewed as contact sheets before acceptance. Comparisons:

- First comparison: 64 of 64 passed, zero differing pixels.
- Second comparison: two tests did not run because the browser failed to launch, the
  known LinuxKit fault recorded in Feature 002. They were not pixel differences.
- Third comparison: 64 of 64 passed, zero differing pixels.
- Feature 002: 25 tests covering 27 references, unchanged.

## Phase 9 — Performance (T034)

**Build.** Production-built web image `sha256:145124ed9b34…` (`NODE_ENV=production`,
`APP_ENV=development`, fixtures render) behind Caddy on `http://localhost:8080`.
Lockfile SHA-256 prefix `12595fe33ef2b5a6`. Host: macOS 13.7.5, Intel Core i5-1038NG7.

**Lighthouse** 13.9.1 (pinned in `e2e`), Chrome 159.0.0.0 (installed), Node 24.24.0:

```sh
node e2e/tests/portfolio-lighthouse.mjs http://localhost:8080
```

- Settings: mobile form factor, simulated throttling (150 ms RTT, 1,638.4 kbps, 4× CPU).
- Runs: cold, a fresh Chrome profile per run, three runs per URL, median reported.
- The budget check rejected an over-budget fixture first (`--self-test`).
- SEO is scored without `is-crawlable`, because non-production pages are `noindex`
  by design (R7). The release gate repeats the run on real content.
- INP cannot be measured in a lab run, so the Feature 002 harness gates it (next
  table). Total Blocking Time is recorded as context only: it is not a constitution
  budget, and on this host it moved between runs. In two full runs, different pages
  crossed 200 ms (`/en/experience`, then `/en`, `/vi/projects` and `/vi/contact`).

The first run found two real Best Practices defects, both fixed:

- A `/favicon.ico` 404 on every page. A neutral `icon.svg` was added.
- `next/image`'s inline `style` attribute violated the nonce CSP on case studies.
  Images now render without it.

| Route | Perf | A11y | BP | SEO | LCP | CLS | TBT (context) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `/en` | 97 | 100 | 100 | 100 | 984 ms | 0 | 204 ms |
| `/en/about` | 99 | 100 | 100 | 100 | 946 ms | 0 | 115 ms |
| `/en/experience` | 99 | 100 | 100 | 100 | 950 ms | 0 | 111 ms |
| `/en/projects` | 99 | 100 | 100 | 100 | 953 ms | 0 | 126 ms |
| `/en/projects/sample-platform` | 99 | 100 | 100 | 100 | 957 ms | 0 | 141 ms |
| `/en/resume` | 99 | 100 | 100 | 100 | 950 ms | 0 | 123 ms |
| `/en/contact` | 99 | 100 | 100 | 100 | 950 ms | 0 | 115 ms |
| `/vi` | 99 | 100 | 100 | 100 | 948 ms | 0 | 139 ms |
| `/vi/about` | 99 | 100 | 100 | 100 | 942 ms | 0 | 125 ms |
| `/vi/experience` | 98 | 100 | 100 | 100 | 949 ms | 0 | 158 ms |
| `/vi/projects` | 96 | 100 | 100 | 100 | 964 ms | 0 | 227 ms |
| `/vi/projects/sample-platform` | 99 | 100 | 100 | 100 | 955 ms | 0 | 135 ms |
| `/vi/resume` | 99 | 100 | 100 | 100 | 952 ms | 0 | 135 ms |
| `/vi/contact` | 94 | 100 | 100 | 100 | 987 ms | 0 | 274 ms |

Every template, in both languages, meets constitution V's Lighthouse budgets:
Performance ≥ 90, Accessibility, Best Practices and SEO ≥ 95, LCP ≤ 2.5 s and
CLS ≤ 0.1.

**Feature 002 harness** (`DESIGN_PERF=1 PW_CHANNEL=chrome pnpm --filter e2e test
design-system-performance`), extended to the public templates. Chrome
159.0.8154.112, 390×844 with touch, 4× CPU, 150 ms RTT, 1.6 Mbps down. Three cold
runs per route; deltas are measured against `/status`.

| Route | JS gzip Δ | CSS gzip Δ | Fonts | Median LCP | Median CLS | Median slowest input |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| `/status` | 0 B | 0 B | 0 | 472 ms | 0 | 0 ms |
| `/en/dev/design-system` | 2,639 B | 3,593 B | 0 | 672 ms | 0 | 152 ms |
| `/vi/dev/design-system` | 2,639 B | 3,593 B | 0 | 752 ms | 0 | 144 ms |
| `/en` | 2,016 B | 3,593 B | 0 | 600 ms | 0 | 160 ms |
| `/en/about` | 2,016 B | 3,593 B | 0 | 608 ms | 0 | 152 ms |
| `/en/experience` | 2,016 B | 3,593 B | 0 | 616 ms | 0 | 152 ms |
| `/en/projects` | 2,016 B | 3,593 B | 0 | 632 ms | 0 | 168 ms |
| `/en/projects/sample-platform` | 2,016 B | 3,593 B | 0 | 636 ms | 0 | 152 ms |
| `/en/resume` | 2,016 B | 3,593 B | 0 | 596 ms | 0 | 144 ms |
| `/en/contact` | 2,573 B | 3,593 B | 0 | 592 ms | 0 | 152 ms |
| `/vi` | 2,016 B | 3,593 B | 0 | 636 ms | 0 | 152 ms |
| `/vi/about` | 2,016 B | 3,593 B | 0 | 636 ms | 0 | 152 ms |
| `/vi/experience` | 2,016 B | 3,593 B | 0 | 628 ms | 0 | 152 ms |
| `/vi/projects` | 2,016 B | 3,593 B | 0 | 640 ms | 0 | 160 ms |
| `/vi/projects/sample-platform` | 2,016 B | 3,593 B | 0 | 676 ms | 0 | 160 ms |
| `/vi/resume` | 2,016 B | 3,593 B | 0 | 640 ms | 0 | 160 ms |
| `/vi/contact` | 2,573 B | 3,593 B | 0 | 656 ms | 0 | 160 ms |

Zero violations. In an earlier run every public template also passed, but the
Feature 002 preview `/en/dev/design-system` reported a median input of 232 ms. The
rerun above measured 152 ms; that page passed in Feature 002, and its Vietnamese
twin measured 152 ms in the same earlier run. This is recorded as host noise, not a
regression.

## Phase 9 — Exclusion and release validation (T035)

**Development and test.** Development mode with fixtures: the full dev e2e suite
passes. Test mode (fixtures only, drafts ignored) is covered by the `load` unit tests.

**Local production** (`make prod-up`, `https://localhost:8443`, CA passed with
`--cacert`; the host trust store is untouched). `make e2e-prod`: 18 passed. Probes:

| Path | Status | Fixture text |
| --- | ---: | ---: |
| `/` | 307 → `/en`, `private, no-store`, `Vary: Cookie` | 0 |
| `/en`, `/vi`, `/en/about`, `/vi/experience`, `/en/projects` | 404 | 0 |
| `/en/projects/sample-platform`, `/vi/resume`, `/en/resume/file`, `/en/contact` | 404 | 0 |
| `/media/fixtures/assets/architecture.svg` | 404 | 0 |
| `/status`, `/en/dev/design-system`, `/dev/design-system`, `/nope` | 404 | 0 |
| `/robots.txt` | 200, `Disallow: /` (no `SITE_URL`) | 0 |
| `/sitemap.xml` | 200, empty `urlset` | 0 |

**`make release-check`** fails before building, naming owner inputs only:

- rule 6 profile: a profile is required
- rule 6 contact: a contact channel is required
- rule 6 `SITE_URL`: SITE_URL must be the https origin of the production site

The online link check resolved 0 links, and tracked files (rule 7) had 0 errors.

**Release dry run.** This ran in a scratch git worktree, since removed, with a
synthetic approved, non-fixture published set and `SITE_URL=https://example.test`.
None of it was committed. The `CONTENT_RELEASE=1` image built and passed its
in-image content check.

The first artifact scan found two traces: the fixture trace glob was serialized
into `required-server-files.json` and `server.js`. Fixed: release builds no longer
name the fixture folder. The rescan was clean. In the release image the runtime
`fixtures/index.ts` is the `null` stub, and the fixture assets are absent.

## Phase 10 — Final technical acceptance (T036, T037)

Final revision, the commit containing this section. Runs on fixture content:

- `make check` passes: Rust format, clippy and tests, the sqlx offline check, web lint,
  typechecks, and unit tests (12 API client, 44 web, 26 scripts).
- The development browser suite passes 108 tests. The 99 skipped are production-only
  or the gated visual and performance suites.
  - In the first full pass, `degraded` and the `design-system` outage test failed
    because `COMPOSE_PROJECT_NAME` was missing from the shell. With it set, both pass.
  - One run made right after a container restart had two failures. They passed on
    rerun, and the activation test passed 12 of 12 under parallel stress.
- `make e2e-prod` passes 18 tests, and the production probes show no fixture text.
- Visual: 64 of 64 portfolio references and Feature 002's 25 tests (27 references)
  pass with zero differing pixels.

### Scenario evidence

| Scenario | Evidence |
| --- | --- |
| US1.1 Name, role and positioning in the resolved language, no placeholders | `portfolio-home` first screen at 390 px, placeholder scan; `portfolio-routing` root redirect by cookie |
| US1.2 Featured work, experience summary, contact in order | `portfolio-home` block order and the closing contact region |
| US1.3 Link preview with localized title, description and share image | `seo.test.ts` (Open Graph and Twitter; a share image becomes `og:image` with a large card); `portfolio-seo` head checks. A real share image is owner input (TC09) |
| US2.1 Featured projects first | `portfolio-projects` ordering |
| US2.2 Case study sections | `portfolio-projects` full and short case studies |
| US2.3 No case study, no detail link | `portfolio-projects` list and 404 |
| US2.4 Media with alt text and dimensions, no layout shift | `portfolio-projects` image attributes, decode and CLS < 0.01; `/media` allow-list and headers |
| US3.1 Roles in reverse chronological order with details | `portfolio-experience` |
| US3.2 Education | `portfolio-experience` `#education` |
| US3.3 Skills grouped, linked to evidence, no ratings | `portfolio-home` About test; `portfolio-experience` evidence landing |
| US3.4 View and download the résumé | `portfolio-resume` headers, inline and attachment; `resume.test.ts` filenames |
| US3.5 One-language résumé labeled as a fallback | `portfolio-resume` Vietnamese fallback and `hreflang` |
| US4.1 Contact on every page | `portfolio-contact` masthead check; `portfolio-a11y` one activation from every page |
| US4.2 Channel and response time | `portfolio-contact` |
| US4.3 Verified social links only | `portfolio-contact`; `seo.test.ts` (`sameAs` drops unverified links) |
| US4.4 Copyable address with confirmation | `portfolio-contact` copy and status region; works without JavaScript |
| US5.1 Language switch keeps the equivalent route | `portfolio-shell` (route, query and fragment kept, choice saved) |
| US5.2 Untranslated content omitted, not machine-translated | `validate.test.ts` and `load.test.ts` (`omit`, localization rules) |
| US5.3 Language, alternates and canonical declared | `portfolio-seo`; `seo.test.ts` |
| US6.1 Sitemap of every public page in both languages | `seo.test.ts`; `portfolio-seo` (production: empty) |
| US6.2 Unique localized title and description | `portfolio-seo` uniqueness across templates |
| US6.3 Localized 404 | `portfolio-routing`, `portfolio-shell`, `portfolio-seo` |

### Success criteria

| Criterion | Status |
| --- | --- |
| SC-001 Name, role and contact within 5 s at 390 px | Technical support verified (first-screen test). **Pending owner**: the moderated test with real content (TC10) |
| SC-002 Résumé in two activations, contact in one | **Met**: `portfolio-a11y`, every page at 390 and 1,440 px |
| SC-003 Lighthouse and Core Web Vitals budgets | **Met on fixtures** (Phase 9 tables). **Pending owner**: rerun on real content at the release gate |
| SC-004 WCAG 2.2 AA automated, keyboard and reflow | **Met**: `portfolio-a11y` and axe in every portfolio suite. **Pending**: the manual screen-reader pass per template |
| SC-005 Published facts trace to verified entries; bad builds fail | **Met** for the mechanism: release-mode check, production `publishable()` filtering, release dry run and scan. No owner content exists yet |
| SC-006 Sitemap, canonical, alternates and share metadata; nothing private discoverable | **Met** on fixtures and in local production (robots, sitemap, 404s). Canonical URLs on `SITE_URL` are verified at the release gate |

### Still pending

- Owner content TC01–TC10, D4 (displayed name), `SITE_URL`, and a passing
  `make release-check`.
- Manual screen-reader pass per template (SC-004) and the moderated SC-001 check.
- Carried forward from Feature 002: T032 (manual screen-reader checks), remote
  acceptance, GitHub-hosted CI and branch protection on `main`.
- Nothing has been pushed, merged or deployed.
