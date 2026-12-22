/**
 * Release-mode online link check (data-model rule 3). Bounded: per-request timeout,
 * redirect limit, one retry for transient failures, small concurrency.
 *
 * Outcomes:
 * - ok: a 2xx response after at most `maxRedirects` https redirects
 * - invalid: 4xx (except 401/403/429), an unknown host, a non-https or excess redirect → fails release
 * - transient: timeout, connection error or 5xx after one retry → fails release, retry later
 * - rate-limited: 429 after one retry → fails release, retry later
 * - blocked: 401/403/999, the site refuses automated checks → warning; the manual checkedOn stands
 */
export type Outcome = 'ok' | 'invalid' | 'transient' | 'rate-limited' | 'blocked';
export type LinkResult = { url: string; outcome: Outcome; detail: string };
export type CheckOptions = {
  fetch?: typeof fetch;
  timeoutMs?: number;
  maxRedirects?: number;
  /** Upper bound on any Retry-After wait. */
  maxWaitMs?: number;
  /** Tests only: local stub servers speak plain HTTP. */
  allowHttp?: boolean;
};

const sleep = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

async function once(
  url: string,
  o: Required<CheckOptions>,
): Promise<LinkResult & { retryAfterMs?: number }> {
  let current = url;
  for (let hop = 0; ; hop++) {
    let target: URL;
    try {
      target = new URL(current);
    } catch {
      return { url, outcome: 'invalid', detail: `malformed URL ${current}` };
    }
    if (target.protocol !== 'https:' && !(o.allowHttp && target.protocol === 'http:'))
      return { url, outcome: 'invalid', detail: `not https: ${current}` };
    let response: Response;
    try {
      const request = (method: string) =>
        o.fetch(current, { method, redirect: 'manual', signal: AbortSignal.timeout(o.timeoutMs) });
      response = await request('HEAD');
      if (response.status === 405 || response.status === 501) response = await request('GET');
      await response.body?.cancel();
    } catch (error) {
      const code = (error as { cause?: { code?: string } }).cause?.code;
      if (code === 'ENOTFOUND')
        return { url, outcome: 'invalid', detail: `unknown host ${target.host}` };
      const name = (error as Error).name;
      return {
        url,
        outcome: 'transient',
        detail:
          name === 'TimeoutError'
            ? `timed out after ${o.timeoutMs} ms`
            : `network error ${code ?? name}`,
      };
    }
    const status = response.status;
    if (status >= 200 && status < 300)
      return { url, outcome: 'ok', detail: `${status}${hop ? ` after ${hop} redirect(s)` : ''}` };
    if (status >= 300 && status < 400) {
      const location = response.headers.get('location');
      if (!location) return { url, outcome: 'invalid', detail: `${status} without Location` };
      if (hop >= o.maxRedirects)
        return { url, outcome: 'invalid', detail: `more than ${o.maxRedirects} redirects` };
      current = new URL(location, current).href;
      continue;
    }
    if (status === 429) {
      const seconds = Number(response.headers.get('retry-after'));
      return {
        url,
        outcome: 'rate-limited',
        detail: '429 Too Many Requests',
        retryAfterMs: Number.isFinite(seconds) ? seconds * 1000 : 1000,
      };
    }
    if (status === 401 || status === 403 || status === 999)
      return { url, outcome: 'blocked', detail: `${status}: the site refuses automated checks` };
    if (status >= 500)
      return { url, outcome: 'transient', detail: `${status} server error`, retryAfterMs: 1000 };
    return { url, outcome: 'invalid', detail: `${status}` };
  }
}

export async function checkLink(url: string, options: CheckOptions = {}): Promise<LinkResult> {
  const o: Required<CheckOptions> = {
    fetch: options.fetch ?? fetch,
    timeoutMs: options.timeoutMs ?? 8000,
    maxRedirects: options.maxRedirects ?? 5,
    maxWaitMs: options.maxWaitMs ?? 5000,
    allowHttp: options.allowHttp ?? false,
  };
  const first = await once(url, o);
  if (first.outcome !== 'transient' && first.outcome !== 'rate-limited') return strip(first);
  await sleep(Math.min(first.retryAfterMs ?? 1000, o.maxWaitMs));
  return strip(await once(url, o));
}

function strip({ url, outcome, detail }: LinkResult): LinkResult {
  return { url, outcome, detail };
}

export async function checkLinks(urls: string[], options: CheckOptions = {}, concurrency = 4) {
  const unique = [...new Set(urls)];
  const results: LinkResult[] = [];
  let next = 0;
  await Promise.all(
    Array.from({ length: Math.min(concurrency, unique.length) }, async () => {
      while (next < unique.length) {
        const url = unique[next++]!;
        results.push(await checkLink(url, options));
      }
    }),
  );
  return results;
}
