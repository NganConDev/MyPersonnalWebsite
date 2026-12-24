// T091 (Feature 004, research R16): p95 under the declared workload: 1 owner, at most 5
// concurrent requests, 20 sessions and 50,000 security events. Session-checked endpoints and
// event pages < 200 ms; Argon2 steps (password sign-in, reauthentication) < 800 ms.
// Opt-in (WORKSPACE_PERF=1) on the isolated stack: it resets the e2e owner and seeds rows.
import { writeFileSync } from 'node:fs';

import { expect, test } from '@playwright/test';

import {
  enabled,
  freshCode,
  freshOwner,
  PASSWORD,
  resetThrottles,
  seedWorkload,
  USERNAME,
} from './owner-support.ts';

test.skip(
  !enabled || process.env.WORKSPACE_PERF !== '1',
  'needs E2E_OWNER_RESET=1 WORKSPACE_PERF=1',
);
test.describe.configure({ timeout: 900_000 });

const API = `${process.env.E2E_BASE_URL ?? 'http://localhost:8080'}/api/v1`;
const ORIGIN = new URL(API).origin;

/** A tiny cookie-carrying client for the JSON API. */
class Client {
  jar = new Map<string, string>();
  csrf = '';
  async call(method: string, path: string, body?: unknown, csrf = this.csrf) {
    const headers: Record<string, string> = { Origin: ORIGIN };
    if (this.jar.size) headers.Cookie = [...this.jar].map(([k, v]) => `${k}=${v}`).join('; ');
    if (csrf) headers['X-CSRF-Token'] = csrf;
    if (body !== undefined) headers['Content-Type'] = 'application/json';
    const started = performance.now();
    const r = await fetch(API + path, {
      method,
      headers,
      body: body === undefined ? undefined : JSON.stringify(body),
      redirect: 'manual',
    });
    const text = await r.text();
    const ms = performance.now() - started;
    for (const c of r.headers.getSetCookie()) {
      const [pair] = c.split(';');
      const i = pair!.indexOf('=');
      const [k, v] = [pair!.slice(0, i), pair!.slice(i + 1)];
      if (v) this.jar.set(k, v);
      else this.jar.delete(k);
    }
    const json = text ? JSON.parse(text) : null;
    if (json && typeof json.csrfToken === 'string') this.csrf = json.csrfToken;
    return { status: r.status, json, ms };
  }
  /** Pre-sign-in token, then the password step: the Argon2 call is the second request. */
  async password() {
    const csrf = await this.call('GET', '/auth/csrf', undefined, '');
    expect(csrf.status).toBe(204);
    const token = this.jar.get('nnk_csrf') ?? this.jar.get('__Host-nnk_csrf') ?? '';
    return this.call('POST', '/auth/sign-in', { username: USERNAME, password: PASSWORD }, token);
  }
}

function p95(samples: number[]) {
  const s = [...samples].sort((a, b) => a - b);
  return s[Math.min(s.length - 1, Math.ceil(0.95 * s.length) - 1)]!;
}

/** `total` requests, `concurrency` at a time; every response must have the expected status. */
async function load(
  total: number,
  concurrency: number,
  status: number,
  run: () => Promise<{ status: number; ms: number }>,
) {
  const samples: number[] = [];
  let next = 0;
  await Promise.all(
    Array.from({ length: concurrency }, async () => {
      while (next < total) {
        next++;
        const r = await run();
        expect(r.status).toBe(status);
        samples.push(r.ms);
      }
    }),
  );
  return samples;
}

test('p95 under the R16 workload', async () => {
  freshOwner();
  resetThrottles();
  // Enroll through the API, keeping the setup key for codes.
  const owner = new Client();
  expect((await owner.password()).json.next).toBe('enroll');
  // `enroll` carries no token: the enrollment session's CSRF token comes from the session view.
  const enrolling = await owner.call('GET', '/auth/session');
  expect(enrolling.json.level).toBe('enrollment');
  const start = await owner.call('POST', '/auth/totp/enrollment');
  expect(start.status).toBe(201);
  const key: string = start.json.setupKey.replace(/\s/g, '');
  const verify = await owner.call('POST', '/auth/totp/enrollment/verify', {
    code: await freshCode(key),
  });
  expect(verify.status).toBe(200);
  await owner.call('GET', '/auth/session');

  // 20 live sessions (this one plus 19) and 50,000 events.
  seedWorkload(19, 50_000);

  const results: Record<
    string,
    { n: number; c: number; p50: number; p95: number; max: number; target: number }
  > = {};
  const record = (name: string, samples: number[], c: number, target: number) => {
    const s = [...samples].sort((a, b) => a - b);
    results[name] = {
      n: s.length,
      c,
      p50: Math.round(s[Math.floor(s.length / 2)]! * 10) / 10,
      p95: Math.round(p95(s) * 10) / 10,
      max: Math.round(s.at(-1)! * 10) / 10,
      target,
    };
    // Saved after every measurement, so a later failure still leaves the numbers taken so far.
    writeFileSync('test-results/workspace-perf.json', JSON.stringify(results, null, 2));
  };

  // Warm-up, then the session-checked reads at 1 and 5 concurrent requests.
  await load(50, 5, 200, () => owner.call('GET', '/auth/session'));
  const deep = await owner.call('GET', '/owner/security-events?limit=25');
  let cursor = deep.json.nextCursor as string;
  for (let i = 0; i < 400; i++) {
    const r = await owner.call(
      'GET',
      `/owner/security-events?before=${encodeURIComponent(cursor)}&limit=50`,
    );
    cursor = r.json.nextCursor ?? cursor;
  }
  for (const c of [1, 5]) {
    record(
      `GET /auth/session c${c}`,
      await load(500, c, 200, () => owner.call('GET', '/auth/session')),
      c,
      200,
    );
    record(
      `GET /owner/account c${c}`,
      await load(300, c, 200, () => owner.call('GET', '/owner/account')),
      c,
      200,
    );
    record(
      `GET /owner/sessions c${c}`,
      await load(300, c, 200, () => owner.call('GET', '/owner/sessions')),
      c,
      200,
    );
    record(
      `GET /owner/security-events (newest) c${c}`,
      await load(300, c, 200, () => owner.call('GET', '/owner/security-events?limit=25')),
      c,
      200,
    );
    record(
      `GET /owner/security-events (20,000 deep) c${c}`,
      await load(300, c, 200, () =>
        owner.call('GET', `/owner/security-events?before=${encodeURIComponent(cursor)}&limit=25`),
      ),
      c,
      200,
    );
  }

  // Argon2: the password step, 5 concurrent, in batches under the per-source limit (10 per
  // 15 minutes), clearing the throttle between batches (test database only).
  const argon: number[] = [];
  for (let batch = 0; batch < 12; batch++) {
    resetThrottles();
    argon.push(...(await load(5, 5, 200, () => new Client().password())));
  }
  record('POST /auth/sign-in (Argon2) c5', argon, 5, 800);

  // Reauthentication (Argon2 + TOTP): one per time step, since a step cannot be reused.
  const reauth: number[] = [];
  for (let i = 0; i < 6; i++) {
    resetThrottles();
    const r = await owner.call('POST', '/auth/reauthenticate', {
      password: PASSWORD,
      code: await freshCode(key),
    });
    expect(r.status).toBe(200);
    reauth.push(r.ms);
  }
  record('POST /auth/reauthenticate (Argon2) c1', reauth, 1, 800);

  console.table(results);
  for (const [name, r] of Object.entries(results)) expect(r.p95, name).toBeLessThan(r.target);
});
