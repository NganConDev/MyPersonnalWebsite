import type { ReactNode } from 'react';
import { cookies } from 'next/headers';
import { previewLocale } from '@/features/design-system/access';
import { newsreader, geist, jetbrains } from '@/features/design-system/fonts';
import { readPreference } from '@/features/design-system/preferences';
import '@/app/globals.css';
import '@/features/design-system/tokens.css';

export default async function PreviewLayout({
  children,
  params,
}: {
  children: ReactNode;
  params: Promise<{ locale: string }>;
}) {
  const locale = await previewLocale(params);
  const jar = await cookies();
  const mode = readPreference('appearance', ...jar.getAll('ds_appearance').map((c) => c.value));
  return (
    <html
      lang={locale}
      data-mode={mode}
      className={['ds', newsreader.variable, geist.variable, jetbrains.variable].join(' ')}
    >
      <body>{children}</body>
    </html>
  );
}
