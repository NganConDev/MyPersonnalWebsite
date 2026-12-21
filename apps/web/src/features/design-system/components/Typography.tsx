import type { ReactNode } from 'react';
export function Heading({
  level,
  id,
  children,
}: {
  level: 1 | 2 | 3;
  id?: string;
  children: ReactNode;
}) {
  const Tag = level === 1 ? 'h1' : level === 2 ? 'h2' : 'h3';
  return (
    <Tag id={id} tabIndex={id ? -1 : undefined}>
      {children}
    </Tag>
  );
}
export function Caption({ children }: { children: ReactNode }) {
  return <p className="caption">{children}</p>;
}
