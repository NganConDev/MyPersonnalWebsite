'use client';

import { useCallback, useId, useRef, useState } from 'react';

import { Icon } from '@/features/design-system/icons';

import { type AdminCopy, fill } from '../copy';
import {
  ACCEPT,
  type Refusal,
  milestone,
  precheck,
  refusalFromResponse,
  refusalMessage,
  withoutReserved,
} from '../upload';
import { UploadRow, type UploadState } from './UploadRow';

type Item = { id: number; file: File; state: UploadState };

/** What the upload route answers on success; wired to the generated types with T023/T024. */
export type Uploaded = { id: string; name: string; thumbUrl?: string; hasAlt?: boolean };

let seq = 0;

/**
 * §6.8: a labelled `<input type=file multiple>` styled as a dashed well. Without JavaScript the
 * input posts the form (`action`, with the `csrf` field); with it, files upload one by one with a
 * determinate progress bar and a polite live region (started, 50%, done, refused).
 */
export function DropZone({
  action,
  csrf,
  t,
  maxMb = 10,
  accept = ACCEPT,
  multiple = true,
  onUploaded,
  extra,
  bare,
  label,
  askRights = true,
  rightsError,
}: {
  action: string;
  csrf: string;
  t: AdminCopy;
  maxMb?: number;
  accept?: string;
  multiple?: boolean;
  onUploaded?: (u: Uploaded) => void;
  /** Extra hidden fields (for example the media id when replacing a file). */
  extra?: Record<string, string>;
  /**
   * Render a `<div>` instead of a `<form>` (no no-JavaScript submit): required when the zone sits
   * inside another form, such as the media picker inside the editor (forms can't nest).
   */
  bare?: boolean;
  /** Drop label; defaults to the images-and-PDF copy. */
  label?: string;
  /**
   * Ask who holds the rights (required, one answer for the whole batch). The API requires it and
   * the UI never fills it in. Turn off only for a replace, which keeps the stored rights.
   */
  askRights?: boolean;
  /** The server refused an upload without rights (no-JavaScript round trip): show it as a field error. */
  rightsError?: boolean;
}) {
  const [items, setItems] = useState<Item[]>([]);
  const [over, setOver] = useState(false);
  const [live, setLive] = useState('');
  const input = useRef<HTMLInputElement>(null);
  const rightsInput = useRef<HTMLInputElement>(null);
  const [rightsMissing, setRightsMissing] = useState(!!rightsError);
  const aborts = useRef(new Map<number, XMLHttpRequest>());
  const id = useId();
  const rightsId = `${id}-rights`;
  const fields = withoutReserved(extra);

  const patch = useCallback((n: number, state: UploadState) => {
    setItems((all) => all.map((i) => (i.id === n ? { ...i, state } : i)));
  }, []);

  const send = useCallback(
    (n: number, file: File) => {
      const xhr = new XMLHttpRequest();
      aborts.current.set(n, xhr);
      let last = -1;
      const bump = (pct: number) => {
        const m = milestone(last, pct);
        last = pct;
        if (m === 'started') setLive(fill(t.uploadStarted, { name: file.name }));
        if (m === 'half') setLive(fill(t.uploadHalf, { name: file.name }));
        patch(n, { kind: 'uploading', pct });
      };
      const refuse = (r: Refusal) => {
        patch(n, { kind: 'refused', refusal: r });
        setLive(fill(t.uploadRefusedLive, { name: file.name }));
      };
      xhr.open('POST', action);
      xhr.setRequestHeader('accept', 'application/json');
      xhr.upload.onprogress = (e) =>
        e.lengthComputable && bump(Math.min(99, Math.floor((e.loaded / e.total) * 100)));
      xhr.onerror = () => refuse({ code: 'interrupted' });
      xhr.onabort = () => {
        setItems((all) => all.filter((i) => i.id !== n));
        setLive(fill(t.uploadCancelled, { name: file.name }));
        input.current?.focus();
      };
      xhr.onload = () => {
        aborts.current.delete(n);
        let body: unknown = null;
        try {
          body = JSON.parse(xhr.responseText);
        } catch {}
        if (xhr.status >= 200 && xhr.status < 300) {
          const u = body as Uploaded | null;
          patch(n, {
            kind: 'done',
            altHref: u?.id ? `/workspace/media/${encodeURIComponent(u.id)}#alt` : undefined,
          });
          setLive(fill(t.uploadDone, { name: file.name }));
          if (u && onUploaded) onUploaded(u);
        } else {
          refuse(
            refusalFromResponse(xhr.status, body, {
              sizeMb: (file.size / 1048576).toFixed(1),
              limitMb: maxMb,
              retryAfterSecs: Number(xhr.getResponseHeader('retry-after')) || undefined,
            }),
          );
        }
      };
      const form = new FormData();
      // F13: caller fields first, never `csrf`; the token is set last so nothing can replace it.
      for (const [k, v] of Object.entries(fields)) form.set(k, v);
      form.set('file', file);
      if (askRights) form.set('rights', rightsInput.current?.value.trim() ?? '');
      form.set('csrf', csrf);
      bump(0);
      xhr.send(form);
    },
    // eslint-disable-next-line react-hooks/exhaustive-deps -- `fields` is derived from `extra`
    [action, askRights, csrf, extra, maxMb, onUploaded, patch, t],
  );

  const add = (files: FileList | File[]) => {
    if (askRights && !rightsInput.current?.value.trim()) {
      setRightsMissing(true);
      setLive(t.uploadRightsMissing);
      rightsInput.current?.focus();
      return;
    }
    for (const file of Array.from(files).slice(0, multiple ? 20 : 1)) {
      const n = ++seq;
      const early = precheck(file, maxMb * 1048576);
      setItems((all) => [
        ...all,
        {
          id: n,
          file,
          state: early ? { kind: 'refused', refusal: early } : { kind: 'uploading', pct: 0 },
        },
      ]);
      if (early) setLive(fill(t.uploadRefusedLive, { name: file.name }));
      else send(n, file);
    }
  };

  const Wrap = bare ? 'div' : 'form';
  const wrapProps = bare ? {} : { action, method: 'post', encType: 'multipart/form-data' as const };
  return (
    <Wrap {...wrapProps} className="adm-drop-form">
      {!bare && (
        <>
          {Object.entries(fields).map(([k, v]) => (
            <input key={k} type="hidden" name={k} value={v} />
          ))}
          <input type="hidden" name="csrf" value={csrf} />
        </>
      )}
      {askRights && (
        <div className="ws-field adm-rights">
          <label htmlFor={rightsId}>
            {t.uploadRightsLabel}
            <span className="adm-sr"> ({t.required})</span>
          </label>
          <input
            ref={rightsInput}
            id={rightsId}
            name={bare ? undefined : 'rights'}
            className={`ws-input${rightsMissing ? ' invalid' : ''}`}
            required
            maxLength={200}
            autoComplete="off"
            autoFocus={rightsError || undefined}
            aria-required="true"
            aria-invalid={rightsMissing || undefined}
            aria-describedby={`${rightsId}-hint${rightsMissing ? ` ${rightsId}-err` : ''}`}
            onChange={(e) => e.target.value.trim() && setRightsMissing(false)}
          />
          <p className="ws-hint" id={`${rightsId}-hint`}>
            {t.uploadRightsHint}
          </p>
          {rightsMissing && (
            <p className="adm-field-error" id={`${rightsId}-err`}>
              {t.uploadRightsMissing}
            </p>
          )}
        </div>
      )}
      <div
        className={`adm-drop${over ? ' over' : ''}`}
        onDragOver={(e) => {
          e.preventDefault();
          setOver(true);
        }}
        onDragLeave={() => setOver(false)}
        onDrop={(e) => {
          e.preventDefault();
          setOver(false);
          add(e.dataTransfer.files);
        }}
      >
        <Icon name="DropFile" />
        <label htmlFor={id}>{fill(label ?? t.dropLabel, { mb: maxMb })}</label>
        <input
          ref={input}
          id={id}
          type="file"
          name={bare ? undefined : 'file'}
          accept={accept}
          multiple={multiple}
          onChange={(e) => {
            if (e.target.files?.length) add(e.target.files);
            e.target.value = '';
          }}
        />
        {!bare && (
          <noscript>
            <button type="submit" className="ws-btn primary">
              {t.upload}
            </button>
          </noscript>
        )}
      </div>
      <div role="status" aria-live="polite" className="adm-sr">
        {live}
      </div>
      {items.length > 0 && (
        <ul className="adm-uploads">
          {items.map((i) => (
            <UploadRow
              key={i.id}
              name={i.file.name}
              size={i.file.size}
              type={i.file.type}
              state={i.state}
              t={t}
              onCancel={() => aborts.current.get(i.id)?.abort()}
              onRetry={() => send(i.id, i.file)}
              onDismiss={() => setItems((all) => all.filter((x) => x.id !== i.id))}
            />
          ))}
        </ul>
      )}
    </Wrap>
  );
}

export { refusalMessage };
