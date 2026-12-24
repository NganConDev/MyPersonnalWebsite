'use client';

import { useEffect, useRef, type ReactNode } from 'react';

/**
 * The account menu (design-proposal §4): a native disclosure, so the signed-in name and Sign out
 * work without JavaScript. Scripting adds Escape and outside-press closing.
 */
export function AccountMenu({ summary, children }: { summary: ReactNode; children: ReactNode }) {
  const root = useRef<HTMLDetailsElement>(null);
  useEffect(() => {
    const el = root.current;
    if (!el) return;
    const outside = (e: PointerEvent) => {
      if (el.open && !el.contains(e.target as Node)) el.open = false;
    };
    const escape = (e: KeyboardEvent) => {
      if (e.key === 'Escape' && el.open) {
        el.open = false;
        el.querySelector('summary')?.focus();
      }
    };
    document.addEventListener('pointerdown', outside);
    el.addEventListener('keydown', escape);
    return () => {
      document.removeEventListener('pointerdown', outside);
      el.removeEventListener('keydown', escape);
    };
  }, []);
  return (
    <details ref={root} className="ws-account">
      <summary>{summary}</summary>
      <div className="ws-accountpanel">{children}</div>
    </details>
  );
}
