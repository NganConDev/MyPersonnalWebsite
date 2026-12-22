/**
 * Thin wrapper over the generated client (research R4). Types come only from the generated
 * `schema.d.ts`; this module adds the base URL, a deadline, Problem Details mapping and a check
 * that a response is one the contract documents (audit M06), nothing else.
 */
import createClient from 'openapi-fetch';

import type { components, paths } from './schema.d.ts';

export type { components, paths };

type Schemas = components['schemas'];

/** Outcome of an API call: a documented JSON body, a Problem, or no usable answer at all. */
export type ApiResult<T> =
  | { kind: 'ok'; status: number; data: T }
  | { kind: 'problem'; status: number; problem: Schemas['Problem'] }
  | { kind: 'unavailable' };

export interface ClientOptions {
  fetch?: typeof fetch;
  /** Per-call deadline; a stalled upstream becomes `unavailable`. Default 5000 ms. */
  timeoutMs?: number;
}

const PROBLEM_JSON = 'application/problem+json';
const JSON_TYPE = 'application/json';
const DEFAULT_TIMEOUT_MS = 5000;

// Exhaustive at compile time: adding or removing a contract enum value breaks the build here.
const LIVENESS_STATUS: Record<Schemas['LivenessStatus'], true> = { alive: true };
const READINESS_STATUS: Record<Schemas['ReadinessStatus'], true> = { ready: true, not_ready: true };
const DATABASE_CHECK: Record<Schemas['DatabaseCheck'], true> = { ok: true, unavailable: true };
const MIGRATION_STATE: Record<Schemas['MigrationState'], true> = {
  pending: true,
  ok: true,
  failed: true,
  incompatible: true,
};

type Guard<T> = (body: unknown) => body is T;
const isObject = (v: unknown): v is Record<string, unknown> => typeof v === 'object' && v !== null;
const oneOf = (allowed: Record<string, true>, v: unknown) =>
  typeof v === 'string' && Object.hasOwn(allowed, v);

const isLiveness: Guard<Schemas['Liveness']> = (b): b is Schemas['Liveness'] =>
  isObject(b) && oneOf(LIVENESS_STATUS, b.status) && typeof b.version === 'string';

const isReadiness: Guard<Schemas['Readiness']> = (b): b is Schemas['Readiness'] =>
  isObject(b) &&
  oneOf(READINESS_STATUS, b.status) &&
  typeof b.version === 'string' &&
  isObject(b.checks) &&
  oneOf(DATABASE_CHECK, b.checks.database) &&
  oneOf(MIGRATION_STATE, b.checks.migrations);

const isProblem: Guard<Schemas['Problem']> = (b): b is Schemas['Problem'] =>
  isObject(b) &&
  typeof b.code === 'string' &&
  typeof b.status === 'number' &&
  typeof b.title === 'string' &&
  typeof b.type === 'string' &&
  typeof b.request_id === 'string';

async function settle<T>(
  call: (signal: AbortSignal) => Promise<{ data?: unknown; error?: unknown; response: Response }>,
  documented: { statuses: readonly number[]; guard: Guard<T> },
  timeoutMs: number,
): Promise<ApiResult<T>> {
  let result: Awaited<ReturnType<typeof call>>;
  try {
    result = await call(AbortSignal.timeout(timeoutMs));
  } catch {
    return { kind: 'unavailable' };
  }
  const { response } = result;
  const body = result.data ?? result.error;
  const type = response.headers.get('content-type') ?? '';
  if (type.startsWith(PROBLEM_JSON)) {
    return isProblem(body)
      ? { kind: 'problem', status: response.status, problem: body }
      : { kind: 'unavailable' };
  }
  if (
    type.startsWith(JSON_TYPE) &&
    documented.statuses.includes(response.status) &&
    documented.guard(body)
  ) {
    return { kind: 'ok', status: response.status, data: body };
  }
  return { kind: 'unavailable' };
}

export function createApiClient(baseUrl: string, options: ClientOptions = {}) {
  const client = createClient<paths>({ baseUrl, fetch: options.fetch });
  const timeoutMs = options.timeoutMs ?? DEFAULT_TIMEOUT_MS;
  return {
    /** Liveness; never depends on the database. Documented: 200. */
    getLiveness: () =>
      settle(
        (signal) => client.GET('/health/live', { cache: 'no-store', signal }),
        { statuses: [200], guard: isLiveness },
        timeoutMs,
      ),
    /** Readiness; documented 200 when ready, 503 (same body shape) when not. */
    getReadiness: () =>
      settle(
        (signal) => client.GET('/health/ready', { cache: 'no-store', signal }),
        { statuses: [200, 503], guard: isReadiness },
        timeoutMs,
      ),
  };
}

export type ApiClient = ReturnType<typeof createApiClient>;
