'use client';

import { useState, useSyncExternalStore, type ReactNode } from 'react';

const subscribe = () => () => {};

/** Icon-only show/hide for the password field `target` (W7). Rendered only once hydrated, so a
 * page without JavaScript never shows a control that does nothing. */
export function PasswordToggle({
  target,
  show,
  hide,
  showIcon,
  hideIcon,
}: {
  target: string;
  show: string;
  hide: string;
  showIcon: ReactNode;
  hideIcon: ReactNode;
}) {
  const ready = useSyncExternalStore(
    subscribe,
    () => true,
    () => false,
  );
  const [visible, setVisible] = useState(false);
  if (!ready) return null;
  return (
    <button
      type="button"
      className="ws-eye"
      aria-controls={target}
      aria-pressed={visible}
      aria-label={visible ? hide : show}
      title={visible ? hide : show}
      onClick={() => {
        const input = document.getElementById(target);
        if (input instanceof HTMLInputElement) {
          input.type = visible ? 'password' : 'text';
          setVisible(!visible);
          input.focus();
        }
      }}
    >
      {visible ? hideIcon : showIcon}
    </button>
  );
}
