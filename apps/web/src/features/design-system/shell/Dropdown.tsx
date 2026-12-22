'use client';

import { useEffect, useId, useRef, useState, type ReactNode } from 'react';

/**
 * A disclosure button and its panel (DESIGN.md: Masthead, FR-018). Escape closes it and returns
 * focus to the button; a pointer press outside or focus moving out closes it too, so opening one
 * dropdown closes the other. CSS hides a closed panel only when scripting is enabled; without
 * JavaScript the button is hidden and the panel shows inline, so its links still work.
 */
export function Dropdown({
  className,
  button,
  expand,
  children,
}: {
  className: string;
  /** The button's content: its accessible name and visible value. */
  button: ReactNode;
  /** The chevron, rendered on the server. */
  expand: ReactNode;
  /** The panel. A pointer choice (a link or an input) closes it and returns focus to the button;
   * keyboard choices keep it open, and Escape closes it. */
  children: ReactNode;
}) {
  const [open, setOpen] = useState(false);
  const root = useRef<HTMLDivElement>(null);
  const toggle = useRef<HTMLButtonElement>(null);
  const panel = useId();
  const close = (focus = false) => {
    setOpen(false);
    if (focus) toggle.current?.focus();
  };
  useEffect(() => {
    if (!open) return;
    const outside = (event: PointerEvent) => {
      if (!root.current?.contains(event.target as Node)) setOpen(false);
    };
    document.addEventListener('pointerdown', outside);
    return () => document.removeEventListener('pointerdown', outside);
  }, [open]);
  return (
    <div
      ref={root}
      className={`dropdown ${className}`}
      data-open={open || undefined}
      onKeyDown={(event) => {
        if (event.key !== 'Escape' || !open) return;
        // Keep the compact menu open: this Escape belongs to the dropdown. React listens on the
        // document, like the menu, so only stopImmediatePropagation keeps it from the menu.
        event.nativeEvent.stopImmediatePropagation();
        close(true);
      }}
      onBlur={(event) => {
        const next = event.relatedTarget as Node | null;
        if (next && !event.currentTarget.contains(next)) setOpen(false);
      }}
    >
      <button
        ref={toggle}
        type="button"
        className="dropdown-button"
        aria-expanded={open}
        aria-controls={panel}
        onClick={() => setOpen((value) => !value)}
      >
        {button}
        <span className="dropdown-expand">{expand}</span>
      </button>
      <div
        id={panel}
        className="dropdown-panel"
        onClick={(event) => {
          // detail is 0 for clicks made with the keyboard. Defer so the choice applies first.
          const option = (event.target as Element).closest('a, label, input');
          if (event.detail > 0 && option) setTimeout(() => close(true));
        }}
      >
        {children}
      </div>
    </div>
  );
}
