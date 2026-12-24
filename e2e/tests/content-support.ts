/**
 * Feature 005 e2e seeding (T038/T039; contracts/cli.md). UNRUN until the 005 images are on the
 * isolated stack. The public site reads the API, so the fictional fixtures have to be in the test
 * database before the public specs run. One step, idempotent, never in a test:
 *
 *   1. `pnpm --filter web content:export --fixtures --out .local/005/e2e/fixtures.json`
 *      (the fixtures set alone; never real content).
 *   2. `docker compose run --rm api portfolio import /export/fixtures.json --assets /import
 *      --fixtures` with `APP_ENV=test` for that one container: `--fixtures` refuses (exit 7)
 *      anywhere else. Assets go through the normal ingest into the stack's `media` volume.
 *      Rows are keyed by `import_key`, so a re-run creates nothing and changes nothing (SC-005).
 *
 * Wired as the config's `globalSetup` when `E2E_SEED_FIXTURES=1` (see ../global-setup.ts).
 * It refuses unless the compose project is an isolated one (never `personal002`, the owner's
 * stack with the real account, nor the default `platform`), and it never passes
 * `--confirm-real-import`. The import's guards (1604c17) go by intent and data: `--fixtures` needs
 * APP_ENV=test and refuses a database holding any non-fixture row, so seeding always starts with
 * `freshContent()` (owner-support.ts), which empties the content tables and media first.
 */
import { execFileSync, spawnSync } from 'node:child_process';
import { mkdirSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

import { freshContent } from './owner-support.ts';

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

/** Empties the content, then exports the fixtures and imports them into the isolated stack. */
export function seedFixtures(): SeedResult {
  const project = isolatedProject();
  // `--fixtures` refuses a database with non-fixture rows: always start from empty content.
  freshContent();
  mkdirSync(OUT_DIR, { recursive: true });
  const out = resolve(OUT_DIR, 'fixtures.json');

  const exportSummary = execFileSync(
    'corepack',
    ['pnpm', '--filter', 'web', 'content:export', '--fixtures', '--out', out],
    { cwd: root, encoding: 'utf8', env: { ...process.env, COREPACK_ENABLE_DOWNLOAD_PROMPT: '0' } },
  ).trim();

  // A one-off api container from the stack's own image; `--no-deps` leaves the running
  // services alone. The fixture asset paths
  // are relative to apps/web/src/content, the export's `content` root.
  // Pin the one-off container to the running api's image: compose falls back to
  // platform-api:dev when GIT_SHA is unset, which may be an older build.
  const composeArgs = ['compose', '--env-file', `${root}/.env`, '-f', `${root}/infra/compose.yaml`];
  const env = { ...process.env, COMPOSE_PROJECT_NAME: project };
  const apiId = execFileSync('docker', [...composeArgs, 'ps', '-q', 'api'], {
    encoding: 'utf8',
    env,
  }).trim();
  // The tag comes from the image the container actually runs (its id), never from the tag it was
  // created with: that tag may since point elsewhere or be gone, and compose would then BUILD
  // platform-api:<tag> from the working tree. No tag on the running image → refuse.
  const imageId = apiId
    ? execFileSync('docker', ['inspect', '--format', '{{.Image}}', apiId], {
        encoding: 'utf8',
      }).trim()
    : '';
  const tags = imageId
    ? (JSON.parse(
        execFileSync('docker', ['image', 'inspect', '--format', '{{json .RepoTags}}', imageId], {
          encoding: 'utf8',
        }),
      ) as string[] | null)
    : [];
  const tag = (tags ?? [])
    .map((t) => /^platform-api:([\w.-]+)$/.exec(t)?.[1])
    .find((t) => t !== undefined && t !== 'dev');
  if (!tag)
    throw new Error(
      `refusing to seed: the running api image in ${project} (${imageId || 'none'}) has no platform-api tag`,
    );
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
      // Separate mounts: a mount nested under a read-only one cannot be created.
      `${OUT_DIR}:/export:ro`,
      '-v',
      `${root}/apps/web/src/content:/import/content:ro`,
      'api',
      'portfolio',
      'import',
      '/export/fixtures.json',
      '--assets',
      '/import',
      '--fixtures',
    ],
    { cwd: root, encoding: 'utf8', env: { ...env, GIT_SHA: tag } },
  );
  const importSummary = `${run.stdout ?? ''}${run.stderr ?? ''}`.trim();
  if (run.status !== 0) {
    const why =
      run.status === 7
        ? 'refused (exit 7): --fixtures needs APP_ENV=test and a database with fixture rows only'
        : run.status === 2
          ? 'refused the export file or the arguments (exit 2)'
          : `failed (exit ${run.status ?? 'signal'})`;
    throw new Error(`api portfolio import --fixtures ${why}\n${importSummary}`);
  }
  return { project, exportSummary, importSummary };
}
