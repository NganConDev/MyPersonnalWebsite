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
  children,
}: {
  id?: string;
  title: ReactNode;
  meta?: ReactNode;
  when: Period;
  locale: Locale;
  present: string;
  children?: ReactNode;
}) {
  return (
    <li id={id} className="entry">
      <p className="when">{period(when, locale, present)}</p>
      <div className="story">
        <h3>{title}</h3>
        {meta && <p className="meta">{meta}</p>}
        {children}
      </div>
    </li>
  );
}

export function Entries({ children }: { children: ReactNode }) {
  return <ul className="entries">{children}</ul>;
}
