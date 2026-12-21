'use client';
import { usePathname } from 'next/navigation';
import { type ReactNode, useRef, useState, useEffect, useSyncExternalStore } from 'react';

function subscribe(listener: () => void) {
  window.addEventListener('hashchange', listener);
  return () => window.removeEventListener('hashchange', listener);
}

/** `#section` items mark the current section; path items mark the current page. */
export type NavItem = { href: string; label: string; icon?: ReactNode };

export function Navigation({
  labels,
  icons,
  items,
  action,
  children,
}: {
  labels: { nav: string; menu: string };
  /** Menu and close icons, rendered on the server (DESIGN.md: Icons). */
  icons?: { open: ReactNode; close: ReactNode };
  items: NavItem[];
  /** The one primary action: beside the menu button when compact, after the links when wide. */
  action?: ReactNode;
  children: ReactNode;
}) {
  const [open, setOpen] = useState(false);
  const pathname = usePathname();
  const fragment = useSyncExternalStore(
    subscribe,
    () => location.hash.slice(1),
    () => '',
  );
  const toggle = useRef<HTMLButtonElement>(null);
  const panel = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const narrow = matchMedia('(width < 75rem)');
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
  const current = (href: string) => {
    if (href.startsWith('#')) return fragment === href.slice(1) ? 'location' : undefined;
    return pathname === href || pathname.startsWith(href + '/') ? 'page' : undefined;
  };
  return (
    <>
      {action && <span className="reach compact">{action}</span>}
      <button
        ref={toggle}
        type="button"
        className="menu"
        aria-expanded={open}
        aria-controls="index"
        onClick={() => setOpen(!open)}
      >
        {icons && (
          <span className="menu-icon" aria-hidden="true">
            {icons.open}
            {icons.close}
          </span>
        )}
        {labels.menu}
      </button>
      <div id="index" ref={panel} className="index">
        <nav aria-label={labels.nav}>
          {items.map(({ href, label, icon }) => (
            <a
              key={href}
              href={href}
              className={icon ? 'with-icon' : undefined}
              aria-current={current(href)}
              onClick={() => setOpen(false)}
            >
              {icon}
              {label}
            </a>
          ))}
        </nav>
        {action && <span className="reach wide">{action}</span>}
        {children}
      </div>
    </>
  );
}
