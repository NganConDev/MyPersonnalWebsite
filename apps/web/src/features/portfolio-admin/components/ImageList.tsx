'use client';

import { useEffect, useRef, useState } from 'react';

import { Icon } from '@/features/design-system/icons';
import { MediaPicker, type PickerImage } from '../../admin/components/MediaPicker';
import type { AdminCopy } from '../../admin/copy';
import { fill } from '../../admin/copy';
import { IMAGE_MAX, addId, toCsv } from '../image-list';
import { moved } from '../reorder';

/**
 * An ordered list of images (case-study screenshots or diagrams). The order and members post as
 * one hidden field (`name`, comma-separated ids). "Add" is the shared MediaPicker; Move up, Move
 * down and Remove are buttons. Alt text lives on the media item, so each row links to it.
 */
export function ImageList({
  name,
  addName,
  label,
  initial,
  pool,
  returnTo,
  uploadAction,
  csrf,
  t,
  emptyText,
  editAlt,
}: {
  name: string;
  addName: string;
  label: string;
  initial: PickerImage[];
  pool: PickerImage[];
  returnTo: string;
  uploadAction: string;
  csrf: string;
  t: AdminCopy;
  emptyText: string;
  editAlt: string;
}) {
  const [items, setItems] = useState(initial);
  const [adder, setAdder] = useState(0);
  const hidden = useRef<HTMLInputElement>(null);
  const box = useRef<HTMLFieldSetElement>(null);
  const live = useRef<HTMLParagraphElement>(null);
  const synced = useRef(toCsv(initial.map((i) => i.id)));
  const known = useRef(new Map([...pool, ...initial].map((i) => [i.id, i])));
  const ids = items.map((i) => i.id);

  // Tell the form (and the unsaved guard) when the list changes; the first render never counts.
  useEffect(() => {
    const csv = toCsv(ids);
    if (csv === synced.current) return;
    synced.current = csv;
    hidden.current?.dispatchEvent(new Event('change', { bubbles: true }));
  });

  // The picker reports a choice through its own hidden input; take it and reset the picker.
  useEffect(() => {
    const el = box.current;
    if (!el) return;
    const on = (e: Event) => {
      const input = e.target as HTMLInputElement | null;
      if (!input || input.name !== addName || !input.value) return;
      const id = input.value;
      const img = known.current.get(id);
      setItems((cur) => {
        const next = addId(
          cur.map((i) => i.id),
          id,
        );
        return next.length === cur.length
          ? cur
          : [...cur, img ?? { id, name: id, thumbUrl: '', hasAlt: false }];
      });
      setAdder((n) => n + 1);
      e.stopPropagation();
    };
    el.addEventListener('change', on, true);
    return () => el.removeEventListener('change', on, true);
  }, [addName]);

  const announce = (m: string) => {
    if (live.current) live.current.textContent = m;
  };
  const move = (i: number, dir: 'up' | 'down') => {
    const next = moved(ids, items[i]!.id, dir);
    if (!next) return;
    setItems(next.map((id) => items.find((x) => x.id === id)!));
    announce(
      fill(t.moved, { name: items[i]!.name, n: i + (dir === 'up' ? 0 : 2), total: items.length }),
    );
  };
  return (
    <fieldset className="pf-images" ref={box}>
      <legend>{label}</legend>
      <input ref={hidden} type="hidden" name={name} value={toCsv(ids)} />
      {items.length === 0 ? (
        <p className="ws-hint">{emptyText}</p>
      ) : (
        <ol className="pf-rowlist">
          {items.map((img, i) => (
            <li key={img.id} className="ws-card pf-row pf-imagerow">
              <div className="adm-thumb" aria-hidden="true">
                {img.thumbUrl ? (
                  // eslint-disable-next-line @next/next/no-img-element -- workspace thumbnails come from the media API
                  <img src={img.thumbUrl} alt="" width={96} height={96} />
                ) : (
                  <Icon name="MissingImage" />
                )}
              </div>
              <div className="pf-imagemeta">
                <p>{img.name}</p>
                <span className={`ws-pill ws-pill-sm ${img.hasAlt ? 'ok' : 'warn'}`}>
                  <Icon name={img.hasAlt ? 'Healthy' : 'Warning'} />
                  {img.hasAlt ? t.altOk : t.noAltYet}
                </span>
                <a
                  className="ws-link"
                  href={`/workspace/media/${img.id}`}
                  target="_blank"
                  rel="noreferrer"
                >
                  {editAlt}
                  <span className="adm-sr"> ({t.opensNewTab})</span>
                </a>
              </div>
              <div className="adm-move">
                <button
                  type="button"
                  className="ws-btn secondary adm-icon-btn"
                  disabled={i === 0}
                  aria-label={fill(t.moveUpNamed, { name: img.name })}
                  onClick={() => move(i, 'up')}
                >
                  <Icon name="MoveUp" />
                </button>
                <button
                  type="button"
                  className="ws-btn secondary adm-icon-btn"
                  disabled={i === items.length - 1}
                  aria-label={fill(t.moveDownNamed, { name: img.name })}
                  onClick={() => move(i, 'down')}
                >
                  <Icon name="MoveDown" />
                </button>
                <button
                  type="button"
                  className="ws-btn secondary"
                  onClick={() => {
                    setItems((cur) => cur.filter((x) => x.id !== img.id));
                    announce(fill(t.removeImage, {}) + ': ' + img.name);
                  }}
                >
                  <Icon name="Delete" />
                  {t.removeImage}
                  <span className="adm-sr">: {img.name}</span>
                </button>
              </div>
            </li>
          ))}
        </ol>
      )}
      <p className="adm-sr" role="status" aria-live="polite" ref={live} />
      {items.length < IMAGE_MAX && (
        <MediaPicker
          key={adder}
          name={addName}
          label={label}
          t={t}
          value={null}
          images={pool}
          returnTo={returnTo}
          uploadAction={uploadAction}
          csrf={csrf}
        />
      )}
    </fieldset>
  );
}
