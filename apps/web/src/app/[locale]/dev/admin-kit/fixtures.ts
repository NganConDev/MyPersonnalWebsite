import type { PickerImage } from '@/features/admin/components/MediaPicker';
import type { UploadState } from '@/features/admin/components/UploadRow';
import type { Problem } from '@/features/admin/publish';
import type { Refusal } from '@/features/admin/upload';

/** Clearly fictional sample data for the dev-only admin kit preview. Nothing here is owner data. */
export const CSRF = 'preview-csrf-not-a-real-token';
/** Inert: a fragment link, so no form leaves the page. */
export const INERT = '#';
export const ZONE = 'UTC';
export const WHEN = '2031-03-14T09:30:00Z';
export const EARLIER = '2031-01-02T08:00:00Z';

export const images: PickerImage[] = [
  { id: 'img-1', name: 'sample-lake.jpg', thumbUrl: '', hasAlt: true },
  { id: 'img-2', name: 'sample-mountain.png', thumbUrl: '', hasAlt: false },
  { id: 'img-3', name: 'sample-city.webp', thumbUrl: '', hasAlt: true },
  { id: 'img-4', name: 'sample-forest.jpg', thumbUrl: '', hasAlt: false },
];

export const problems: Problem[] = [
  { id: 'p1', message: 'Title (English) is required.', fieldId: 'kit-title-en' },
  { id: 'p2', message: 'Summary (Tiếng Việt) is over the limit.', fieldId: 'kit-title-vi' },
  { id: 'p3', message: 'Cover image has no alt text.', fieldId: 'missing-field' },
];

export type Row = { id: string; title: string; state: string; updated: string };
export const rows: Row[] = [
  { id: 'r1', title: 'Sample project alpha', state: 'published', updated: '2031-03-01' },
  { id: 'r2', title: 'Sample project beta', state: 'draft', updated: '2031-02-20' },
  { id: 'r3', title: 'Sample project gamma', state: 'scheduled', updated: '2031-02-11' },
];

export const refusals: Refusal[] = [
  { code: 'type' },
  { code: 'svg' },
  { code: 'size', params: { sizeMb: '14.2', limitMb: 10 } },
  { code: 'dimensions' },
  { code: 'pdf-unsafe' },
  { code: 'corrupt' },
  { code: 'rate', params: { seconds: 30 } },
  { code: 'busy' },
  { code: 'interrupted' },
  { code: 'unknown' },
];

export const uploads: { name: string; size: number; type: string; state: UploadState }[] = [
  {
    name: 'uploading-sample.jpg',
    size: 3_400_000,
    type: 'image/jpeg',
    state: { kind: 'uploading', pct: 42 },
  },
  {
    name: 'accepted-sample.png',
    size: 820_000,
    type: 'image/png',
    state: { kind: 'done', altHref: '#alt' },
  },
  {
    name: 'accepted-document.pdf',
    size: 1_200_000,
    type: 'application/pdf',
    state: { kind: 'done' },
  },
  ...refusals.map((refusal, i) => ({
    name: `refused-${i + 1}.${refusal.code === 'pdf-unsafe' ? 'pdf' : 'jpg'}`,
    size: 12_000_000,
    type: refusal.code === 'pdf-unsafe' ? 'application/pdf' : 'image/jpeg',
    state: { kind: 'refused', refusal } as UploadState,
  })),
];
