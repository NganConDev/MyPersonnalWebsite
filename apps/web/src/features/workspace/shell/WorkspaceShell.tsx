import { cookies, headers } from 'next/headers';
import Link from 'next/link';
import type { ReactNode } from 'react';

import { Icon } from '@/features/design-system/icons';

import { Prefs } from '../components/Prefs';
import { ZonedTime } from '../components/ZonedTime';
import { TimezoneSync } from '../components/TimezoneSync';
import { MODULES, SIDEBAR_COOKIE, current, hasBottomBar, sidebarState, working } from '../nav';
import { fill, type Copy, type SessionView as Session } from '../server';
import { zoned } from '../time';
import { AccountMenu } from './AccountMenu';

function Brand({ t }: { t: Copy }) {
  return (
    <Link className="ws-brand" href="/workspace" prefetch={false}>
      {/* The NNK monogram (DESIGN.md: Brand); decorative, the label names the link. */}
      {/* eslint-disable-next-line @next/next/no-img-element */}
      <img
        src="/brand/mark-24.png"
        srcSet="/brand/mark-24.png 1x, /brand/mark-48.png 2x, /brand/mark-72.png 3x"
        width={59}
        height={24}
        alt=""
      />
      <span className="ws-collapsible">{t.workspace}</span>
    </Link>
  );
}

function NavList({ t, path, tooltips }: { t: Copy; path: string; tooltips?: boolean }) {
  const here = current(path);
  return (
    <ul className="ws-navlist">
      {working(MODULES).map((m) => (
        <li key={m.key}>
          <Link
            href={m.href}
            prefetch={false}
            aria-current={here?.key === m.key ? 'page' : undefined}
            // Collapsed items keep their visible-text name for assistive technology; the tooltip
            // is for pointer users (W4).
            title={tooltips ? t[m.key] : undefined}
          >
            <Icon name={m.icon} />
            <span className="ws-collapsible">{t[m.key]}</span>
          </Link>
        </li>
      ))}
    </ul>
  );
}

function SignOut({ t, csrf, className }: { t: Copy; csrf: string; className: string }) {
  return (
    <form method="post" action="/workspace/sign-out">
      <input type="hidden" name="csrf" value={csrf} />
      <button type="submit" className={className}>
        <Icon name="SignOut" />
        {t.signOut}
      </button>
    </form>
  );
}

/**
 * The owner workspace frame (design-proposal §4, W2–W5): a collapsible sidebar from 768 px, a
 * menu sheet below it, and a labelled bottom bar once three primary modules work. Only working
 * modules are listed (FR-044, FR-053). Every control is a link or a form, so it works without
 * JavaScript; scripting only adds the browser's zone (W5).
 */
export async function WorkspaceShell({
  session,
  lang,
  t,
  zone,
  children,
}: {
  session: Session;
  lang: 'en' | 'vi';
  t: Copy;
  zone: string;
  children: ReactNode;
}) {
  const path = (await headers()).get('x-pathname') ?? '/workspace';
  const sidebar = sidebarState((await cookies()).get(SIDEBAR_COOKIE)?.value);
  const tz = zoned(new Date(), zone, lang)!;
  const site = `/${lang}`;
  return (
    <div className="ws-app" data-sidebar={sidebar ?? 'auto'} lang={lang}>
      <TimezoneSync current={zone} />
      <a className="ws-skip" href="#main">
        {t.skip}
      </a>
      <aside className="ws-sidebar">
        <Brand t={t} />
        <nav aria-label={t.nav}>
          <NavList t={t} path={path} tooltips />
        </nav>
        <div className="ws-sidefoot">
          <a className="ws-navitem" href={site} title={t.backToWebsite}>
            <Icon name="Back" />
            <span className="ws-collapsible">{t.backToWebsite}</span>
          </a>
          <form method="post" action="/workspace/preferences/sidebar">
            <input type="hidden" name="next" value={path} />
            {/* CSS shows the one that applies to the current width and state. */}
            <button
              type="submit"
              name="state"
              value="collapsed"
              className="ws-navitem ws-collapse"
              title={t.collapseSidebar}
            >
              <Icon name="SidebarCollapse" />
              <span className="ws-collapsible">{t.collapseSidebar}</span>
            </button>
            <button
              type="submit"
              name="state"
              value="expanded"
              className="ws-navitem ws-expand"
              aria-label={t.expandSidebar}
              title={t.expandSidebar}
            >
              <Icon name="SidebarExpand" />
            </button>
          </form>
        </div>
      </aside>
      <div className="ws-body">
        <header className="ws-header">
          <details className="ws-sheet">
            <summary aria-label={t.menu} title={t.menu}>
              <Icon name="Menu" className="open" />
              <Icon name="Close" className="close" />
            </summary>
            <div className="ws-sheetpanel">
              <nav aria-label={t.nav}>
                <NavList t={t} path={path} />
              </nav>
              <Prefs lang={lang} t={t} compact />
              <a className="ws-navitem" href={site}>
                <Icon name="Back" />
                {t.backToWebsite}
              </a>
              <SignOut t={t} csrf={session.csrfToken} className="ws-navitem" />
            </div>
          </details>
          <span className="ws-phonebrand">
            <Brand t={t} />
          </span>
          <div className="ws-headend">
            <span className="ws-tzchip" title={tz.zone}>
              <Icon name="Time" />
              {tz.label}
            </span>
            <span className="ws-wideonly">
              <Prefs lang={lang} t={t} />
            </span>
            <AccountMenu
              summary={
                <>
                  <span className="ws-avatar" aria-hidden="true">
                    {session.username.slice(0, 1).toUpperCase()}
                  </span>
                  <span className="sr-only">{t.accountMenu}: </span>
                  <span className="ws-username">{session.username}</span>
                  <Icon name="Expand" className="ws-chev" />
                </>
              }
            >
              <p className="ws-menuhead">
                {fill(t.signedInAt, { time: '' }).trim()}{' '}
                <ZonedTime value={session.signedInAt} zone={zone} lang={lang} />
              </p>
              <a className="ws-navitem" href={site}>
                <Icon name="Back" />
                {t.backToWebsite}
              </a>
              <SignOut t={t} csrf={session.csrfToken} className="ws-navitem" />
            </AccountMenu>
          </div>
        </header>
        {children}
        {hasBottomBar() && (
          <nav className="ws-bottombar" aria-label={t.bottomNav}>
            <NavList t={t} path={path} />
          </nav>
        )}
      </div>
    </div>
  );
}
