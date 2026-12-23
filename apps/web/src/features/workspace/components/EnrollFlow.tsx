'use client';

import Link from 'next/link';
import { useActionState, type ReactNode } from 'react';

import { startEnrollment, verifyEnrollment, type VerifyState } from '../enroll-actions';
import type { Copy as All } from '../server';
import { Alert, AlertSlot } from './Alert';
import { CopyButton } from './CopyButton';
import { OtpField } from './fields';
import { Qr } from './Qr';
import { SubmitButton } from './SubmitButton';

export type Pending = {
  setupKey: string;
  qr: { size: number; modules: string };
  expiresAt?: string;
};

type Copy = Pick<
  All,
  | 'enrollTitle'
  | 'enrollIntro'
  | 'stepConnect'
  | 'stepCodes'
  | 'stepOf'
  | 'scanQr'
  | 'appExamples'
  | 'cantScan'
  | 'setupKey'
  | 'copy'
  | 'copied'
  | 'copyKey'
  | 'codeFromApp'
  | 'verify'
  | 'verifying'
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
  | 'showKey'
>;

/** Two labelled steps (W6): the current one is named for assistive technology. */
function Stepper({ t, at }: { t: Copy; at: 1 | 2 }) {
  const steps = [t.stepConnect, t.stepCodes];
  return (
    <ol
      className="ws-stepper"
      aria-label={t.stepOf.replace('{step}', String(at)).replace('{total}', '2')}
    >
      {steps.map((label, i) => (
        <li
          key={label}
          className={i + 1 < at ? 'done' : i + 1 === at ? 'current' : undefined}
          aria-current={i + 1 === at ? 'step' : undefined}
        >
          <span className="ws-stepnum" aria-hidden="true">
            {i + 1}
          </span>
          {label}
        </li>
      ))}
    </ol>
  );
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
  if (!text) return <AlertSlot />;
  return (
    <Alert kind={state.status === 'expired' || state.status === 'rate' ? 'warning' : 'error'}>
      {text}
    </Alert>
  );
}

function Head({ title, intro, nested }: { title: string; intro?: string; nested?: boolean }) {
  const H = nested ? 'h3' : 'h1';
  return (
    <div className="ws-authhead">
      <H>{title}</H>
      {intro && <p className="ws-sub">{intro}</p>}
    </div>
  );
}

/**
 * Enrollment (design-proposal §5.1a, W6): Connect app, then Save recovery codes. The codes exist
 * only in the verify action's response: reloading the page never shows them again.
 */
export function EnrollFlow({
  pending,
  expires,
  finished,
  unavailable,
  csrf,
  t,
  icons,
  start = startEnrollment,
  doneHref = '/workspace',
  nested = false,
}: {
  /** Starts (or restarts) the pending key: enrollment, or replacement from Account. */
  start?: (form: FormData) => Promise<void>;
  /** The session's CSRF token, submitted with every form here. */
  csrf: string;
  /** Where Continue goes once the codes are saved. */
  doneHref?: string;
  /** Inside a page that already has its heading (Account): h3 headings. */
  nested?: boolean;
  pending: Pending | null;
  /** "Key expires at 14:12 GMT+7", zoned on the server. */
  expires: string | null;
  finished: boolean;
  unavailable: boolean;
  t: Copy;
  /** Server-rendered icons: loader, info, copy, check, download. */
  icons: Record<'loader' | 'info' | 'copy' | 'check' | 'download', ReactNode>;
}) {
  const [state, action] = useActionState(verifyEnrollment, { status: 'idle' });

  if (state.status === 'codes') {
    const text = state.codes.join('\n') + '\n';
    return (
      <>
        <Stepper t={t} at={2} />
        <Head title={t.recoveryTitle} nested={nested} />
        <Alert kind="info" live={false}>
          {t.recoveryIntro}
        </Alert>
        <ol className="ws-codes">
          {state.codes.map((c) => (
            <li key={c}>
              <code>{c}</code>
            </li>
          ))}
        </ol>
        <div className="ws-row">
          <CopyButton
            text={text}
            label={t.copyCodes}
            copied={t.copied}
            icon={icons.copy}
            done={icons.check}
          />
          <a
            className="ws-btn secondary"
            href={`data:text/plain;charset=utf-8,${encodeURIComponent(text)}`}
            download="nnk-recovery-codes.txt"
          >
            {icons.download}
            {t.download}
          </a>
        </div>
        <form className="ws-form" method="get" action={doneHref.split('?')[0]}>
          {doneHref.includes('?') &&
            [...new URLSearchParams(doneHref.split('?')[1])].map(([k, v]) => (
              <input key={k} type="hidden" name={k} value={v} />
            ))}
          <label className="ws-check">
            <input type="checkbox" required />
            <span>{t.savedCodes}</span>
          </label>
          <button type="submit" className="ws-btn primary full">
            {t.continue}
          </button>
        </form>
      </>
    );
  }

  if (finished) {
    return (
      <>
        <Head title={t.enrollTitle} />
        <Alert kind="info">{t.authenticatorReady}</Alert>
        <Link className="ws-btn primary full" href="/workspace" prefetch={false}>
          {t.continue}
        </Link>
      </>
    );
  }

  if (!pending) {
    return (
      <>
        <Stepper t={t} at={1} />
        <Head title={t.enrollTitle} intro={t.enrollIntro} nested={nested} />
        <Problem state={unavailable ? { status: 'unavailable' } : state} t={t} />
        <form className="ws-form" action={start}>
          <input type="hidden" name="csrf" value={csrf} />
          <SubmitButton label={t.showKey} pending={t.verifying} loader={icons.loader} />
        </form>
      </>
    );
  }

  return (
    <>
      <Stepper t={t} at={1} />
      <Head title={t.enrollTitle} intro={t.enrollIntro} nested={nested} />
      <div className="ws-scan">
        <div className="ws-qrframe">
          <Qr size={pending.qr.size} modules={pending.qr.modules} />
        </div>
        <div className="ws-scantext">
          <p className="ws-strong">{t.scanQr}</p>
          <p className="ws-sub">{t.appExamples}</p>
        </div>
      </div>
      <div className="ws-keybox">
        <p className="ws-label" id="setup-key-label">
          {t.cantScan}
        </p>
        <div className="ws-keyrow">
          <code className="ws-key-value" aria-labelledby="setup-key-label">
            {pending.setupKey}
          </code>
          <CopyButton
            text={pending.setupKey.replace(/\s+/g, '')}
            label={t.copyKey}
            copied={t.copied}
            icon={icons.copy}
            done={icons.check}
            iconOnly
          />
        </div>
        {expires && <p className="ws-hint">{expires}</p>}
      </div>
      <Problem state={state} t={t} />
      <form className="ws-form" action={action}>
        <input type="hidden" name="csrf" value={csrf} />
        <OtpField id="code" label={t.codeFromApp} required invalid={state.status === 'failed'} />
        <SubmitButton label={t.verify} pending={t.verifying} loader={icons.loader} />
      </form>
    </>
  );
}
