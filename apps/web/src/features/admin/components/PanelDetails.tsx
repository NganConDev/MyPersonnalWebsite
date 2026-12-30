'use client';

import { type ReactNode, useEffect, useRef } from 'react';

import { panelOpen } from '../publish';

/**
 * §5.3: below 64rem the publish panel is a collapsible summary ("Draft · Private · Saved 14:02
 * GMT+7 ▾") shown first (CSS `order`; the DOM keeps it after the form). From 64rem up it is always
 * open and the summary is hidden. Server-rendered `open`, so without JavaScript it is expanded.
 */
export function PanelDetails({
  summary,
  children,
  hasProblems = false,
}: {
  summary: ReactNode;
  children: ReactNode;
  /** A refused publish is showing its summary: keep the panel open and move focus to it. */
  hasProblems?: boolean;
}) {
  const ref = useRef<HTMLDetailsElement>(null);
  const first = useRef(true);
  useEffect(() => {
    const mq = window.matchMedia('(min-width: 64rem)');
    const sync = () => {
      if (ref.current) ref.current.open = panelOpen(mq.matches, hasProblems);
    };
    // After the first run, problems clearing must not close a panel the owner is working in.
    if (first.current || hasProblems) sync();
    first.current = false;
    // The summary's own effect ran while the panel was still closed (focus fails on a hidden
    // element), so focus it again now that the panel is open.
    if (hasProblems) ref.current?.querySelector<HTMLElement>('.adm-summary')?.focus();
    mq.addEventListener('change', sync);
    return () => mq.removeEventListener('change', sync);
  }, [hasProblems]);
  return (
    <details ref={ref} className="adm-panel-details" open>
      <summary className="adm-panel-summary">{summary}</summary>
      {children}
    </details>
  );
}
