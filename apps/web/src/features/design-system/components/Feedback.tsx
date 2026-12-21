import type { ReactNode } from 'react';

export function Feedback({
  kind,
  label,
  detail,
  icon,
}: {
  kind: 'success' | 'warning' | 'error';
  label: string;
  detail: string;
  /** An optional decorative status icon; the label always carries the meaning. */
  icon?: ReactNode;
}) {
  return (
    <p className="feedback">
      <strong className={icon ? `${kind} with-icon` : kind}>
        {icon}
        {label}
      </strong>{' '}
      {detail}
    </p>
  );
}
