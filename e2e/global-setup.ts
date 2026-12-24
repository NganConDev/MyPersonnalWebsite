/**
 * Opt-in global setup: `E2E_SEED_FIXTURES=1` seeds the 005 fixtures into the isolated stack once
 * per run (tests/content-support.ts). Without it (the default, and always inside the pinned
 * visual container, which has no Docker) nothing happens.
 */
import { seedFixtures } from './tests/content-support.ts';

export default function globalSetup() {
  if (process.env.E2E_SEED_FIXTURES !== '1') return;
  const r = seedFixtures();
  console.log(`seeded fixtures into ${r.project}\n${r.exportSummary}\n${r.importSummary}`);
}
