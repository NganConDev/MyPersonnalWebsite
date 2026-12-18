/**
 * Thin wrapper over the generated client (research R4). Types come only from the generated
 * `schema.d.ts`; this module adds the base URL and Problem Details mapping, nothing else.
 */
import createClient from 'openapi-fetch';

import type { components, paths } from './schema.d.ts';

export type { components, paths };

type Schemas = components['schemas'];

/** Outcome of an API call: a documented JSON body, a Problem, or no answer at all. */
export type ApiResult<T> =
  | { kind: 'ok'; status: number; data: T }
  | { kind: 'problem'; status: number; problem: Schemas['Problem'] }
  | { kind: 'unavailable' };

export interface ClientOptions {
  fetch?: typeof fetch;
}

const PROBLEM_JSON = 'application/problem+json';

async function settle<T>(
  call: () => Promise<{ data?: unknown; error?: unknown; response: Response }>,
): Promise<ApiResult<T>> {
  let result: Awaited<ReturnType<typeof call>>;
  try {
    result = await call();
  } catch {
    return { kind: 'unavailable' };
  }
  const { response } = result;
  const body = result.data ?? result.error;
  if (response.headers.get('content-type')?.startsWith(PROBLEM_JSON)) {
    return { kind: 'problem', status: response.status, problem: body as Schemas['Problem'] };
  }
  if (body === undefined) {
    return { kind: 'unavailable' };
  }
  // The body matched a documented response for this status (generated contract).
  return { kind: 'ok', status: response.status, data: body as T };
}

export function createApiClient(baseUrl: string, options: ClientOptions = {}) {
  const client = createClient<paths>({ baseUrl, fetch: options.fetch });
  return {
    /** Liveness; never depends on the database. */
    getLiveness: () =>
      settle<Schemas['Liveness']>(() => client.GET('/health/live', { cache: 'no-store' })),
    /** Readiness; 200 when ready, 503 (same body shape) when not. */
    getReadiness: () =>
      settle<Schemas['Readiness']>(() => client.GET('/health/ready', { cache: 'no-store' })),
  };
}

export type ApiClient = ReturnType<typeof createApiClient>;
