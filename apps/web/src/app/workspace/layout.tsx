import type { Metadata } from 'next';
import type { ReactNode } from 'react';

import { initialAppearance } from '@/features/design-system/access';
import { workspaceCopy } from '@/features/workspace/server';
import '@/app/globals.css';
import '@/features/design-system/tokens.css';
import '@/features/workspace/workspace.css';

// Feature 004 R19: personalized by session, so never prerendered, cached or revalidated.
export const dynamic = 'force-dynamic';
export const revalidate = 0;

export const metadata: Metadata = {
  title: { default: 'Workspace', template: '%s · Workspace' },
  robots: { index: false, follow: false, nocache: true },
};

/**
 * Root of the private workspace: no public chrome (design-proposal §4). The authoritative session
 * check (`GET /auth/session`) runs in `(shell)/layout.tsx`; `proxy.ts` only redirects a missing
 * cookie.
 */
export default async function WorkspaceRootLayout({ children }: { children: ReactNode }) {
  const mode = await initialAppearance();
  const { lang } = await workspaceCopy();
  return (
    <html lang={lang} data-mode={mode} className="ds">
      <body>{children}</body>
    </html>
  );
}
