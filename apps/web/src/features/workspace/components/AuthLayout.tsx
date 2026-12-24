import type { ReactNode } from 'react';

import { Icon } from '@/features/design-system/icons';

import type { Copy } from '../server';
import { Prefs } from './Prefs';
import { TimezoneSync } from './TimezoneSync';

/** The sign-in family's layout (design-proposal §3): top bar and one centred card. */
export function AuthLayout({
  lang,
  t,
  zone,
  wide,
  bar,
  children,
}: {
  lang: 'en' | 'vi';
  t: Copy;
  /** The stored zone, if any; the browser's zone is saved when it differs. */
  zone?: string;
  wide?: boolean;
  /** Extra controls for the top bar's end (Sign out during enrollment). */
  bar?: ReactNode;
  children: ReactNode;
}) {
  return (
    <div className="ws-auth" lang={lang}>
      <TimezoneSync current={zone ?? ''} refresh={false} />
      <header className="ws-authbar">
        <a className="ws-back" href={`/${lang}`}>
          <Icon name="Back" />
          <span>{t.backToWebsite}</span>
        </a>
        <div className="ws-authbar-end">
          {bar}
          <Prefs lang={lang} t={t} />
        </div>
      </header>
      <main className="ws-authmain" id="main">
        <div className={wide ? 'ws-card ws-authcard wide' : 'ws-card ws-authcard'}>
          {/* The NNK monogram (DESIGN.md: Brand); decorative, the heading names the page. */}
          {/* eslint-disable-next-line @next/next/no-img-element */}
          <img
            className="ws-mark"
            src="/brand/mark-32.png"
            srcSet="/brand/mark-32.png 1x, /brand/mark-64.png 2x, /brand/mark-96.png 3x"
            width={79}
            height={32}
            alt=""
          />
          {children}
        </div>
      </main>
    </div>
  );
}
