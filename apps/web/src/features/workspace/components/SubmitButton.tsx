'use client';

import { useFormStatus } from 'react-dom';

/** The single primary action: disabled with a pending label while the form submits. */
export function SubmitButton({ label, pending }: { label: string; pending: string }) {
  const status = useFormStatus();
  return (
    <button type="submit" className="action primary ws-submit" disabled={status.pending}>
      {status.pending ? pending : label}
    </button>
  );
}
