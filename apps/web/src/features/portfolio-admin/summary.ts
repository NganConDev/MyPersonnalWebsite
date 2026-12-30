/** Publish-refusal problems as the summary's links, in the owner's language (C9). */
import type { AdminCopy } from '../admin/copy.ts';
import { fill } from '../admin/copy.ts';
import type { Problem } from '../admin/publish.ts';
import type { PortfolioCopy } from './copy.ts';
import { fieldDomId } from './problems.ts';
import type { FieldProblem } from './wire.ts';

const SIMPLE: Record<string, keyof PortfolioCopy> = {
  title: 'pfTitle',
  summary: 'pfSummary',
  role: 'pfRole',
  name: 'pfName',
  organization: 'pfOrganization',
  location: 'pfLocation',
  positioning: 'pfPositioning',
  bioShort: 'pfBioShort',
  availability: 'pfAvailability',
  address: 'pfAddress',
  responseTime: 'pfResponseTime',
  institution: 'pfInstitution',
  qualification: 'pfQualification',
  field: 'pfField',
  area: 'pfArea',
  label: 'pfLabel',
  slug: 'pfSlug',
  url: 'pfUrl',
  contributions: 'pfContributions',
  cover: 'pfCover',
  portrait: 'pfPortrait',
  notes: 'pfNotes',
  bioLong: 'pfBioLong',
};

/** A human name for the field a problem points at. */
export function fieldLabel(field: string, p: PortfolioCopy): string {
  const n = (re: RegExp) => {
    const m = re.exec(field);
    return m ? Number(m[1]) + 1 : 0;
  };
  let i: number;
  if ((i = n(/^caseStudy\.context\[(\d+)\]$/))) return fill(p.pfContext, { n: i });
  if (field === 'caseStudy.overview.team') return p.pfTeam;
  if ((i = n(/^caseStudy\.architecture\.text\[(\d+)\]$/))) return fill(p.pfArchitecture, { n: i });
  if ((i = n(/^links\[(\d+)\]\.label$/))) return fill(p.pfLinkLabel, { n: i });
  if ((i = n(/^caseStudy\.challenges\[(\d+)\]\.challenge$/))) return fill(p.pfChallenge, { n: i });
  if ((i = n(/^caseStudy\.challenges\[(\d+)\]\.solution$/))) return fill(p.pfSolution, { n: i });
  if ((i = n(/^caseStudy\.results\[(\d+)\]\.text$/))) return fill(p.pfResult, { n: i });
  if ((i = n(/^caseStudy\.results\[(\d+)\]\.evidenceUrl$/))) return fill(p.pfEvidence, { n: i });
  if ((i = n(/^links\[(\d+)\]\.url$/))) return fill(p.rowN, { what: p.fLinkUrl, n: i });
  const key = SIMPLE[field];
  return key ? p[key] : field;
}

const capital = (s: string) => (s ? s.charAt(0).toUpperCase() + s.slice(1) : s);

export function problemMessage(pr: FieldProblem, t: AdminCopy, p: PortfolioCopy): string {
  const field = fieldLabel(pr.field, p);
  const language = pr.locale === 'vi' ? t.languageVi : t.languageEn;
  switch (pr.code) {
    case 'missing-locale':
      return capital(fill(p.pcMissing, { field, language }));
    case 'evidence-required':
    case 'url-not-https': {
      // Result evidence accepts either an https link or a private note (003 rule).
      const n = /^caseStudy\.results\[(\d+)\]\.evidence(Url|Note)$/.exec(pr.field);
      if (n)
        return fill(pr.code === 'evidence-required' ? p.pcEvidence : p.pcEvidenceHttps, {
          n: Number(n[1]) + 1,
        });
      return pr.code === 'url-not-https'
        ? capital(fill(p.pcUrlHttps, { field }))
        : capital(fill(p.pcRequired, { field }));
    }
    case 'required':
      return capital(fill(p.pcRequired, { field }));
    case 'contributions-count':
      return p.pcContributions;
    case 'alt-required':
      return capital(fill(p.pcAlt, { field, language }));
    case 'invalid-slug':
      return p.pcSlug;
    case 'slug-taken':
      return p.pcSlugTaken;
    case 'invalid-omitted-locales':
      return p.pcOmitted;
    case 'not-a-document':
      return p.pcPdf;
    case 'invalid-filename':
      return p.pcFilename;
    default:
      return pr.message || pr.code;
  }
}

/** The summary's list: one link per problem, targeting the control that carries the error. */
export function summaryProblems(
  problems: readonly FieldProblem[],
  t: AdminCopy,
  p: PortfolioCopy,
): Problem[] {
  return problems.map((pr, i) => ({
    id: `${pr.field}:${pr.locale ?? ''}:${pr.code}:${i}`,
    message: problemMessage(pr, t, p),
    fieldId: fieldDomId(pr.field, pr.locale),
  }));
}

/** Inline error text by control id, in the owner's language. */
export function inlineErrors(
  problems: readonly FieldProblem[],
  t: AdminCopy,
  p: PortfolioCopy,
): Record<string, string> {
  const out: Record<string, string> = {};
  for (const pr of problems) {
    const id = fieldDomId(pr.field, pr.locale);
    if (!(id in out)) out[id] = problemMessage(pr, t, p);
  }
  return out;
}
