import { Icon } from '@/features/design-system/icons';

import type { AdminCopy } from '../copy';
import { type Refusal, formatSize, refusalMessage, retryable } from '../upload';

export type UploadState =
  | { kind: 'uploading'; pct: number }
  | { kind: 'done'; altHref?: string }
  | { kind: 'refused'; refusal: Refusal };

/** §6.8: name, determinate progress with percentage and size, Cancel; or the outcome. */
export function UploadRow({
  name,
  size,
  state,
  t,
  onCancel,
  onRetry,
}: {
  name: string;
  size: number;
  state: UploadState;
  t: AdminCopy;
  onCancel?: () => void;
  onRetry?: () => void;
}) {
  return (
    <li className="adm-upload-row">
      <span className="adm-upload-name" title={name}>
        {name}
      </span>
      {state.kind === 'uploading' && (
        <>
          <progress max={100} value={state.pct} aria-label={name} />
          <span className="ws-time">
            {state.pct}% · {formatSize(size)}
          </span>
          {onCancel && (
            <button type="button" className="ws-btn secondary" onClick={onCancel}>
              {t.cancel}
            </button>
          )}
        </>
      )}
      {state.kind === 'done' && (
        <span className="adm-upload-ok">
          <Icon name="Healthy" />
          {t.uploadedClean}
          {state.altHref && (
            <>
              {' '}
              <a className="ws-link" href={state.altHref}>
                {t.addAlt}
              </a>
            </>
          )}
        </span>
      )}
      {state.kind === 'refused' && (
        <span className="adm-upload-bad">
          <Icon name="Failed" />
          {t.refusedPrefix.replace('{reason}', refusalMessage(state.refusal, t))}
          {retryable(state.refusal) && onRetry && (
            <>
              {' '}
              <button type="button" className="ws-btn secondary" onClick={onRetry}>
                {t.retry}
              </button>
            </>
          )}
        </span>
      )}
    </li>
  );
}
