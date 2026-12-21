/**
 * Content check (data-model.md § Content check rules 1–7). Pure: assets are read through
 * `readAsset`, so the same code runs in unit tests, the CLI and the release build.
 */
import {
  locales,
  type Approval,
  type ContentSet,
  type Item,
  type Link,
  type Locale,
  type Media,
  type Period,
  type Text,
} from './schema.ts';

export type Issue = {
  rule: 1 | 2 | 3 | 4 | 5 | 6 | 7;
  severity: 'error' | 'warning' | 'info';
  path: string;
  message: string;
};
export type Options = {
  /** Release mode adds the publication rules (1, 3 verification, 6). */
  release: boolean;
  siteUrl?: string;
  /** YYYY-MM-DD, for link freshness. */
  today: string;
  readAsset: (file: string) => Uint8Array | undefined;
};

const PLACEHOLDER = /\b(TODO|TBD|FIXME|Lorem)\b|\[(…|\.\.\.)\]/i;
const KEBAB = /^[a-z0-9]+(-[a-z0-9]+)*$/;
const MONTH = /^\d{4}-(0[1-9]|1[0-2])$/;
const DAY = /^\d{4}-\d{2}-\d{2}$/;
const LINK_MAX_AGE_DAYS = 180;
const BUDGET = { raster: 1_000_000, share: 300_000, svg: 200_000, pdf: 2_000_000 };
const EXPERIENCE_TYPES = ['full-time', 'part-time', 'contract', 'freelance', 'internship'];
const PLATFORMS = ['github', 'linkedin', 'gitlab', 'mastodon', 'website'];

export function validate(set: ContentSet, options: Options): Issue[] {
  const issues: Issue[] = [];
  const { release } = options;
  const add = (rule: Issue['rule'], path: string, message: string, onlyRelease = false) => {
    if (onlyRelease && !release) return;
    issues.push({ rule, severity: 'error', path, message });
  };

  function approval(path: string, item: Approval) {
    if (item.fixture) add(1, path, 'fictional fixture content cannot be published', true);
    if (item.status !== 'verified') add(1, path, `status is ${item.status}, not verified`, true);
    else if (!item.approvedOn || !DAY.test(item.approvedOn))
      add(1, path, 'missing approvedOn date (owner approval)', true);
  }
  function text(
    path: string,
    value: Text | undefined,
    owner: Item,
    required = true,
    rule: Issue['rule'] = 2,
  ) {
    if (!value || locales.every((l) => !value[l]?.trim())) {
      if (required) add(rule, path, 'required text is missing');
      return;
    }
    for (const l of locales) {
      if (owner.omit?.includes(l)) continue;
      if (!value[l]?.trim()) add(rule, `${path}.${l}`, `missing ${l} text (add it or omit ${l})`);
    }
  }
  function link(path: string, value: Link, owner: Item) {
    let url: URL | undefined;
    try {
      url = new URL(value.url);
    } catch {
      /* reported below */
    }
    if (url?.protocol !== 'https:' || url.username || url.password)
      add(3, path, 'link must be an https URL without credentials');
    text(`${path}.label`, value.label, owner);
    if (!value.verified) add(3, path, 'link is not verified', true);
    if (!value.checkedOn || !DAY.test(value.checkedOn))
      add(3, path, 'link has no checkedOn date', true);
    else if (days(value.checkedOn, options.today) > LINK_MAX_AGE_DAYS)
      add(3, path, `link was last checked more than ${LINK_MAX_AGE_DAYS} days ago`, true);
  }
  function period(path: string, value: Period) {
    const ok =
      MONTH.test(value.start) &&
      (value.end === undefined ||
        value.end === 'present' ||
        (MONTH.test(value.end) && value.start <= value.end));
    if (!ok) add(5, path, 'period must be YYYY-MM with start ≤ end');
  }
  function media(path: string, value: Media, owner: Item) {
    approval(path, value);
    if (!value.decorative) text(`${path}.alt`, value.alt, owner, true, 4);
    if (!value.rights?.trim()) add(4, `${path}.rights`, 'media needs a rights statement');
    const data = options.readAsset(value.file);
    if (!data) return add(4, path, `asset ${value.file} is missing`);
    const ext = value.file.split('.').pop()?.toLowerCase();
    if (ext === 'svg') {
      if (data.length > BUDGET.svg) add(4, path, `SVG exceeds ${BUDGET.svg} bytes`);
      const unsafe = svgProblems(decode(data));
      if (unsafe.length) add(4, path, `unsafe SVG: ${unsafe.join(', ')}`);
      const size = svgSize(decode(data));
      if (size && (size.width !== value.width || size.height !== value.height))
        add(4, path, `dimensions ${value.width}×${value.height} do not match the file`);
      return;
    }
    if (ext !== 'png' && ext !== 'jpg' && ext !== 'jpeg')
      return add(4, path, 'media must be PNG, JPEG or SVG');
    const budget = value.kind === 'share' ? BUDGET.share : BUDGET.raster;
    if (data.length > budget) add(4, path, `file exceeds the ${budget}-byte budget`);
    const size = rasterSize(data);
    if (!size || size.width !== value.width || size.height !== value.height)
      add(4, path, `dimensions ${value.width}×${value.height} do not match the file`);
    const found = rasterMetadata(data);
    if (found.length)
      add(4, path, `image carries metadata (${found.join(', ')}): run content:sanitize`);
  }
  function strings(path: string, value: unknown) {
    if (typeof value === 'string') {
      if (PLACEHOLDER.test(value)) add(1, path, 'contains a placeholder marker');
    } else if (Array.isArray(value)) value.forEach((v, i) => strings(`${path}[${i}]`, v));
    else if (value && typeof value === 'object')
      for (const [k, v] of Object.entries(value)) strings(`${path}.${k}`, v);
  }

  for (const [key, value] of Object.entries(set)) strings(key, value);

  const skillIds = new Set(set.skills.flatMap((g) => g.skills.map((s) => s.id)));
  const slugs = new Set(set.projects.map((p) => p.slug));
  const used = new Set<string>();

  const p = set.profile;
  if (!p) add(6, 'profile', 'a profile is required', true);
  else {
    approval('profile', p);
    for (const k of ['name', 'role', 'positioning', 'bioShort'] as const)
      text(`profile.${k}`, p[k], p);
    p.bioLong?.forEach((t, i) => text(`profile.bioLong[${i}]`, t, p));
    text('profile.location', p.location, p, false);
    text('profile.availability', p.availability, p, false);
    if (p.portrait) media('profile.portrait', p.portrait, p);
    if (p.shareImage) {
      media('profile.shareImage', p.shareImage, p);
      if (p.shareImage.width !== 1200 || p.shareImage.height !== 630)
        add(4, 'profile.shareImage', 'share image must be 1200×630');
    }
    if (!p.nameConfirmed) add(6, 'profile.name', 'the displayed name is not confirmed (D4)', true);
  }

  set.experience.forEach((e, i) => {
    const at = `experience[${i}]`;
    approval(at, e);
    text(`${at}.organization`, e.organization, e);
    text(`${at}.title`, e.title, e);
    text(`${at}.location`, e.location, e, false);
    if (!EXPERIENCE_TYPES.includes(e.type)) add(5, `${at}.type`, `unknown type ${e.type}`);
    period(`${at}.period`, e.period);
    if (e.contributions.length < 1 || e.contributions.length > 5)
      add(5, `${at}.contributions`, 'between 1 and 5 contributions are required');
    e.contributions.forEach((c, j) => text(`${at}.contributions[${j}]`, c, e));
    for (const s of e.skills) {
      used.add(s);
      if (!skillIds.has(s)) add(5, `${at}.skills`, `unknown skill ${s}`);
    }
    for (const slug of e.projects ?? [])
      if (!slugs.has(slug)) add(5, `${at}.projects`, `unknown project ${slug}`);
  });

  set.education.forEach((e, i) => {
    const at = `education[${i}]`;
    approval(at, e);
    text(`${at}.institution`, e.institution, e);
    text(`${at}.qualification`, e.qualification, e);
    text(`${at}.field`, e.field, e, false);
    text(`${at}.notes`, e.notes, e, false);
    period(`${at}.period`, e.period);
  });

  const groups = new Set<string>();
  set.skills.forEach((g, i) => {
    const at = `skills[${i}]`;
    approval(at, g);
    text(`${at}.area`, g.area, g);
    if (groups.has(g.id)) add(5, `${at}.id`, `duplicate group ${g.id}`);
    groups.add(g.id);
    if (!g.skills.length) add(2, `${at}.skills`, 'a skill group needs at least one skill');
  });

  const seen = new Set<string>();
  const featured = new Set<number>();
  set.projects.forEach((project, i) => {
    const at = `projects[${i}]`;
    approval(at, project);
    if (!KEBAB.test(project.slug)) add(5, `${at}.slug`, 'slug must be kebab-case');
    if (seen.has(project.slug)) add(5, `${at}.slug`, `duplicate slug ${project.slug}`);
    seen.add(project.slug);
    for (const k of ['title', 'summary', 'role'] as const) text(`${at}.${k}`, project[k], project);
    period(`${at}.period`, project.period);
    for (const s of project.technologies) {
      used.add(s);
      if (!skillIds.has(s)) add(5, `${at}.technologies`, `unknown skill ${s}`);
    }
    project.links.forEach((l, j) => link(`${at}.links[${j}]`, l, project));
    if (project.featured !== undefined) {
      if (!Number.isInteger(project.featured) || project.featured < 1 || project.featured > 3)
        add(5, `${at}.featured`, 'featured must be 1, 2 or 3');
      else if (featured.has(project.featured))
        add(5, `${at}.featured`, `featured ${project.featured} is used twice`);
      featured.add(project.featured);
    }
    const study = project.caseStudy;
    if (!study) return;
    const cs = `${at}.caseStudy`;
    const sections = [
      study.overview?.team,
      study.context?.length,
      study.architecture,
      study.challenges?.length,
      study.screenshots?.length,
      study.results?.length,
    ].filter(Boolean).length;
    if (sections < 2) add(5, cs, 'a case study needs at least two sections');
    text(`${cs}.overview.team`, study.overview?.team, project, false);
    study.context?.forEach((t, j) => text(`${cs}.context[${j}]`, t, project));
    study.architecture?.text.forEach((t, j) => text(`${cs}.architecture.text[${j}]`, t, project));
    study.architecture?.diagrams.forEach((m, j) =>
      media(`${cs}.architecture.diagrams[${j}]`, m, project),
    );
    study.challenges?.forEach((c, j) => {
      text(`${cs}.challenges[${j}].challenge`, c.challenge, project);
      text(`${cs}.challenges[${j}].solution`, c.solution, project);
    });
    study.screenshots?.forEach((m, j) => media(`${cs}.screenshots[${j}]`, m, project));
    study.results?.forEach((r, j) => {
      const rp = `${cs}.results[${j}]`;
      if (r.verified !== true) add(5, rp, 'only verified results can be published');
      if (!r.evidence?.trim()) add(5, rp, 'a result needs an evidence note');
      text(`${rp}.text`, r.text, project);
    });
  });

  for (const s of skillIds)
    if (!used.has(s))
      issues.push({
        rule: 5,
        severity: 'warning',
        path: 'skills',
        message: `skill ${s} has no evidence`,
      });

  const resumeLocales = new Set<Locale>();
  set.resumes.forEach((r, i) => {
    const at = `resumes[${i}]`;
    approval(at, r);
    if (!locales.includes(r.locale)) add(5, `${at}.locale`, `unknown locale ${r.locale}`);
    if (resumeLocales.has(r.locale)) add(5, `${at}.locale`, `two résumés for ${r.locale}`);
    resumeLocales.add(r.locale);
    if (!DAY.test(r.updatedOn)) add(2, `${at}.updatedOn`, 'updatedOn must be YYYY-MM-DD');
    if (!/^[A-Za-z0-9._-]+\.pdf$/.test(r.filename))
      add(
        2,
        `${at}.filename`,
        'filename must be ASCII letters, digits, dot, dash or underscore, ending .pdf',
      );
    if (!r.metadataReviewed)
      add(4, `${at}.metadataReviewed`, 'the owner has not reviewed the PDF metadata report', true);
    const data = options.readAsset(r.file);
    if (!data) return add(4, at, `asset ${r.file} is missing`);
    if (data.length > BUDGET.pdf) add(4, at, `PDF exceeds ${BUDGET.pdf} bytes`);
    const pdf = pdfReport(decode(data));
    if (!pdf.isPdf) add(4, at, 'file is not a PDF');
    if (pdf.active.length) add(4, at, `PDF has active content: ${pdf.active.join(', ')}`);
    for (const field of pdf.fields)
      issues.push({
        rule: 4,
        severity: 'info',
        path: at,
        message: `PDF metadata present: ${field}`,
      });
  });
  if (set.resumes.length && !resumeLocales.has('en'))
    add(6, 'resumes', 'an English résumé is required when any résumé is published (D3)');

  if (!set.contact) add(6, 'contact', 'a contact channel is required', true);
  else {
    approval('contact', set.contact);
    if (set.contact.kind !== 'email') add(5, 'contact.kind', 'contact kind must be email');
    if (!/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(set.contact.address ?? ''))
      add(2, 'contact.address', 'a valid email address is required');
    text('contact.responseTime', set.contact.responseTime, set.contact, false);
  }

  set.social.forEach((s, i) => {
    approval(`social[${i}]`, s);
    if (!PLATFORMS.includes(s.platform))
      add(5, `social[${i}].platform`, `unknown platform ${s.platform}`);
    link(`social[${i}].link`, s.link, s);
  });

  if (release) {
    let site: URL | undefined;
    try {
      site = options.siteUrl ? new URL(options.siteUrl) : undefined;
    } catch {
      /* reported below */
    }
    if (
      !site ||
      site.protocol !== 'https:' ||
      site.pathname !== '/' ||
      site.search ||
      site.username
    )
      add(6, 'SITE_URL', 'SITE_URL must be the https origin of the production site');
  }
  return issues;
}

/** Rule 7: nothing under content.local is tracked, the ignore rule holds, no tracked drafts. */
export function trackedFileIssues(git: {
  tracked: string[];
  ignored: boolean;
  read: (file: string) => string;
}): Issue[] {
  const issues: Issue[] = [];
  const add = (path: string, message: string) =>
    issues.push({ rule: 7, severity: 'error', path, message });
  for (const file of git.tracked.filter((f) => /(^|\/)content\.local\//.test(f)))
    add(file, 'owner drafts are tracked by git: remove them from the index');
  if (!git.ignored)
    add('.gitignore', 'apps/web/content.local/ is no longer covered by an ignore rule');
  for (const file of git.tracked.filter((f) =>
    /apps\/web\/src\/content\/(published|assets)\//.test(f),
  ))
    if (/status:\s*['"]draft['"]|"status":\s*"draft"/.test(git.read(file)))
      add(file, 'tracked content contains a draft item');
  return issues;
}

function days(from: string, to: string) {
  return (Date.parse(to) - Date.parse(from)) / 86_400_000;
}
function decode(data: Uint8Array) {
  return new TextDecoder('latin1').decode(data);
}

export function svgProblems(source: string): string[] {
  const s = source.toLowerCase();
  const rules: [string, RegExp][] = [
    ['script', /<script/],
    ['event handler', /\son[a-z]+\s*=/],
    ['javascript: URL', /javascript:/],
    ['data: URL', /data:/],
    ['foreignObject', /<foreignobject/],
    ['iframe', /<iframe/],
    ['embed', /<embed/],
    ['object', /<object/],
    ['DOCTYPE', /<!doctype/],
    ['ENTITY', /<!entity/],
    ['@import', /@import/],
    ['external href', /[\s:]href\s*=\s*["'](?!#)/],
    ['external url()', /url\(\s*["']?(?!#)/],
  ];
  return rules.filter(([, re]) => re.test(s)).map(([name]) => name);
}

function svgSize(source: string) {
  const tag = /<svg\b[^>]*>/i.exec(source)?.[0] ?? '';
  const n = (attr: string) => Number(new RegExp(`\\s${attr}="(\\d+(?:\\.\\d+)?)"`).exec(tag)?.[1]);
  const width = n('width');
  const height = n('height');
  return width && height ? { width, height } : undefined;
}

function rasterSize(d: Uint8Array) {
  const view = new DataView(d.buffer, d.byteOffset, d.byteLength);
  if (d[0] === 0x89 && d[1] === 0x50)
    return { width: view.getUint32(16), height: view.getUint32(20) };
  if (d[0] === 0xff && d[1] === 0xd8) {
    for (let i = 2; i + 9 < d.length;) {
      if (d[i] !== 0xff) return undefined;
      const marker = d[i + 1]!;
      const length = view.getUint16(i + 2);
      if (marker >= 0xc0 && marker <= 0xcf && ![0xc4, 0xc8, 0xcc].includes(marker))
        return { height: view.getUint16(i + 5), width: view.getUint16(i + 7) };
      i += 2 + length;
    }
  }
  return undefined;
}

/** EXIF (including GPS) and XMP blocks in PNG or JPEG files. */
export function rasterMetadata(d: Uint8Array): string[] {
  const found = new Set<string>();
  const view = new DataView(d.buffer, d.byteOffset, d.byteLength);
  if (d[0] === 0x89 && d[1] === 0x50) {
    for (let i = 8; i + 8 <= d.length;) {
      const length = view.getUint32(i);
      const type = String.fromCharCode(...d.slice(i + 4, i + 8));
      if (type === 'eXIf') found.add('EXIF');
      if (['tEXt', 'iTXt', 'zTXt'].includes(type)) {
        const body = decode(d.slice(i + 8, i + 8 + length));
        found.add(/xmp/i.test(body) ? 'XMP' : 'text');
        if (/exif|gps/i.test(body)) found.add('EXIF');
      }
      if (type === 'IEND') break;
      i += 12 + length;
    }
  } else if (d[0] === 0xff && d[1] === 0xd8) {
    for (let i = 2; i + 4 < d.length && d[i] === 0xff;) {
      const marker = d[i + 1]!;
      const length = view.getUint16(i + 2);
      if (marker === 0xe1) {
        const head = decode(d.slice(i + 4, i + 4 + 32));
        if (head.startsWith('Exif')) found.add('EXIF');
        if (/xmp|adobe/i.test(head)) found.add('XMP');
      }
      if (marker === 0xda) break;
      i += 2 + length;
    }
  }
  return [...found];
}

export function pdfReport(source: string) {
  const active = [
    ['/JavaScript', /\/JavaScript\b/],
    ['/JS', /\/JS[\s(<[/]/],
    ['/OpenAction', /\/OpenAction\b/],
    ['/Launch', /\/Launch\b/],
    ['/EmbeddedFile', /\/EmbeddedFiles?\b/],
    ['/RichMedia', /\/RichMedia\b/],
    ['/AcroForm', /\/AcroForm\b/],
    ['/XFA', /\/XFA\b/],
  ] as const;
  const fields = [
    'Author',
    'Creator',
    'Producer',
    'Title',
    'Subject',
    'Keywords',
    'CreationDate',
    'ModDate',
  ]
    .map((name) => ({ name, value: new RegExp(`/${name}\\s*\\(([^)]*)\\)`).exec(source)?.[1] }))
    .filter((f) => f.value !== undefined)
    .map((f) => `${f.name} (${f.value})`);
  if (/<x:xmpmeta/i.test(source)) fields.push('XMP packet');
  if (/\/ObjStm\b/.test(source)) fields.push('compressed object streams: fields may be hidden');
  return {
    isPdf: source.startsWith('%PDF-'),
    active: active.filter(([, re]) => re.test(source)).map(([name]) => name),
    fields,
  };
}
