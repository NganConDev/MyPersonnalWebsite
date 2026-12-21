'use client';
import { useState } from 'react';
import { Button, TextLink } from '../components/Actions';
import { Feedback } from '../components/Feedback';
import type { Copy } from '../locales/messages';

export function Components({
  labels,
}: {
  labels: Pick<
    Copy,
    | 'samples'
    | 'show'
    | 'reset'
    | 'shown'
    | 'disabled'
    | 'reason'
    | 'success'
    | 'error'
    | 'warning'
    | 'successText'
    | 'errorText'
    | 'warningText'
    | 'typography'
  >;
}) {
  const [shown, setShown] = useState(false);
  return (
    <>
      <div className="actions">
        <Button variant="primary" onClick={() => setShown(true)}>
          {labels.show}
        </Button>
        <Button onClick={() => setShown(false)}>{labels.reset}</Button>
        <Button disabled aria-describedby="reason">
          {labels.disabled}
        </Button>
      </div>
      <p className="caption" id="reason">
        {labels.reason}
      </p>
      <p className="result" role="status">
        {shown ? labels.shown : ''}
      </p>
      <h3>{labels.samples}</h3>
      {(['success', 'warning', 'error'] as const).map((k) => (
        <Feedback key={k} kind={k} label={labels[k]} detail={labels[`${k}Text`]} />
      ))}
      <TextLink href="#typography">{labels.typography}</TextLink>
    </>
  );
}
