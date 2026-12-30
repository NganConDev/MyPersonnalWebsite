// 004 review F2 for the portfolio actions: the token is the form's own `csrf` field, never fetched,
// and a post without it reaches the API without the header (so the API answers 403 #csrf).
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';

import { forward } from '../workspace/forward-core.ts';

const here = (p: string) => readFileSync(fileURLToPath(new URL(p, import.meta.url)), 'utf8');
const actions = here('./actions.ts');

test('every action takes the token from the form and nothing fetches one', () => {
  assert.doesNotMatch(actions, /\/auth\/session|sessionCsrf|csrfToken\(\)/);
  const exported = [...actions.matchAll(/export async function (\w+)\(/g)].map((m) => m[1]);
  assert.deepEqual(exported.sort(), [
    'lifecycle',
    'moveItem',
    'resumeAction',
    'saveFeatured',
    'saveItem',
  ]);
  // One read of the form's token per action.
  assert.equal(actions.match(/field\(form, 'csrf', 64\)/g)?.length, exported.length);
  // The only way the forwarder gets a token is the `csrf` bound from it.
  for (const m of actions.matchAll(/csrfToken:\s*([^,\n}]+)/g)) assert.equal(m[1]?.trim(), 'csrf');
});

test('every form that posts to an action renders the hidden csrf field', () => {
  for (const f of ['./ResumePage.tsx', './ListPage.tsx']) {
    const s = here(f);
    const forms = (s.match(/<form[^>]*action=\{/g) ?? []).length;
    const inputs = (s.match(/<input type="hidden" name="csrf"/g) ?? []).length;
    assert.ok(forms > 0, f);
    assert.ok(inputs >= forms, f);
  }
  // The editor form and its panel: the panel renders the token for every form it owns.
  assert.match(here('../admin/components/PublishPanel.tsx'), /name="csrf" value=\{csrf\}/);
});

test('a post with a missing csrf field is forwarded without the header', async () => {
  const seen: (string | null)[] = [];
  const fetchImpl = (async (_u: unknown, init?: RequestInit) => {
    seen.push(new Headers(init?.headers).get('x-csrf-token'));
    return new Response(JSON.stringify({ code: 'csrf', type: 'about:blank#csrf' }), {
      status: 403,
      headers: { 'content-type': 'application/problem+json' },
    });
  }) as typeof fetch;
  const incoming = {
    cookie: null,
    origin: null,
    secFetchSite: null,
    forwardedFor: null,
    userAgent: null,
  };
  const none = await forward('http://api', 'PUT', '/owner/projects/x', incoming, {
    body: {},
    csrfToken: '',
    fetchImpl,
  });
  const foreign = await forward('http://api', 'PUT', '/owner/projects/x', incoming, {
    body: {},
    csrfToken: 'f'.repeat(64),
    fetchImpl,
  });
  assert.equal(seen[0], null);
  assert.equal(seen[1], 'f'.repeat(64));
  assert.equal(none.status, 403);
  assert.equal(foreign.status, 403);
});
