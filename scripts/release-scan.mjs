// Feature 003 release artifact scan (plan §2): no fixture or draft traces in a release image.
// Usage: node scripts/release-scan.mjs <directory>. make release-check runs it inside the image.
import { readdirSync, readFileSync, statSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const PATHS = [/(^|\/)content\.local(\/|$)/, /(^|\/)src\/content\/fixtures\/assets\//];
const TEXT = [
  ['fixture persona', /Alex Example/],
  ['fixture contact', /alex@example\.com/],
  ['fixture marker', /fixture:\s*(!0|true)|"fixture":\s*true/],
  ['fixture asset path', /fixtures\/assets\//],
];
const SCANNED = /\.(js|mjs|cjs|json|html|rsc|txt|css|map|body|meta|pdf|svg)$/;

export function scan(root) {
  const found = [];
  const walk = (dir) => {
    for (const name of readdirSync(dir)) {
      const full = path.join(dir, name);
      const rel = path.relative(root, full).split(path.sep).join('/');
      if (PATHS.some((re) => re.test(rel))) {
        found.push({ file: rel, reason: 'draft or fixture path' });
        continue;
      }
      const stat = statSync(full);
      if (stat.isDirectory()) walk(full);
      else if (SCANNED.test(name) && stat.size < 20_000_000) {
        const body = readFileSync(full, 'latin1');
        const hit = TEXT.find(([, re]) => re.test(body));
        if (hit) found.push({ file: rel, reason: hit[0] });
      }
    }
  };
  walk(root);
  return found;
}

if (fileURLToPath(import.meta.url) === path.resolve(process.argv[1] ?? '')) {
  const found = scan(process.argv[2]);
  for (const f of found) console.log(`  ${f.reason}: ${f.file}`);
  console.log(
    `Release artifact scan: ${found.length ? found.length + ' trace(s) found' : 'clean'}`,
  );
  process.exit(found.length ? 1 : 0);
}
