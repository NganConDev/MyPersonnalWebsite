import type { ReactNode } from 'react';

import { initialAppearance } from '@/features/design-system/access';
import { validLocale } from '@/features/design-system/locales/location';
import '@/app/globals.css';
import '@/features/design-system/tokens.css';

export default async function PublicLayout({
  children,
  params,
}: {
  children: ReactNode;
  params: Promise<{ locale: string }>;
}) {
  const { locale } = await params;
  const mode = await initialAppearance();
  return (
    <html lang={validLocale(locale) ? locale : 'en'} data-mode={mode} className="ds">
      <body>{children}</body>
    </html>
  );
}
