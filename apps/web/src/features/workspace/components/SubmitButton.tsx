'use client';

import type { ReactNode } from 'react';
import { useFormStatus } from 'react-dom';

/** The single primary action: disabled with a loader and pending label while the form submits. */
export function SubmitButton({
  label,
  pending,
  loader,
  full = true,
}: {
  label: string;
  pending: string;
  /** The loader icon, rendered on the server. */
  loader: ReactNode;
  full?: boolean;
}) {
  const status = useFormStatus();
  return (
    <button
      type="submit"
      className={full ? 'ws-btn primary full' : 'ws-btn primary'}
      disabled={status.pending}
      aria-disabled={status.pending}
    >
      {status.pending && <span className="ws-spin">{loader}</span>}
      {status.pending ? pending : label}
    </button>
  );
}
