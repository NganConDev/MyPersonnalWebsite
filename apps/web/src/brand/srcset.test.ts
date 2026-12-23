import assert from 'node:assert/strict';
import { readdirSync, readFileSync, statSync } from 'node:fs';
import { join } from 'node:path';
import { test } from 'node:test';

// React builds an image preload from `srcSet` alone; without an explicit 1x candidate the preload
// fetches the 2x file at DPR 1 and the <img> sometimes shows it downscaled (qa D-087-4).
const files = (dir: string): string[] =>
  readdirSync(dir).flatMap((name) => {
    const path = join(dir, name);
    if (statSync(path).isDirectory()) return files(path);
    return path.endsWith('.tsx') ? [path] : [];
  });

test('every density srcSet lists its 1x candidate explicitly', () => {
  const missing: string[] = [];
  for (const path of files('src')) {
    for (const m of readFileSync(path, 'utf8').matchAll(/srcSet="([^"]*)"/g)) {
      const value = m[1] ?? '';
      if (/\s2x\b/.test(value) && !/\s1x\b/.test(value)) missing.push(`${path}: ${value}`);
    }
  }
  assert.deepEqual(missing, []);
});
