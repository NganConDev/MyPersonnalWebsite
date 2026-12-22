'use client';

import { useState, useSyncExternalStore, type ReactNode } from 'react';

const subscribe = () => () => {};

/**
 * Copies `text`. Shown only once hydrated and only where the clipboard is available. Icon-only
 * (FR-008: Copy) keeps its name in `aria-label` and a tooltip; "Copied" is announced politely.
 */
export function CopyButton({
  text,
  label,
  copied,
  icon,
  done: doneIcon,
  iconOnly = false,
}: {
  text: string;
  label: string;
  copied: string;
  icon?: ReactNode;
  done?: ReactNode;
  iconOnly?: boolean;
}) {
  const ready = useSyncExternalStore(
    subscribe,
    () => typeof navigator !== 'undefined' && !!navigator.clipboard,
    () => false,
  );
  const [done, setDone] = useState(false);
  if (!ready) return null;
  const name = done ? copied : label;
  return (
    <button
      type="button"
      className={iconOnly ? 'ws-btn icon' : 'ws-btn secondary'}
      aria-label={iconOnly ? name : undefined}
      title={iconOnly ? name : undefined}
      onClick={() => {
        void navigator.clipboard.writeText(text).then(() => setDone(true));
      }}
    >
      {done ? doneIcon : icon}
      {iconOnly ? (
        <span className="sr-only" aria-live="polite">
          {done ? copied : ''}
        </span>
      ) : (
        <span aria-live="polite">{name}</span>
      )}
    </button>
  );
}
