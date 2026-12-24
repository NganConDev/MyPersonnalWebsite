// T043 (Feature 005, research R14): p95 under the declared CMS workload.
//   Volume: 1 profile, 30 experience, 10 education, 15 skill groups × 10, 50 projects with case
//   studies, 500 media assets: at least that many, the fixtures plus generated rows (skills 160,
//   case-study projects 50 of 58, media 510 with the measured uploads).
//   Mix: 80% public portfolio reads, 15% owner list/get, 5% owner saves; 10 concurrent clients
//   for 60 s. Targets: public and owner JSON p95 < 200 ms; media bytes (≤ 500 KB variants)
//   p95 < 200 ms; a 10 MB JPEG upload p95 < 5 s.
// SC-007 (public pages within 10% of 003) is measured separately with the 003 Lighthouse script.
// Opt-in (CMS_PERF=1) on an isolated stack: it resets the e2e owner and replaces the content.
import { readFileSync, writeFileSync } from 'node:fs';

import { expect, test } from '@playwright/test';

import { seedFixtures } from './content-support.ts';
import {
  enabled,
  freshCode,
  freshOwner,
  PASSWORD,
  resetThrottles,
  USERNAME,
} from './owner-support.ts';

test.skip(!enabled || process.env.CMS_PERF !== '1', 'needs E2E_OWNER_RESET=1 CMS_PERF=1');
test.describe.configure({ timeout: 3_600_000 });

const BASE = process.env.E2E_BASE_URL ?? 'http://localhost:8080';
const API = `${BASE}/api/v1`;
const ORIGIN = new URL(API).origin;
const run = Date.now().toString(36);

type Res = { status: number; json: any; ms: number };

/** A cookie-carrying client for the JSON API (as workspace-perf, T091). */
class Client {
  jar = new Map<string, string>();
  csrf = '';
  async call(method: string, path: string, body?: unknown, csrf = this.csrf): Promise<Res> {
    const headers: Record<string, string> = { Origin: ORIGIN };
    if (this.jar.size) headers.Cookie = [...this.jar].map(([k, v]) => `${k}=${v}`).join('; ');
    if (csrf) headers['X-CSRF-Token'] = csrf;
    if (body !== undefined) headers['Content-Type'] = 'application/json';
    const started = performance.now();
    const r = await fetch(API + path, {
      method,
      headers,
      body: body === undefined ? undefined : JSON.stringify(body),
      redirect: 'manual',
    });
    const text = await r.text();
    const ms = performance.now() - started;
    this.cookies(r);
    const json = text && r.headers.get('content-type')?.includes('json') ? JSON.parse(text) : null;
    if (json && typeof json.csrfToken === 'string') this.csrf = json.csrfToken;
    return { status: r.status, json, ms };
  }
  async upload(name: string, type: string, bytes: Uint8Array): Promise<Res> {
    const form = new FormData();
    form.set('rights', 'E2E perf fixture (synthetic)');
    form.set('file', new Blob([new Uint8Array(bytes)], { type }), name);
    const started = performance.now();
    const r = await fetch(`${API}/owner/media`, {
      method: 'POST',
      headers: {
        Origin: ORIGIN,
        'X-CSRF-Token': this.csrf,
        Cookie: [...this.jar].map(([k, v]) => `${k}=${v}`).join('; '),
      },
      body: form,
    });
    const text = await r.text();
    return {
      status: r.status,
      json: text ? JSON.parse(text) : null,
      ms: performance.now() - started,
    };
  }
  private cookies(r: Response) {
    for (const c of r.headers.getSetCookie()) {
      const [pair] = c.split(';');
      const i = pair!.indexOf('=');
      const [k, v] = [pair!.slice(0, i), pair!.slice(i + 1)];
      if (v) this.jar.set(k, v);
      else this.jar.delete(k);
    }
  }
}

/** Plain timed GET of public bytes (no cookies). */
async function bytes(path: string): Promise<{ status: number; ms: number; size: number }> {
  const started = performance.now();
  const r = await fetch(BASE + path);
  const b = await r.arrayBuffer();
  return { status: r.status, ms: performance.now() - started, size: b.byteLength };
}

function p95(samples: number[]) {
  const s = [...samples].sort((a, b) => a - b);
  return s[Math.min(s.length - 1, Math.ceil(0.95 * s.length) - 1)]!;
}

/** `total` jobs, `concurrency` at a time; every job must pass its own status check. */
async function load<T>(total: number, concurrency: number, job: (i: number) => Promise<T>) {
  const out: T[] = [];
  let next = 0;
  await Promise.all(
    Array.from({ length: concurrency }, async () => {
      while (next < total) out.push(await job(next++));
    }),
  );
  return out;
}

const month = (i: number) => `20${10 + (i % 15)}-${String((i % 12) + 1).padStart(2, '0')}`;

test('p95 under the R14 CMS workload', async ({ browser }) => {
  // --- Owner, enrolled through the API (as T091) ---------------------------------------------
  freshOwner();
  resetThrottles();
  const owner = new Client();
  const csrf0 = await owner.call('GET', '/auth/csrf', undefined, '');
  expect(csrf0.status).toBe(204);
  const token = owner.jar.get('nnk_csrf') ?? owner.jar.get('__Host-nnk_csrf') ?? '';
  const signIn = await owner.call(
    'POST',
    '/auth/sign-in',
    { username: USERNAME, password: PASSWORD },
    token,
  );
  expect(signIn.json.next).toBe('enroll');
  await owner.call('GET', '/auth/session');
  const start = await owner.call('POST', '/auth/totp/enrollment');
  expect(start.status).toBe(201);
  const key: string = start.json.setupKey.replace(/\s/g, '');
  expect(
    (await owner.call('POST', '/auth/totp/enrollment/verify', { code: await freshCode(key) }))
      .status,
  ).toBe(200);
  await owner.call('GET', '/auth/session');

  // --- Volume: fixtures (1 profile, 2 experience, 1 education, 2 groups, 10 projects, 4 media)
  // plus generated rows up to R14 --------------------------------------------------------------
  seedFixtures();
  const publish = async (type: string, id: string, version: number) => {
    const r = await owner.call('POST', `/owner/${type}/${id}/publish`, {
      version,
      visibility: 'public',
    });
    expect(r.status, `${type} publish: ${JSON.stringify(r.json)}`).toBe(200);
  };
  const create = async (type: string, body: Record<string, unknown>) => {
    const r = await owner.call('POST', `/owner/${type}`, { version: 0, ...body });
    expect(r.status, `${type}: ${JSON.stringify(r.json)}`).toBe(201);
    await publish(type, r.json.id, r.json.version);
    return r.json as { id: string; version: number };
  };
  const media0 = await owner.call('GET', '/owner/media?limit=50');
  const shot = (media0.json.items as { id: string; kind: string }[]).find(
    (m) => m.kind === 'image',
  )!.id;

  await load(28, 4, (i) =>
    create('experiences', {
      organizationEn: `Perf org ${i}`,
      organizationVi: `Tổ chức ${i}`,
      titleEn: `Perf role ${i}`,
      titleVi: `Vai trò ${i}`,
      kind: 'full-time',
      startMonth: month(i),
      locationEn: 'Example City',
      locationVi: 'Thành phố mẫu',
      contributionsEn: ['One contribution.', 'Another contribution.'],
      contributionsVi: ['Một đóng góp.', 'Một đóng góp khác.'],
    }),
  );
  await load(9, 3, (i) =>
    create('education', {
      institutionEn: `Perf school ${i}`,
      institutionVi: `Trường ${i}`,
      qualificationEn: 'BSc',
      qualificationVi: 'Cử nhân',
      fieldEn: 'Computing',
      fieldVi: 'Tin học',
      startMonth: month(i),
    }),
  );
  await load(13, 3, (g) =>
    create('skill-groups', {
      areaEn: `Perf area ${g}`,
      areaVi: `Lĩnh vực ${g}`,
      // 13 generated groups × 12 + the fixtures' 4 = 160 skills, at least R14's 15 × 10.
      skills: Array.from({ length: 12 }, (_, k) => ({ name: `perf-${g}-${k}` })),
    }),
  );
  const projectBody = (i: number) => ({
    slug: `perf-${run}-${i}`,
    titleEn: `Perf project ${i}`,
    titleVi: `Dự án ${i}`,
    summaryEn: 'A generated project for the performance run.',
    summaryVi: 'Một dự án tạo cho lần đo hiệu năng.',
    roleEn: 'Engineer',
    roleVi: 'Kỹ sư',
    startMonth: month(i),
    omittedLocales: [],
    links: [],
    skillIds: [],
    caseStudy: {
      context: [{ en: 'Why it exists.', vi: 'Vì sao có nó.' }],
      challenges: [
        {
          challenge: { en: 'A challenge.', vi: 'Một thử thách.' },
          solution: { en: 'A fix.', vi: 'Một cách giải.' },
        },
      ],
      screenshots: [shot],
    },
  });
  // 48 generated + the 2 fixture case studies = 50 projects with case studies (R14); the other 8
  // fixture projects have none. `load` returns in completion order: keep each project with the
  // index of its own body.
  const projects = await load(48, 4, async (i) => ({
    i,
    ...(await create('projects', projectBody(i))),
  }));

  // Media: 496 more small images (the same 1×1 WebP; uploads are never deduplicated, each is
  // its own asset row and stored files).
  const pixel = readFileSync(
    new URL('../../apps/api/tests/fixtures/media/accepted/pixel.webp', import.meta.url),
  );
  // R12 allows 60 uploads per session per 10 minutes (auth_throttle): seed in batches of 50,
  // clearing the throttle between them (test database only, as T091 does for Argon2).
  const uploaded: string[] = [];
  for (let from = 0; from < 496; from += 50) {
    resetThrottles();
    const n = Math.min(50, 496 - from);
    uploaded.push(
      ...(await load(n, 2, async (i) => {
        const r = await owner.upload(`perf-${run}-${from + i}.webp`, 'image/webp', pixel);
        expect(r.status, JSON.stringify(r.json)).toBe(201);
        return r.json.id as string;
      })),
    );
  }
  expect(uploaded.length).toBe(496);

  // --- Results ----------------------------------------------------------------------------------
  const results: Record<
    string,
    { n: number; c: number; p50: number; p95: number; max: number; target: number }
  > = {};
  const record = (name: string, samples: number[], c: number, target: number) => {
    const s = [...samples].sort((a, b) => a - b);
    results[name] = {
      n: s.length,
      c,
      p50: Math.round(s[Math.floor(s.length / 2)]! * 10) / 10,
      p95: Math.round(p95(s) * 10) / 10,
      max: Math.round(s.at(-1)! * 10) / 10,
      target,
    };
    writeFileSync('test-results/cms-perf.json', JSON.stringify(results, null, 2));
  };

  // --- The mix: 10 clients for 60 s -------------------------------------------------------------
  const slugs = [
    'sample-platform',
    'sample-reporting-tool',
    ...projects.map((_, i) => `perf-${run}-${i}`),
  ];
  // Each client saves its own project, so saves never conflict with each other.
  const saves = projects
    .slice(0, 10)
    .map((p) => ({ id: p.id, body: projectBody(p.i), version: 0 }));
  // Public reads come from a cookie-less visitor.
  const visitor = new Client();
  for (const s of saves) {
    const r = await owner.call('GET', `/owner/projects/${s.id}`);
    s.version = r.json.version;
  }
  // Warm-up.
  await load(50, 10, () => visitor.call('GET', '/public/portfolio?locale=en'));

  const samples = { public: [] as number[], ownerRead: [] as number[], ownerSave: [] as number[] };
  const until = Date.now() + 60_000;
  let seq = 0;
  await Promise.all(
    Array.from({ length: 10 }, async (_, c) => {
      const mine = saves[c]!;
      while (Date.now() < until) {
        const roll = (seq++ * 37) % 100; // deterministic 80/15/5 spread
        const locale = seq % 2 ? 'en' : 'vi';
        if (roll < 80) {
          const r =
            roll % 2
              ? await visitor.call('GET', `/public/portfolio?locale=${locale}`)
              : await visitor.call(
                  'GET',
                  `/public/projects/${slugs[seq % slugs.length]}?locale=${locale}`,
                );
          expect(r.status).toBe(200);
          samples.public.push(r.ms);
        } else if (roll < 95) {
          const which = roll % 3;
          const r =
            which === 0
              ? await owner.call('GET', '/owner/projects')
              : which === 1
                ? await owner.call('GET', '/owner/media?limit=50')
                : await owner.call('GET', `/owner/projects/${mine.id}`);
          expect(r.status).toBe(200);
          samples.ownerRead.push(r.ms);
        } else {
          const r = await owner.call('PUT', `/owner/projects/${mine.id}`, {
            ...mine.body,
            version: mine.version,
            summaryEn: `Saved at ${seq}.`,
          });
          expect(r.status, JSON.stringify(r.json)).toBe(200);
          mine.version = r.json.version;
          samples.ownerSave.push(r.ms);
        }
      }
    }),
  );
  record('public JSON reads (80%) c10', samples.public, 10, 200);
  record('owner list/get (15%) c10', samples.ownerRead, 10, 200);
  record('owner saves (5%) c10', samples.ownerSave, 10, 200);

  // --- Media bytes: ≤ 500 KB variants, 10 concurrent ------------------------------------------
  const pub = await visitor.call('GET', '/public/projects/sample-platform?locale=en');
  const urls: string[] = [];
  for (const m of [...pub.json.caseStudy.screenshots, ...pub.json.caseStudy.diagrams])
    for (const v of m.variants as { url: string }[]) urls.push(v.url);
  expect(urls.length).toBeGreaterThan(0);
  const media = await load(1000, 10, async (i) => {
    const r = await bytes(urls[i % urls.length]!);
    expect(r.status).toBe(200);
    expect(r.size).toBeLessThanOrEqual(500 * 1024);
    return r.ms;
  });
  record('media variant bytes c10', media, 10, 200);

  // --- Upload: a 10 MB JPEG (generated noise, so it cannot compress), 2 concurrent -------------
  const page = await browser.newPage();
  const dataUrl = await page.evaluate(async () => {
    const c = document.createElement('canvas');
    [c.width, c.height] = [3300, 2500]; // 3000×2200 tops out near 8 MiB
    const g = c.getContext('2d')!;
    const img = g.createImageData(c.width, c.height);
    for (let i = 0; i < img.data.length; i++) img.data[i] = (Math.random() * 256) | 0;
    g.putImageData(img, 0, 0);
    // Highest quality whose file is at most 10 MiB and at least 9 MiB.
    let lo = 0.5;
    let hi = 1;
    let best: Blob | null = null;
    for (let k = 0; k < 8; k++) {
      const q = (lo + hi) / 2;
      const b = await new Promise<Blob>((r) => c.toBlob((x) => r(x!), 'image/jpeg', q));
      if (b.size <= 10 * 1024 * 1024) {
        best = b;
        lo = q;
      } else hi = q;
    }
    // A data URL, not a number array: a 10 MB array crashes the renderer when serialised.
    return await new Promise<string>((r) => {
      const f = new FileReader();
      f.onload = () => r(f.result as string);
      f.readAsDataURL(best!);
    });
  });
  const big = Buffer.from(dataUrl.split(',')[1]!, 'base64');
  await page.close();
  expect(big.byteLength).toBeGreaterThan(9 * 1024 * 1024);
  expect(big.byteLength).toBeLessThanOrEqual(10 * 1024 * 1024);
  resetThrottles();
  const uploads = await load(10, 2, async (i) => {
    const r = await owner.upload(`perf-${run}-big-${i}.jpg`, 'image/jpeg', big);
    expect(r.status, JSON.stringify(r.json)).toBe(201);
    return r.ms;
  });
  record(`upload ${(big.byteLength / 1048576).toFixed(1)} MiB JPEG c2`, uploads, 2, 5000);

  console.table(results);
  for (const [name, r] of Object.entries(results)) expect.soft(r.p95, name).toBeLessThan(r.target);
});
