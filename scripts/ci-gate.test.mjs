// AT-24: the CI summary fails closed.
import assert from 'node:assert/strict';
import { test } from 'node:test';

import { evaluate } from './ci-gate.mjs';

function needs({
  api = 'success',
  web = 'success',
  apiChanged = 'true',
  webChanged = 'true',
  ...over
} = {}) {
  const n = {
    changes: { result: 'success', outputs: { api: apiChanged, web: webChanged } },
    api: { result: api },
    web: { result: web },
    contract: { result: 'success' },
    audit: { result: 'success' },
    secrets: { result: 'success' },
    stack: { result: 'success' },
  };
  for (const [job, result] of Object.entries(over)) n[job] = { ...n[job], result };
  return n;
}

const cases = [
  ['all success', needs(), true],
  ['web-only change, api skipped', needs({ api: 'skipped', apiChanged: 'false' }), true],
  ['api skipped although api changed', needs({ api: 'skipped' }), false],
  ['api failed', needs({ api: 'failure' }), false],
  ['web cancelled', needs({ web: 'cancelled' }), false],
  ['stack failed', needs({ stack: 'failure' }), false],
  ['contract cancelled', needs({ contract: 'cancelled' }), false],
  ['secrets skipped unexpectedly', needs({ secrets: 'skipped' }), false],
  [
    'changes failed while api/web skipped',
    needs({
      api: 'skipped',
      web: 'skipped',
      apiChanged: 'false',
      webChanged: 'false',
      changes: 'failure',
    }),
    false,
  ],
  ['missing mandatory job', (({ audit, ...rest }) => rest)(needs()), false],
  ['empty needs', {}, false],
];

for (const [name, input, passes] of cases) {
  test(name, () => assert.equal(evaluate(input).length === 0, passes));
}
