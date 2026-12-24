/**
 * Feature 005 e2e seeding (T038/T039; contracts/cli.md). UNRUN until the 005 images are on the
 * isolated stack. The public site reads the API, so the fictional fixtures have to be in the test
 * database before the public specs run. One step, idempotent, never in a test:
 *
 *   1. `pnpm --filter web content:export --fixtures --out .local/005/e2e/fixtures.json`
 *      (the fixtures set alone; never real content).
 *   2. `docker compose run --rm api portfolio import /import/fixtures.json --assets /import
 *      --fixtures` with `APP_ENV=test` for that one container: `--fixtures` refuses (exit 7)
 *      anywhere else. Assets go through the normal ingest into the stack's `media` volume.
 *      Rows are keyed by `import_key`, so a re-run creates nothing and changes nothing (SC-005).
 *
 * Wired as the config's `globalSetup` when `E2E_SEED_FIXTURES=1` (see ../global-setup.ts).
 * It refuses unless the compose project is an isolated one (never `personal002`, the owner's
 * stack with the real account, nor the default `platform`), and it never passes
 * `--i-know-this-is-the-owner-db`.
 *
 * Known blocker (reported 2026-12-24): inside compose every stack's DATABASE_URL is
 * `…@db:5432/…`, so the import's port-5432 owner guard refuses this run (exit 7) until the
 * backend exempts `--fixtures` + `APP_ENV=test`. Seeding fails loudly with that exit code.
 */
import { execFileSync, spawnSync } from 'node:child_process';
import { mkdirSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '../..');
const OWNER_PROJECTS = ['personal002', 'platform'];
/** Gitignored, never in an image (.dockerignore): the export only lives here. */
const OUT_DIR = resolve(root, '.local/005/e2e');

/** The isolated compose project the stack runs as, or a clear refusal. */
export function isolatedProject(): string {
  const project = process.env.COMPOSE_PROJECT_NAME ?? '';
  if (!project || OWNER_PROJECTS.includes(project)) {
    throw new Error(
      `refusing to seed fixtures: COMPOSE_PROJECT_NAME is '${project || '(unset)'}'; ` +
        'seed only an isolated test stack (for example personal004t)',
    );
  }
  return project;
}

export type SeedResult = { project: string; exportSummary: string; importSummary: string };

/** Exports the fixtures and imports them into the isolated stack (idempotent). */
export function seedFixtures(): SeedResult {
  const project = isolatedProject();
  mkdirSync(OUT_DIR, { recursive: true });
  const out = resolve(OUT_DIR, 'fixtures.json');

  const exportSummary = execFileSync(
    'corepack',
    ['pnpm', '--filter', 'web', 'content:export', '--fixtures', '--out', out],
    { cwd: root, encoding: 'utf8', env: { ...process.env, COREPACK_ENABLE_DOWNLOAD_PROMPT: '0' } },
  ).trim();

  // A one-off api container from the stack's own image (GIT_SHA from the environment, as for
  // the stack itself); `--no-deps` leaves the running services alone. The fixture asset paths
  // are relative to apps/web/src/content, the export's `content` root.
  const run = spawnSync(
    'docker',
    [
      'compose',
      '--env-file',
      `${root}/.env`,
      '-f',
      `${root}/infra/compose.yaml`,
      'run',
      '--rm',
      '--no-deps',
      '-T',
      '-e',
      'APP_ENV=test',
      '-v',
      `${OUT_DIR}:/import:ro`,
      '-v',
      `${root}/apps/web/src/content:/import/content:ro`,
      'api',
      'portfolio',
      'import',
      '/import/fixtures.json',
      '--assets',
      '/import',
      '--fixtures',
    ],
    { cwd: root, encoding: 'utf8', env: { ...process.env, COMPOSE_PROJECT_NAME: project } },
  );
  const importSummary = `${run.stdout ?? ''}${run.stderr ?? ''}`.trim();
  if (run.status !== 0) {
    const why =
      run.status === 7
        ? 'refused (exit 7): --fixtures needs APP_ENV=test, and the owner-db guard reads db:5432'
        : run.status === 2
          ? 'the export file is invalid (exit 2)'
          : `failed (exit ${run.status ?? 'signal'})`;
    throw new Error(`api portfolio import --fixtures ${why}\n${importSummary}`);
  }
  return { project, exportSummary, importSummary };
}
