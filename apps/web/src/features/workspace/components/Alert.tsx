import type { ReactNode } from 'react';

import { Icon } from '@/features/design-system/icons';

const ICON = { error: 'Failed', warning: 'Warning', info: 'Info' } as const;

/** Tinted feedback with an icon and text (DESIGN.md: Owner workspace, Feedback). */
export function Alert({
  kind,
  children,
  live = true,
}: {
  kind: 'error' | 'warning' | 'info';
  children: ReactNode;
  live?: boolean;
}) {
  return (
    <div
      className={`ws-alert ${kind}`}
      role={live ? (kind === 'info' ? 'status' : 'alert') : undefined}
    >
      <Icon name={ICON[kind]} />
      <p>{children}</p>
    </div>
  );
}

/** An empty live region, so a later message is announced. */
export function AlertSlot() {
  return <div className="ws-alert-slot" role="status" aria-live="polite" />;
}

export function Pill({
  kind,
  icon,
  children,
}: {
  kind: 'ok' | 'bad' | 'warn' | 'unknown' | 'info';
  icon: 'Healthy' | 'Failed' | 'Warning' | 'Unknown' | 'Info';
  children: ReactNode;
}) {
  return (
    <span className={`ws-pill ${kind}`}>
      <Icon name={icon} />
      {children}
    </span>
  );
}
