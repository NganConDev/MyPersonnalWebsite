'use client';

import type { ReactNode } from 'react';
import { useEffect, useId, useSyncExternalStore } from 'react';
import { type Mode, modes, savePreference, readPreference } from '../preferences';
import { Dropdown } from './Dropdown';

function subscribe(notify: () => void) {
  const observer = new MutationObserver(notify);
  observer.observe(document.documentElement, { attributeFilter: ['data-mode'] });
  return () => observer.disconnect();
}

export function Appearance({
  initial,
  labels,
  icons,
  expand,
  inline = false,
}: {
  initial: Mode;
  labels: Record<Mode | 'mode', string>;
  /** One icon per mode, rendered on the server. */
  icons?: Partial<Record<Mode, ReactNode>>;
  /** The dropdown chevron, rendered on the server. */
  expand?: ReactNode;
  /** In page content (the palette specimen) the options show as one row, not a dropdown. */
  inline?: boolean;
}) {
  const name = useId();
  const mode = useSyncExternalStore(
    subscribe,
    () => document.documentElement.dataset.mode,
    () => initial,
  );
  useEffect(() => {
    function restore(event: PageTransitionEvent) {
      if (!event.persisted) return;
      try {
        const values = document.cookie
          .split(/;\s*/)
          .filter((pair) => pair.startsWith('ds_appearance='))
          .map((pair) => pair.slice('ds_appearance='.length));
        const choice = readPreference('appearance', ...values);
        document.documentElement.dataset.mode = choice;
      } catch {
        /* Keep the in-memory choice if storage is blocked. */
      }
    }
    window.addEventListener('pageshow', restore);
    return () => window.removeEventListener('pageshow', restore);
  }, []);
  const current = (modes as readonly string[]).includes(mode ?? '') ? (mode as Mode) : initial;
  const options = (
    <fieldset className="options">
      <legend className="sr-only">{labels.mode}</legend>
      {modes.map((choice) => (
        <label key={choice}>
          <input
            type="radio"
            name={name}
            // Back/forward re-renders from the cookie; stop the browser restoring a stale choice.
            autoComplete="off"
            value={choice}
            checked={choice === current}
            onChange={() => {
              document.documentElement.dataset.mode = choice;
              savePreference('appearance', choice);
            }}
          />
          {icons?.[choice]}
          <span>
            {labels[choice]}
            {choice === 'system' && current === 'system' && (
              <>
                <small className="os-light"> · {labels.light}</small>
                <small className="os-dark"> · {labels.dark}</small>
              </>
            )}
          </span>
        </label>
      ))}
    </fieldset>
  );
  if (inline) return <div className="appearance inline">{options}</div>;
  return (
    <Dropdown
      className="appearance"
      expand={expand}
      button={
        <>
          {icons?.[current]}
          <span className="sr-only">{labels.mode}: </span>
          <span>{labels[current]}</span>
        </>
      }
    >
      {options}
    </Dropdown>
  );
}
