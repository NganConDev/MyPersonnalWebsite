# Quickstart: Brand and Icons

Prerequisites: the same as Feature 003 (`specs/003-public-portfolio/quickstart.md`). Use Node 24,
`PW_CHANNEL=chrome` and `COMPOSE_PROJECT_NAME=personal002`.

## Track I: icons (no A1 needed)

1. `make check` must pass. The new unit tests cover the inventory against DESIGN.md and the
   locales, and the lint rule restricting `lucide-react` imports.
2. Rebuild the web image, then run the portfolio suites and `design-system.spec`. Expect 0 axe
   violations at 320, 390 and 1,440 px, and the SC-002 activation counts unchanged.
3. Visual: run `sh .local/003/visual.sh none <out> "" portfolio-visual` and
   `sh .local/002/visual.sh none <out>`. Review every diff before updating the references.
4. Performance:
   - run `DESIGN_PERF=1` with the harness. Record the JS delta (≤ 5 KB gzip over the 003
     baseline) and the *lab interaction latency* (≤ 200 ms);
   - run Lighthouse on all public templates (budgets from SC-004);
   - write "field INP: not measured (009)" in the results.
5. Bundle check: search the client chunks for Lucide icon names. Only the inventory's names may
   appear.

## Track B: brand

1. Run `node apps/web/scripts/brand.mjs`. This regenerates the variants, and also checks
   fidelity (SC-005) and dark-mode contrast.
2. Open `apps/web/src/brand/generated/sheet.png` and have the owner judge legibility at 16, 32 and
   48 px.
3. Run `brand.spec.ts` and the visual suites, reviewing every diff.

## Expected results

All suites pass. Reviewed visual references are committed, the budgets hold, and the release
check fails only on owner items: A1 approval and the Feature 003 TC items.
