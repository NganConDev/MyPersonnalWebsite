/**
 * Opt-in global setup: `E2E_SEED_FIXTURES=1` resets the content and seeds the 005 fixtures into
 * the isolated stack once per run (tests/content-support.ts). Without it (the default, and always
 * inside the pinned visual container, which has no Docker) nothing happens.
 *
 * Public responses carry `Cache-Control: public, max-age=30`, so the public site may show the
 * previous content for up to 30 s after a reset (backend-005 review). Setup waits until a fixture
 * page answers 200 before any spec runs.
 */
import { seedFixtures } from './tests/content-support.ts';

const SENTINEL = '/en/projects/sample-platform';

async function waitForPublicFixtures(baseURL: string, timeoutMs = 90_000) {
  const started = Date.now();
  let last = 0;
  while (Date.now() - started < timeoutMs) {
    last = (await fetch(new URL(SENTINEL, baseURL), { redirect: 'manual' })).status;
    if (last === 200) return Date.now() - started;
    await new Promise((r) => setTimeout(r, 2_000));
  }
  throw new Error(`seeded fixtures not public: ${SENTINEL} answered ${last} after ${timeoutMs} ms`);
}

export default async function globalSetup() {
  if (process.env.E2E_SEED_FIXTURES !== '1') return;
  const r = seedFixtures();
  console.log(`seeded fixtures into ${r.project}\n${r.exportSummary}\n${r.importSummary}`);
  const ms = await waitForPublicFixtures(process.env.E2E_BASE_URL ?? 'http://localhost:8080');
  console.log(`public site shows the fixtures after ${ms} ms`);
}
