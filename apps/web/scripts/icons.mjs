// Copies the path data of the inventory icons out of lucide-react (pinned) into
// src/features/design-system/icons/paths.json, so no Lucide module reaches the app
// bundle: lucide-react's per-icon modules import its "use client" Icon component.
// usage: node scripts/icons.mjs [--check]
import { readFileSync, writeFileSync } from 'node:fs';
import { isDeepStrictEqual } from 'node:util';
import { fileURLToPath } from 'node:url';

const out = fileURLToPath(
  new URL('../src/features/design-system/icons/paths.json', import.meta.url),
);
const { inventory } = await import('../src/features/design-system/icons/inventory.ts');

export async function build() {
  const paths = {};
  for (const [name, { lucide }] of Object.entries(inventory)) {
    const node = (await import(`lucide-react/icons/${lucide}`)).__iconData?.node;
    if (!node?.length)
      throw new Error(`icons: lucide-react/icons/${lucide} has no path data (${name})`);
    paths[name] = node;
  }
  return paths;
}

if (process.argv[1]?.endsWith('icons.mjs')) {
  const paths = await build();
  if (process.argv.includes('--check')) {
    if (!isDeepStrictEqual(JSON.parse(readFileSync(out, 'utf8')), paths)) {
      console.error('icons: paths.json is out of date; run `pnpm --filter web icons`.');
      process.exit(1);
    }
    console.log('icons: paths.json matches the inventory');
  } else {
    writeFileSync(out, JSON.stringify(paths, null, 2) + '\n');
    console.log(`icons: wrote ${Object.keys(paths).length} icons`);
  }
}
