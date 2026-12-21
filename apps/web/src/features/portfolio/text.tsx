import type { ElementType } from 'react';

import { localize } from '@/content/load';
import type { Locale, Text } from '@/content/model';

/** Localized content text, marked with its language when it falls back to English. */
export function T({
  value,
  locale,
  as: Tag = 'span',
  className,
}: {
  value?: Text;
  locale: Locale;
  as?: ElementType;
  className?: string;
}) {
  const { text, lang } = localize(value, locale);
  if (!text) return null;
  return (
    <Tag lang={lang === locale ? undefined : lang} className={className}>
      {text}
    </Tag>
  );
}
