import assert from 'node:assert/strict';
import { test } from 'node:test';

import { anchor, format, month, period, portfolioCopy } from './copy.ts';

test('both languages define every interface string with the same placeholders', () => {
  const { en, vi } = portfolioCopy;
  assert.deepEqual(Object.keys(vi).sort(), Object.keys(en).sort());
  for (const key of Object.keys(en) as (keyof typeof en)[]) {
    assert.ok(vi[key].trim(), key);
    const slots = (s: string) => (s.match(/\{\w+\}/g) ?? []).sort();
    assert.deepEqual(slots(vi[key]), slots(en[key]), key);
  }
});

test('placeholders and month formatting', () => {
  assert.equal(format('Updated {year}', { year: 2026 }), 'Updated 2026');
  assert.equal(month('2025-03', 'en', 'Present'), 'Mar 2025');
  assert.match(month('2025-03', 'vi', 'Hiện tại'), /3.*2025/);
  assert.equal(month('present', 'en', 'Present'), 'Present');
  assert.equal(month(undefined, 'vi', 'Hiện tại'), 'Hiện tại');
});

test('periods read as a range with an en dash, ongoing as Present', () => {
  assert.equal(period({ start: '2025-03', end: 'present' }, 'en', 'Present'), 'Mar 2025 – Present');
  assert.equal(period({ start: '2025-03' }, 'en', 'Present'), 'Mar 2025 – Present');
  assert.equal(period({ start: '2023-06', end: '2023-06' }, 'en', 'Present'), 'Jun 2023');
  assert.match(period({ start: '2019-09', end: '2023-06' }, 'vi', 'Hiện tại'), /2019 – .*2023/);
});

test('anchors are stable kebab-case ids', () => {
  assert.equal(anchor('role', 'Example Corp', '2025-03'), 'role-example-corp-2025-03');
  assert.equal(anchor('role', 'Đại học Mẫu', '2019-09'), 'role-dai-hoc-mau-2019-09');
});
