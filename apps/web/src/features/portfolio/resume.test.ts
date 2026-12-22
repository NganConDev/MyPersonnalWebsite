import assert from 'node:assert/strict';
import { test } from 'node:test';

import { emptySet } from '../../content/model.ts';
import type { Resume } from '../../content/model.ts';
import { disposition, pickResume, sizeLabel } from './resume.ts';

test('ASCII names pass through; UTF-8 names get an ASCII fallback and an encoded form', () => {
  assert.equal(
    disposition('inline', 'Alex-Resume-en.pdf'),
    `inline; filename="Alex-Resume-en.pdf"; filename*=UTF-8''Alex-Resume-en.pdf`,
  );
  assert.equal(
    disposition('attachment', 'Nguyễn Văn A – CV.pdf'),
    `attachment; filename="Nguyen Van A _ CV.pdf"; filename*=UTF-8''Nguy%E1%BB%85n%20V%C4%83n%20A%20%E2%80%93%20CV.pdf`,
  );
  assert.equal(
    disposition('inline', 'a"b\\c.pdf'),
    `inline; filename="a_b_c.pdf"; filename*=UTF-8''a%22b%5Cc.pdf`,
  );
});

test('the résumé in the page language wins; otherwise English, marked as a fallback', () => {
  const r = (locale: 'en' | 'vi'): Resume => ({
    locale,
    file: `x-${locale}.pdf`,
    updatedOn: '2026-12-01',
    filename: `x-${locale}.pdf`,
    metadataReviewed: true,
    status: 'verified',
    approvedOn: '2026-12-01',
  });
  const set = emptySet();
  assert.equal(pickResume(set, 'en'), undefined);
  set.resumes = [r('en')];
  assert.deepEqual(pickResume(set, 'vi'), { resume: r('en'), fallback: true });
  set.resumes = [r('en'), r('vi')];
  assert.deepEqual(pickResume(set, 'vi'), { resume: r('vi'), fallback: false });
});

test('sizes round up to whole kilobytes', () => {
  assert.equal(sizeLabel(1, 'en'), '1 KB');
  assert.equal(sizeLabel(150_000, 'en'), '147 KB');
  assert.equal(sizeLabel(1_600_000, 'vi'), '1,5 MB');
});
