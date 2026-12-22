import type { ComponentPropsWithoutRef } from 'react';

import { PasswordToggle } from './PasswordToggle';

type InputProps = Omit<ComponentPropsWithoutRef<'input'>, 'id' | 'name' | 'className'>;

/** A labelled text input (design-proposal §6). */
export function TextField({ id, label, ...input }: { id: string; label: string } & InputProps) {
  return (
    <div className="ws-field">
      <label htmlFor={id}>{label}</label>
      <input id={id} name={id} className="ws-input" {...input} />
    </div>
  );
}

/** A password input. The show/hide control appears only with JavaScript; without it the field
 * still works as a plain password field. */
export function PasswordField({
  id,
  label,
  show,
  hide,
  ...input
}: { id: string; label: string; show: string; hide: string } & InputProps) {
  return (
    <div className="ws-field">
      <div className="ws-field-head">
        <label htmlFor={id}>{label}</label>
        <PasswordToggle target={id} show={show} hide={hide} />
      </div>
      <input id={id} name={id} type="password" className="ws-input" {...input} />
    </div>
  );
}

/** A 6-digit one-time code: numeric keyboard, one-time-code autofill. */
export function OtpField({ id, label, ...input }: { id: string; label: string } & InputProps) {
  return (
    <div className="ws-field">
      <label htmlFor={id}>{label}</label>
      <input
        id={id}
        name={id}
        className="ws-input ws-otp"
        inputMode="numeric"
        autoComplete="one-time-code"
        pattern="[0-9 ]{6,7}"
        maxLength={7}
        spellCheck={false}
        {...input}
      />
    </div>
  );
}
