import type { ReactNode } from 'react';

import { previewLocale, initialAppearance } from '@/features/design-system/access';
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
  const mode = await initialAppearance();
  return (
    <html lang={locale} data-mode={mode} className="ds">
      <body>{children}</body>
    </html>
  );
}
