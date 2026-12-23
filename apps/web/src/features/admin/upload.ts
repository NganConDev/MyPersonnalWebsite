import { type AdminCopy, fill } from './copy.ts';

export const ACCEPT = 'image/jpeg,image/png,image/webp,application/pdf';
export const MAX_BYTES = 10 * 1024 * 1024;
const TYPES = new Set(ACCEPT.split(','));

/** The media API's refusal codes (the API's error codes own the copy; wired in T023/T024). */
export type RefusalCode =
  'type' | 'svg' | 'size' | 'edge' | 'rate' | 'storage' | 'interrupted' | 'unknown';

export type Refusal = { code: RefusalCode; params?: Record<string, string | number> };

const KEY = {
  type: 'refuseType',
  svg: 'refuseSvg',
  size: 'refuseSize',
  edge: 'refuseEdge',
  rate: 'refuseRate',
  storage: 'refuseStorage',
  interrupted: 'refuseInterrupted',
  unknown: 'refuseUnknown',
} as const satisfies Record<RefusalCode, keyof AdminCopy>;

/** Refusal copy names the rule and the limit (§5.6). */
export function refusalMessage(r: Refusal, t: AdminCopy): string {
  return fill(t[KEY[r.code]], r.params ?? {});
}

/** Whether a refusal can be retried as-is (interrupted only). */
export const retryable = (r: Refusal) => r.code === 'interrupted';

/** The client refuses an obvious type or size early; the server's answer stays authoritative. */
export function precheck(
  file: { name: string; type: string; size: number },
  limit = MAX_BYTES,
): Refusal | null {
  if (file.type === 'image/svg+xml' || /\.svgz?$/i.test(file.name)) return { code: 'svg' };
  if (!TYPES.has(file.type)) return { code: 'type' };
  if (file.size > limit)
    return {
      code: 'size',
      params: { size: (file.size / 1048576).toFixed(1), limit: Math.round(limit / 1048576) },
    };
  return null;
}

export type Milestone = 'started' | 'half' | 'done';

/** Live-region milestones (started, 50%, done), never every percent. */
export function milestone(prev: number, next: number): Milestone | null {
  if (prev < 0 && next >= 0) return 'started';
  if (next >= 100 && prev < 100) return 'done';
  if (next >= 50 && prev < 50) return 'half';
  return null;
}

export function formatSize(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1048576) return `${Math.round(bytes / 1024)} KB`;
  return `${(bytes / 1048576).toFixed(1)} MB`;
}
