/**
 * Workspace navigation (FR-044, W3, W4). A module is listed only once its page and API work;
 * flip `ready` when a story ships, never before.
 */
import type { IconName } from '@/features/design-system/icons/inventory';

export type Group = 'top' | 'content' | 'settings';

export type Module = {
  key: 'overview' | 'portfolio' | 'media' | 'account' | 'sessions' | 'security';
  href: string;
  icon: IconName;
  ready: boolean;
  group: Group;
  /**
   * Phone bottom-bar priority (C2): lower wins one of the three slots; undefined means More only.
   * Data-driven so 006 New post and 008 Log activity take a slot by adding a module with a lower
   * number, which pushes Media, then Portfolio, into More.
   */
  bar?: number;
  /** Other path prefixes that belong to this module (the shared preview route). */
  also?: readonly string[];
};

export const MODULES: readonly Module[] = [
  { key: 'overview', href: '/workspace', icon: 'Overview', ready: true, group: 'top', bar: 1 },
  {
    key: 'portfolio',
    href: '/workspace/portfolio',
    icon: 'Portfolio',
    ready: true,
    group: 'content',
    bar: 2,
    also: ['/workspace/preview'],
  },
  { key: 'media', href: '/workspace/media', icon: 'Media', ready: true, group: 'content', bar: 3 },
  {
    key: 'account',
    href: '/workspace/settings/account',
    icon: 'Account',
    ready: true,
    group: 'settings',
  },
  {
    key: 'sessions',
    href: '/workspace/settings/sessions',
    icon: 'Sessions',
    ready: true,
    group: 'settings',
  },
  {
    key: 'security',
    href: '/workspace/settings/security',
    icon: 'SecurityActivity',
    ready: true,
    group: 'settings',
  },
];

/** Bottom-bar slots besides More (C2: at most four labelled items, the fourth being More). */
export const BAR_SLOTS = 3;

/** The modules that take a bottom-bar slot, in priority order. */
export function barCells(modules: readonly Module[] = MODULES): Module[] {
  return working(modules)
    .filter((m) => m.bar !== undefined)
    .sort((a, b) => (a.bar as number) - (b.bar as number))
    .slice(0, BAR_SLOTS);
}

/** Everything the bar does not show: listed in the More sheet. */
export function moreModules(modules: readonly Module[] = MODULES): Module[] {
  const cells = new Set(barCells(modules).map((m) => m.key));
  return working(modules).filter((m) => !cells.has(m.key));
}

export type NavSection = { group: Group; modules: Module[] };

/**
 * Rail sections in order (C1). A group label appears only once the group has two working modules;
 * a single-module group renders without a label. `top` is never labelled.
 */
export function sections(
  modules: readonly Module[] = MODULES,
): (NavSection & { labelled: boolean })[] {
  const order: Group[] = ['top', 'content', 'settings'];
  return order
    .map((group) => ({ group, modules: working(modules).filter((m) => m.group === group) }))
    .filter((s) => s.modules.length > 0)
    .map((s) => ({ ...s, labelled: s.group !== 'top' && s.modules.length >= 2 }));
}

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
      m.href === '/workspace'
        ? path === m.href
        : [m.href, ...(m.also ?? [])].some((h) => path === h || path.startsWith(h + '/')),
    ) ?? null
  );
}

export const SIDEBAR_COOKIE = 'ws_sidebar';
export type Sidebar = 'expanded' | 'collapsed';

/** The stored sidebar state; anything unexpected is "unset" (null). */
export function sidebarState(raw: string | null | undefined): Sidebar | null {
  return raw === 'expanded' || raw === 'collapsed' ? raw : null;
}
