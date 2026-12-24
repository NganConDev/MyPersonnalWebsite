// Turns the owner-approved NNK logo (src/brand/source) into the site's brand files.
// Only colour-to-alpha against the logo's own paper, cropping, uniform scaling and tiling are
// applied; the geometry is never redrawn (specs/003a-brand-and-icons, research R3–R4).
//   node scripts/brand.mjs          write every output
//   node scripts/brand.mjs --check  fail if any committed output differs from a fresh build
import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync, mkdirSync, rmSync } from 'node:fs';
import { createRequire } from 'node:module';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const require = createRequire(import.meta.url);
let sharp;
try {
  sharp = require(require.resolve('sharp', { paths: [require.resolve('next')] }));
} catch {
  throw new Error('brand: sharp was not found through next; see research R4.');
}

const PAPER_SAMPLE = 64; // corner square used to measure the logo's paper colour
const INK = 8; // alpha above which a pixel counts as part of the drawing
const CANVAS = { light: [0xf7, 0xfa, 0xfc], dark: [0x0f, 0x17, 0x2a] };
const DARK_TEXT = [0xf1, 0xf5, 0xf9];
const TILE = { r: 255, g: 255, b: 255, alpha: 1 };
// 28: public header; 24: workspace rail; 32: sign-in card. Each drawn at its native size (1x/2x/3x) so
// the browser never resamples the raster by a non-integer factor (004 T087 flake).
const MARK_HEIGHTS = [24, 28, 32, 48, 56, 64, 72, 84, 96];
const png = { compressionLevel: 9, palette: false };

const sha = (b) => createHash('sha256').update(b).digest('hex');
const luminance = ([r, g, b]) => {
  const c = (v) => ((v /= 255) <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4);
  return 0.2126 * c(r) + 0.7152 * c(g) + 0.0722 * c(b);
};
const ratio = (a, b) => {
  const [x, y] = [luminance(a), luminance(b)].sort((p, q) => q - p);
  return (x + 0.05) / (y + 0.05);
};

/** Colour-to-alpha against the paper: the inverse of laying ink at alpha `a` over `paper`. */
function toAlpha(src, width, height, paper) {
  const out = Buffer.alloc(width * height * 4);
  for (let i = 0, o = 0; i < src.length; i += 3, o += 4) {
    let a = 0;
    for (let c = 0; c < 3; c++) a = Math.max(a, (paper - src[i + c]) / paper);
    a = Math.min(1, Math.max(0, a));
    for (let c = 0; c < 3; c++)
      out[o + c] = a
        ? Math.round(Math.min(255, Math.max(0, (src[i + c] - (1 - a) * paper) / a)))
        : 0;
    out[o + 3] = Math.round(a * 255);
  }
  return out;
}

/** Lays the master back over the paper; 8-bit rounding of alpha and colour, and the paper's own noise, stay within 2 levels. */
function fidelity(src, rgba, paper) {
  const ink = { within: 0, total: 0 };
  const blank = { within: 0, total: 0 };
  for (let i = 0, o = 0; i < src.length; i += 3, o += 4) {
    const a = rgba[o + 3] / 255;
    let worst = 0;
    for (let c = 0; c < 3; c++)
      worst = Math.max(worst, Math.abs(rgba[o + c] * a + paper * (1 - a) - src[i + c]));
    const bucket = a ? ink : blank;
    bucket.total++;
    if (worst <= 2.5) bucket.within++;
  }
  return { ink, blank };
}

/** Splits the drawing into the monogram band and the name band at the widest empty row run. */
function bands(rgba, width, height) {
  const inked = (y) => {
    for (let x = 0; x < width; x++) if (rgba[(y * width + x) * 4 + 3] > INK) return true;
    return false;
  };
  const rows = Array.from({ length: height }, (_, y) => inked(y));
  const first = rows.indexOf(true);
  const last = rows.lastIndexOf(true);
  let gap = { start: 0, length: 0 };
  for (let y = first, run = 0; y <= last; y++) {
    run = rows[y] ? 0 : run + 1;
    if (run > gap.length) gap = { start: y - run + 1, length: run };
  }
  const box = (top, bottom) => {
    let left = width;
    let right = 0;
    for (let y = top; y <= bottom; y++)
      for (let x = 0; x < width; x++)
        if (rgba[(y * width + x) * 4 + 3] > INK)
          [left, right] = [Math.min(left, x), Math.max(right, x)];
    return { top, bottom, left, width: right - left + 1, height: bottom - top + 1 };
  };
  return { monogram: box(first, gap.start - 1), name: box(gap.start + gap.length, last) };
}

function medianContrast(rgba, width, b) {
  const ratios = { light: [], dark: [] };
  for (let y = b.top; y <= b.bottom; y++)
    for (let x = b.left; x < b.left + b.width; x++) {
      const o = (y * width + x) * 4;
      if (rgba[o + 3] < 250) continue;
      const px = [rgba[o], rgba[o + 1], rgba[o + 2]];
      for (const t of ['light', 'dark']) ratios[t].push(ratio(px, CANVAS[t]));
    }
  const stats = (list) => {
    list.sort((p, q) => p - q);
    const r = (v) => Math.round(v * 100) / 100;
    return { min: r(list[0]), median: r(list[list.length >> 1]), max: r(list.at(-1)) };
  };
  return { light: stats(ratios.light), dark: stats(ratios.dark) };
}

export async function build() {
  const source = readFileSync(join(root, 'src/brand/source/nnk-logo.png'));
  const provenance = JSON.parse(
    readFileSync(join(root, 'src/brand/source/provenance.json'), 'utf8'),
  );
  if (sha(source) !== provenance.sha256)
    throw new Error('brand: source hash differs from provenance.json');

  const { data: src, info } = await sharp(source)
    .removeAlpha()
    .raw()
    .toBuffer({ resolveWithObject: true });
  const { width, height } = info;
  let paper = 255;
  for (let y = 0; y < PAPER_SAMPLE; y++)
    for (let x = 0; x < PAPER_SAMPLE; x++) {
      const i = (y * width + x) * 3;
      paper = Math.min(paper, src[i], src[i + 1], src[i + 2]);
    }
  const rgba = toAlpha(src, width, height, paper);
  const raw = { raw: { width, height, channels: 4 } };
  const cut = (b) =>
    sharp(rgba, raw).extract({ left: b.left, top: b.top, width: b.width, height: b.height });
  const split = bands(rgba, width, height);
  const lockupBox = {
    top: split.monogram.top,
    bottom: split.name.bottom,
    left: Math.min(split.monogram.left, split.name.left),
  };
  lockupBox.width =
    Math.max(split.monogram.left + split.monogram.width, split.name.left + split.name.width) -
    lockupBox.left;
  lockupBox.height = lockupBox.bottom - lockupBox.top + 1;

  const monogram = await cut(split.monogram).png(png).toBuffer();
  const lockup = await cut(lockupBox).png(png).toBuffer();

  // Dark lockup: only the name's colour changes; its alpha (shape) is kept.
  const dark = Buffer.from(rgba);
  for (let y = split.name.top; y <= split.name.bottom; y++)
    for (let x = 0; x < width; x++) {
      const o = (y * width + x) * 4;
      if (dark[o + 3]) [dark[o], dark[o + 1], dark[o + 2]] = DARK_TEXT;
    }
  const lockupDark = await sharp(dark, raw)
    .extract({
      left: lockupBox.left,
      top: lockupBox.top,
      width: lockupBox.width,
      height: lockupBox.height,
    })
    .png(png)
    .toBuffer();

  const scaled = (h) =>
    sharp(monogram).resize({ height: h, kernel: 'lanczos3' }).png(png).toBuffer();
  const fit = (size, inner, background) =>
    sharp(monogram)
      .resize({
        width: inner,
        height: inner,
        fit: 'contain',
        background: { r: 0, g: 0, b: 0, alpha: 0 },
      })
      .toBuffer()
      .then((m) =>
        sharp({ create: { width: size, height: size, channels: 4, background } })
          .composite([{ input: m, gravity: 'center' }])
          .png(png)
          .toBuffer(),
      );
  const clear = { r: 0, g: 0, b: 0, alpha: 0 };

  const files = {
    'src/brand/generated/master.png': await sharp(rgba, raw).png(png).toBuffer(),
    'src/brand/generated/monogram.png': monogram,
    'src/brand/generated/lockup.png': lockup,
    'src/brand/generated/lockup-dark.png': lockupDark,
    'src/app/icon.png': await fit(32, 32, clear),
    'src/app/apple-icon.png': await fit(180, 148, TILE),
    'public/brand/icon-192.png': await fit(192, 176, clear),
    'public/brand/icon-512.png': await fit(512, 472, clear),
    'public/brand/maskable-512.png': await fit(512, 360, TILE),
  };
  for (const h of MARK_HEIGHTS) files[`public/brand/mark-${h}.png`] = await scaled(h);
  // Full lockup for branding surfaces (the specimen; later the share image), 2x of 240 px wide.
  const lockupAt = (b) => sharp(b).resize({ width: 480, kernel: 'lanczos3' }).png(png).toBuffer();
  files['public/brand/lockup.png'] = await lockupAt(lockup);
  files['public/brand/lockup-dark.png'] = await lockupAt(lockupDark);

  // Legibility sheet (TC01): favicon sizes on both canvases, magnified 4× without smoothing.
  const cells = [];
  for (const [row, t] of ['light', 'dark'].entries())
    for (const [col, s] of [16, 32, 48].entries()) {
      const icon = await fit(s, s, clear);
      const zoom = await sharp(icon)
        .resize({ width: s * 4, kernel: 'nearest' })
        .toBuffer();
      cells.push({ input: zoom, left: 16 + col * 216, top: 16 + row * 216 });
      cells.push({ input: icon, left: 16 + col * 216, top: 16 + row * 216 + 200 - s });
      void t;
    }
  const bg = (t) => ({ r: CANVAS[t][0], g: CANVAS[t][1], b: CANVAS[t][2], alpha: 1 });
  const halves = await Promise.all(
    ['light', 'dark'].map((t) =>
      sharp({ create: { width: 664, height: 216, channels: 4, background: bg(t) } })
        .png()
        .toBuffer(),
    ),
  );
  files['src/brand/generated/sheet.png'] = await sharp({
    create: { width: 664, height: 448, channels: 4, background: bg('light') },
  })
    .composite([
      { input: halves[0], left: 0, top: 0 },
      { input: halves[1], left: 0, top: 216 },
      ...cells,
    ])
    .png(png)
    .toBuffer();

  const manifest = {
    source: provenance.file,
    sourceSha256: provenance.sha256,
    files: Object.fromEntries(
      Object.entries(files)
        .sort(([a], [b]) => a.localeCompare(b))
        .map(([p, b]) => [p, { sha256: sha(b), bytes: b.length }]),
    ),
  };
  files['src/brand/generated/manifest.json'] = Buffer.from(
    JSON.stringify(manifest, null, 2) + '\n',
  );

  return {
    files,
    fidelity: fidelity(src, rgba, paper),
    bands: split,
    contrast: medianContrast(rgba, width, split.monogram),
    paper,
  };
}

/** Paths whose bytes differ between two output sets. */
export function drift(expected, actual) {
  return Object.keys(expected).filter((p) => !actual[p] || sha(expected[p]) !== sha(actual[p]));
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const result = await build();
  if (process.argv.includes('--check')) {
    const onDisk = {};
    for (const p of Object.keys(result.files)) {
      try {
        onDisk[p] = readFileSync(join(root, p));
      } catch {
        /* reported as drift */
      }
    }
    const changed = drift(result.files, onDisk);
    if (changed.length) {
      console.error(`brand: outputs differ from the approved source: ${changed.join(', ')}`);
      process.exit(1);
    }
    console.log('brand: outputs match the approved source');
  } else {
    rmSync(join(root, 'src/app/icon.svg'), { force: true });
    for (const [p, b] of Object.entries(result.files)) {
      mkdirSync(dirname(join(root, p)), { recursive: true });
      writeFileSync(join(root, p), b);
    }
    console.log(
      JSON.stringify({
        paper: result.paper,
        bands: result.bands,
        contrast: result.contrast,
        fidelity: result.fidelity,
      }),
    );
  }
}
