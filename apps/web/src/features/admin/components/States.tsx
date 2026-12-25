import type { ReactNode } from 'react';

import { Icon } from '@/features/design-system/icons';
import { Alert } from '@/features/workspace/components/Alert';

import type { AdminCopy } from '../copy';

/** §6.6: one sentence on what goes here, and the primary action. No illustration. */
export function EmptyState({ message, action }: { message: string; action?: ReactNode }) {
  return (
    <div className="ws-empty adm-empty">
      <p>{message}</p>
      {action}
    </div>
  );
}

/** Rows at the final row height, so nothing shifts when the data arrives. */
export function Skeleton({ rows = 5, label }: { rows?: number; label: string }) {
  return (
    <div className="adm-skeleton" role="status" aria-label={label} aria-busy="true">
      {Array.from({ length: rows }, (_, i) => (
        <span key={i} className="adm-skeleton-row" />
      ))}
    </div>
  );
}

/** Alert plus Retry (a link back to the same URL); nothing half-rendered. */
export function ErrorState({
  t,
  message,
  retryHref,
}: {
  t: AdminCopy;
  message?: string;
  retryHref: string;
}) {
  return (
    <div className="adm-state">
      <Alert kind="error">{message ?? t.errorDefault}</Alert>
      <a className="ws-btn secondary" href={retryHref}>
        <Icon name="Refresh" />
        {t.retry}
      </a>
    </div>
  );
}

export function OfflineState({ t }: { t: AdminCopy }) {
  return (
    <div className="ws-alert warning" role="status">
      <Icon name="Offline" />
      <p>{t.offline}</p>
    </div>
  );
}

/** A refusal that names its reasons or references as links (delete refused, upload refused). */
export function RefusedState({
  title,
  items,
  t,
}: {
  title: string;
  items: { label: string; href?: string }[];
  t: AdminCopy;
}) {
  return (
    <div className="ws-alert error adm-refused" role="alert">
      <Icon name="Failed" />
      <div>
        <p>{title}</p>
        {items.length > 0 && (
          <ul aria-label={t.refusedList}>
            {items.map((i) => (
              <li key={`${i.href ?? ''}${i.label}`}>
                {i.href ? (
                  <a className="ws-link" href={i.href}>
                    {i.label}
                  </a>
                ) : (
                  i.label
                )}
              </li>
            ))}
          </ul>
        )}
      </div>
    </div>
  );
}

/** An info Alert in a live region; stays until the next action. */
export function SuccessNote({ children }: { children: ReactNode }) {
  return <Alert kind="info">{children}</Alert>;
}
