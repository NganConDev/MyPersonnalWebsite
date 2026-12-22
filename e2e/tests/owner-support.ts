/**
 * Feature 004 e2e owner (T046, T059). Resets the singleton owner of the running compose stack
 * and creates `e2e.owner` through the real CLI. Destructive, so it runs only with
 * E2E_OWNER_RESET=1, and refuses when an owner with another username exists: a real owner is
 * never touched. The TOTP secret is read from the enroll page like an authenticator app would.
 */
import { execFileSync } from 'node:child_process';
import { createHmac } from 'node:crypto';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

import { expect, type Page } from '@playwright/test';

export const USERNAME = 'e2e.owner';
export const PASSWORD = 'harbor-quartz-meadow-77';
export const enabled = process.env.E2E_OWNER_RESET === '1';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '../..');
const compose = ['compose', '--env-file', `${root}/.env`, '-f', `${root}/infra/compose.yaml`];

function sql(statement: string): string {
  return execFileSync(
    'docker',
    [
      ...compose,
      'exec',
      '-T',
      'db',
      'sh',
      '-c',
      'psql -v ON_ERROR_STOP=1 -U "$POSTGRES_USER" -d "$POSTGRES_DB" -tA',
    ],
    { input: statement, encoding: 'utf8' },
  ).trim();
}

/** Clears rate limits so each test starts from the same point. */
export function resetThrottles(): void {
  sql(`DELETE FROM auth_throttle; UPDATE owner SET failed_attempts = 0, next_attempt_at = NULL;`);
}

/** Removes the e2e owner and everything that hangs off it, then creates it again. */
export function freshOwner(): void {
  const existing = sql('SELECT username FROM owner');
  if (existing && existing !== USERNAME) {
    throw new Error(`refusing to reset: the owner '${existing}' is not the e2e owner`);
  }
  sql(`BEGIN;
    DELETE FROM sessions; DELETE FROM recovery_codes; DELETE FROM owner_totp;
    DELETE FROM auth_challenges; DELETE FROM auth_throttle; DELETE FROM owner;
    COMMIT;`);
  execFileSync(
    'docker',
    [
      ...compose,
      'run',
      '--rm',
      '--no-deps',
      '-T',
      'api',
      'owner',
      'create',
      '--username',
      USERNAME,
    ],
    { input: PASSWORD + '\n', stdio: ['pipe', 'ignore', 'inherit'] },
  );
}

function base32(key: string): Buffer {
  const a = 'ABCDEFGHIJKLMNOPQRSTUVWXYZ234567';
  let bits = '';
  for (const c of key.replace(/\s+/g, '')) bits += a.indexOf(c).toString(2).padStart(5, '0');
  const out: number[] = [];
  for (let i = 0; i + 8 <= bits.length; i += 8) out.push(parseInt(bits.slice(i, i + 8), 2));
  return Buffer.from(out);
}

const used = new Set<number>();

/** A code for a time step not used before in this run (Rust refuses a replayed step). */
export async function freshCode(key: string): Promise<string> {
  let step = Math.floor(Date.now() / 30000);
  while (used.has(step)) {
    await new Promise((r) => setTimeout(r, 1000));
    step = Math.floor(Date.now() / 30000);
  }
  used.add(step);
  const msg = Buffer.alloc(8);
  msg.writeBigUInt64BE(BigInt(step));
  const h = createHmac('sha1', base32(key)).update(msg).digest();
  const o = h[h.length - 1]! & 15;
  const n = (h.readUInt32BE(o) & 0x7fffffff) % 1_000_000;
  return String(n).padStart(6, '0');
}

export async function signInPassword(page: Page, password = PASSWORD, username = USERNAME) {
  await page.getByLabel('Username').fill(username);
  await page.getByLabel('Password', { exact: true }).fill(password);
  await page.getByRole('button', { name: 'Sign in' }).click();
}

/** Enrolls from the enroll page and returns the setup key. */
export async function enroll(page: Page): Promise<string> {
  await expect(page).toHaveURL(/\/workspace\/enroll$/);
  await page.getByRole('button', { name: 'Show my setup key' }).click();
  const key = (await page.locator('.ws-key-value').textContent())!.trim();
  await page.getByLabel('Code from the app').fill(await freshCode(key));
  await page.getByRole('button', { name: 'Verify' }).click();
  await expect(page.getByRole('heading', { name: 'Save your recovery codes' })).toBeVisible();
  return key;
}

/** Sign out from the workspace through the account menu (a native disclosure). */
export async function signOut(page: Page) {
  await page.locator('.ws-account > summary').click();
  await page.getByRole('button', { name: 'Sign out' }).click();
}

/** Test-only, isolated stack: removes every security event (the runtime role never can). */
export function clearEvents(): void {
  sql('DELETE FROM security_events;');
}

/** Test-only: inserts `n` informational events, for paging. */
export function addEvents(n: number): void {
  sql(
    `INSERT INTO security_events (event_type, outcome)
     SELECT 'throttle_cleared', 'info' FROM generate_series(1, ${Math.trunc(n)});`,
  );
}
