# Workspace screenshot references (Feature 004 T087)

These references use the [Feature 002 screenshot profile](../design-system-visual.spec.ts-snapshots/README.md):

- the same pinned amd64 Playwright image, Chromium 161.0.8219.4 revision 1260 and `fonts.conf`;
- locale en-US, UTC, scale 1;
- threshold 0 and zero allowed pixel differences.

There are 56 references: 7 pages × EN/VI × Light/Dark × 390/1440.

The workspace suite differs from the Feature 002 profile in these ways:

- **Live times are masked.** Session and health times change on every request. Each one is
  masked inside a fixed-width box, using screenshot-only CSS
  ([workspace-visual.css](../workspace-visual.css)). That CSS goes in as a constructed stylesheet,
  because the page's CSP refuses inline `<style>` and so silently refuses Playwright's `stylePath`.
  Event and account dates are pinned by setup, so they read "3 days ago".
- **One forced full repaint before each capture (D-087-5).** The first raster after load
  anti-aliased rounded card borders differently between launches. The difference was 1–3 levels.
- **The brand mark is checked functionally as well.** It must be the 1x file at its native size
  (D-087-4).

## Two passes

1. **Setup**, on the host, against the isolated stack. This step resets the e2e owner, signs in
   twice and pins the dates. It saves `e2e/test-results/workspace-visual-state.json`.

   ```sh
   cd e2e && COMPOSE_PROJECT_NAME=personal004t E2E_OWNER_RESET=1 WORKSPACE_VISUAL_SETUP=1 \
     E2E_BASE_URL=http://localhost:8082 PW_CHANNEL=chrome pnpm exec playwright test workspace-visual
   ```

2. **Comparison**, in the pinned container on the stack's edge network. Use the command from the
   Feature 002 README with these changes:
   - network `personal004t_edge`;
   - `-e WORKSPACE_VISUAL=1 -e E2E_BASE_URL=http://localhost:8082`;
   - the TCP listener forwards 8082 to `caddy:8082`;
   - spec `workspace-visual`.

**Start the comparison within 1 hour of setup.** The saved session ends after 1 hour idle, and
every pass renews it. After that, every signed-in page redirects to sign-in. The pinned dates read
"3 days ago" for 12 hours.

Generate missing references only on purpose, with `--update-snapshots=missing`. Review every
image, then run the comparison twice with `--update-snapshots=none`. Chromium can segfault when it
launches on the LinuxKit VM. Retry the run: that is not a rendering failure.
