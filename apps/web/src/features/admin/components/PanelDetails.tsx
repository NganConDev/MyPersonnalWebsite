'use client';

import { type ReactNode, useEffect, useRef } from 'react';

/**
 * §5.3: below 64rem the publish panel is a collapsible summary ("Draft · Private · Saved 14:02
 * GMT+7 ▾") shown first (CSS `order`; the DOM keeps it after the form). From 64rem up it is always
 * open and the summary is hidden. Server-rendered `open`, so without JavaScript it is expanded.
 */
export function PanelDetails({ summary, children }: { summary: ReactNode; children: ReactNode }) {
  const ref = useRef<HTMLDetailsElement>(null);
  useEffect(() => {
    const mq = window.matchMedia('(min-width: 64rem)');
    const sync = () => {
      if (ref.current) ref.current.open = mq.matches;
    };
    sync();
    mq.addEventListener('change', sync);
    return () => mq.removeEventListener('change', sync);
  }, []);
  return (
    <details ref={ref} className="adm-panel-details" open>
      <summary className="adm-panel-summary">{summary}</summary>
      {children}
    </details>
  );
}
