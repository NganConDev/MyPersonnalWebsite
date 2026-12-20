'use client';
import { useEffect, useState } from 'react';
import { type Mode, modes, savePreference, readPreference } from '../preferences';

export function Appearance({
  initial,
  labels,
}: {
  initial: Mode;
  labels: Record<Mode | 'mode', string>;
}) {
  const [mode, setMode] = useState(initial);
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
        setMode(choice);
      } catch {
        /* Keep the in-memory choice if storage is blocked. */
      }
    }
    window.addEventListener('pageshow', restore);
    return () => window.removeEventListener('pageshow', restore);
  }, []);
  return (
    <fieldset className="appearance">
      <legend className="sr-only">{labels.mode}</legend>
      {modes.map((choice) => (
        <label key={choice}>
          <input
            type="radio"
            name="appearance"
            value={choice}
            checked={choice === mode}
            onChange={() => {
              document.documentElement.dataset.mode = choice;
              setMode(choice);
              savePreference('appearance', choice);
            }}
          />
          <span>
            {labels[choice]}
            {choice === 'system' && mode === 'system' && (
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
}
