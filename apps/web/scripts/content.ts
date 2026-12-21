/**
 * content:check [--release] [--online] [--no-git]
 *   Report mode (default): validates published content and fixtures, prints every issue,
 *   and fails only on fixture structure errors or tracked drafts (rule 7).
 *   --release: published content must pass every rule, including SITE_URL and D4.
 *   --online: release only; checks every published link over the network (bounded).
 *   --no-git: skip rule 7 (inside image builds, which have no repository).
 * content:sanitize <image> [...]: re-encode rasters in place, dropping EXIF, GPS and XMP.
 */
import { execFileSync } from 'node:child_process';
import { readFileSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

import { fixtures } from '../src/content/fixtures/index.ts';
import { checkLinks } from '../src/content/links.ts';
import { published } from '../src/content/published/index.ts';
import type { ContentSet } from '../src/content/schema.ts';
import { trackedFileIssues, validate, type Issue } from '../src/content/validate.ts';

const app = fileURLToPath(new URL('../', import.meta.url));
const [command, ...args] = process.argv.slice(2);
const flag = (name: string) => args.includes(name);

function readAsset(file: string) {
  if (file.startsWith('local/')) return undefined;
  const base = path.join(app, 'src', 'content');
  const resolved = path.resolve(base, file);
  if (!resolved.startsWith(base + path.sep)) return undefined;
  try {
    return new Uint8Array(readFileSync(resolved));
  } catch {
    return undefined;
  }
}

function print(title: string, issues: Issue[]) {
  const errors = issues.filter((i) => i.severity === 'error').length;
  console.log(`${title}: ${errors} error(s), ${issues.length - errors} note(s)`);
  for (const i of issues)
    console.log(`  ${i.severity.padEnd(7)} rule ${i.rule}  ${i.path}: ${i.message}`);
  return errors;
}

function links(set: ContentSet) {
  return [
    ...set.projects.flatMap((p) => p.links.map((l) => l.url)),
    ...set.social.map((s) => s.link.url),
  ];
}

async function check() {
  const release = flag('--release');
  const today = new Date().toISOString().slice(0, 10);
  let failed = false;

  const issues = validate(published, { release, siteUrl: process.env.SITE_URL, today, readAsset });
  const errors = print(
    release ? 'Published content (release mode)' : 'Published content (report)',
    issues,
  );
  if (release && errors) failed = true;

  if (!release) {
    const sample = validate(fixtures, { release: false, today, readAsset });
    if (print('Fixtures (structure)', sample)) failed = true;
  }

  if (release && flag('--online')) {
    const results = await checkLinks(links(published));
    for (const r of results) console.log(`  link ${r.outcome.padEnd(12)} ${r.url} (${r.detail})`);
    const bad = results.filter((r) => r.outcome !== 'ok' && r.outcome !== 'blocked');
    if (bad.length) {
      failed = true;
      const retry = bad.some((r) => r.outcome !== 'invalid');
      console.log(
        `Online link check: ${bad.length} failing link(s)${retry ? '; transient or rate-limited links can be retried later' : ''}`,
      );
    } else
      console.log(`Online link check: ${results.length} link(s) resolved or blocked by the site`);
  } else if (release) console.log('Online link check: skipped (pass --online)');

  if (!flag('--no-git')) {
    const root = execFileSync('git', ['rev-parse', '--show-toplevel'], {
      cwd: app,
      encoding: 'utf8',
    }).trim();
    const git = (...a: string[]) => execFileSync('git', a, { cwd: root, encoding: 'utf8' });
    let ignored = true;
    try {
      git('check-ignore', '-q', 'apps/web/content.local/content.json');
    } catch {
      ignored = false;
    }
    const tracked = git('ls-files').split('\n').filter(Boolean);
    const read = (file: string) => {
      try {
        return readFileSync(path.join(root, file), 'latin1');
      } catch {
        return '';
      }
    };
    if (print('Tracked files (rule 7)', trackedFileIssues({ tracked, ignored, read })))
      failed = true;
  }
  process.exit(failed ? 1 : 0);
}

async function sanitize() {
  if (!args.length) throw new Error('usage: content:sanitize <image> [...]');
  // sharp ships with next; resolve it through next rather than adding a dependency.
  const require = createRequire(
    createRequire(path.join(app, 'package.json')).resolve('next/package.json'),
  );
  const sharp = require('sharp') as typeof import('sharp');
  for (const file of args) {
    const input = readFileSync(file);
    const image = sharp(input).rotate(); // apply EXIF orientation before it is dropped
    const format = (await image.metadata()).format;
    const output =
      format === 'jpeg'
        ? await image.jpeg({ quality: 90, mozjpeg: true }).toBuffer()
        : await image.png({ compressionLevel: 9 }).toBuffer();
    writeFileSync(file, output);
    const { width, height } = await sharp(output).metadata();
    console.log(`${file}: ${width}×${height}, ${output.length} bytes, metadata removed`);
  }
}

if (command === 'check') await check();
else if (command === 'sanitize') await sanitize();
else {
  console.error('usage: content.ts check|sanitize');
  process.exit(2);
}
