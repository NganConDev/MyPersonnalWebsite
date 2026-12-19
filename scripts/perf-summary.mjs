// Summarises an oha JSON result; exits 1 if any request failed or p95 exceeds the budget.
import { readFileSync } from 'node:fs';

const [file, budgetMs = '50'] = process.argv.slice(2);
const r = JSON.parse(readFileSync(file, 'utf8'));
const p = r.latencyPercentiles;
const ms = (s) => (s == null ? 'n/a' : `${(s * 1000).toFixed(2)}ms`);
const errors = Object.values(r.errorDistribution ?? {}).reduce((a, b) => a + b, 0);
const statuses = r.statusCodeDistribution ?? {};
const non2xx = Object.entries(statuses)
  .filter(([code]) => !code.startsWith('2'))
  .reduce((a, [, n]) => a + n, 0);
console.log(
  `p50=${ms(p.p50)} p95=${ms(p.p95)} p99=${ms(p.p99)} rps=${r.summary.requestsPerSec.toFixed(0)} ` +
    `status=${JSON.stringify(statuses)} errors=${errors}`,
);
if (errors > 0 || non2xx > 0 || p.p95 == null || p.p95 * 1000 >= Number(budgetMs)) {
  console.error(`FAIL: budget p95 < ${budgetMs}ms with zero errors and zero non-2xx`);
  process.exit(1);
}
