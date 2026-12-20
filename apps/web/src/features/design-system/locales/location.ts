import { languages } from '../preferences.ts';
export type Locale = (typeof languages)[number];
export const sections = ['typography', 'color', 'components'] as const;
export function validLocale(value: string): value is Locale {
  return languages.some((l) => l === value);
}
export function localized(lang: Locale, location?: Pick<Location, 'search' | 'hash'>) {
  return '/' + lang + '/dev/design-system' + (location?.search ?? '') + (location?.hash ?? '');
}
