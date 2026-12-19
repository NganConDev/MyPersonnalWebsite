// Usage: docker compose ... config --format json | node scripts/compose-exposure-cli.mjs [ports] [--deps]
import { readFileSync } from 'node:fs';
import { check } from './compose-exposure.mjs';

const args = process.argv.slice(2);
const expectedPorts = args.find((a) => !a.startsWith('--'))?.split(',');
const problems = check(JSON.parse(readFileSync(0, 'utf8')), {
  expectedPorts,
  allowDbPublish: args.includes('--deps'),
  production: args.includes('--prod'),
});
for (const p of problems) console.error(`exposure: ${p}`);
console.log(problems.length ? 'compose exposure: FAILED' : 'compose exposure: ok');
process.exit(problems.length ? 1 : 0);
