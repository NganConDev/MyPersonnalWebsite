'use client';

import { useState, useSyncExternalStore } from 'react';

const subscribe = () => () => {};

/** Copies `text`. Shown only once hydrated and only where the clipboard is available. */
export function CopyButton({
  text,
  label,
  copied,
  className = 'action secondary',
}: {
  text: string;
  label: string;
  copied: string;
  className?: string;
}) {
  const ready = useSyncExternalStore(
    subscribe,
    () => typeof navigator !== 'undefined' && !!navigator.clipboard,
    () => false,
  );
  const [done, setDone] = useState(false);
  if (!ready) return null;
  return (
    <button
      type="button"
      className={className}
      onClick={() => {
        void navigator.clipboard.writeText(text).then(() => setDone(true));
      }}
    >
      <span aria-live="polite">{done ? copied : label}</span>
    </button>
  );
}
