// Feature 003 T034 (R10, SC-003): Lighthouse category budgets on every public template.
//
//   node tests/portfolio-lighthouse.mjs --self-test       budget check rejects an over-budget fixture
//   node tests/portfolio-lighthouse.mjs [baseURL] [out]   measure (default http://localhost:8080)
//
// Settings (plan §10): mobile form factor, simulated throttling (150 ms RTT, 1,638 kbps,
// 4× CPU), cold, three runs per URL, median, installed Chrome. Run against the
// production-built image on the development stack, so fixture content renders.
// Outside production every page is noindex by design (R7), so the SEO score is computed
// without the `is-crawlable` audit; the release gate repeats this on real content.
// INP needs real input, which a lab run cannot produce: it is gated by the Feature 002
// harness (DESIGN_PERF=1). Total Blocking Time is recorded here as context only, because
// it is not a constitution budget and varies run to run on the measurement host.
import assert from 'node:assert/strict';
import { mkdirSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import path from 'node:path';
import { pathToFileURL } from 'node:url';

const BUDGET = {
  performance: 90,
  accessibility: 95,
  'best-practices': 95,
  seo: 95,
  lcp: 2500,
  cls: 0.1,
};
const TEMPLATES = [
  '',
  '/about',
  '/experience',
  '/projects',
  '/projects/sample-platform',
  '/resume',
  '/contact',
];
const RUNS = 3;

const median = (values) => [...values].sort((a, b) => a - b)[values.length >> 1];

/** Budget violations for one URL's runs, using the median of each figure. */
export function violations(url, runs) {
  const found = [];
  for (const category of ['performance', 'accessibility', 'best-practices', 'seo']) {
    const score = median(runs.map((r) => r.scores[category]));
    if (score < BUDGET[category]) found.push(`${url} ${category} ${score} < ${BUDGET[category]}`);
  }
  for (const metric of ['lcp', 'cls']) {
    const value = median(runs.map((r) => r.metrics[metric]));
    if (value > BUDGET[metric]) found.push(`${url} ${metric} ${value} > ${BUDGET[metric]}`);
  }
  return found;
}

function selfTest() {
  const run = (scores = {}, metrics = {}) => ({
    scores: { performance: 99, accessibility: 100, 'best-practices': 100, seo: 100, ...scores },
    metrics: { lcp: 1200, cls: 0, tbt: 0, ...metrics },
  });
  assert.deepEqual(violations('/ok', [run(), run(), run()]), []);
  const over = run(
    { performance: 89, accessibility: 94, 'best-practices': 94, seo: 94 },
    { lcp: 2501, cls: 0.11, tbt: 9999 },
  );
  assert.deepEqual(
    violations('/bad', [over, over, over]).map((v) => v.split(' ')[1]),
    ['performance', 'accessibility', 'best-practices', 'seo', 'lcp', 'cls'],
  );
  // One slow run does not move the median.
  assert.deepEqual(
    violations('/mixed', [run(), run({ performance: 40 }, { lcp: 9000 }), run()]),
    [],
  );
  console.log('self-test: over-budget fixture rejected, median holds');
}

async function measure(baseURL, out) {
  const { default: lighthouse } = await import('lighthouse');
  // chrome-launcher is Lighthouse's own dependency: resolve it from there (pnpm is strict).
  const lighthouseDir = path.dirname(
    createRequire(import.meta.url).resolve('lighthouse/package.json'),
  );
  const chromeLauncher = await import(
    pathToFileURL(
      createRequire(path.join(lighthouseDir, 'package.json')).resolve('chrome-launcher'),
    ).href
  );
  const flags = {
    output: 'json',
    logLevel: 'error',
    onlyCategories: ['performance', 'accessibility', 'best-practices', 'seo'],
    skipAudits: ['is-crawlable'],
    formFactor: 'mobile',
    throttlingMethod: 'simulate',
    throttling: { rttMs: 150, throughputKbps: 1638.4, cpuSlowdownMultiplier: 4 },
  };
  const urls = ['en', 'vi'].flatMap((l) => TEMPLATES.map((t) => `${baseURL}/${l}${t}`));
  const report = { settings: flags, budget: BUDGET, runs: RUNS, versions: {}, results: [] };
  const found = [];
  for (const url of urls) {
    const runs = [];
    for (let i = 0; i < RUNS; i++) {
      // A fresh profile per run keeps every run cold.
      const chrome = await chromeLauncher.launch({
        chromeFlags: ['--headless=new', '--no-first-run'],
      });
      try {
        const { lhr } = await lighthouse(url, { ...flags, port: chrome.port });
        if (lhr.runtimeError) throw new Error(`${url}: ${lhr.runtimeError.message}`);
        report.versions = {
          lighthouse: lhr.lighthouseVersion,
          chrome: lhr.environment.hostUserAgent.match(/Chrome\/[\d.]+/)?.[0],
          node: process.version,
        };
        runs.push({
          scores: Object.fromEntries(
            Object.entries(lhr.categories).map(([k, c]) => [k, Math.round(c.score * 100)]),
          ),
          metrics: {
            lcp: Math.round(lhr.audits['largest-contentful-paint'].numericValue),
            cls: Number(lhr.audits['cumulative-layout-shift'].numericValue.toFixed(4)),
            tbt: Math.round(lhr.audits['total-blocking-time'].numericValue),
          },
        });
      } finally {
        await chrome.kill();
      }
    }
    const route = url.slice(baseURL.length);
    const med = (pick) => median(runs.map(pick));
    report.results.push({
      path: route,
      median: {
        performance: med((r) => r.scores.performance),
        accessibility: med((r) => r.scores.accessibility),
        'best-practices': med((r) => r.scores['best-practices']),
        seo: med((r) => r.scores.seo),
        lcp: med((r) => r.metrics.lcp),
        cls: med((r) => r.metrics.cls),
        tbt: med((r) => r.metrics.tbt),
      },
      runs,
    });
    found.push(...violations(route, runs));
    console.log(route.padEnd(32), JSON.stringify(report.results.at(-1).median));
  }
  report.violations = found;
  mkdirSync(out, { recursive: true });
  writeFileSync(path.join(out, 'lighthouse.json'), JSON.stringify(report, null, 2));
  console.log(JSON.stringify(report.versions));
  if (found.length) {
    console.error(found.join('\n'));
    process.exit(1);
  }
}

if (process.argv[2] === '--self-test') selfTest();
else {
  selfTest();
  await measure(
    process.argv[2] ?? 'http://localhost:8080',
    process.argv[3] ?? 'test-results/lighthouse',
  );
}
