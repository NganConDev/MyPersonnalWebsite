'use client';

import { type ReactNode, useEffect, useRef, useState } from 'react';

import { Icon } from '@/features/design-system/icons';

import type { AdminCopy } from '../copy';
import { interceptable, saveIsPrimary, saveStatus, statusText } from '../editor';
import { ActionBar } from './ActionBar';

/**
 * §6.7 / C8 / C7: tracks the editor form's dirtiness (no autosave), warns the browser with the
 * native `beforeunload` prompt, and shows an inline leave bar for in-app links with focus on Stay
 * (Escape stays). Renders the sticky ActionBar with Discard and Save draft.
 */
export function UnsavedGuard({
  formId,
  t,
  savedAt,
  loading,
  extra,
  resultKey,
  saveLabel,
}: {
  formId: string;
  t: AdminCopy;
  /** Zoned time of the last save, already formatted by the server ("14:02 GMT+7"). */
  savedAt?: string | null;
  loading?: boolean;
  /** More action-bar buttons (for example "Save and preview"). */
  extra?: ReactNode;
  /** Changes after each server response (success or refusal), so "Saving…" never sticks. */
  resultKey?: string;
  /** The primary button's text; defaults to "Save draft" (items with a draft state). */
  saveLabel?: string;
}) {
  const [dirty, setDirty] = useState(false);
  const [saving, setSaving] = useState(false);
  const [pending, setPending] = useState<string | null>(null);
  const stay = useRef<HTMLButtonElement>(null);
  // The link the owner clicked, so Stay and Escape return focus to it.
  const anchor = useRef<HTMLAnchorElement | null>(null);
  const dirtyRef = useRef(false);
  useEffect(() => {
    dirtyRef.current = dirty;
    // CSS hook: the publish panel's primary button yields to Save draft while the form is dirty.
    const form = document.getElementById(formId);
    if (form) {
      if (dirty) form.setAttribute('data-dirty', '');
      else form.removeAttribute('data-dirty');
    }
  }, [dirty, formId]);
  // A server response (new savedAt or resultKey) ends "Saving…"; a new save time also means clean.
  const [seen, setSeen] = useState({ savedAt, resultKey });
  if (seen.savedAt !== savedAt || seen.resultKey !== resultKey) {
    setSeen({ savedAt, resultKey });
    setSaving(false);
    if (seen.savedAt !== savedAt) setDirty(false);
  }

  useEffect(() => {
    const form = document.getElementById(formId) as HTMLFormElement | null;
    if (!form) return;
    const mark = () => setDirty(true);
    const submit = () => {
      setSaving(true);
      dirtyRef.current = false;
    };
    const reset = () => setTimeout(() => setDirty(false), 0);
    form.addEventListener('input', mark);
    form.addEventListener('change', mark);
    form.addEventListener('submit', submit);
    form.addEventListener('reset', reset);
    const before = (e: BeforeUnloadEvent) => {
      if (dirtyRef.current) e.preventDefault();
    };
    const click = (e: MouseEvent) => {
      if (!dirtyRef.current) return;
      const a = (e.target as Element | null)?.closest?.('a[href]') as HTMLAnchorElement | null;
      if (!a) return;
      const url = interceptable(
        { href: a.href, target: a.target, download: a.hasAttribute('download') },
        e,
        { origin: location.origin, pathname: location.pathname, search: location.search },
      );
      if (!url) return;
      e.preventDefault();
      e.stopPropagation();
      anchor.current = a;
      setPending(url.pathname + url.search + url.hash);
    };
    window.addEventListener('beforeunload', before);
    document.addEventListener('click', click, true);
    return () => {
      form.removeEventListener('input', mark);
      form.removeEventListener('change', mark);
      form.removeEventListener('submit', submit);
      form.removeEventListener('reset', reset);
      window.removeEventListener('beforeunload', before);
      document.removeEventListener('click', click, true);
    };
  }, [formId]);

  useEffect(() => {
    if (pending) stay.current?.focus();
  }, [pending]);

  const keepEditing = () => {
    setPending(null);
    // After the bar unmounts, focus goes back to the link that opened it.
    setTimeout(() => anchor.current?.focus(), 0);
  };

  const status = saveStatus({ dirty, saving, loading, savedAt });
  const busy = status === 'saving' || status === 'loading';
  const leaveBar = pending ? (
    <div
      className="adm-leave"
      role="alertdialog"
      aria-label={t.leaveTitle}
      onKeyDown={(e) => e.key === 'Escape' && keepEditing()}
    >
      <Icon name="Warning" />
      <p>{t.leaveTitle}</p>
      {/* Save draft means "save, then go": the server action redirects to `next` when it is a
              workspace path (see safeReturnPath). */}
      <input type="hidden" name="next" value={pending} form={formId} />
      <button type="submit" form={formId} name="intent" value="save" className="ws-btn primary">
        {saveLabel ?? t.saveDraft}
      </button>
      <button
        type="button"
        className="ws-btn secondary"
        onClick={() => {
          dirtyRef.current = false;
          location.assign(pending);
        }}
      >
        {t.leaveWithout}
      </button>
      <button ref={stay} type="button" className="ws-btn secondary" onClick={keepEditing}>
        {t.stay}
      </button>
    </div>
  ) : null;
  return (
    <>
      <ActionBar status={statusText(status, t, savedAt)} above={leaveBar}>
        {extra}
        <button type="reset" form={formId} className="ws-btn secondary" disabled={!dirty || busy}>
          {t.discard}
        </button>
        <button
          type="submit"
          form={formId}
          name="intent"
          value="save"
          className={saveIsPrimary(status) ? 'ws-btn primary' : 'ws-btn secondary'}
          disabled={busy}
          aria-disabled={busy}
        >
          <Icon name={saving ? 'Loading' : 'Save'} />
          {saving ? t.saving : (saveLabel ?? t.saveDraft)}
        </button>
      </ActionBar>
    </>
  );
}
