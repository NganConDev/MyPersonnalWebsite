'use client';

import { useEffect, useId, useRef, useState } from 'react';
import { createPortal } from 'react-dom';

import { Icon } from '@/features/design-system/icons';

import { type AdminCopy, fill } from '../copy';
import { pickerHref } from '../table';
import { DropZone, type Uploaded } from './DropZone';

export type PickerImage = { id: string; name: string; thumbUrl: string; hasAlt: boolean };

/**
 * §6.4: an image field. With JavaScript, "Choose image" opens a native `<dialog>` (focus trapped,
 * Escape and Cancel return focus to the trigger) with the image grid, a name filter and an inline
 * upload. Without it, the trigger is a link to `/workspace/media?pick=…&return=…`.
 * The chosen id is posted in the hidden field `name`.
 */
export function MediaPicker({
  name,
  label,
  t,
  value,
  images,
  returnTo,
  uploadAction,
  csrf,
}: {
  name: string;
  label: string;
  t: AdminCopy;
  value: PickerImage | null;
  images: PickerImage[];
  /** The editor's own workspace path, for the no-JavaScript round trip. */
  returnTo: string;
  uploadAction: string;
  csrf: string;
}) {
  const [chosen, setChosen] = useState<PickerImage | null>(value);
  const [pool, setPool] = useState(images);
  const [filter, setFilter] = useState('');
  const dialog = useRef<HTMLDialogElement>(null);
  const hidden = useRef<HTMLInputElement>(null);
  const root = useRef<HTMLDivElement>(null);
  // The id last reported to the form; a reset or the first render never counts as a change.
  const synced = useRef(value?.id ?? '');
  const uid = useId();
  // The dialog is portalled out of the editor form (so its filter field and tiles aren't form
  // controls of the editor) but stays inside `.ds`, which carries the tokens.
  const [host, setHost] = useState<Element | null>(null);
  useEffect(() => {
    setHost(root.current?.closest('.ds') ?? document.body);
  }, []);
  // A click after hydration but before the portal exists is remembered, then opened once the
  // dialog mounts: an accepted click always opens the picker (never a dead click).
  const wantOpen = useRef(false);
  useEffect(() => {
    if (host && wantOpen.current) {
      wantOpen.current = false;
      dialog.current?.showModal();
    }
  }, [host]);
  // A programmatic value change fires no events: tell the form (and the unsaved guard) it changed.
  useEffect(() => {
    const id = chosen?.id ?? '';
    if (id === synced.current) return;
    synced.current = id;
    hidden.current?.dispatchEvent(new Event('change', { bubbles: true }));
  }, [chosen]);
  // A native form reset restores the initial image.
  useEffect(() => {
    const form = hidden.current?.form;
    if (!form) return;
    const reset = () => {
      synced.current = value?.id ?? '';
      setChosen(value);
    };
    form.addEventListener('reset', reset);
    return () => form.removeEventListener('reset', reset);
  }, [value]);
  const trigger = useRef<HTMLAnchorElement>(null);
  const href = pickerHref(name, returnTo) ?? '/workspace/media';
  const shown = pool.filter((i) => i.name.toLowerCase().includes(filter.trim().toLowerCase()));

  const close = () => {
    dialog.current?.close();
    trigger.current?.focus();
  };
  const remove = () => {
    setChosen(null);
    trigger.current?.focus();
  };
  const pick = (i: PickerImage) => {
    setChosen(i);
    close();
  };
  const uploaded = (u: Uploaded) => {
    const img = { id: u.id, name: u.name, thumbUrl: u.thumbUrl ?? '', hasAlt: !!u.hasAlt };
    setPool((p) => [img, ...p.filter((x) => x.id !== img.id)]);
  };

  return (
    <div className="adm-picker" ref={root} role="group" aria-labelledby={`${uid}-lbl`}>
      <span className="adm-bi-head" id={`${uid}-lbl`}>
        {label}
      </span>
      <input ref={hidden} type="hidden" name={name} value={chosen?.id ?? ''} />
      <div className="adm-picker-row">
        <div className="adm-thumb" aria-hidden={chosen ? undefined : true}>
          {chosen?.thumbUrl ? (
            // eslint-disable-next-line @next/next/no-img-element -- workspace thumbnails come from the media API
            <img src={chosen.thumbUrl} alt="" width={96} height={96} />
          ) : (
            <Icon name="MissingImage" />
          )}
        </div>
        <div className="adm-picker-meta">
          <p>{chosen ? fill(t.selectedImage, { name: chosen.name }) : t.noImage}</p>
          {chosen && (
            <span className={`ws-pill ws-pill-sm ${chosen.hasAlt ? 'ok' : 'warn'}`}>
              <Icon name={chosen.hasAlt ? 'Healthy' : 'Warning'} />
              {chosen.hasAlt ? t.altOk : t.noAltYet}
            </span>
          )}
          <div className="adm-picker-actions">
            <a
              ref={trigger}
              href={href}
              className="ws-btn secondary"
              onClick={(e) => {
                e.preventDefault();
                if (dialog.current) dialog.current.showModal();
                else wantOpen.current = true;
              }}
            >
              <Icon name="Media" />
              {chosen ? t.changeImage : t.chooseImage}
            </a>
            {chosen && (
              <button type="button" className="ws-btn secondary" onClick={remove}>
                <Icon name="Delete" />
                {t.removeImage}
              </button>
            )}
          </div>
        </div>
      </div>
      {host &&
        createPortal(
          <dialog
            ref={dialog}
            className="adm-dialog"
            aria-labelledby={`${uid}-dlg`}
            onClose={() => trigger.current?.focus()}
            onClick={(e) => e.target === dialog.current && close()}
          >
            <h2 id={`${uid}-dlg`}>{t.pickerTitle}</h2>
            <label className="ws-field">
              {t.pickerFilter}
              <input
                className="ws-input"
                type="search"
                value={filter}
                onChange={(e) => setFilter(e.target.value)}
              />
            </label>
            <p role="status" aria-live="polite" className="adm-sr">
              {fill(t.pickerCount, { n: shown.length })}
            </p>
            {shown.length === 0 ? (
              <p className="ws-hint">{t.pickerEmpty}</p>
            ) : (
              <ul className="adm-grid">
                {shown.map((i) => (
                  <li key={i.id}>
                    <button
                      type="button"
                      className="adm-tile"
                      onClick={() => pick(i)}
                      aria-describedby={i.hasAlt ? undefined : `${uid}-${i.id}-alt`}
                    >
                      <span className="adm-thumb">
                        {i.thumbUrl ? (
                          // eslint-disable-next-line @next/next/no-img-element -- workspace thumbnails come from the media API
                          <img src={i.thumbUrl} alt="" width={160} height={160} loading="lazy" />
                        ) : (
                          <Icon name="MissingImage" />
                        )}
                      </span>
                      <span className="adm-sr">{t.pickerSelect.split('{name}')[0]}</span>
                      <span className="adm-tile-name" title={i.name}>
                        {i.name}
                      </span>
                      {!i.hasAlt && (
                        <span id={`${uid}-${i.id}-alt`} className="ws-pill ws-pill-sm warn">
                          <Icon name="Warning" />
                          {t.noAltYet}
                        </span>
                      )}
                    </button>
                  </li>
                ))}
              </ul>
            )}
            <DropZone
              action={uploadAction}
              csrf={csrf}
              t={t}
              accept="image/jpeg,image/png,image/webp"
              label={t.dropLabelImages}
              bare
              onUploaded={uploaded}
            />
            <div className="adm-dialog-actions">
              <button type="button" className="ws-btn secondary" onClick={close}>
                {t.pickerClose}
              </button>
            </div>
          </dialog>,
          host,
        )}
    </div>
  );
}
