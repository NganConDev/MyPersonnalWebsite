import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';

import { en as ds } from '../locales/en.ts';
import { vi as dsVi } from '../locales/vi.ts';
import { en as site } from '../../portfolio/locales/en.ts';
import { vi as siteVi } from '../../portfolio/locales/vi.ts';
import { en as admin } from '../../admin/locales/en.ts';
import { vi as adminVi } from '../../admin/locales/vi.ts';
import { en as ws } from '../../workspace/locales/en.ts';
import { vi as wsVi } from '../../workspace/locales/vi.ts';
import { inventory, iconOnly } from './inventory.ts';

const read = (p: string) => readFileSync(new URL(p, import.meta.url), 'utf8');
const entries = Object.entries(inventory);

// The one documented exception (DESIGN.md: Icons, W7): `eye` means "reveal" for both the résumé's
// View action and the password field's show control.
const shared: Record<string, string[]> = {
  eye: ['ResumeView', 'ShowPassword'],
  // Feature 005 design-proposal §9: Portfolio shares the briefcase with Experience; Move up shares the arrow.
  'briefcase-business': ['Experience', 'Portfolio'],
  'arrow-up': ['BackToTop', 'MoveUp'],
};

test('each concept has exactly one Lucide icon, and no icon stands for two concepts', () => {
  const owners = new Map<string, string[]>();
  for (const [name, c] of entries) owners.set(c.lucide, [...(owners.get(c.lucide) ?? []), name]);
  for (const [icon, names] of owners) {
    if (names.length > 1) assert.deepEqual(names, shared[icon], `${icon}: ${names.join(', ')}`);
  }
});

test('every label key exists in English and Vietnamese', () => {
  const books = {
    ds: [ds, dsVi],
    portfolio: [site, siteVi],
    ws: [ws, wsVi],
    admin: [admin, adminVi],
  } as const;
  for (const [name, c] of entries) {
    const [book, key] = c.labelKey.split('.') as [keyof typeof books, string];
    for (const copy of books[book]) assert.ok(key in copy, `${name}: ${c.labelKey}`);
  }
});

test('icon-only is used only for the concepts FR-008 allows', () => {
  for (const [name, c] of entries)
    if (c.label === 'icon-only') assert.ok(iconOnly.includes(name), name);
});

test('no app module imports lucide-react; paths.json holds exactly the inventory icons', async () => {
  const source = read('./index.tsx');
  assert.doesNotMatch(source, /from 'lucide-react/);
  const { build } = await import('../../../../scripts/icons.mjs');
  const files = await build();
  // Deterministic: two builds give the same bytes, and they match the committed files.
  assert.deepEqual(await build(), files);
  assert.equal(read('./paths.json'), files.paths);
  assert.equal(read('./LUCIDE-LICENSE'), files.license);
  const paths = JSON.parse(files.paths);
  assert.deepEqual(Object.keys(paths.icons), Object.keys(inventory));
  assert.match(paths.source, /^lucide-react@\d+\.\d+\.\d+$/);
  assert.match(files.license, /ISC License/);
});

test('DESIGN.md lists the same inventory', () => {
  const design = read('../../../../../../DESIGN.md');
  const section = design.slice(design.indexOf('### Icon inventory'));
  const rows = [
    ...section.matchAll(/^\| `(\w+)`\s*\| `([a-z0-9-]+)`\s*\| (visible|icon-only)\s*\|/gm),
  ].map((m) => `${m[1]}:${m[2]}:${m[3]}`);
  assert.deepEqual(rows.sort(), entries.map(([n, c]) => `${n}:${c.lucide}:${c.label}`).sort());
});

test('every inventory icon module exports its path data (not a deprecated alias)', async () => {
  for (const [name, c] of entries) {
    const mod = (await import(`lucide-react/icons/${c.lucide}`)) as {
      __iconData?: { node?: unknown[] };
    };
    assert.ok(mod.__iconData?.node?.length, `${name}: lucide-react/icons/${c.lucide}`);
  }
});
