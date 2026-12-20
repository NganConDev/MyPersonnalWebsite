import { cookies } from 'next/headers';
import { readPreference } from './preferences';
import { validLocale } from './locales/location';
import { notFound } from 'next/navigation';
import { connection } from 'next/server';

export function previewEnabled() {
  return process.env.APP_ENV === 'development';
}

export async function previewLocale(params: Promise<{ locale: string }>) {
  await connection();
  const { locale } = await params;
  if (!previewEnabled() || !validLocale(locale)) notFound();
  return locale;
}

// The standalone server's internal URL differs from the loopback Caddy origin.
export function previewOrigin(headers: Pick<Headers, 'get'>) {
  const host = headers.get('host') ?? '';
  const local = /^(localhost|127\.0\.0\.1|\[::1\])(:\d+)?$/.test(host) ? host : 'localhost';
  return new URL((headers.get('x-forwarded-proto') === 'https' ? 'https://' : 'http://') + local);
}

export async function initialAppearance() {
  const jar = await cookies();
  return readPreference('appearance', ...jar.getAll('ds_appearance').map((c) => c.value));
}
