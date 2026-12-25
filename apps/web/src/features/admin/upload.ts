import { type AdminCopy, fill } from './copy.ts';

export const ACCEPT = 'image/jpeg,image/png,image/webp,application/pdf';
export const MAX_BYTES = 10 * 1024 * 1024;
const TYPES = new Set(ACCEPT.split(','));

/**
 * Refusal codes the client shows. `type`, `size`, `dimensions`, `pdf-unsafe` and `corrupt` are the
 * API's `media_refused` `reason` values (core/error.rs `MediaRefusal`); `rate` and `busy` come
 * from the problem `code` (`rate_limited`, `busy`); `svg` is only ever a client-side early refusal;
 * `interrupted` is a network failure; `unknown` covers anything else.
 */
export type RefusalCode =
  | 'type'
  | 'svg'
  | 'size'
  | 'dimensions'
  | 'pdf-unsafe'
  | 'corrupt'
  | 'rate'
  | 'busy'
  | 'interrupted'
  | 'unknown';

export type Refusal = { code: RefusalCode; params?: Record<string, string | number> };

const KEY = {
  type: 'refuseType',
  svg: 'refuseSvg',
  size: 'refuseSize',
  dimensions: 'refuseDimensions',
  'pdf-unsafe': 'refusePdfUnsafe',
  corrupt: 'refuseCorrupt',
  rate: 'refuseRate',
  busy: 'refuseBusy',
  interrupted: 'refuseInterrupted',
  unknown: 'refuseUnknown',
} as const satisfies Record<RefusalCode, keyof AdminCopy>;

/** Refusal copy names the rule and the limit (§5.6). Never throws, whatever the code. */
export function refusalMessage(r: Refusal, t: AdminCopy): string {
  const key = Object.hasOwn(KEY, r.code) ? KEY[r.code] : KEY.unknown;
  return fill(t[key], r.params ?? {});
}

/**
 * Maps the upload route's problem body to a Refusal. The API sends `code: "media_refused"` with a
 * `reason`, or `rate_limited` / `busy` / `payload_too_large` codes; nothing else is trusted.
 * `ctx` carries what the client already knows (file size, limit, `Retry-After` seconds).
 */
export function refusalFromResponse(
  status: number,
  body: unknown,
  ctx: { sizeMb?: string; limitMb?: number; retryAfterSecs?: number } = {},
): Refusal {
  const b = body && typeof body === 'object' ? (body as Record<string, unknown>) : {};
  const code = typeof b.code === 'string' ? b.code : '';
  const size = { size: ctx.sizeMb ?? '?', limit: ctx.limitMb ?? 10 };
  if (code === 'media_refused') {
    const reason = typeof b.reason === 'string' ? b.reason : '';
    switch (reason) {
      case 'type':
      case 'dimensions':
      case 'pdf-unsafe':
      case 'corrupt':
        return { code: reason };
      case 'size':
        return { code: 'size', params: size };
    }
    return { code: 'unknown' };
  }
  if (code === 'payload_too_large' || status === 413) return { code: 'size', params: size };
  if (code === 'rate_limited' || status === 429)
    return {
      code: 'rate',
      params: { minutes: Math.max(1, Math.ceil((ctx.retryAfterSecs ?? 60) / 60)) },
    };
  if (code === 'busy' || status === 503) return { code: 'busy' };
  return { code: 'unknown' };
}

/** Whether a refusal can be retried as-is (interrupted or busy). */
export const retryable = (r: Refusal) => r.code === 'interrupted' || r.code === 'busy';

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

/** Names the extra form field the API reserves for the session token. Callers may never set it. */
const RESERVED = new Set(['csrf']);

/** F13: drops reserved names (any case) from caller-supplied hidden fields. */
export function withoutReserved(
  fields: Record<string, string> | undefined,
): Record<string, string> {
  return Object.fromEntries(
    Object.entries(fields ?? {}).filter(([k]) => !RESERVED.has(k.trim().toLowerCase())),
  );
}

export const isPdf = (type: string) => type === 'application/pdf';
