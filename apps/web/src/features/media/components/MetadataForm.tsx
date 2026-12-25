'use client';

import { useActionState, useEffect } from 'react';

import type { AdminCopy, Lang } from '../../admin/copy';
import { BilingualField } from '../../admin/components/BilingualField';
import { UnsavedGuard } from '../../admin/components/UnsavedGuard';
import { ConflictBanner } from '../../admin/components/ConflictBanner';
import { Alert } from '../../workspace/components/Alert';
import type { MediaCopy } from '../copy';
import { CAPTION_MAX, RIGHTS_MAX, type SaveState, type Values } from '../media-flow';
import { saveMedia } from '../save-action';
import { AltFields } from './AltFields';

const FORM_ID = 'med-form';

/**
 * §5.7 metadata form: alt text EN | VI, decorative, captions, rights. Saves with a Server Action
 * (works without JavaScript too). A refused save (changed elsewhere, invalid) keeps the owner's
 * text in the form; "Reload latest" is the only thing that discards it. Save stays refused until
 * reload, because the version in the form is the one that is now stale.
 */
export function MetadataForm({
  id,
  csrf,
  version,
  kind,
  omitted,
  initial,
  t,
  m,
  lang,
  zone,
  savedAt,
}: {
  id: string;
  csrf: string;
  version: number;
  kind: 'image' | 'document';
  omitted: string;
  initial: Values;
  t: AdminCopy;
  m: MediaCopy;
  lang: Lang;
  zone: string;
  /** Formatted time of the last save this session, for the action bar. */
  savedAt?: string;
}) {
  const [state, action] = useActionState<SaveState, FormData>(saveMedia, {
    status: 'idle',
    key: 0,
  });
  const v = state.values ?? initial;
  // React resets the form after an action, and the guard treats a reset as "clean". A refused save
  // leaves the owner's text in the form, so mark it unsaved again once the reset has passed.
  useEffect(() => {
    if (
      state.status !== 'conflict' &&
      state.status !== 'invalid' &&
      state.status !== 'refused' &&
      state.status !== 'failed'
    )
      return;
    const t = setTimeout(
      () => document.getElementById(FORM_ID)?.dispatchEvent(new Event('input', { bubbles: true })),
      100,
    );
    return () => clearTimeout(t);
  }, [state.key, state.status]);
  const rightsError = state.status === 'invalid' && !v.rights.trim();
  return (
    <>
      {state.status === 'conflict' && state.changedAt && (
        <ConflictBanner
          t={t}
          changedAt={state.changedAt}
          zone={zone}
          lang={lang}
          reloadHref={`/workspace/media/${id}`}
          formId={FORM_ID}
        />
      )}
      {state.status === 'invalid' && <Alert kind="error">{m.nInvalid}</Alert>}
      {state.status === 'refused' && (
        <Alert kind="error">
          <p>{m.nSaveRefused}</p>
          <ul>
            {(state.lines ?? []).map((l, i) => (
              <li key={i}>
                <strong>{l.kind}</strong>: {l.message}{' '}
                {l.href && (
                  <a className="ws-link" href={l.href}>
                    {m.ownerOpen}
                  </a>
                )}
              </li>
            ))}
          </ul>
        </Alert>
      )}
      {state.status === 'failed' && <Alert kind="error">{m.nFailed}</Alert>}
      <form id={FORM_ID} className="ws-card med-section med-form" action={action}>
        <input type="hidden" name="csrf" value={csrf} />
        <input type="hidden" name="id" value={id} />
        <input type="hidden" name="version" value={version} />
        <input type="hidden" name="kind" value={kind} />
        <input type="hidden" name="omitted" value={omitted} />
        <div key={state.key} className="med-form">
          {kind === 'image' && (
            <AltFields t={t} m={m} altEn={v.altEn} altVi={v.altVi} decorative={v.decorative} />
          )}
          <BilingualField
            idBase="med-caption"
            label={m.captionLabel}
            hint={m.captionHint}
            limit={CAPTION_MAX}
            multiline
            t={t}
            en={{ name: 'captionEn', value: v.captionEn }}
            vi={{ name: 'captionVi', value: v.captionVi }}
          />
          <div className="ws-field">
            <label htmlFor="med-rights">
              {m.rightsLabel}
              <span className="adm-sr"> ({t.required})</span>
            </label>
            <input
              id="med-rights"
              name="rights"
              className={`ws-input${rightsError ? ' invalid' : ''}`}
              required
              aria-required="true"
              maxLength={RIGHTS_MAX}
              defaultValue={v.rights}
              aria-invalid={rightsError || undefined}
              aria-describedby={`med-rights-hint${rightsError ? ' med-rights-err' : ''}`}
            />
            <p className="ws-hint" id="med-rights-hint">
              {m.rightsHint}
            </p>
            {rightsError && (
              <p className="adm-field-error" id="med-rights-err">
                {m.rightsMissing}
              </p>
            )}
          </div>
        </div>
      </form>
      <UnsavedGuard
        formId={FORM_ID}
        t={t}
        saveLabel={m.save}
        savedAt={state.savedAt ?? savedAt}
        resultKey={String(state.key)}
      />
    </>
  );
}
