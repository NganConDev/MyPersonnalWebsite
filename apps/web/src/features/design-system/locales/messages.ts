import { en } from './en.ts';
import { vi } from './vi.ts';
import type { Locale } from './location.ts';
export type Copy = typeof en;
export function message(copy: Partial<Copy>, key: keyof Copy, locale: Locale) {
  return copy[key] ? { lang: locale, text: copy[key] } : { lang: 'en', text: en[key] };
}
export const dictionaries = { en, vi };
