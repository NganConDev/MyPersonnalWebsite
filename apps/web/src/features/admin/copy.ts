import { en } from './locales/en.ts';
import { vi } from './locales/vi.ts';

export type Lang = 'en' | 'vi';
export type AdminCopy = Record<keyof typeof en, string>;

/** Admin copy for the workspace language (`workspaceCopy().lang`). */
export function adminCopy(lang: Lang): AdminCopy {
  return lang === 'vi' ? vi : en;
}

/** `{name}` placeholders, as the workspace's own `fill` (which is server-only). */
export function fill(template: string, values: Record<string, string | number>): string {
  return template.replace(/\{(\w+)\}/g, (_, k: string) => String(values[k] ?? ''));
}
