import type { Metadata } from 'next';
import type { ReactNode } from 'react';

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
export default function WorkspaceRootLayout({ children }: { children: ReactNode }) {
  return (
    <html lang="en" className="ds">
      <body>{children}</body>
    </html>
  );
}
