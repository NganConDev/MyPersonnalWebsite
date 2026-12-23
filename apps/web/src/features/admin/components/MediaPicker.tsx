'use client';

import { useRef, useState } from 'react';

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
  const trigger = useRef<HTMLAnchorElement>(null);
  const href = pickerHref(name, returnTo) ?? '/workspace/media';
  const shown = pool.filter((i) => i.name.toLowerCase().includes(filter.trim().toLowerCase()));

  const close = () => {
    dialog.current?.close();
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
    <div className="adm-picker">
      <span className="adm-bi-head">{label}</span>
      <input type="hidden" name={name} value={chosen?.id ?? ''} />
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
                dialog.current?.showModal();
              }}
            >
              <Icon name="Media" />
              {chosen ? t.changeImage : t.chooseImage}
            </a>
            {chosen && (
              <button type="button" className="ws-btn secondary" onClick={() => setChosen(null)}>
                <Icon name="Delete" />
                {t.removeImage}
              </button>
            )}
          </div>
        </div>
      </div>
      <dialog
        ref={dialog}
        className="adm-dialog"
        aria-labelledby={`${name}-dlg`}
        onClose={() => trigger.current?.focus()}
        onClick={(e) => e.target === dialog.current && close()}
      >
        <h2 id={`${name}-dlg`}>{t.pickerTitle}</h2>
        <label className="ws-field">
          {t.pickerFilter}
          <input
            className="ws-input"
            type="search"
            value={filter}
            onChange={(e) => setFilter(e.target.value)}
          />
        </label>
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
                  aria-label={fill(t.pickerSelect, { name: i.name })}
                >
                  <span className="adm-thumb">
                    {i.thumbUrl ? (
                      // eslint-disable-next-line @next/next/no-img-element -- workspace thumbnails come from the media API
                      <img src={i.thumbUrl} alt="" width={160} height={160} loading="lazy" />
                    ) : (
                      <Icon name="MissingImage" />
                    )}
                  </span>
                  <span className="adm-tile-name" title={i.name}>
                    {i.name}
                  </span>
                  {!i.hasAlt && (
                    <span className="ws-pill ws-pill-sm warn">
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
          onUploaded={uploaded}
        />
        <div className="adm-dialog-actions">
          <button type="button" className="ws-btn secondary" onClick={close}>
            {t.pickerClose}
          </button>
        </div>
      </dialog>
    </div>
  );
}
