// Review F2: every Server Action and route handler takes the CSRF token from the submitted form
// (`field(form, 'csrf', 64)`) and never fetches one itself. Server Actions import `next/headers`,
// so this checks the source contract instead of running them.
import assert from 'node:assert/strict';
import { readdirSync, readFileSync, statSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { test } from 'node:test';

const root = fileURLToPath(new URL('../../', import.meta.url));

function sources(dir: string): string[] {
  return readdirSync(dir).flatMap((n) => {
    const p = join(dir, n);
    if (statSync(p).isDirectory()) return sources(p);
    return /\.(ts|tsx)$/.test(n) && !/\.test\.ts$/.test(n) ? [p] : [];
  });
}
const read = (p: string) => readFileSync(join(root, p), 'utf8');
const all = [...sources(join(root, 'features/workspace')), ...sources(join(root, 'app/workspace'))];

test('no token-fetching helper exists in the workspace code', () => {
  for (const f of all) assert.doesNotMatch(readFileSync(f, 'utf8'), /sessionCsrf/, f);
});

test('every csrfToken passed to the forwarder comes from the form', () => {
  for (const f of all.filter((x) => !x.endsWith('forward-core.ts'))) {
    for (const m of readFileSync(f, 'utf8').matchAll(/csrfToken:\s*(field\([^)]*\)|[^,\n}]+)/g)) {
      const v = (m[1] ?? '').trim();
      // Allowed: the form field, a local bound from it, or a typed member (types / session views).
      assert.match(v, /^(field\(form, 'csrf', 64\)|csrf|string|null|unknown)/, `${f}: ${v}`);
    }
  }
});

test('actions bind the token from the form and never GET /auth/session for it', () => {
  for (const file of [
    'features/workspace/account-actions.ts',
    'features/workspace/enroll-actions.ts',
  ]) {
    const s = read(file);
    assert.doesNotMatch(s, /'\/auth\/session'/, file);
    assert.match(s, /field\(form, 'csrf', 64\)/, file);
  }
  const account = read('features/workspace/account-actions.ts');
  assert.equal(account.match(/csrfToken: field\(form, 'csrf', 64\)/g)?.length, 4);
  const enroll = read('features/workspace/enroll-actions.ts');
  assert.equal(enroll.match(/const csrf = field\(form, 'csrf', 64\)/g)?.length, 2);
});

test('every form posting to an action renders the hidden csrf input', () => {
  for (const file of [
    'features/workspace/components/AccountForms.tsx',
    'features/workspace/components/EnrollFlow.tsx',
  ]) {
    const s = read(file);
    const forms = (s.match(/<form className="ws-form" action=\{/g) ?? []).length;
    const inputs = (s.match(/<input type="hidden" name="csrf" value=\{csrf\} \/>/g) ?? []).length;
    assert.ok(forms > 0);
    assert.equal(inputs, forms, file);
  }
});
