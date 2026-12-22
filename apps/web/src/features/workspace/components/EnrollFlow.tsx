'use client';

import Link from 'next/link';
import { useActionState } from 'react';

import { Icon } from '@/features/design-system/icons';

import { startEnrollment, verifyEnrollment, type VerifyState } from '../enroll-actions';
import { CopyButton } from './CopyButton';
import { OtpField } from './fields';
import { Qr } from './Qr';
import { SubmitButton } from './SubmitButton';

export type Pending = { setupKey: string; qr: { size: number; modules: string } };

type Copy = Record<
  | 'enrollTitle'
  | 'enrollIntro'
  | 'enrollStep'
  | 'scanQr'
  | 'cantScan'
  | 'setupKey'
  | 'copied'
  | 'copyKey'
  | 'codeFromApp'
  | 'verify'
  | 'signingIn'
  | 'failed'
  | 'rateLimited'
  | 'busy'
  | 'unavailable'
  | 'keyExpired'
  | 'recoveryTitle'
  | 'recoveryIntro'
  | 'copyCodes'
  | 'download'
  | 'savedCodes'
  | 'continue'
  | 'authenticatorReady'
  | 'showKey',
  string
>;

function step(t: Copy, n: number) {
  return <p className="ws-step">{t.enrollStep.replace('{step}', String(n))}</p>;
}

function Problem({ state, t }: { state: VerifyState; t: Copy }) {
  const text =
    state.status === 'failed'
      ? t.failed
      : state.status === 'rate'
        ? t.rateLimited.replace('{minutes}', String(state.wait))
        : state.status === 'busy'
          ? t.busy
          : state.status === 'unavailable'
            ? t.unavailable
            : state.status === 'expired'
              ? t.keyExpired
              : null;
  if (!text) return <p className="ws-message" role="status" aria-live="polite" />;
  return (
    <p className="ws-message feedback" role="alert">
      <strong className="error with-icon">
        <Icon name="Failed" />
        {text}
      </strong>
    </p>
  );
}

/**
 * Enrollment steps (design-proposal §5.1a). Step 3, the recovery codes, exists only in the
 * verify action's response: reloading the page never shows them again.
 */
export function EnrollFlow({
  pending,
  finished,
  unavailable,
  t,
}: {
  pending: Pending | null;
  finished: boolean;
  unavailable: boolean;
  t: Copy;
}) {
  const [state, action] = useActionState(verifyEnrollment, { status: 'idle' });

  if (state.status === 'codes') {
    const text = state.codes.join('\n') + '\n';
    return (
      <>
        <h1>{t.recoveryTitle}</h1>
        {step(t, 3)}
        <p className="ws-intro">{t.recoveryIntro}</p>
        <ol className="ws-codes">
          {state.codes.map((c) => (
            <li key={c}>
              <code>{c}</code>
            </li>
          ))}
        </ol>
        <p className="ws-links">
          <CopyButton text={text} label={t.copyCodes} copied={t.copied} />
          <a
            className="action secondary"
            href={`data:text/plain;charset=utf-8,${encodeURIComponent(text)}`}
            download="nnk-recovery-codes.txt"
          >
            {t.download}
          </a>
        </p>
        <form className="ws-form" method="get" action="/workspace">
          <label className="ws-check">
            <input type="checkbox" required />
            <span>{t.savedCodes}</span>
          </label>
          <button type="submit" className="action primary ws-submit">
            {t.continue}
          </button>
        </form>
      </>
    );
  }

  if (finished) {
    return (
      <>
        <h1>{t.enrollTitle}</h1>
        <p className="ws-intro">{t.authenticatorReady}</p>
        <p>
          <Link className="action primary" href="/workspace" prefetch={false}>
            {t.continue}
          </Link>
        </p>
      </>
    );
  }

  if (!pending) {
    return (
      <>
        <h1>{t.enrollTitle}</h1>
        {step(t, 1)}
        <p className="ws-intro">{t.enrollIntro}</p>
        <Problem state={unavailable ? { status: 'unavailable' } : state} t={t} />
        <form className="ws-form" action={startEnrollment}>
          <SubmitButton label={t.showKey} pending={t.signingIn} />
        </form>
      </>
    );
  }

  return (
    <>
      <h1>{t.enrollTitle}</h1>
      {step(t, 1)}
      <p className="ws-intro">{t.enrollIntro}</p>
      <div className="ws-scan">
        <Qr size={pending.qr.size} modules={pending.qr.modules} />
        <div className="ws-key">
          <p>{t.scanQr}</p>
          <p id="setup-key-label">{t.cantScan}</p>
          <p>
            <code className="ws-key-value" aria-labelledby="setup-key-label">
              {pending.setupKey}
            </code>
          </p>
          <CopyButton
            text={pending.setupKey.replace(/\s+/g, '')}
            label={t.copyKey}
            copied={t.copied}
          />
        </div>
      </div>
      <Problem state={state} t={t} />
      <form className="ws-form" action={action}>
        <OtpField id="code" label={t.codeFromApp} required />
        <SubmitButton label={t.verify} pending={t.signingIn} />
      </form>
    </>
  );
}
