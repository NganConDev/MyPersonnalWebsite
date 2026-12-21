'use client';
import { useEffect, useRef } from 'react';
import type { ReactNode } from 'react';

// Swatches use the same CSS aliases as the controls, including light-dark().
export function TokenValues({ children }: { children: ReactNode }) {
  const list = useRef<HTMLUListElement>(null);
  useEffect(() => {
    const device = matchMedia('(prefers-color-scheme: dark)');
    function sync() {
      list.current?.querySelectorAll('[data-swatch]').forEach((el) => {
        const rgb = getComputedStyle(el).backgroundColor.match(/\d+/g);
        const output = el.parentElement?.querySelector('code');
        if (rgb && output)
          output.textContent =
            '#' +
            rgb
              .slice(0, 3)
              .map((v) => Number(v).toString(16).padStart(2, '0'))
              .join('')
              .toUpperCase();
      });
    }
    sync();
    const observer = new MutationObserver(sync);
    observer.observe(document.documentElement, { attributeFilter: ['data-mode'] });
    device.addEventListener('change', sync);
    return () => {
      observer.disconnect();
      device.removeEventListener('change', sync);
    };
  }, []);
  return (
    <ul className="palette" ref={list}>
      {children}
    </ul>
  );
}
