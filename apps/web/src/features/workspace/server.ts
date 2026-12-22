import 'server-only';

import { cookies, headers } from 'next/headers';
import { cache } from 'react';

import { forward, type Forwarded, type Incoming } from './forward.ts';
import { en } from './locales/en.ts';
import { vi } from './locales/vi.ts';

/** The API's internal origin (compose: http://api:8080). */
export function apiBase(): string {
  const base = process.env.API_INTERNAL_URL;
  if (!base) throw new Error('API_INTERNAL_URL is not set');
  return base;
}

/** What the forwarder may pass on from a browser request (research R1). */
export function incomingFrom(h: Pick<Headers, 'get'>): Incoming {
  return {
    cookie: h.get('cookie'),
    origin: h.get('origin'),
    secFetchSite: h.get('sec-fetch-site'),
    forwardedFor: h.get('x-forwarded-for'),
    userAgent: h.get('user-agent'),
  };
}

/**
 * Like `incomingFrom(await headers())`, for Server Components and Actions: the cookie comes from
 * `cookies()`, which already holds a value set earlier in this request (the rotated session
 * after enrollment), where the raw request header would still carry the revoked token.
 */
export async function incomingNow(): Promise<Incoming> {
  const jar = (await cookies()).toString();
  return { ...incomingFrom(await headers()), cookie: jar || null };
}

export type SessionView = {
  level: 'enrollment' | 'full';
  username: string;
  signedInAt: string;
  idleExpiresAt: string;
  absoluteExpiresAt: string;
  reauthenticatedAt?: string;
  csrfToken: string;
};

/** `GET /auth/session` once per render: the authoritative check (FR-017). */
export const currentSession = cache(
  async (): Promise<Forwarded & { session: SessionView | null }> => {
    const r = await forward(apiBase(), 'GET', '/auth/session', await incomingNow());
    return { ...r, session: r.status === 200 ? (r.body as SessionView) : null };
  },
);

export type Copy = Record<keyof typeof en, string>;

/** Workspace language from its own preference cookie (R14); English by default. */
export async function workspaceCopy(): Promise<{ lang: 'en' | 'vi'; t: Copy }> {
  const lang = (await cookies()).get('ws_language')?.value === 'vi' ? 'vi' : 'en';
  return { lang, t: lang === 'vi' ? vi : en };
}

export function fill(template: string, values: Record<string, string | number>): string {
  return template.replace(/\{(\w+)\}/g, (_, k: string) => String(values[k] ?? ''));
}

/** A 303 to `location` that relays the API's cookies unchanged and is never cached. */
export function relay(r: Forwarded, location: string): Response {
  const h = new Headers({ location, 'cache-control': 'private, no-store' });
  for (const c of r.setCookies) h.append('set-cookie', c);
  return new Response(null, { status: 303, headers: h });
}

/** A form field as a bounded string (the API enforces the real limits). */
export function field(form: FormData, name: string, max = 512): string {
  const v = form.get(name);
  return typeof v === 'string' ? v.slice(0, max) : '';
}
