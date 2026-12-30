'use client';

import { useRouter } from 'next/navigation';

import type { AdminCopy } from '../../admin/copy';
import { DropZone } from '../../admin/components/DropZone';

/**
 * Replace-file drop zone (one file): the shared DropZone posting to the replace route with the
 * version being replaced, then refreshing the page so the facts and the new version show.
 */
export function ReplaceZone({
  action,
  csrf,
  version,
  accept,
  label,
  t,
}: {
  action: string;
  csrf: string;
  version: number;
  accept: string;
  label: string;
  t: AdminCopy;
}) {
  const router = useRouter();
  return (
    <DropZone
      action={action}
      csrf={csrf}
      t={t}
      accept={accept}
      multiple={false}
      askRights={false}
      label={label}
      extra={{ version: String(version) }}
      onUploaded={() => router.refresh()}
    />
  );
}
