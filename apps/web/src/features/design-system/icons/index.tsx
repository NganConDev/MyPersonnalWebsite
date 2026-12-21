import { createElement } from 'react';
import * as House from 'lucide-react/icons/house';
import * as FolderKanban from 'lucide-react/icons/folder-kanban';
import * as BriefcaseBusiness from 'lucide-react/icons/briefcase-business';
import * as UserRound from 'lucide-react/icons/user-round';
import * as Mail from 'lucide-react/icons/mail';
import * as FileText from 'lucide-react/icons/file-text';
import * as Menu from 'lucide-react/icons/menu';
import * as X from 'lucide-react/icons/x';
import * as Languages from 'lucide-react/icons/languages';
import * as Sun from 'lucide-react/icons/sun';
import * as Moon from 'lucide-react/icons/moon';
import * as Monitor from 'lucide-react/icons/monitor';
import * as Eye from 'lucide-react/icons/eye';
import * as Download from 'lucide-react/icons/download';
import * as Copy from 'lucide-react/icons/copy';
import * as Check from 'lucide-react/icons/check';
import * as CircleExclamationPoint from 'lucide-react/icons/circle-exclamation-point';
import * as AtSign from 'lucide-react/icons/at-sign';
import * as ArrowUpRight from 'lucide-react/icons/arrow-up-right';
import * as ArrowUp from 'lucide-react/icons/arrow-up';
import * as IdCard from 'lucide-react/icons/id-card';
import * as CalendarDays from 'lucide-react/icons/calendar-days';
import * as UsersRound from 'lucide-react/icons/users-round';
import * as Layers from 'lucide-react/icons/layers';
import * as SearchX from 'lucide-react/icons/search-x';

import type { IconName } from './inventory';

type IconData = { node: [string, Record<string, string>][] };
/** Each per-icon module exports its path data as `__iconData` (lucide-react 1.94.0, pinned). */
type IconModule = { __iconData: IconData };

/**
 * Lucide icons drawn from their path data on the server: no Lucide runtime reaches the browser.
 * This is the only module that may import from lucide-react (eslint no-restricted-imports).
 */
const data: Record<IconName, IconData> = {
  Home: (House as unknown as IconModule).__iconData,
  Projects: (FolderKanban as unknown as IconModule).__iconData,
  Experience: (BriefcaseBusiness as unknown as IconModule).__iconData,
  About: (UserRound as unknown as IconModule).__iconData,
  Contact: (Mail as unknown as IconModule).__iconData,
  Resume: (FileText as unknown as IconModule).__iconData,
  Menu: (Menu as unknown as IconModule).__iconData,
  Close: (X as unknown as IconModule).__iconData,
  Language: (Languages as unknown as IconModule).__iconData,
  ThemeLight: (Sun as unknown as IconModule).__iconData,
  ThemeDark: (Moon as unknown as IconModule).__iconData,
  ThemeSystem: (Monitor as unknown as IconModule).__iconData,
  ResumeView: (Eye as unknown as IconModule).__iconData,
  ResumeDownload: (Download as unknown as IconModule).__iconData,
  Copy: (Copy as unknown as IconModule).__iconData,
  Copied: (Check as unknown as IconModule).__iconData,
  CopyFailed: (CircleExclamationPoint as unknown as IconModule).__iconData,
  Email: (AtSign as unknown as IconModule).__iconData,
  External: (ArrowUpRight as unknown as IconModule).__iconData,
  BackToTop: (ArrowUp as unknown as IconModule).__iconData,
  Role: (IdCard as unknown as IconModule).__iconData,
  Period: (CalendarDays as unknown as IconModule).__iconData,
  Team: (UsersRound as unknown as IconModule).__iconData,
  Technologies: (Layers as unknown as IconModule).__iconData,
  NotFound: (SearchX as unknown as IconModule).__iconData,
};

/** Every concept this module can draw, in inventory order (for the design-system specimen). */
export const iconNames = Object.keys(data) as IconName[];

/** A decorative icon: hidden from assistive technology; size and colour come from CSS. */
export function Icon({ name, className }: { name: IconName; className?: string }) {
  const icon = data[name];
  if (!icon?.node) throw new Error(`Icon: no path data for ${String(name)}`);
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
      {icon.node.map(([tag, attrs]) => createElement(tag, attrs))}
    </svg>
  );
}
