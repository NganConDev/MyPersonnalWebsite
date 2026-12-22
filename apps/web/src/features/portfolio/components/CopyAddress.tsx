'use client';

import { useState } from 'react';

import { Button } from '@/features/design-system/components/Actions';
import { Feedback } from '@/features/design-system/components/Feedback';

/** Copies the address; the result is announced in a polite live region. */
export function CopyAddress({
  address,
  labels,
}: {
  address: string;
  labels: { copy: string; copied: string; copyFailed: string };
}) {
  const [result, setResult] = useState<'copied' | 'failed'>();
  return (
    <>
      <div className="actions">
        <Button
          onClick={() =>
            navigator.clipboard.writeText(address).then(
              () => setResult('copied'),
              () => setResult('failed'),
            )
          }
        >
          {labels.copy}
        </Button>
      </div>
      <div role="status">
        {result === 'copied' && <Feedback kind="success" label={labels.copied} detail="" />}
        {result === 'failed' && <Feedback kind="error" label={labels.copyFailed} detail="" />}
      </div>
    </>
  );
}
