/**
 * content:export [--out <path>]
 *   Writes the owner's published and local-draft content (never fixtures) as JSON for
 *   `api portfolio import` (research R10). Default output: <repo>/.local/005/export.json
 *   (gitignored). Shape: scripts/content-export.md.
 * content:export --fixtures [--out <path>]
 *   Test stacks only: the fictional fixtures set alone, never with real content, for
 *   `api portfolio import --fixtures`. Default output: <repo>/.local/005/fixtures.json.
 */
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

import { buildExport, buildFixturesExport } from '../src/content/export.ts';
import type { ContentSet } from '../src/content/model.ts';
import { fixtures } from '../src/content/fixtures/index.ts';
import { published } from '../src/content/published/index.ts';

const app = fileURLToPath(new URL('../', import.meta.url));
const args = process.argv.slice(2);
const fixturesOnly = args.includes('--fixtures');
const at = args.indexOf('--out');
const out =
  at >= 0 && args[at + 1]
    ? path.resolve(args[at + 1]!)
    : path.resolve(
        app,
        '..',
        '..',
        '.local',
        '005',
        fixturesOnly ? 'fixtures.json' : 'export.json',
      );

function localDrafts(): Partial<ContentSet> | undefined {
  try {
    return JSON.parse(readFileSync(path.join(app, 'content.local', 'content.json'), 'utf8'));
  } catch {
    return undefined; // no local drafts is normal
  }
}

if (fixturesOnly && !fixtures) {
  console.error('content:export --fixtures: this build has no fixtures (release image)');
  process.exit(1);
}
const result = fixturesOnly
  ? buildFixturesExport(fixtures ?? undefined)
  : buildExport(published, localDrafts());
mkdirSync(path.dirname(out), { recursive: true });
writeFileSync(out, JSON.stringify(result, null, 2) + '\n');
const counts = Object.entries(result.types).map(
  ([k, v]) => `${k} ${v.length} (${v.filter((e) => e.approved).length} approved)`,
);
console.log(
  `content:export${fixturesOnly ? ' --fixtures' : ''}: ${counts.join(', ')}; ${result.assets.length} asset(s) -> ${out}`,
);
