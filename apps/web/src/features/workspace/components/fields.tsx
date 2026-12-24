import type { ComponentPropsWithoutRef } from 'react';

import { Icon } from '@/features/design-system/icons';

import { PasswordToggle } from './PasswordToggle';

type InputProps = Omit<ComponentPropsWithoutRef<'input'>, 'id' | 'name' | 'className'> & {
  invalid?: boolean;
  hint?: string;
};

function cls(extra: string, invalid?: boolean) {
  return `ws-input${extra}${invalid ? ' invalid' : ''}`;
}

/** A labelled text input (DESIGN.md: Owner workspace, Controls). */
export function TextField({
  id,
  label,
  invalid,
  hint,
  ...input
}: { id: string; label: string } & InputProps) {
  return (
    <div className="ws-field">
      <label htmlFor={id}>{label}</label>
      <input
        id={id}
        name={id}
        className={cls('', invalid)}
        aria-invalid={invalid || undefined}
        {...input}
      />
      {hint && <p className="ws-hint">{hint}</p>}
    </div>
  );
}

/** A password input with an icon-only show/hide control (JavaScript only). */
export function PasswordField({
  id,
  label,
  show,
  hide,
  invalid,
  hint,
  ...input
}: { id: string; label: string; show: string; hide: string } & InputProps) {
  return (
    <div className="ws-field">
      <label htmlFor={id}>{label}</label>
      <div className="ws-control">
        <input
          id={id}
          name={id}
          type="password"
          className={cls(' with-eye', invalid)}
          aria-invalid={invalid || undefined}
          {...input}
        />
        <PasswordToggle
          target={id}
          show={show}
          hide={hide}
          showIcon={<Icon name="ShowPassword" />}
          hideIcon={<Icon name="HidePassword" />}
        />
      </div>
      {hint && <p className="ws-hint">{hint}</p>}
    </div>
  );
}

/** A 6-digit one-time code: numeric keyboard, one-time-code autofill. */
export function OtpField({
  id,
  label,
  invalid,
  hint,
  ...input
}: { id: string; label: string } & InputProps) {
  return (
    <div className="ws-field">
      <label htmlFor={id}>{label}</label>
      <input
        id={id}
        name={id}
        className={cls(' ws-otp', invalid)}
        aria-invalid={invalid || undefined}
        inputMode="numeric"
        autoComplete="one-time-code"
        pattern="[0-9 ]{6,7}"
        maxLength={7}
        spellCheck={false}
        {...input}
      />
      {hint && <p className="ws-hint">{hint}</p>}
    </div>
  );
}
