import assert from 'node:assert/strict';
import { createServer } from 'node:http';
import type { AddressInfo } from 'node:net';
import { after, before, test } from 'node:test';

import { checkLink, checkLinks } from './links.ts';

let origin = '';
let hits429 = 0;
const server = createServer((req, res) => {
  const path = req.url ?? '/';
  if (path === '/ok') return res.writeHead(200).end();
  if (path === '/head-refused') return res.writeHead(req.method === 'HEAD' ? 405 : 200).end();
  if (path === '/moved') return res.writeHead(301, { location: '/ok' }).end();
  if (path.startsWith('/loop'))
    return res.writeHead(302, { location: '/loop' + path.length }).end();
  if (path === '/insecure') return res.writeHead(302, { location: 'ftp://x.example/' }).end();
  if (path === '/gone') return res.writeHead(404).end();
  if (path === '/limited') {
    hits429++;
    return res.writeHead(429, { 'retry-after': '0' }).end();
  }
  if (path === '/forbidden') return res.writeHead(403).end();
  if (path === '/broken') return res.writeHead(503).end();
  if (path === '/slow') return void setTimeout(() => res.writeHead(200).end(), 500);
  res.writeHead(500).end();
});
before(async () => {
  await new Promise<void>((resolve) => server.listen(0, '127.0.0.1', resolve));
  origin = `http://127.0.0.1:${(server.address() as AddressInfo).port}`;
});
after(() => server.close());

const check = (path: string, extra = {}) =>
  checkLink(origin + path, { allowHttp: true, timeoutMs: 200, maxWaitMs: 10, ...extra });

test('2xx, HEAD fallback and bounded redirects resolve', async () => {
  assert.equal((await check('/ok')).outcome, 'ok');
  assert.equal((await check('/head-refused')).outcome, 'ok');
  assert.match((await check('/moved')).detail, /1 redirect/);
  const loop = await check('/loop', { maxRedirects: 3 });
  assert.equal(loop.outcome, 'invalid');
  assert.match(loop.detail, /more than 3 redirects/);
  assert.equal((await check('/insecure')).outcome, 'invalid');
});

test('invalid links are told apart from transient failures and rate limiting', async () => {
  assert.equal((await check('/gone')).outcome, 'invalid');
  assert.equal((await check('/broken')).outcome, 'transient');
  const slow = await check('/slow');
  assert.equal(slow.outcome, 'transient');
  assert.match(slow.detail, /timed out/);
  hits429 = 0;
  assert.equal((await check('/limited')).outcome, 'rate-limited');
  assert.equal(hits429, 2, 'one bounded retry');
  assert.equal((await check('/forbidden')).outcome, 'blocked');
  assert.equal((await checkLink('http://example.com/')).outcome, 'invalid', 'https only');
});

test('checkLinks deduplicates and checks every URL', async () => {
  const results = await checkLinks([origin + '/ok', origin + '/ok', origin + '/gone'], {
    allowHttp: true,
  });
  assert.deepEqual(results.map((r) => r.outcome).sort(), ['invalid', 'ok']);
});
