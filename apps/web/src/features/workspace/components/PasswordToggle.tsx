'use client';

import { useState, useSyncExternalStore } from 'react';

const subscribe = () => () => {};

/** Shows or hides the password in the field `target`. Rendered only once hydrated, so a page
 * without JavaScript never shows a control that does nothing. */
export function PasswordToggle({
  target,
  show,
  hide,
}: {
  target: string;
  show: string;
  hide: string;
}) {
  // False during server rendering and before hydration, true afterwards.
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
      className="ws-toggle text-link"
      aria-controls={target}
      aria-pressed={visible}
      onClick={() => {
        const input = document.getElementById(target);
        if (input instanceof HTMLInputElement) {
          input.type = visible ? 'password' : 'text';
          setVisible(!visible);
          input.focus();
        }
      }}
    >
      {visible ? hide : show}
    </button>
  );
}
