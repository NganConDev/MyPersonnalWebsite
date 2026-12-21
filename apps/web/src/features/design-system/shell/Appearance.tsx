'use client';

import type { ReactNode } from 'react';
import { useEffect, useId, useState, useSyncExternalStore } from 'react';
import { type Mode, modes, savePreference, readPreference } from '../preferences';

function subscribe(notify: () => void) {
  const observer = new MutationObserver(notify);
  observer.observe(document.documentElement, { attributeFilter: ['data-mode'] });
  return () => observer.disconnect();
}

export function Appearance({
  initial,
  labels,
  icons,
}: {
  initial: Mode;
  labels: Record<Mode | 'mode', string>;
  /** One icon per mode, rendered on the server. */
  icons?: Partial<Record<Mode, ReactNode>>;
}) {
  const name = useId();
  const [tipOff, setTipOff] = useState(false);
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
  return (
    <fieldset
      className="appearance"
      // Wide layouts show the options as icons with tooltips (DESIGN.md: Icons); Escape hides them.
      data-tip-off={tipOff || undefined}
      onKeyDown={(e) => e.key === 'Escape' && setTipOff(true)}
      onPointerLeave={() => setTipOff(false)}
      onBlur={() => setTipOff(false)}
    >
      <legend className="sr-only">{labels.mode}</legend>
      {modes.map((choice) => (
        <label key={choice} className={icons ? 'has-tip' : undefined}>
          <input
            type="radio"
            name={name}
            // Back/forward re-renders from the cookie; stop the browser restoring a stale choice.
            autoComplete="off"
            value={choice}
            checked={choice === mode}
            onChange={() => {
              document.documentElement.dataset.mode = choice;

              savePreference('appearance', choice);
            }}
          />
          {icons?.[choice]}
          <span className="mode-label">
            {labels[choice]}
            {choice === 'system' && mode === 'system' && (
              <>
                <small className="os-light"> · {labels.light}</small>
                <small className="os-dark"> · {labels.dark}</small>
              </>
            )}
          </span>
          {icons && (
            <span className="tip" aria-hidden="true">
              <span>{labels[choice]}</span>
            </span>
          )}
        </label>
      ))}
    </fieldset>
  );
}
