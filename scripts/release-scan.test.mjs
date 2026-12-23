// Feature 003 T008: a release artifact carrying fixture or draft traces fails the scan.
import assert from 'node:assert/strict';
import { mkdirSync, mkdtempSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { test } from 'node:test';

import { scan, secretsFrom } from './release-scan.mjs';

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

test('Feature 004: env files, e2e content, test keys and e2e credentials fail', () => {
  const cases = {
    'app/.env': 'X=1',
    'app/.env.local': 'X=1',
    'e2e/tests/a.spec.js': 'x',
    'infra/compose.states.yaml': 'services: {}',
    'health-proxy/index.js': 'x',
    'chunks/f.js': 'u:"e2e.owner"',
    'chunks/g.js': 'p:"harbor-quartz-meadow-77"',
    'chunks/h.js': 'k:"BwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwc="',
  };
  for (const [name, body] of Object.entries(cases)) {
    const found = scan(tree({ [name]: body }));
    assert.equal(found.length, 1, `${name} should fail: ${JSON.stringify(found)}`);
  }
  // Development images: fixtures pass with fixtures off; the Feature 004 rules still apply.
  assert.deepEqual(scan(tree({ 'a.js': 'Alex Example' }), { fixtures: false }), []);
  assert.equal(scan(tree({ 'a.js': 'e2e.owner' }), { fixtures: false }).length, 1);
  // .env.example documents the variables and is not a secret, but it has no place in an image.
  assert.equal(scan(tree({ '.env.example': 'X=' })).length, 1);
});

test('Feature 004: binaries are scanned with --all-files, and local secrets are found', () => {
  const root = tree({ 'usr/local/bin/api': 'ELF..e2e.owner..', 'bin/ok': 'ELF' });
  assert.deepEqual(scan(root), []);
  assert.equal(scan(root, { allFiles: true }).length, 1);

  const env = tree({
    '.env':
      'POSTGRES_PASSWORD=abcdefghijklmnop\nTOTP_ENCRYPTION_KEY="Zm9vYmFyYmF6cXV4"\nSITE_ORIGIN=http://localhost:8080\nSHORT_KEY=abc\n',
  });
  const secrets = secretsFrom(path.join(env, '.env'));
  assert.deepEqual(secrets, ['abcdefghijklmnop', 'Zm9vYmFyYmF6cXV4']);
  const leaked = tree({ 'server.js': 'const p="abcdefghijklmnop"', 'ok.js': 'x' });
  assert.deepEqual(
    scan(leaked, { secrets }).map((f) => f.reason),
    ['development credential'],
  );
});
