'use client';

import { useState, type ReactNode } from 'react';

import { Button } from '@/features/design-system/components/Actions';
import { Feedback } from '@/features/design-system/components/Feedback';

/** Copies the address; the result is announced in a polite live region. */
export function CopyAddress({
  address,
  labels,
  icons,
}: {
  address: string;
  labels: { copy: string; copied: string; copyFailed: string };
  /** Rendered on the server, so no icon code ships with this component. */
  icons: { copy: ReactNode; copied: ReactNode; failed: ReactNode };
}) {
  const [result, setResult] = useState<'copied' | 'failed'>();
  const [tipOff, setTipOff] = useState(false);
  return (
    <>
      <div className="actions">
        {/* Icon-only (FR-008): named for assistive technology; the tooltip repeats the name. */}
        <span
          className="has-tip"
          data-tip-off={tipOff || undefined}
          onKeyDown={(e) => e.key === 'Escape' && setTipOff(true)}
          onPointerLeave={() => setTipOff(false)}
          onBlur={() => setTipOff(false)}
        >
          <Button
            aria-label={labels.copy}
            data-icon-only=""
            onClick={() =>
              navigator.clipboard.writeText(address).then(
                () => setResult('copied'),
                () => setResult('failed'),
              )
            }
          >
            {icons.copy}
          </Button>
          <span className="tip" aria-hidden="true">
            <span>{labels.copy}</span>
          </span>
        </span>
      </div>
      <div role="status">
        {result === 'copied' && (
          <Feedback kind="success" label={labels.copied} detail="" icon={icons.copied} />
        )}
        {result === 'failed' && (
          <Feedback kind="error" label={labels.copyFailed} detail="" icon={icons.failed} />
        )}
      </div>
    </>
  );
}
