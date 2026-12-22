import { gzipSync } from 'node:zlib';
import { writeFileSync, mkdirSync } from 'node:fs';
import { expect, test, type Browser, type Page } from '@playwright/test';
import { isProd, openDropdown } from './support.ts';

// Budgets from specs/002-design-system/plan.md. Gzip level 9 with this Node runtime.
const budget = { js: 15 * 1024, css: 10 * 1024, fonts: 0, cls: 0.1, lcp: 2500, input: 200 };

type Run = {
  js: number;
  css: number;
  fontRequests: number;
  fontPreloads: number;
  lcp: number;
  cls: number;
  input: number;
  transfer: number;
};
type Route = { path: string; cold: Run[]; warmTransfer: number };

const median = (values: number[]) => [...values].sort((a, b) => a - b)[values.length >> 1];
const worst = (values: number[]) => Math.max(...values);

function violations(root: Route, routes: Route[]) {
  const found: string[] = [];
  const rootJs = worst(root.cold.map((r) => r.js));
  const rootCss = worst(root.cold.map((r) => r.css));
  for (const { path, cold } of routes) {
    const check = (name: string, value: number, limit: number) => {
      if (value > limit) found.push(`${path} ${name} ${value} > ${limit}`);
    };
    check('js', worst(cold.map((r) => r.js)) - rootJs, budget.js);
    check('css', worst(cold.map((r) => r.css)) - rootCss, budget.css);
    check('font requests', worst(cold.map((r) => r.fontRequests)), budget.fonts);
    check('font preloads', worst(cold.map((r) => r.fontPreloads)), budget.fonts);
    check('cls', median(cold.map((r) => r.cls)), budget.cls);
    check('lcp', median(cold.map((r) => r.lcp)), budget.lcp);
    check('input', median(cold.map((r) => r.input)), budget.input);
  }
  return found;
}

test('budget comparison rejects an over-budget fixture', () => {
  const run = (over: Partial<Run> = {}): Run => ({
    js: 100_000,
    css: 5_000,
    fontRequests: 0,
    fontPreloads: 0,
    lcp: 1000,
    cls: 0,
    input: 50,
    transfer: 0,
    ...over,
  });
  const root: Route = { path: '/', cold: [run(), run(), run()], warmTransfer: 0 };
  const fine: Route = { path: '/ok', cold: [run(), run(), run()], warmTransfer: 0 };
  expect(violations(root, [fine])).toEqual([]);
  const over = run({
    js: 100_000 + budget.js + 1,
    css: 5_000 + budget.css + 1,
    fontRequests: 1,
    fontPreloads: 1,
    lcp: 2501,
    cls: 0.11,
    input: 201,
  });
  const bad: Route = { path: '/bad', cold: [over, over, over], warmTransfer: 0 };
  expect(violations(root, [bad]).map((v) => v.split(' ').slice(1, -3).join(' '))).toEqual([
    'js',
    'css',
    'font requests',
    'font preloads',
    'cls',
    'lcp',
    'input',
  ]);
  // A single slow cold run must not move the median, but the worst asset total counts.
  const mixed: Route = {
    path: '/mixed',
    cold: [run(), run({ lcp: 9000 }), run()],
    warmTransfer: 0,
  };
  expect(violations(root, [mixed])).toEqual([]);
});

async function measure(browser: Browser, path: string): Promise<{ run: Run; page: Page }> {
  const context = await browser.newContext({
    viewport: { width: 390, height: 844 },
    hasTouch: true,
  });
  const page = await context.newPage();
  const cdp = await context.newCDPSession(page);
  await cdp.send('Network.enable');
  await cdp.send('Network.emulateNetworkConditions', {
    offline: false,
    latency: 150,
    downloadThroughput: (1.6 * 1024 * 1024) / 8,
    uploadThroughput: (750 * 1024) / 8,
  });
  await cdp.send('Emulation.setCPUThrottlingRate', { rate: 4 });
  let transfer = 0;
  cdp.on('Network.loadingFinished', (e) => (transfer += e.encodedDataLength));
  await page.addInitScript(() => {
    const w = window as unknown as { __perf: { lcp: number; cls: number; input: number } };
    w.__perf = { lcp: 0, cls: 0, input: 0 };
    new PerformanceObserver((l) => {
      for (const e of l.getEntries()) w.__perf.lcp = e.startTime;
    }).observe({ type: 'largest-contentful-paint', buffered: true });
    new PerformanceObserver((l) => {
      for (const e of l.getEntries() as (PerformanceEntry & {
        value: number;
        hadRecentInput: boolean;
      })[])
        if (!e.hadRecentInput) w.__perf.cls += e.value;
    }).observe({ type: 'layout-shift', buffered: true });
    new PerformanceObserver((l) => {
      for (const e of l.getEntries()) w.__perf.input = Math.max(w.__perf.input, e.duration);
    }).observe({ type: 'event', buffered: true, durationThreshold: 16 } as PerformanceObserverInit);
  });
  const assets = new Map<string, { type: string; gz: number }>();
  let fontRequests = 0;
  const pending: Promise<void>[] = [];
  page.on('response', (response) => {
    const type = response.request().resourceType();
    if (type === 'font') fontRequests++;
    if ((type === 'script' || type === 'stylesheet') && !assets.has(response.url())) {
      assets.set(response.url(), { type, gz: 0 });
      pending.push(
        response.body().then(
          (body) => void (assets.get(response.url())!.gz = gzipSync(body, { level: 9 }).length),
          () => undefined,
        ),
      );
    }
  });
  const response = await page.goto(path, { waitUntil: 'networkidle' });
  expect(response?.status(), path).toBe(200);
  await page.waitForTimeout(2000);
  const fontPreloads =
    (await page.locator('link[rel=preload][as=font]').count()) +
    (/as="?font/.test(response?.headers().link ?? '') ? 1 : 0);
  if (path !== '/status') {
    const menu = page.getByRole('button', { name: /Menu|Trình đơn/ });
    await menu.click();
    // 003A: appearance is a dropdown; the measured interaction opens it and chooses Dark.
    await openDropdown(page.locator('header'), 'appearance');
    await page
      .locator('header')
      .getByRole('radio', { name: /^(Dark|Tối)$/ })
      .check();
    await menu.click();
    await page.waitForTimeout(500);
  }
  await Promise.all(pending);
  const perf = await page.evaluate(
    () => (window as unknown as { __perf: { lcp: number; cls: number; input: number } }).__perf,
  );
  const sum = (type: string) =>
    [...assets.values()].filter((a) => a.type === type).reduce((n, a) => n + a.gz, 0);
  return {
    page,
    run: {
      js: sum('script'),
      css: sum('stylesheet'),
      fontRequests,
      fontPreloads,
      transfer,
      ...perf,
      lcp: Math.round(perf.lcp),
      cls: Number(perf.cls.toFixed(4)),
    },
  };
}

test('production build stays within budget', async ({ browser, baseURL }) => {
  test.skip(
    process.env.DESIGN_PERF !== '1' || isProd(baseURL),
    'Explicit measurement only: DESIGN_PERF=1 against the development-access production build',
  );
  test.setTimeout(30 * 60_000);
  const results: Route[] = [];
  // Feature 003 adds the public templates in both languages (T034).
  const pub = [
    '',
    '/about',
    '/experience',
    '/projects',
    '/projects/sample-platform',
    '/resume',
    '/contact',
  ];
  const paths = [
    '/status',
    '/en/dev/design-system',
    '/vi/dev/design-system',
    ...['en', 'vi'].flatMap((l) => pub.map((p) => `/${l}${p}`)),
  ];
  for (const path of paths) {
    const cold: Run[] = [];
    let warmTransfer = 0;
    for (let i = 0; i < 3; i++) {
      const { run, page } = await measure(browser, path);
      cold.push(run);
      if (i === 2) {
        const cdp = await page.context().newCDPSession(page);
        await cdp.send('Network.enable');
        cdp.on('Network.loadingFinished', (e) => (warmTransfer += e.encodedDataLength));
        await page.reload({ waitUntil: 'networkidle' });
      }
      await page.context().close();
    }
    results.push({ path, cold, warmTransfer });
  }
  const [root, ...previews] = results;
  const report = {
    browser: browser.version(),
    node: process.version,
    budget,
    results,
    violations: violations(root, previews),
  };
  mkdirSync('test-results', { recursive: true });
  writeFileSync('test-results/design-system-performance.json', JSON.stringify(report, null, 2));
  console.log(JSON.stringify(report));
  expect(report.violations).toEqual([]);
});
