/**
 * Opt-in global setup: `E2E_SEED_FIXTURES=1` resets the content and seeds the 005 fixtures into
 * the isolated stack once per run (tests/content-support.ts). Without it (the default, and always
 * inside the pinned visual container, which has no Docker) nothing happens.
 *
 * Public responses carry `Cache-Control: public, max-age=30`, so the public site may show the
 * previous content for up to 30 s after a reset (backend-005 review). Setup waits until a fixture
 * page answers 200 before any spec runs.
 *
 * That project page reads fresh, but the portfolio data behind the masthead and the other pages
 * uses the 30 s data cache (REVALIDATE_SECONDS): on a fresh stack something may have cached it
 * while the database was still empty. So setup also waits until /en/about and /vi/about show the
 * fixture owner's name in the masthead.
 *
 * The fixture data lives outside e2e/, which the pinned visual container does not mount, so it is
 * loaded only when seeding is on.
 */
import { seedFixtures } from './tests/content-support.ts';

const SENTINEL = '/en/projects/sample-platform';
const escapeHtml = (s: string) =>
  s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');
/** Portfolio-backed pages and the fixture owner's name each must show in the masthead. */
async function portfolioPages() {
  const { fixtures } = await import('../apps/web/src/content/fixtures/index.ts');
  return (['en', 'vi'] as const).map((lang) => {
    const name = fixtures.profile?.name[lang];
    if (!name) throw new Error(`the fixture profile has no ${lang} name`);
    return { path: `/${lang}/about`, name };
  });
}

/** True when the page answers 200 and its <header> carries the owner's name. */
async function showsOwner(baseURL: string, path: string, name: string) {
  const r = await fetch(new URL(path, baseURL), { redirect: 'manual' });
  if (r.status !== 200) return `${path} answered ${r.status}`;
  const header = /<header[\s\S]*?<\/header>/.exec(await r.text())?.[0] ?? '';
  return header.includes(escapeHtml(name)) ? null : `${path} masthead lacks "${name}"`;
}

async function waitForPublicFixtures(baseURL: string, timeoutMs = 90_000) {
  const pages = await portfolioPages();
  const started = Date.now();
  let last = '';
  while (Date.now() - started < timeoutMs) {
    const status = (await fetch(new URL(SENTINEL, baseURL), { redirect: 'manual' })).status;
    last = status === 200 ? '' : `${SENTINEL} answered ${status}`;
    for (const p of pages) last ||= (await showsOwner(baseURL, p.path, p.name)) ?? '';
    if (!last) return Date.now() - started;
    await new Promise((r) => setTimeout(r, 2_000));
  }
  throw new Error(`seeded fixtures not public: ${last} after ${timeoutMs} ms`);
}

export default async function globalSetup() {
  if (process.env.E2E_SEED_FIXTURES !== '1') return;
  const r = seedFixtures();
  console.log(`seeded fixtures into ${r.project}\n${r.exportSummary}\n${r.importSummary}`);
  const ms = await waitForPublicFixtures(process.env.E2E_BASE_URL ?? 'http://localhost:8080');
  console.log(`public site shows the fixtures after ${ms} ms`);
}
