'use client';

import { useEffect, useRef, useState } from 'react';

import type { AdminCopy } from '../../admin/copy';
import { BilingualField } from '../../admin/components/BilingualField';
import type { MediaCopy } from '../copy';
import { ALT_MAX } from '../media-flow';

/**
 * Alt text EN | VI with the Decorative checkbox (§5.7). Checking it disables both fields
 * (a disabled field posts nothing, and the save route sends no alt text for a decorative image).
 */
export function AltFields({
  t,
  m,
  altEn,
  altVi,
  decorative,
}: {
  t: AdminCopy;
  m: MediaCopy;
  altEn: string;
  altVi: string;
  decorative: boolean;
}) {
  const [deco, setDeco] = useState(decorative);
  const root = useRef<HTMLDivElement>(null);
  // Discard (a native form reset) must put the checkbox state back too.
  useEffect(() => {
    const form = root.current?.closest('form');
    const reset = () => setDeco(decorative);
    form?.addEventListener('reset', reset);
    return () => form?.removeEventListener('reset', reset);
  }, [decorative]);
  return (
    <div className="med-alt" id="alt" ref={root}>
      <label className="ws-check">
        <input
          type="checkbox"
          name="decorative"
          checked={deco}
          onChange={(e) => setDeco(e.target.checked)}
          aria-describedby="med-deco-note"
        />
        {m.decorativeLabel}
      </label>
      <p className="ws-hint" id="med-deco-note">
        {m.decorativeNote}
      </p>
      <BilingualField
        idBase="med-alt"
        label={m.altLabel}
        hint={m.altHint}
        limit={ALT_MAX}
        t={t}
        disabled={deco}
        en={{ name: 'altEn', value: altEn }}
        vi={{ name: 'altVi', value: altVi }}
      />
    </div>
  );
}
