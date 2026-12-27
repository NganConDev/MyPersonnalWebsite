// Usage: node scripts/branch-name-cli.mjs <type> [feature-id] <description> [--create]
//        node scripts/branch-name-cli.mjs --check <branch>
// Prints the branch name. With --create, fetches origin/main and creates the branch from it.
// Pushing stays a separate, explicit step (docs/git-workflow.md).
import { execFileSync } from 'node:child_process';
import { branchName, parseBranch, specDirectory } from './branch-name.mjs';

const args = process.argv.slice(2);
const git = (...a) => execFileSync('git', a, { encoding: 'utf8' }).trim();
const fail = (message) => {
  console.error(`branch: ${message}`);
  process.exit(1);
};

if (args[0] === '--check') {
  const name = args[1] ?? git('branch', '--show-current');
  if (!parseBranch(name)) fail(`"${name}" does not match <type>/<feature-id>-<short-description>`);
  console.log(`branch: ok ${name}`);
  process.exit(0);
}

const create = args.includes('--create');
const words = args.filter((a) => a !== '--create');
const [type, id, description] = words.length === 3 ? words : [words[0], '', words[1]];
let name;
try {
  name = branchName({ type, id, description });
} catch (error) {
  fail(error.message);
}
if (!create) {
  console.log(name);
  process.exit(0);
}
if (git('status', '--porcelain')) fail('the working tree has changes; commit or stash them first');
git('fetch', '--quiet', 'origin', 'main');
execFileSync('git', ['switch', '--no-track', '-c', name, 'origin/main'], { stdio: 'inherit' });
const dir = specDirectory(name);
console.log(`branch: created ${name} from origin/main${dir ? `; Spec Kit directory ${dir}` : ''}`);
