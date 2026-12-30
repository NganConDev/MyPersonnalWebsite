'use client';

import { useEffect, useState } from 'react';

import { slugRedirects } from '../publish';
import type { ItemState } from '../status';

/**
 * §5.4: while the slug of a published item differs from its saved value, say that the old
 * address(es) will redirect here permanently. The server renders the first state (so it also works
 * without JavaScript); typing updates it live. Polite status text, never a blocking message.
 */
export function SlugRedirectNote({
  inputId,
  initial,
  current,
  state,
  text,
}: {
  inputId: string;
  initial: string;
  /** The slug the server rendered in the field. */
  current: string;
  state: ItemState;
  text: string;
}) {
  const [value, setValue] = useState(current);
  useEffect(() => {
    const input = document.getElementById(inputId) as HTMLInputElement | null;
    if (!input) return;
    const on = () => setValue(input.value);
    on();
    input.addEventListener('input', on);
    return () => input.removeEventListener('input', on);
  }, [inputId]);
  const show = slugRedirects(state, initial, value.trim());
  return (
    <p className="ws-hint" role="status" id={`${inputId}-redirect`} hidden={!show}>
      {show ? text : ''}
    </p>
  );
}
