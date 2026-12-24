import assert from 'node:assert/strict';
import { test } from 'node:test';

import {
  backTo,
  decodeProblems,
  decodeUsedBy,
  encodeProblems,
  encodeUsedBy,
  itemPath,
  notice,
  opMethod,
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
