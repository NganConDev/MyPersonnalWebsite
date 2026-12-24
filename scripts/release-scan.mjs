// Release artifact scan. Feature 003 (plan §2): no fixture or draft traces in a release image.
// Feature 004 (T088): no .env file, e2e content, test-only compose file, test key, e2e owner
// credential or local development secret in the api or web image.
// Usage: node scripts/release-scan.mjs <directory> [--all-files] [--no-fixtures]
//   [--secrets-from <env file>]. --no-fixtures checks only the Feature 004 rules (development
//   images carry Feature 003 fixtures by design; the release image is checked for both).
// make release-check and make artifact-check run it.
import { lstatSync, readdirSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

// Feature 003: fixtures and drafts (development images carry them by design).
const FIXTURE_PATHS = [/(^|\/)content\.local(\/|$)/, /(^|\/)src\/content\/fixtures\/assets\//];
// Feature 004: never in any image.
const SECURITY_PATHS = [
  /(^|\/)\.env(\.[^/]*)?$/,
  /(^|\/)e2e(\/|$)/,
  /(^|\/)compose\.states\.ya?ml$/,
  /(^|\/)health-proxy(\/|$)/,
];
const FIXTURE_TEXT = [
  ['fixture persona', /Alex Example/],
  ['fixture contact', /alex@example\.com/],
  ['fixture marker', /fixture:\s*(!0|true)|"fixture":\s*true/],
  ['fixture asset path', /fixtures\/assets\//],
];
const SECURITY_TEXT = [
  ['e2e owner', /e2e\.owner|E2E_OWNER_RESET/],
  ['e2e credential', /harbor-quartz-meadow-77|cobalt-lantern-river-58|tide-lantern-orbit-42/],
  // The Rust tests' TOTP key ([7; 32]) in base64.
  ['test key', /BwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwc/],
];

/** Values of PASSWORD, KEY and SECRET variables in an env file: development credentials. */
export function secretsFrom(file) {
  return readFileSync(file, 'utf8')
    .split('\n')
    .map((line) => line.match(/^\s*([A-Z0-9_]*(?:PASSWORD|KEY|SECRET)[A-Z0-9_]*)=(.*)$/))
    .filter(Boolean)
    .map(([, , value]) => value.trim().replace(/^(['"])(.*)\1$/, '$2'))
    .filter((value) => value.length >= 12);
}
const SCANNED = /\.(js|mjs|cjs|json|html|rsc|txt|css|map|body|meta|pdf|svg)$/;

export function scan(root, { allFiles = false, secrets = [], fixtures = true } = {}) {
  const PATHS = fixtures ? [...FIXTURE_PATHS, ...SECURITY_PATHS] : SECURITY_PATHS;
  const TEXT = fixtures ? [...FIXTURE_TEXT, ...SECURITY_TEXT] : SECURITY_TEXT;
  const found = [];
  const walk = (dir) => {
    for (const name of readdirSync(dir)) {
      const full = path.join(dir, name);
      const rel = path.relative(root, full).split(path.sep).join('/');
      if (PATHS.some((re) => re.test(rel))) {
        found.push({ file: rel, reason: 'draft or fixture path' });
        continue;
      }
      const stat = lstatSync(full); // links are not followed: an image may hold dangling ones
      if (stat.isDirectory()) walk(full);
      else if (stat.isFile() && (allFiles || SCANNED.test(name)) && stat.size < 200_000_000) {
        const body = readFileSync(full, 'latin1');
        const hit = TEXT.find(([, re]) => re.test(body));
        if (hit) found.push({ file: rel, reason: hit[0] });
        else if (secrets.some((v) => body.includes(v)))
          found.push({ file: rel, reason: 'development credential' });
      }
    }
  };
  walk(root);
  return found;
}

if (fileURLToPath(import.meta.url) === path.resolve(process.argv[1] ?? '')) {
  const args = process.argv.slice(3);
  const env = args.indexOf('--secrets-from');
  const found = scan(process.argv[2], {
    allFiles: args.includes('--all-files'),
    fixtures: !args.includes('--no-fixtures'),
    secrets: env >= 0 ? secretsFrom(args[env + 1]) : [],
  });
  for (const f of found) console.log(`  ${f.reason}: ${f.file}`);
  console.log(
    `Release artifact scan: ${found.length ? found.length + ' trace(s) found' : 'clean'}`,
  );
  process.exit(found.length ? 1 : 0);
}
