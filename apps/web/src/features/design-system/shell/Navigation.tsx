'use client';
import { type ReactNode, useRef, useState, useEffect, useSyncExternalStore } from 'react';
import type { Copy } from '../locales/messages';
import { sections } from '../locales/location';

function subscribe(listener: () => void) {
  window.addEventListener('hashchange', listener);
  return () => window.removeEventListener('hashchange', listener);
}
type Labels = Pick<Copy, 'nav' | 'menu' | 'close' | (typeof sections)[number]>;
export function Navigation({ labels, children }: { labels: Labels; children: ReactNode }) {
  const [open, setOpen] = useState(false);
  const fragment = useSyncExternalStore(
    subscribe,
    () => location.hash.slice(1),
    () => '',
  );
  const toggle = useRef<HTMLButtonElement>(null);
  const panel = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const narrow = matchMedia('(width < 66rem)');
    let previous: EventTarget | null = document.activeElement;
    function track(event: FocusEvent) {
      previous = event.target;
    }
    function resize() {
      setOpen(false);
      if (narrow.matches && previous instanceof Node && panel.current?.contains(previous))
        toggle.current?.focus();
      if (!narrow.matches && previous === toggle.current)
        panel.current?.querySelector('a')?.focus();
    }
    function escape(e: KeyboardEvent) {
      if (e.key === 'Escape' && toggle.current?.getAttribute('aria-expanded') === 'true') {
        setOpen(false);
        toggle.current.focus();
      }
    }
    document.addEventListener('focusin', track);
    document.addEventListener('keydown', escape);
    narrow.addEventListener('change', resize);
    return () => {
      document.removeEventListener('focusin', track);
      document.removeEventListener('keydown', escape);
      narrow.removeEventListener('change', resize);
    };
  }, []);
  return (
    <>
      <button
        ref={toggle}
        type="button"
        className="menu"
        aria-expanded={open}
        aria-controls="index"
        onClick={() => setOpen(!open)}
      >
        {open ? labels.close : labels.menu}
        <span aria-hidden="true" />
      </button>
      <div id="index" ref={panel} className="index">
        <nav aria-label={labels.nav}>
          {sections.map((id) => (
            <a
              key={id}
              href={'#' + id}
              aria-current={fragment === id ? 'location' : undefined}
              onClick={() => setOpen(false)}
            >
              {labels[id]}
            </a>
          ))}
        </nav>
        {children}
      </div>
    </>
  );
}
