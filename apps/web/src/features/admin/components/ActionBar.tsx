import type { ReactNode } from 'react';

/**
 * §6.7: sticky save bar. Status text is a polite live region; buttons are supplied by the caller.
 * `above` is a full-width first row (the unsaved-changes leave bar), so no offset is guessed.
 */
export function ActionBar({
  status,
  children,
  above,
}: {
  status: string;
  children: ReactNode;
  above?: ReactNode;
}) {
  return (
    <div className="adm-actionbar">
      {above}
      <p role="status" aria-live="polite" className="adm-actionbar-status">
        {status}
      </p>
      <div className="adm-actionbar-buttons">{children}</div>
    </div>
  );
}
