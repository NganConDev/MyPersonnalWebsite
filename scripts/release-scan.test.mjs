// Feature 003 T008: a release artifact carrying fixture or draft traces fails the scan.
import assert from 'node:assert/strict';
import { mkdirSync, mkdtempSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { test } from 'node:test';

import { scan } from './release-scan.mjs';

function tree(files) {
  const root = mkdtempSync(path.join(tmpdir(), 'release-scan-'));
  for (const [name, body] of Object.entries(files)) {
    mkdirSync(path.dirname(path.join(root, name)), { recursive: true });
    writeFileSync(path.join(root, name), body);
  }
  return root;
}

test('a clean build passes', () => {
  const root = tree({ 'server.js': 'console.log("ok")', 'static/app.js': 'const a={b:!0}' });
  assert.deepEqual(scan(root), []);
});

test('fixture persona, fixture markers and draft paths fail', () => {
  const cases = {
    'chunks/a.js': 'name:{en:"Alex Example"}',
    'chunks/b.js': 'address:"alex@example.com"',
    'chunks/c.js': 'x={status:"verified",fixture:!0}',
    'chunks/d.json': '{"fixture":true}',
    'chunks/e.js': 'file:"fixtures/assets/resume-en.pdf"',
    'src/content/fixtures/assets/resume-en.pdf': '%PDF',
    'content.local/content.json': '{}',
  };
  for (const [name, body] of Object.entries(cases)) {
    const found = scan(tree({ [name]: body }));
    assert.equal(found.length, 1, `${name} should fail: ${JSON.stringify(found)}`);
  }
});
