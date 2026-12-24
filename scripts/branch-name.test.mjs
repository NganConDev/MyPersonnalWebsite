import assert from 'node:assert/strict';
import { test } from 'node:test';
import { branchName, parseBranch, specDirectory, TYPES } from './branch-name.mjs';

test('builds names with and without a feature ID', () => {
  assert.equal(
    branchName({ type: 'feat', id: '004', description: 'auth-workspace' }),
    'feat/004-auth-workspace',
  );
  assert.equal(
    branchName({ type: 'fix', id: '003a', description: 'masthead-fit' }),
    'fix/003a-masthead-fit',
  );
  assert.equal(branchName({ type: 'docs', description: 'git-workflow' }), 'docs/git-workflow');
});

test('accepts every documented prefix', () => {
  assert.equal(TYPES.length, 12);
  for (const type of TYPES) assert.ok(parseBranch(`${type}/006a-notification-center`));
});

test('rejects names outside the convention', () => {
  for (const name of [
    'main',
    'develop',
    '004-auth-workspace', // historical Spec Kit form: kept, not used for new branches
    'feature/004-auth',
    'feat/004',
    'feat/004-Auth-Workspace',
    'feat/004_auth',
    'feat/004-auth--workspace',
    'feat/004-auth-',
    'feat/DesignUI_UX',
    'feat/004-auth/extra',
    `feat/${'a'.repeat(240)}`,
  ])
    assert.equal(parseBranch(name), null, name);
  assert.throws(() => branchName({ type: 'feature', description: 'x' }), /type must be/);
  assert.throws(() => branchName({ type: 'feat', id: '4', description: 'x' }), /three digits/);
  assert.throws(() => branchName({ type: 'feat', description: 'Auth Workspace' }), /kebab-case/);
});

test('maps a feature branch to its Spec Kit directory', () => {
  assert.equal(specDirectory('feat/004-auth-workspace'), 'specs/004-auth-workspace');
  assert.equal(specDirectory('fix/003a-brand-and-icons'), 'specs/003a-brand-and-icons');
  assert.equal(specDirectory('docs/git-workflow'), null);
  assert.deepEqual(parseBranch('feat/004-auth-workspace'), {
    type: 'feat',
    id: '004',
    description: 'auth-workspace',
  });
});
