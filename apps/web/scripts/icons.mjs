// Copies the path data of the inventory icons out of lucide-react (pinned) into
// src/features/design-system/icons/paths.json, with Lucide's licence beside it
// (LUCIDE-LICENSE: ISC, and MIT for the Feather-derived icons). No Lucide module reaches the
// app bundle: lucide-react's per-icon modules import its "use client" Icon component.
// usage: node scripts/icons.mjs [--check]
import { readFileSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const dir = new URL('../src/features/design-system/icons/', import.meta.url);
const out = {
  paths: fileURLToPath(new URL('paths.json', dir)),
  license: fileURLToPath(new URL('LUCIDE-LICENSE', dir)),
};
const require = createRequire(import.meta.url);
const pkg = require('lucide-react/package.json');
const { inventory } = await import('../src/features/design-system/icons/inventory.ts');

/** The generated files, byte for byte; the same inputs always give the same bytes. */
export async function build() {
  const icons = {};
  for (const [name, { lucide }] of Object.entries(inventory)) {
    const node = (await import(`lucide-react/icons/${lucide}`)).__iconData?.node;
    if (!node?.length)
      throw new Error(`icons: lucide-react/icons/${lucide} has no path data (${name})`);
    icons[name] = node;
  }
  const paths = {
    source: `${pkg.name}@${pkg.version}`,
    license: `${pkg.license}; see LUCIDE-LICENSE`,
    icons,
  };
  return {
    paths: JSON.stringify(paths, null, 2) + '\n',
    license: readFileSync(
      join(dirname(require.resolve('lucide-react/package.json')), 'LICENSE'),
      'utf8',
    ),
  };
}

if (process.argv[1]?.endsWith('icons.mjs')) {
  const files = await build();
  if (process.argv.includes('--check')) {
    const stale = Object.keys(files).filter((k) => readFileSync(out[k], 'utf8') !== files[k]);
    if (stale.length) {
      console.error(`icons: ${stale.join(', ')} out of date; run \`pnpm --filter web icons\`.`);
      process.exit(1);
    }
    console.log('icons: paths.json and LUCIDE-LICENSE match the inventory');
  } else {
    for (const k of Object.keys(files)) writeFileSync(out[k], files[k]);
    console.log(`icons: wrote ${Object.keys(JSON.parse(files.paths).icons).length} icons`);
  }
}
