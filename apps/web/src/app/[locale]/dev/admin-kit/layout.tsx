import type { ReactNode } from 'react';

import { previewLocale, initialAppearance } from '@/features/design-system/access';
import '@/app/globals.css';
import '@/features/design-system/tokens.css';
import '@/features/workspace/workspace.css';
import '@/features/admin/admin.css';

/** Dev-only (404 unless APP_ENV=development, see previewLocale). */
export default async function AdminKitLayout({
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
