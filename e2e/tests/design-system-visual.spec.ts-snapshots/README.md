# Feature 002 screenshot profile

Run the [visual suite](../design-system-visual.spec.ts) with a production-built
web container in development mode. The page uses native system font stacks. [fonts.conf](fonts.conf) maps the image's
`system-ui`, `sans-serif` and `monospace` to Liberation Sans and Liberation Mono. Use a separate Linux amd64 browser container
on the same Compose edge network. No remote or shared baselines.

- Ubuntu 24.04.5, Playwright 1.66.1, Chromium 161.0.8219.4 revision 1260.
- Image `mcr.microsoft.com/playwright@sha256:6e51ecafc37cbc4a35e851b5610767561f89e7f0de7d2e91032b74a24f854199`.
- Headless Chromium in a fresh process per test. Single process avoids renderer
  fork failures on the local LinuxKit VM. Browser locale en-US, UTC, scale 1.
- Names use language, selected mode, emulated scheme and width. Include 390×844
  and 1440×900 plus three 320×800 views. Freeze motion and hide the caret only
  for screenshots. No masks. Zero allowed pixel differences.

Reproduce from the repository root. Set the Compose project to the one used
for the local stack. The temporary TCP listener preserves the localhost Host
header required by Caddy. It runs inside the disposable comparison container.

```sh
docker run --rm --init --platform linux/amd64 --shm-size=1g \
  --network "${COMPOSE_PROJECT_NAME:-personal002}_edge" \
  -e DESIGN_VISUAL=1 -e APP_ENV=development -e E2E_BASE_URL=http://localhost:8080 \
  -v "$PWD/e2e:/work/e2e" -v "$PWD/node_modules:/work/node_modules:ro" -w /work/e2e \
  -v "$PWD/e2e/tests/design-system-visual.spec.ts-snapshots/fonts.conf:/etc/fonts/local.conf:ro" \
  mcr.microsoft.com/playwright@sha256:6e51ecafc37cbc4a35e851b5610767561f89e7f0de7d2e91032b74a24f854199 \
  sh -c 'node -e "const net=require(\"net\");net.createServer(s=>{const d=net.connect(8080,\"caddy\");s.on(\"error\",()=>d.destroy());d.on(\"error\",()=>s.destroy());s.pipe(d).pipe(s)}).listen(8080)" &
    exec node node_modules/@playwright/test/cli.js test design-system-visual --update-snapshots=none --output=/tmp/check-results'
```

Only generate missing references deliberately, with `--update-snapshots=missing`.
Review every image, commit approved references, then run the comparison twice.
