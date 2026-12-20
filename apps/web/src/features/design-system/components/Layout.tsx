import type { ReactNode } from 'react';
import { Heading } from './Typography';
export function Container({ children }: { children: ReactNode }) {
  return <div className="frame">{children}</div>;
}
export function ReadingColumn({ children }: { children: ReactNode }) {
  return <div className="reading">{children}</div>;
}
export function Section({
  id,
  index,
  title,
  children,
}: {
  id: string;
  index: number;
  title: string;
  children: ReactNode;
}) {
  return (
    <section aria-labelledby={id} className="section">
      <span className="number" aria-hidden="true">
        {String(index + 1).padStart(2, '0')}
      </span>
      <ReadingColumn>
        <Heading level={2} id={id}>
          {title}
        </Heading>
        {children}
      </ReadingColumn>
    </section>
  );
}
