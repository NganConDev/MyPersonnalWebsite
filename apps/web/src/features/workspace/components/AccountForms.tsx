'use client';

import Link from 'next/link';
import { useActionState } from 'react';

import { Icon } from '@/features/design-system/icons';

import {
  changePassword,
  reauthenticate,
  regenerateCodes,
  type AccountState,
} from '../account-actions';
import type { Copy } from '../server';
import { ACCOUNT, type Section } from '../settings/account-flow';
import { Alert, AlertSlot } from './Alert';
import { CopyButton } from './CopyButton';
import { OtpField, PasswordField } from './fields';
import { SubmitButton } from './SubmitButton';

function Problem({ state, t }: { state: AccountState; t: Copy }) {
  const text =
    state.status === 'failed'
      ? t.failed
      : state.status === 'mismatch'
        ? t.passwordMismatch
        : state.status === 'rate'
          ? t.rateLimited.replace('{minutes}', String(state.wait))
          : state.status === 'busy'
            ? t.busy
            : state.status === 'unavailable'
              ? t.unavailable
              : null;
  if (!text) return <AlertSlot />;
  return <Alert kind={state.status === 'rate' ? 'warning' : 'error'}>{text}</Alert>;
}

const loader = <Icon name="Loading" />;

function Cancel({ t }: { t: Copy }) {
  return (
    <Link className="ws-btn ghost" href={ACCOUNT} prefetch={false}>
      {t.cancel}
    </Link>
  );
}

/** "Confirm it's you" (design-proposal §5.1b): inline, in place of the section's form. */
export function ReauthPanel({ next, csrf, t }: { next: Section; csrf: string; t: Copy }) {
  const [state, action] = useActionState(reauthenticate, { status: 'idle' });
  return (
    <div className="ws-reauth">
      <p className="ws-strong ws-reauthhead">
        <Icon name="Private" />
        {t.confirmTitle}
      </p>
      <p className="ws-sub">{t.confirmIntro}</p>
      <Problem state={state} t={t} />
      <form className="ws-form" action={action}>
        <input type="hidden" name="csrf" value={csrf} />
        <input type="hidden" name="next" value={next} />
        <PasswordField
          id="password"
          label={t.password}
          show={t.showPassword}
          hide={t.hidePassword}
          autoComplete="current-password"
          required
          invalid={state.status === 'failed'}
        />
        <OtpField id="code" label={t.codeFromApp} required invalid={state.status === 'failed'} />
        <div className="ws-row">
          <SubmitButton label={t.confirm} pending={t.verifying} loader={loader} full={false} />
          <Cancel t={t} />
        </div>
      </form>
    </div>
  );
}

const POLICY: Record<string, keyof Copy> = {
  too_short: 'policyTooShort',
  too_long: 'policyTooLong',
  common: 'policyCommon',
};

/** New password and its confirmation; the failed rule is announced inline. */
export function PasswordForm({ csrf, t }: { csrf: string; t: Copy }) {
  const [state, action] = useActionState(changePassword, { status: 'idle' });
  const policy = state.status === 'policy' ? state.violations : [];
  return (
    <>
      <Problem state={state} t={t} />
      <form className="ws-form" action={action}>
        <input type="hidden" name="csrf" value={csrf} />
        <PasswordField
          id="newPassword"
          label={t.newPassword}
          show={t.showPassword}
          hide={t.hidePassword}
          autoComplete="new-password"
          required
          minLength={12}
          maxLength={128}
          hint={t.passwordRules}
          invalid={policy.length > 0}
          aria-describedby={policy.length > 0 ? 'policy' : undefined}
        />
        {policy.length > 0 && (
          <ul className="ws-policy" id="policy" role="alert">
            {policy.map((v) => (
              <li key={v}>{t[POLICY[v] ?? 'unavailable']}</li>
            ))}
          </ul>
        )}
        <PasswordField
          id="confirmPassword"
          label={t.confirmPassword}
          show={t.showPassword}
          hide={t.hidePassword}
          autoComplete="new-password"
          required
          invalid={state.status === 'mismatch'}
        />
        <div className="ws-row">
          <SubmitButton
            label={t.changePassword}
            pending={t.verifying}
            loader={loader}
            full={false}
          />
          <Cancel t={t} />
        </div>
      </form>
    </>
  );
}

/** Generate new codes; they are shown once, here, from the action's response. */
export function CodesForm({ csrf, t }: { csrf: string; t: Copy }) {
  const [state, action] = useActionState(regenerateCodes, { status: 'idle' });
  if (state.status === 'codes') {
    const text = state.codes.join('\n') + '\n';
    return (
      <>
        <Alert kind="info">{`${t.recoveryIntro} ${t.earlierCodesVoid}`}</Alert>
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
            icon={<Icon name="Copy" />}
            done={<Icon name="Copied" />}
          />
          <a
            className="ws-btn secondary"
            href={`data:text/plain;charset=utf-8,${encodeURIComponent(text)}`}
            download="nnk-recovery-codes.txt"
          >
            <Icon name="ResumeDownload" />
            {t.download}
          </a>
          <Link className="ws-btn primary" href={ACCOUNT} prefetch={false}>
            {t.done}
          </Link>
        </div>
      </>
    );
  }
  return (
    <>
      <p className="ws-sub">{t.generateIntro}</p>
      <Problem state={state} t={t} />
      <form className="ws-form" action={action}>
        <input type="hidden" name="csrf" value={csrf} />
        <div className="ws-row">
          <SubmitButton
            label={t.generateCodes}
            pending={t.verifying}
            loader={loader}
            full={false}
          />
          <Cancel t={t} />
        </div>
      </form>
    </>
  );
}
