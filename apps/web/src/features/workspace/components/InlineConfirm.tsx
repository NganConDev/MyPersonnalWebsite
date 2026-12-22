import type { ReactNode } from 'react';

/**
 * A destructive action confirmed in place (UX2): a native disclosure reveals the question and
 * the confirming form, so it works without JavaScript and never uses a modal.
 */
export function InlineConfirm({
  label,
  question,
  confirm,
  cancelHint,
  icon,
  children,
  tone = 'danger',
}: {
  label: string;
  question: string;
  confirm: string;
  /** Visible text for closing the disclosure again. */
  cancelHint: string;
  icon?: ReactNode;
  /** The hidden fields and the form's action, as a `<form>` with a submit button inside. */
  children: (submit: ReactNode) => ReactNode;
  tone?: 'danger' | 'neutral';
}) {
  return (
    <details className={`ws-confirm ${tone}`}>
      <summary className="ws-btn secondary">
        {icon}
        <span className="ws-confirm-open">{label}</span>
        <span className="ws-confirm-close">{cancelHint}</span>
      </summary>
      <div className="ws-confirm-panel" role="group" aria-label={question}>
        <p>{question}</p>
        {children(
          <button type="submit" className={tone === 'danger' ? 'ws-btn danger' : 'ws-btn primary'}>
            {confirm}
          </button>,
        )}
      </div>
    </details>
  );
}
