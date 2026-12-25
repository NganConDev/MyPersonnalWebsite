import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { test } from 'node:test';

import { portfolioCopy } from './copy.ts';
import {
  backTo,
  decodeProblems,
  decodeUsedBy,
  encodeProblems,
  encodeUsedBy,
  itemPath,
  notice,
  MESSAGE,
  failureState,
  opMethod,
  runSteps,
  opPath,
  planSteps,
  stepBody,
  type PlanInput,
} from './flow.ts';

const NOW = Date.parse('2026-12-24T06:00:00Z');
const base: PlanInput = {
  intent: 'publish',
  when: 'now',
  stored: { state: 'draft', visibility: 'private' },
  visibility: 'public',
  at: null,
  alsoPublishMedia: true,
  singleton: false,
};

test('publish from a draft carries visibility and the dependent-media choice', () => {
  assert.deepEqual(planSteps(base, NOW), {
    steps: [{ op: 'publish', visibility: 'public', alsoPublishMedia: true }],
  });
});

test('the When radio turns publish into schedule, and it needs a future time', () => {
  const sched = { ...base, when: 'schedule', at: '2026-12-26T02:00:00.000Z' };
  assert.deepEqual(planSteps(sched, NOW), {
    steps: [
      {
        op: 'schedule',
        at: '2026-12-26T02:00:00.000Z',
        visibility: 'public',
        alsoPublishMedia: true,
      },
    ],
  });
  assert.deepEqual(planSteps({ ...sched, at: null }, NOW), { refused: 'needTime' });
  assert.deepEqual(planSteps({ ...sched, at: '2026-12-24T05:00:00.000Z' }, NOW), {
    refused: 'pastTime',
  });
});

test('"Publish now" after a past time ignores the schedule', () => {
  const p = planSteps(
    { ...base, intent: 'publishNow', when: 'schedule', at: '2020-01-01T00:00:00.000Z' },
    NOW,
  );
  assert.deepEqual(p, { steps: [{ op: 'publish', visibility: 'public', alsoPublishMedia: true }] });
});

test('update on a published item only changes visibility when it differs', () => {
  const pub = {
    ...base,
    intent: 'update',
    stored: { state: 'published' as const, visibility: 'public' as const },
  };
  assert.deepEqual(planSteps(pub, NOW), { steps: [] });
  assert.deepEqual(planSteps({ ...pub, visibility: 'private' }, NOW), {
    steps: [{ op: 'visibility', visibility: 'private' }],
  });
});

test('changing the time of a scheduled item cancels then schedules again', () => {
  const s = {
    ...base,
    intent: 'update',
    stored: {
      state: 'scheduled' as const,
      visibility: 'public' as const,
      scheduledAt: '2026-12-26T02:00:00Z',
    },
    at: '2026-12-27T02:00:00.000Z',
  };
  assert.deepEqual(planSteps(s, NOW), {
    steps: [
      { op: 'cancel-schedule' },
      {
        op: 'schedule',
        at: '2026-12-27T02:00:00.000Z',
        visibility: 'public',
        alsoPublishMedia: true,
      },
    ],
  });
  // Unchanged time: nothing to do.
  assert.deepEqual(planSteps({ ...s, at: '2026-12-26T02:00:00.000Z' }, NOW), { steps: [] });
});

test('restore, and the actions that never follow a save', () => {
  assert.deepEqual(
    planSteps(
      { ...base, intent: 'restore', stored: { state: 'archived', visibility: 'private' } },
      NOW,
    ),
    {
      steps: [{ op: 'restore' }],
    },
  );
  assert.deepEqual(planSteps({ ...base, intent: 'save' }, NOW), { steps: [] });
  assert.deepEqual(planSteps({ ...base, intent: 'delete' }, NOW), { steps: [] });
  // A singleton cannot be scheduled.
  assert.deepEqual(
    planSteps({ ...base, singleton: true, when: 'schedule', at: '2027-01-01T00:00:00.000Z' }, NOW),
    { steps: [] },
  );
});

test('request paths and bodies', () => {
  assert.equal(opPath('projects', 'abc', 'publish'), '/owner/projects/abc/publish');
  assert.equal(
    opPath('skills', 'abc', 'cancel-schedule'),
    '/owner/skill-groups/abc/cancel-schedule',
  );
  assert.equal(opPath('profile', '', 'unpublish'), '/owner/profile/unpublish');
  assert.equal(opPath('resumes', 'r1', 'archive'), '/owner/resumes/r1/archive');
  assert.equal(itemPath('contact', ''), '/owner/contact');
  assert.equal(itemPath('social', 'x'), '/owner/social-profiles/x');
  assert.deepEqual(stepBody({ op: 'restore' }, 5), { version: 5 });
  assert.deepEqual(stepBody({ op: 'visibility', visibility: 'private' }, 5), {
    version: 5,
    visibility: 'private',
  });
});

test('redirect notices are whitelisted and targets stay in the workspace', () => {
  assert.equal(notice('published'), 'published');
  assert.equal(notice('<script>'), null);
  assert.equal(notice(['published']), null);
  assert.equal(
    backTo('/workspace/portfolio/projects/x', 'saved'),
    '/workspace/portfolio/projects/x?m=saved',
  );
  assert.equal(backTo('https://evil.example/', 'saved'), '/workspace/portfolio');
});

test('refused-delete references survive a redirect and are re-validated', () => {
  const enc = encodeUsedBy([{ id: 'p', kind: 'experience', title: 'Role' }]);
  assert.deepEqual(decodeUsedBy(enc), [{ id: 'p', kind: 'experience', title: 'Role' }]);
  assert.deepEqual(decodeUsedBy('not json'), []);
  assert.deepEqual(decodeUsedBy(undefined), []);
});

test('a refused publish survives a redirect and is re-validated', () => {
  const p = [
    { field: 'mediaId', code: 'not-a-document', message: 'Pick a PDF document.', locale: null },
  ];
  assert.deepEqual(decodeProblems(encodeProblems(p)), p);
  assert.deepEqual(decodeProblems('[{"field":1}]'), []);
  assert.deepEqual(decodeProblems(undefined), []);
  assert.equal(notice('refused'), 'refused');
});

test('visibility is a PUT; every other transition is a POST (cms-api.md)', () => {
  assert.equal(opMethod('visibility'), 'PUT');
  for (const op of [
    'publish',
    'unpublish',
    'schedule',
    'cancel-schedule',
    'archive',
    'restore',
  ] as const)
    assert.equal(opMethod(op), 'POST');
});

const reply = (status: number, body: unknown = null) =>
  ({
    status,
    body,
    unavailable: false,
  }) as unknown as import('../workspace/forward-core.ts').Forwarded;

test('a refused visibility step is never silent: the run stops, keeps the owner values, and has a banner', async () => {
  const steps = [
    { op: 'publish', visibility: 'public', alsoPublishMedia: false },
    { op: 'visibility', visibility: 'private' },
  ] as const;
  const calls: string[] = [];
  // The save already returned 200; publish answers 200 (version 5), visibility answers 405.
  const ran = await runSteps(steps, 4, async (step) => {
    calls.push(`${opMethod(step.op)} ${step.op}`);
    return step.op === 'publish' ? reply(200, { version: 5 }) : reply(405);
  });
  assert.deepEqual(calls, ['POST publish', 'PUT visibility']);
  assert.equal(ran.ok, false);
  if (ran.ok) return;
  assert.equal(ran.version, 5);
  const values = { visibility: 'private', title: 'typed by the owner' } as never;
  const state = failureState(ran.outcome, 1, values, ran.version);
  assert.equal(state.status, 'failed');
  assert.equal(state.values, values);
  // A failed status shows a banner, and the stored version/state, not the form, drive the display.
  assert.equal(MESSAGE[state.status], 'nFailed');
  for (const lang of ['en', 'vi'] as const) assert.ok(portfolioCopy(lang).nFailed);
});

test('every non-success status shows either a banner or its own summary', () => {
  for (const s of ['failed', 'unavailable', 'forbidden', 'rate', 'invalid', 'need-time'] as const)
    assert.ok(MESSAGE[s], s);
});

test('the publish panel status shows the server visibility, not the pending form choice', () => {
  const src = readFileSync(
    path.join(path.dirname(fileURLToPath(import.meta.url)), 'components/ItemEditor.tsx'),
    'utf8',
  );
  assert.match(src, /visibility=\{m\.visibility\}/);
  assert.match(src, /visibilityChoice=\{/);
});

test('the résumé cards pass the server visibility and no pending choice to the panel', () => {
  const src = readFileSync(
    path.join(path.dirname(fileURLToPath(import.meta.url)), 'ResumePage.tsx'),
    'utf8',
  );
  assert.match(src, /visibility=\{cur\.visibility\}/);
  assert.doesNotMatch(src, /visibilityChoice/);
});
