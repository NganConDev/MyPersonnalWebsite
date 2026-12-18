// Usage: NEEDS='${{ toJSON(needs) }}' node scripts/ci-gate-cli.mjs
import { evaluate } from './ci-gate.mjs';

let needs;
try {
  needs = JSON.parse(process.env.NEEDS ?? '');
} catch {
  console.error('::error::NEEDS must contain the needs context as JSON');
  process.exit(1);
}
const problems = evaluate(needs);
for (const p of problems) console.error(`::error::${p}`);
console.log(problems.length ? 'CI gate: FAILED' : 'CI gate: passed');
process.exit(problems.length ? 1 : 0);
