import type { ReactNode } from 'react';

import type { Locale, Period } from '@/content/model';

import { period } from '../copy';

/** A dated row for roles, education and projects: period in the margin, story beside it. */
export function EntryRow({
  id,
  title,
  meta,
  when,
  locale,
  present,
  level = 3,
  children,
}: {
  id?: string;
  title: ReactNode;
  meta?: ReactNode;
  when: Period;
  locale: Locale;
  present: string;
  /** 2 when the rows sit directly under the page title. */
  level?: 2 | 3;
  children?: ReactNode;
}) {
  const H = level === 2 ? 'h2' : 'h3';
  return (
    <li id={id} className="entry">
      <p className="when">{period(when, locale, present)}</p>
      <div className="story">
        <H className="entry-title">{title}</H>
        {meta && <p className="meta">{meta}</p>}
        {children}
      </div>
    </li>
  );
}

export function Entries({ children, className }: { children: ReactNode; className?: string }) {
  return <ul className={className ? `entries ${className}` : 'entries'}>{children}</ul>;
}
