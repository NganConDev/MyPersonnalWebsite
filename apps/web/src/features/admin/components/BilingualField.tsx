'use client';

import { useId, useState } from 'react';

import type { AdminCopy } from '../copy';
import { fill } from '../copy';
import {
  type CounterLevel,
  counterLevel,
  counterText,
  countChars,
  shouldAnnounce,
} from '../bilingual';

type Side = { name: string; value: string; error?: string };

/**
 * §6.3: one label, two columns (English / Tiếng Việt, each input `lang`-tagged, accessible name
 * "Title, English"), side by side when the container is ≥ 640px, stacked below. Counters are
 * announced politely only at 90% and at the limit; over the limit is an inline error.
 * An omitted column collapses to its note.
 */
export function BilingualField({
  label,
  limit,
  multiline,
  en,
  vi,
  omitted,
  t,
  hint,
  required,
  idBase,
  disabled,
}: {
  label: string;
  limit: number;
  multiline?: boolean;
  en: Side;
  vi: Side;
  /** Languages the item omits (C4); the note text comes from the caller (type-specific). */
  omitted?: { en?: string; vi?: string };
  t: AdminCopy;
  hint?: string;
  required?: boolean;
  /** Stable id prefix, so validation links can focus `${idBase}-en` / `${idBase}-vi`. */
  idBase?: string;
  disabled?: boolean;
}) {
  const auto = useId();
  const base = idBase ?? auto;
  return (
    <fieldset className="adm-bilingual" disabled={disabled}>
      <legend>
        {label}
        {required && <span className="adm-sr"> ({t.required})</span>}
      </legend>
      {hint && (
        <p className="ws-hint" id={`${base}-hint`}>
          {hint}
        </p>
      )}
      <div className="adm-bi-grid">
        <Column
          code="en"
          id={`${base}-en`}
          side={en}
          omitted={omitted?.en}
          label={label}
          limit={limit}
          multiline={multiline}
          t={t}
          hint={hint ? `${base}-hint` : undefined}
        />
        <Column
          code="vi"
          id={`${base}-vi`}
          side={vi}
          omitted={omitted?.vi}
          label={label}
          limit={limit}
          multiline={multiline}
          t={t}
          hint={hint ? `${base}-hint` : undefined}
        />
      </div>
    </fieldset>
  );
}

function Column({
  code,
  id,
  side,
  omitted,
  label,
  limit,
  multiline,
  t,
  hint,
}: {
  code: 'en' | 'vi';
  id: string;
  side: Side;
  omitted?: string;
  label: string;
  limit: number;
  multiline?: boolean;
  t: AdminCopy;
  hint?: string;
}) {
  const [value, setValue] = useState(side.value);
  const [live, setLive] = useState('');
  const [level, setLevel] = useState<CounterLevel>(() =>
    counterLevel(countChars(side.value), limit),
  );
  const column = code === 'en' ? t.english : t.vietnamese;
  const language = code === 'en' ? t.languageEn : t.languageVi;
  const name = fill(t.fieldName, { label, language: column });

  if (omitted !== undefined) {
    return (
      <div className="adm-bi-col adm-omitted">
        <span className="adm-bi-head">{column}</span>
        <p className="ws-hint">{omitted || fill(t.omittedGeneric, { language, code })}</p>
      </div>
    );
  }

  const count = countChars(value);
  const next = counterLevel(count, limit);
  const update = (v: string) => {
    setValue(v);
    const c = countChars(v);
    const l = counterLevel(c, limit);
    if (shouldAnnounce(level, l))
      setLive(
        fill(l === 'at' ? t.counterAt : t.counterNear, {
          label,
          language: column,
          count: c,
          limit,
        }),
      );
    setLevel(l);
  };
  const errId = `${id}-err`;
  const over = next === 'over';
  const error = side.error ?? (over ? fill(t.counterOver, { n: count - limit, limit }) : undefined);
  const props = {
    id,
    name: side.name,
    value,
    lang: code,
    'aria-label': name,
    'aria-invalid': error ? true : undefined,
    'aria-describedby': [`${id}-count`, error ? errId : '', hint ?? ''].filter(Boolean).join(' '),
    className: `ws-input${error ? ' invalid' : ''}`,
    onChange: (e: { target: { value: string } }) => update(e.target.value),
  };
  return (
    <div className="adm-bi-col">
      <label className="adm-bi-head" htmlFor={id}>
        {column}
      </label>
      {multiline ? <textarea rows={5} {...props} /> : <input type="text" {...props} />}
      <span id={`${id}-count`} className={`adm-counter ${next}`}>
        {counterText(count, limit)}
      </span>
      {error && (
        <p id={errId} className="adm-field-error">
          {error}
        </p>
      )}
      <span className="adm-sr" role="status" aria-live="polite">
        {live}
      </span>
    </div>
  );
}
