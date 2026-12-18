import 'server-only';

import { createApiClient } from '@platform/api-client';

/** Server-side API access over the internal network (never from the browser). */
export function api() {
  const base = process.env.API_INTERNAL_URL;
  if (!base) {
    throw new Error('API_INTERNAL_URL is not set');
  }
  return createApiClient(new URL('/api/v1', base).toString());
}
