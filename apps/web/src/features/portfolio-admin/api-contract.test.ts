/**
 * Every owner call the web makes must exist in the generated OpenAPI document with the same
 * method (a wrong verb returned 405 and was silent once: visibility is a PUT). Two checks: the
 * path helpers of `flow.ts` for every kind and op, and every literal `forward(..., 'METHOD',
 * '/owner/...')` / `api('METHOD', ...)` call found in the action sources.
 */
import assert from 'node:assert/strict';
import { readdirSync, readFileSync, statSync } from 'node:fs';
import path from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';

import { collectionPath, itemPath, opMethod, opPath, type Op } from './flow.ts';
import { LIST_TYPES, type ListKind } from './types.ts';

const here = path.dirname(fileURLToPath(import.meta.url));
const src = path.resolve(here, '../..');
const spec = JSON.parse(
  readFileSync(path.resolve(src, '../../../packages/api-client/openapi.json'), 'utf8'),
) as { paths: Record<string, Record<string, unknown>> };

const norm = (p: string) =>
  p
    .replace(/\?.*$/, '')
    .replace(/([^/])\$\{[^}]*\}$/, '$1')
    .replace(/\$\{[^}]*\}/g, '{}')
    .replace(/\{[^}]*\}/g, '{}');
const table = new Map<string, Set<string>>();
for (const [p, ops] of Object.entries(spec.paths)) {
  const k = norm(p);
  const s = table.get(k) ?? new Set<string>();
  for (const m of Object.keys(ops)) s.add(m.toUpperCase());
  table.set(k, s);
}
/** A `{}` on either side may stand for a literal segment (`/owner/${api}/${id}` vs `/owner/{type}/{id}`). */
const has = (method: string, p: string) => {
  const want = norm(p).split('/');
  return [...table].some(
    ([k, ms]) =>
      ms.has(method) &&
      k.split('/').length === want.length &&
      k.split('/').every((seg, i) => seg === want[i] || seg === '{}' || want[i] === '{}'),
  );
};

const OPS: Op[] = [
  'publish',
  'unpublish',
  'schedule',
  'cancel-schedule',
  'archive',
  'restore',
  'visibility',
];
const lists = Object.keys(LIST_TYPES) as ListKind[];

test('flow.ts paths and verbs exist in the OpenAPI document', () => {
  for (const k of lists) {
    assert.ok(has('GET', collectionPath(k)), `GET ${collectionPath(k)}`);
    assert.ok(has('POST', collectionPath(k)), `POST ${collectionPath(k)}`);
    assert.ok(has('PUT', `${collectionPath(k)}/order`), `PUT ${collectionPath(k)}/order`);
    for (const m of ['GET', 'PUT', 'DELETE'])
      assert.ok(has(m, itemPath(k, '${id}')), `${m} ${itemPath(k, '${id}')}`);
    for (const op of OPS) {
      if (
        op === 'visibility' ||
        op === 'publish' ||
        op === 'unpublish' ||
        op === 'schedule' ||
        op === 'cancel-schedule' ||
        op === 'archive' ||
        op === 'restore'
      ) {
        assert.ok(
          has(opMethod(op), opPath(k, '${id}', op)),
          `${opMethod(op)} ${opPath(k, '${id}', op)}`,
        );
      }
    }
  }
  // Résumés and the two singletons (publish and unpublish, visibility; no schedule or archive).
  for (const op of OPS.filter(
    (o) => !['schedule', 'cancel-schedule', 'archive', 'restore'].includes(o),
  )) {
    for (const k of ['profile', 'contact'] as const)
      assert.ok(has(opMethod(op), opPath(k, '', op)), `${opMethod(op)} ${opPath(k, '', op)}`);
  }
  for (const op of OPS.filter((o) => o !== 'cancel-schedule'))
    assert.ok(
      has(opMethod(op), opPath('resumes', '${id}', op)),
      `${opMethod(op)} ${opPath('resumes', '${id}', op)}`,
    );
  for (const k of ['profile', 'contact'] as const) {
    assert.ok(has('PUT', itemPath(k, '')), `PUT ${itemPath(k, '')}`);
  }
});

function walk(dir: string): string[] {
  return readdirSync(dir).flatMap((n) => {
    const p = path.join(dir, n);
    return statSync(p).isDirectory()
      ? walk(p)
      : /\.(ts|tsx)$/.test(n) && !/\.test\./.test(n)
        ? [p]
        : [];
  });
}

test('every literal owner call in the sources matches a method and path in the OpenAPI document', () => {
  const re =
    /(?:forward|api)\(\s*(?:apiBase\(\),\s*)?'(GET|POST|PUT|DELETE)',\s*[`'](\/(?:owner|auth)\/[^`']*)[`']/g;
  const seen: string[] = [];
  for (const file of walk(path.join(src, 'features')).concat(walk(path.join(src, 'app')))) {
    const text = readFileSync(file, 'utf8');
    for (const m of text.matchAll(re)) {
      seen.push(`${m[1]} ${m[2]}`);
      assert.ok(
        has(m[1]!, m[2]!),
        `${path.relative(src, file)}: ${m[1]} ${m[2]} is not in openapi.json`,
      );
    }
  }
  assert.ok(seen.length >= 8, `found only ${seen.length} literal calls`);
});
