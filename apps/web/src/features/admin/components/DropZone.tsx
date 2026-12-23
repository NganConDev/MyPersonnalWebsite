'use client';

import { useCallback, useId, useRef, useState } from 'react';

import { Icon } from '@/features/design-system/icons';

import { type AdminCopy, fill } from '../copy';
import { ACCEPT, type Refusal, milestone, precheck, refusalMessage } from '../upload';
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
}) {
  const [items, setItems] = useState<Item[]>([]);
  const [over, setOver] = useState(false);
  const [live, setLive] = useState('');
  const input = useRef<HTMLInputElement>(null);
  const aborts = useRef(new Map<number, XMLHttpRequest>());
  const id = useId();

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
      xhr.onabort = () => setItems((all) => all.filter((i) => i.id !== n));
      xhr.onload = () => {
        aborts.current.delete(n);
        let body: unknown = null;
        try {
          body = JSON.parse(xhr.responseText);
        } catch {}
        if (xhr.status >= 200 && xhr.status < 300) {
          const u = body as Uploaded | null;
          patch(n, { kind: 'done' });
          setLive(fill(t.uploadDone, { name: file.name }));
          if (u && onUploaded) onUploaded(u);
        } else {
          const r = body as { code?: Refusal['code']; params?: Refusal['params'] } | null;
          refuse({ code: r?.code ?? 'unknown', params: r?.params });
        }
      };
      const form = new FormData();
      form.set('csrf', csrf);
      for (const [k, v] of Object.entries(extra ?? {})) form.set(k, v);
      form.set('file', file);
      bump(0);
      xhr.send(form);
    },
    [action, csrf, extra, onUploaded, patch, t],
  );

  const add = (files: FileList | File[]) => {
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

  return (
    <form action={action} method="post" encType="multipart/form-data" className="adm-drop-form">
      <input type="hidden" name="csrf" value={csrf} />
      {Object.entries(extra ?? {}).map(([k, v]) => (
        <input key={k} type="hidden" name={k} value={v} />
      ))}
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
        <label htmlFor={id}>{fill(t.dropLabel, { mb: maxMb })}</label>
        <input
          ref={input}
          id={id}
          type="file"
          name="file"
          accept={accept}
          multiple={multiple}
          onChange={(e) => {
            if (e.target.files?.length) add(e.target.files);
            e.target.value = '';
          }}
        />
        <noscript>
          <button type="submit" className="ws-btn primary">
            {t.upload}
          </button>
        </noscript>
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
              state={i.state}
              t={t}
              onCancel={() => aborts.current.get(i.id)?.abort()}
              onRetry={() => send(i.id, i.file)}
            />
          ))}
        </ul>
      )}
    </form>
  );
}

export { refusalMessage };
