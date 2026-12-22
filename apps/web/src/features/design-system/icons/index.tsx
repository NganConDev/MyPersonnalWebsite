import { createElement } from 'react';
import type { IconName } from './inventory';
import paths from './paths.json';

type IconNode = [string, Record<string, string>][];

/**
 * Lucide path data (ISC, and MIT for Feather-derived icons: see LUCIDE-LICENSE), copied from the
 * pinned lucide-react by `scripts/icons.mjs` into paths.json
 * and drawn on the server: no Lucide module, and so no Lucide runtime, reaches the browser.
 */
const data = paths.icons as unknown as Record<IconName, IconNode>;

/** Every concept this module can draw, in inventory order (for the design-system specimen). */
export const iconNames = Object.keys(data) as IconName[];

/** A decorative icon: hidden from assistive technology; size and colour come from CSS. */
export function Icon({ name, className }: { name: IconName; className?: string }) {
  const node = data[name];
  if (!node?.length) throw new Error(`Icon: no path data for ${String(name)}`);
  return (
    <svg
      className={className ? `icon ${className}` : 'icon'}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth={1.75}
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
      focusable="false"
    >
      {node.map(([tag, attrs]) => createElement(tag, attrs))}
    </svg>
  );
}
