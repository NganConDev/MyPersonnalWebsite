import assert from 'node:assert/strict';
import { test } from 'node:test';

import { build, drift } from '../../scripts/brand.mjs';

const result = (await build()) as {
  files: Record<string, Buffer>;
  fidelity: { ink: { within: number; total: number }; blank: { within: number; total: number } };
  bands: Record<'monogram' | 'name', { top: number; bottom: number; width: number }>;
  contrast: Record<'light' | 'dark', { min: number; median: number; max: number }>;
};

test('the transparent master laid back over the paper reproduces the approved source (SC-005)', () => {
  const { ink, blank } = result.fidelity;
  assert.equal(ink.within, ink.total, `drawn: ${ink.within}/${ink.total} within 2 levels`);
  assert.equal(blank.within, blank.total, `paper: ${blank.within}/${blank.total} within its noise`);
});

test('the monogram and the name are cropped from separate bands', () => {
  const { monogram, name } = result.bands;
  assert.ok(monogram.bottom < name.top, JSON.stringify(result.bands));
  assert.ok(monogram.width >= 1024, `monogram is ${monogram.width}px wide`);
});

test('the mark’s median colour reaches 3:1 on both theme canvases (FR-004)', () => {
  for (const theme of ['light', 'dark'] as const) {
    assert.ok(
      result.contrast[theme].median >= 3,
      `${theme}: ${JSON.stringify(result.contrast[theme])}`,
    );
  }
});

test('every listed output is produced, and the build is reproducible', async () => {
  const again = await build();
  assert.deepEqual(Object.keys(result.files).sort(), Object.keys(again.files).sort());
  assert.deepEqual(drift(result.files, again.files), []);
  for (const path of [
    'src/app/icon.png',
    'src/app/apple-icon.png',
    'public/brand/mark-24.png',
    'public/brand/mark-28.png',
    'public/brand/mark-32.png',
    'public/brand/mark-48.png',
    'public/brand/mark-56.png',
    'public/brand/mark-64.png',
    'public/brand/mark-72.png',
    'public/brand/mark-84.png',
    'public/brand/mark-96.png',
    'public/brand/icon-192.png',
    'public/brand/icon-512.png',
    'public/brand/maskable-512.png',
    'public/brand/lockup.png',
    'public/brand/lockup-dark.png',
    'src/brand/generated/lockup.png',
    'src/brand/generated/lockup-dark.png',
    'src/brand/generated/sheet.png',
  ])
    assert.ok(result.files[path], path);
});

test('drift reports a changed output', () => {
  const changed = { ...result.files, 'src/app/icon.png': Buffer.from('x') };
  assert.deepEqual(drift(result.files, changed), ['src/app/icon.png']);
});
