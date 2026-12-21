import type { Locale } from '../design-system/locales/location.ts';
import { en } from './locales/en.ts';
import { vi } from './locales/vi.ts';

export const portfolioCopy = { en, vi };

/** Interface copy with `{name}` placeholders filled. */
export function format(template: string, values: Record<string, string | number>) {
  return template.replace(/\{(\w+)\}/g, (_, key: string) => String(values[key] ?? ''));
}

/** "2025-03" → "Mar 2025" / "Th3 2025"; "present" → the localized word. */
export function month(value: string | undefined, locale: Locale, present: string) {
  if (!value || value === 'present') return present;
  const [year, m] = value.split('-').map(Number);
  return new Intl.DateTimeFormat(locale === 'vi' ? 'vi-VN' : 'en-GB', {
    month: 'short',
    year: 'numeric',
    timeZone: 'UTC',
  }).format(new Date(Date.UTC(year!, m! - 1, 1)));
}

export const routes = (l: Locale) => ({
  home: `/${l}`,
  projects: `/${l}/projects`,
  experience: `/${l}/experience`,
  about: `/${l}/about`,
  resume: `/${l}/resume`,
  contact: `/${l}/contact`,
});

/** "Mar 2025 – Present"; a single month when start and end match. */
export function period(p: { start: string; end?: string }, locale: Locale, present: string) {
  const start = month(p.start, locale, present);
  if (p.end === p.start) return start;
  return `${start} – ${month(p.end, locale, present)}`;
}

/** Stable fragment ids, e.g. role-example-corp-2025-03. */
export function anchor(...parts: string[]) {
  return parts
    .join('-')
    .normalize('NFD')
    .replace(/[̀-ͯ]/g, '')
    .replace(/đ/gi, 'd')
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, '-')
    .replace(/^-|-$/g, '');
}
