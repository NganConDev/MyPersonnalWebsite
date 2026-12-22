# Feature 003 — Validation guide

Environment setup follows [Feature 002 quickstart](../002-design-system/quickstart.md)
steps 1–3: Node 24, `PW_CHANNEL=chrome` on macOS 13, Compose project and pinned
visual container.

## 1. Gates

```sh
make check                                       # includes content:check in fixture-aware mode
corepack pnpm --filter web content:check --release   # must FAIL until owner content is approved
```

The release check must report each missing owner input by name, and nothing else.

## 2. Development journeys (fixtures)

```sh
APP_ENV=development make up
corepack pnpm --filter e2e test portfolio
```

Covers [spec](spec.md) stories 1–6 against fixtures and the [route contract](contracts/routes.md):

- redirect headers
- cross-user cookie probe
- equivalent-route language switching
- résumé view and download headers
- axe on every template
- reflow from 320 to 1,440 px, 200% text, forced colors and reduced motion
- no-JS rendering
- localized 404

## 3. Foundation regression

```sh
corepack pnpm --filter e2e test smoke a11y degraded headers design-system
```

`/status` replaces `/` in the foundation suites. `/` must redirect in every
environment. Health endpoints must be unchanged.

## 4. Visual baselines

Use the pinned container command from the
[snapshot README](../../e2e/tests/design-system-visual.spec.ts-snapshots/README.md),
with `portfolio-visual` in place of `design-system-visual`. References are stored in
`e2e/tests/portfolio-visual.spec.ts-snapshots/`. There are 64 references: 8 templates × en, vi × light, dark
× 390, 1,440. Review the first images, then compare twice with zero differing
pixels. The Feature 002 suite's 27 references must still match.

## 5. Performance

Run the Feature 002 harness (`DESIGN_PERF=1`) on the public templates, and
Lighthouse ([R10](research.md#r10-lighthouse-budgets)) on the production image with
development access. Apply constitution V to every template in both languages.
Record environment limitations exactly, as Feature 002 did.

```sh
DESIGN_PERF=1 PW_CHANNEL=chrome corepack pnpm --filter e2e test design-system-performance
node e2e/tests/portfolio-lighthouse.mjs --self-test           # budget check rejects a bad fixture
node e2e/tests/portfolio-lighthouse.mjs http://localhost:8080  # writes e2e/test-results/lighthouse/
```

Lighthouse scores SEO without `is-crawlable`, because non-production pages are `noindex`.
INP is gated by the harness; Lighthouse records Total Blocking Time as context only.

## 6. Test and production exclusion

Follow Feature 002 step 3. Before owner content is published, local production
mode must show:

- every public page returns 404, and no fixture or draft text appears in any response
- the sitemap is empty
- robots rules match the [contract](contracts/routes.md)
- `/` still redirects with private, no-store headers
- `/status` and the preview return 404
- the foundation production suites pass

This is local production verification only. It proves that nothing unapproved is
exposed, not that the site is ready. Pass the exported CA explicitly
(`curl --cacert .local/caddy-root.crt`) and never install it into the host trust store.

## 6b. Release validation

`make release-check` must fail until every owner input is approved, D4 is confirmed
and `SITE_URL` is set. It must name each missing input. Its artifact scan must find
no fixture or draft traces in a `CONTENT_RELEASE=1` image. Canonical,
alternate and sitemap checks on real content belong to the release gate.

## 7. Release gate (owner)

1. Track C content is approved and D4 is confirmed.
2. `SITE_URL` is set.
3. The release content check passes.
4. Lighthouse passes on real content.
5. The manual screen-reader pass covers each template.
6. Remote CI and branch protection remain separate, deferred items.
