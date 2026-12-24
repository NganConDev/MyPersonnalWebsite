import { defineConfig, devices } from '@playwright/test';

/**
 * Stack tests against a running stack (make up / make prod-up).
 * TLS verification is never disabled: production mode trusts Caddy's local CA through
 * NODE_EXTRA_CA_CERTS (make trust), and browser tests run only against the HTTP dev stack.
 */
const baseURL = process.env.E2E_BASE_URL ?? 'http://localhost:8080';

export default defineConfig({
  testDir: './tests',
  // 005: E2E_SEED_FIXTURES=1 imports the fixtures into the isolated stack first (no-op otherwise).
  globalSetup: './global-setup.ts',
  fullyParallel: false,
  workers: 1,
  forbidOnly: !!process.env.CI,
  retries: 0,
  reporter: process.env.CI ? [['list'], ['html', { open: 'never' }]] : 'list',
  use: { baseURL, trace: 'retain-on-failure' },
  // Bundled Chromium (CI/Linux). Locally, PW_CHANNEL=chrome uses an installed Chrome where the
  // bundled browser is unsupported (e.g. macOS 13).
  projects: [
    {
      name: 'chromium',
      use: {
        ...devices['Desktop Chrome'],
        channel: process.env.PW_CHANNEL || undefined,
        // Isolated HTTPS pass: trust one key (base64 SHA-256 SPKI of Caddy's leaf, verified against
        // the exported root first) for this launch only. The host trust store stays untouched.
        launchOptions: process.env.DS_TRUSTED_BROWSER
          ? { args: [`--ignore-certificate-errors-spki-list=${process.env.DS_TRUSTED_BROWSER}`] }
          : undefined,
      },
    },
  ],
});
