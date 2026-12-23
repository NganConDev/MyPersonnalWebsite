import type { ReactNode } from 'react';

/** §6.7: sticky save bar. Status text is a polite live region; buttons are supplied by the caller. */
export function ActionBar({ status, children }: { status: string; children: ReactNode }) {
  return (
    <div className="adm-actionbar">
      <p role="status" aria-live="polite" className="adm-actionbar-status">
        {status}
      </p>
      <div className="adm-actionbar-buttons">{children}</div>
    </div>
  );
}
