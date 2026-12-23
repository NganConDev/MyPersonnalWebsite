/**
 * Workspace navigation (FR-044, W3, W4). A module is listed only once its page and API work;
 * flip `ready` when a story ships, never before.
 */
import type { IconName } from '@/features/design-system/icons/inventory';

export type Module = {
  key: 'overview' | 'media' | 'account' | 'sessions' | 'security';
  href: string;
  icon: IconName;
  ready: boolean;
};

export const MODULES: readonly Module[] = [
  { key: 'overview', href: '/workspace', icon: 'Overview', ready: true },
  { key: 'media', href: '/workspace/media', icon: 'Media', ready: true },
  { key: 'account', href: '/workspace/settings/account', icon: 'Account', ready: true },
  { key: 'sessions', href: '/workspace/settings/sessions', icon: 'Sessions', ready: true },
  { key: 'security', href: '/workspace/settings/security', icon: 'SecurityActivity', ready: true },
];

export function working(modules: readonly Module[] = MODULES): Module[] {
  return modules.filter((m) => m.ready);
}

/** The labelled phone bottom bar returns once three or more primary modules work (W3). */
export function hasBottomBar(modules: readonly Module[] = MODULES): boolean {
  return working(modules).length >= 3;
}

/** The current module for a path: exact for Overview, by prefix for the others. */
export function current(path: string, modules: readonly Module[] = MODULES): Module | null {
  return (
    working(modules).find((m) =>
      m.href === '/workspace' ? path === m.href : path === m.href || path.startsWith(m.href + '/'),
    ) ?? null
  );
}

export const SIDEBAR_COOKIE = 'ws_sidebar';
export type Sidebar = 'expanded' | 'collapsed';

/** The stored sidebar state; anything unexpected is "unset" (null). */
export function sidebarState(raw: string | null | undefined): Sidebar | null {
  return raw === 'expanded' || raw === 'collapsed' ? raw : null;
}
