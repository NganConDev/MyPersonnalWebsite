'use client';

import type { ReactNode } from 'react';

import { BilingualField } from '../../admin/components/BilingualField';
import { MediaPicker, type PickerImage } from '../../admin/components/MediaPicker';
import { ImageList } from './ImageList';
import { ADD_FIELDS } from '../image-list';
import type { AdminCopy } from '../../admin/copy';
import { fill } from '../../admin/copy';
import type { PortfolioCopy } from '../copy';
import { LIMITS, ROW_MAX, rowCount, type Values } from '../forms';
import { valueOf } from '../omit';
import type { Kind } from '../types';

export type Related = {
  skills: { id: string; name: string }[];
  projects: { id: string; title: string }[];
};
export type Pickers = {
  images: PickerImage[];
  chosen: Record<string, PickerImage | null>;
  /** Case-study lists, in saved order. */
  shots: PickerImage[];
  diagrams: PickerImage[];
  returnTo: string;
  uploadAction: string;
};

export type Ctx = {
  kind: Kind;
  v: Values;
  err: Record<string, string>;
  omit: { en: boolean; vi: boolean };
  /** Text of omitted languages, kept so toggling the checkbox never loses it. */
  kept: Record<string, string>;
  t: AdminCopy;
  p: PortfolioCopy;
  csrf: string;
  related: Related;
  pickers: Pickers;
};

/** Text input with label, hint and an inline error tied by `aria-describedby`. */
function Txt({
  id,
  name,
  label,
  value,
  err,
  hint,
  type = 'text',
  maxLength,
  required,
  t,
}: {
  id: string;
  name: string;
  label: string;
  value: string;
  err?: string;
  hint?: string;
  type?: 'text' | 'url' | 'email' | 'month' | 'date';
  maxLength?: number;
  required?: boolean;
  t: AdminCopy;
}) {
  const d = [hint ? `${id}-hint` : '', err ? `${id}-err` : ''].filter(Boolean).join(' ');
  return (
    <div className="ws-field">
      <label htmlFor={id}>
        {label}
        {required && <span className="adm-sr"> ({t.required})</span>}
      </label>
      <input
        id={id}
        name={name}
        type={type}
        defaultValue={value}
        className={`ws-input${err ? ' invalid' : ''}`}
        maxLength={maxLength}
        aria-required={required ? true : undefined}
        aria-invalid={err ? true : undefined}
        aria-describedby={d || undefined}
        autoCapitalize={type === 'url' || type === 'email' ? 'none' : undefined}
        spellCheck={type === 'text' ? undefined : false}
      />
      {hint && (
        <p className="ws-hint" id={`${id}-hint`}>
          {hint}
        </p>
      )}
      {err && (
        <p className="adm-field-error" id={`${id}-err`}>
          {err}
        </p>
      )}
    </div>
  );
}

function Check({
  name,
  label,
  checked,
  value = '1',
}: {
  name: string;
  label: string;
  checked: boolean;
  value?: string;
}) {
  return (
    <label className="adm-check">
      <input type="checkbox" name={name} value={value} defaultChecked={checked} />
      <span>{label}</span>
    </label>
  );
}

const noteFor = (c: Ctx, code: 'en' | 'vi') =>
  fill(c.p.omittedNote, { language: code === 'en' ? c.t.languageEn : c.t.languageVi, code });
const omittedOf = (c: Ctx) => ({
  ...(c.omit.en ? { en: noteFor(c, 'en') } : {}),
  ...(c.omit.vi ? { vi: noteFor(c, 'vi') } : {}),
});

/** Omitted columns keep their text in hidden inputs, so it is still saved and comes back on toggle. */
function Kept({ c, names }: { c: Ctx; names: { en: string; vi: string } }) {
  return (
    <>
      {c.omit.en && <input type="hidden" name={names.en} value={valueOf(c.kept, c.v, names.en)} />}
      {c.omit.vi && <input type="hidden" name={names.vi} value={valueOf(c.kept, c.v, names.vi)} />}
    </>
  );
}

function Bi({
  c,
  base,
  label,
  limit,
  multiline,
  hint,
  required,
  idBase,
}: {
  c: Ctx;
  base: string;
  label: string;
  limit: number;
  multiline?: boolean;
  hint?: string;
  required?: boolean;
  /** Overrides the id prefix (rows use their problem path). */
  idBase?: string;
}) {
  const id = idBase ?? `pf-${base}`;
  return (
    <>
      <BilingualField
        idBase={id}
        label={label}
        limit={limit}
        multiline={multiline}
        hint={hint}
        required={required}
        t={c.t}
        en={{
          name: `${base}En`,
          value: valueOf(c.kept, c.v, `${base}En`),
          error: c.err[`${id}-en`],
        }}
        vi={{
          name: `${base}Vi`,
          value: valueOf(c.kept, c.v, `${base}Vi`),
          error: c.err[`${id}-vi`],
        }}
        omitted={omittedOf(c)}
      />
      <Kept c={c} names={{ en: `${base}En`, vi: `${base}Vi` }} />
    </>
  );
}

function Months({ c }: { c: Ctx }) {
  return (
    <div className="pf-pair">
      <Txt
        id="pf-startMonth"
        name="startMonth"
        type="month"
        label={c.p.fStart}
        value={c.v.startMonth ?? ''}
        err={c.err['pf-startMonth']}
        required
        t={c.t}
      />
      <Txt
        id="pf-endMonth"
        name="endMonth"
        type="month"
        label={c.p.fEnd}
        value={c.v.endMonth ?? ''}
        err={c.err['pf-endMonth']}
        hint={c.p.fEndHint}
        t={c.t}
      />
    </div>
  );
}

function Checks({
  legend,
  name,
  items,
  chosen,
  none,
}: {
  legend: string;
  name: string;
  items: { id: string; label: string }[];
  chosen: string[];
  none: string;
}) {
  return (
    <fieldset className="adm-radios pf-checks">
      <legend>{legend}</legend>
      {items.length === 0 ? (
        <p className="ws-hint">{none}</p>
      ) : (
        items.map((i) => (
          <Check
            key={i.id}
            name={name}
            value={i.id}
            label={i.label}
            checked={chosen.includes(i.id)}
          />
        ))
      )}
    </fieldset>
  );
}

/** A repeating group: the rows that have content plus one blank row. Clearing a row removes it. */
function Rows({
  c,
  prefix,
  legend,
  hint,
  what,
  children,
}: {
  c: Ctx;
  prefix: string;
  legend: string;
  hint?: string;
  what: string;
  children: (i: number) => ReactNode;
}) {
  const n = rowCount(c.v, prefix);
  return (
    <fieldset className="pf-rows">
      <legend>{legend}</legend>
      {hint && <p className="ws-hint">{hint}</p>}
      <ol className="pf-rowlist">
        {Array.from({ length: n }, (_, i) => (
          <li key={i} className="ws-card pf-row">
            <h4 className="pf-rowhead">{fill(c.p.rowN, { what, n: i + 1 })}</h4>
            {children(i)}
          </li>
        ))}
      </ol>
      {n >= ROW_MAX && <p className="ws-hint">{`${ROW_MAX} / ${ROW_MAX}`}</p>}
    </fieldset>
  );
}

function ImageField({ c, name, label }: { c: Ctx; name: string; label: string }) {
  return (
    <MediaPicker
      name={name}
      label={label}
      t={c.t}
      value={c.pickers.chosen[name] ?? null}
      images={c.pickers.images}
      returnTo={c.pickers.returnTo}
      uploadAction={c.pickers.uploadAction}
      csrf={c.csrf}
    />
  );
}

const KINDS = [
  ['full-time', 'kindFullTime'],
  ['part-time', 'kindPartTime'],
  ['contract', 'kindContract'],
  ['freelance', 'kindFreelance'],
  ['internship', 'kindInternship'],
] as const;
const PLATFORMS = [
  ['github', 'platformGithub'],
  ['linkedin', 'platformLinkedin'],
  ['gitlab', 'platformGitlab'],
  ['mastodon', 'platformMastodon'],
  ['website', 'platformWebsite'],
] as const;

function Select({
  id,
  name,
  label,
  value,
  options,
}: {
  id: string;
  name: string;
  label: string;
  value: string;
  options: readonly (readonly [string, string])[];
}) {
  return (
    <div className="ws-field">
      <label htmlFor={id}>{label}</label>
      <select id={id} name={name} className="ws-input" defaultValue={value}>
        {options.map(([v, l]) => (
          <option key={v} value={v}>
            {l}
          </option>
        ))}
      </select>
    </div>
  );
}

const ids = (s: string | undefined) => (s ? s.split(',').filter(Boolean) : []);

function ResultText({ c, i }: { c: Ctx; i: number }) {
  const id = `pf-caseStudy-results-${i}-text`;
  return (
    <>
      <BilingualField
        idBase={id}
        label={c.p.fResultText}
        limit={LIMITS.case}
        multiline
        t={c.t}
        en={{
          name: `res.${i}.en`,
          value: valueOf(c.kept, c.v, `res.${i}.en`),
          error: c.err[`${id}-en`],
        }}
        vi={{
          name: `res.${i}.vi`,
          value: valueOf(c.kept, c.v, `res.${i}.vi`),
          error: c.err[`${id}-vi`],
        }}
        omitted={omittedOf(c)}
      />
      <Kept c={c} names={{ en: `res.${i}.en`, vi: `res.${i}.vi` }} />
    </>
  );
}

function LinkLabels({ c, i }: { c: Ctx; i: number }) {
  return (
    <BilingualField
      idBase={`pf-links-${i}-label`}
      label={c.p.fLinkLabel}
      limit={LIMITS.label}
      t={c.t}
      en={{ name: `link.${i}.labelEn`, value: c.v[`link.${i}.labelEn`] ?? '' }}
      vi={{ name: `link.${i}.labelVi`, value: c.v[`link.${i}.labelVi`] ?? '' }}
    />
  );
}

function ChallengeRow({ c, i }: { c: Ctx; i: number }) {
  const row = (part: 'challenge' | 'solution', label: string) => {
    const id = `pf-caseStudy-challenges-${i}-${part}`;
    const base = `ch.${i}.${part}`;
    return (
      <>
        <BilingualField
          idBase={id}
          label={label}
          limit={LIMITS.case}
          multiline
          t={c.t}
          en={{
            name: `${base}En`,
            value: valueOf(c.kept, c.v, `${base}En`),
            error: c.err[`${id}-en`],
          }}
          vi={{
            name: `${base}Vi`,
            value: valueOf(c.kept, c.v, `${base}Vi`),
            error: c.err[`${id}-vi`],
          }}
          omitted={omittedOf(c)}
        />
        <Kept c={c} names={{ en: `${base}En`, vi: `${base}Vi` }} />
      </>
    );
  };
  return (
    <>
      {row('challenge', c.p.fChallenge)}
      {row('solution', c.p.fSolution)}
    </>
  );
}

const Section = ({ id, title, children }: { id: string; title: string; children: ReactNode }) => (
  <section className="pf-section" id={id} aria-labelledby={`${id}-h`}>
    <h2 id={`${id}-h`}>{title}</h2>
    {children}
  </section>
);

/** The fields of one kind. Posted names equal the `Values` keys (forms.ts). */
export function KindFields(c: Ctx) {
  const { v, err, p, t } = c;
  const skillItems = c.related.skills.map((s) => ({ id: s.id, label: s.name }));
  switch (c.kind) {
    case 'experience':
      return (
        <Section id="basics" title={p.secBasics}>
          <Bi c={c} base="title" label={p.fTitle} limit={LIMITS.title} required />
          <Bi
            c={c}
            base="organization"
            label={p.fOrganization}
            limit={LIMITS.organization}
            required
          />
          <Select
            id="pf-kind"
            name="kind"
            label={p.fKind}
            value={v.kind || 'full-time'}
            options={KINDS.map(([k, key]) => [k, p[key]] as const)}
          />
          <Months c={c} />
          <Bi c={c} base="location" label={p.fLocation} limit={LIMITS.location} />
          <Check name="remote" label={p.fRemote} checked={v.remote === '1'} />
          <Bi
            c={c}
            base="contributions"
            label={p.fContributions}
            hint={p.fContributionsHint}
            limit={LIMITS.contribution * 5}
            multiline
          />
          <Checks
            legend={p.fSkillsUsed}
            name="skillId"
            items={skillItems}
            chosen={ids(v.skillIds)}
            none={p.fRelatedNone}
          />
          <Checks
            legend={p.fProjectsUsed}
            name="projectId"
            items={c.related.projects.map((s) => ({ id: s.id, label: s.title }))}
            chosen={ids(v.projectIds)}
            none={p.fRelatedNone}
          />
        </Section>
      );
    case 'education':
      return (
        <Section id="basics" title={p.secBasics}>
          <Bi c={c} base="institution" label={p.fInstitution} limit={LIMITS.institution} required />
          <Bi
            c={c}
            base="qualification"
            label={p.fQualification}
            limit={LIMITS.qualification}
            required
          />
          <Bi c={c} base="field" label={p.fField} limit={LIMITS.field} />
          <Months c={c} />
          <Bi c={c} base="notes" label={p.fNotes} limit={LIMITS.notes} multiline />
        </Section>
      );
    case 'social':
      return (
        <Section id="basics" title={p.secBasics}>
          <Select
            id="pf-platform"
            name="platform"
            label={p.fPlatform}
            value={v.platform || 'github'}
            options={PLATFORMS.map(([k, key]) => [k, p[key]] as const)}
          />
          <Txt
            id="pf-url"
            name="url"
            type="url"
            label={p.fUrl}
            value={v.url ?? ''}
            err={err['pf-url']}
            hint={p.fUrlHint}
            required
            t={t}
          />
          <Bi c={c} base="label" label={p.fLabel} limit={LIMITS.label} />
          <Check name="verified" label={p.fVerified} checked={v.verified === '1'} />
          <Txt
            id="pf-checkedOn"
            name="checkedOn"
            type="date"
            label={p.fCheckedOn}
            value={v.checkedOn ?? ''}
            err={err['pf-checkedOn']}
            t={t}
          />
        </Section>
      );
    case 'skills':
      return (
        <Section id="basics" title={p.secBasics}>
          <Bi c={c} base="area" label={p.fArea} limit={LIMITS.area} required />
          <Rows
            c={c}
            prefix="sk"
            legend={p.fSkillsHeading}
            hint={`${p.fSkillsHint} ${p.rowBlankHint}`}
            what={p.fSkillName}
          >
            {(i) => (
              <>
                <input type="hidden" name={`sk.${i}.id`} value={v[`sk.${i}.id`] ?? ''} />
                <Txt
                  id={`pf-sk-${i}`}
                  name={`sk.${i}.name`}
                  label={p.fSkillName}
                  value={v[`sk.${i}.name`] ?? ''}
                  err={err[`pf-sk-${i}`]}
                  maxLength={60}
                  t={t}
                />
              </>
            )}
          </Rows>
        </Section>
      );
    case 'projects':
      return (
        <>
          <Section id="basics" title={p.secBasics}>
            <Bi c={c} base="title" label={p.fTitle} limit={LIMITS.title} required />
            <Bi c={c} base="summary" label={p.fSummary} limit={LIMITS.summary} multiline required />
            <Bi c={c} base="role" label={p.fRole} limit={LIMITS.role} required />
            <Months c={c} />
            <Checks
              legend={p.fSkillsUsed}
              name="skillId"
              items={skillItems}
              chosen={ids(v.skillIds)}
              none={p.fRelatedNone}
            />
            <input type="hidden" name="featured" value={v.featured ?? ''} />
          </Section>
          <Section id="case-study" title={p.secCaseStudy}>
            <p className="ws-hint">{p.paragraphsHint}</p>
            <Bi
              c={c}
              base="team"
              idBase="pf-caseStudy-overview-team"
              label={p.fTeam}
              limit={LIMITS.case}
              multiline
            />
            <Bi
              c={c}
              base="context"
              idBase="pf-caseStudy-context"
              label={p.fContext}
              limit={LIMITS.case * 4}
              multiline
            />
            <Bi
              c={c}
              base="arch"
              idBase="pf-caseStudy-architecture-text"
              label={p.fArchitecture}
              limit={LIMITS.case * 4}
              multiline
            />
            <ImageList
              key={`d-${c.pickers.diagrams.map((i) => i.id).join()}`}
              name="keepDiagrams"
              addName={ADD_FIELDS.diagrams}
              label={p.imgDiagrams}
              initial={c.pickers.diagrams}
              pool={c.pickers.images}
              returnTo={c.pickers.returnTo}
              uploadAction={c.pickers.uploadAction}
              csrf={c.csrf}
              t={t}
              emptyText={p.imgNone}
              editAlt={p.imgEditAlt}
            />
            <Rows
              c={c}
              prefix="ch"
              legend={p.fChallenges}
              hint={p.rowBlankHint}
              what={p.fChallenge}
            >
              {(i) => <ChallengeRow c={c} i={i} />}
            </Rows>
            <Rows c={c} prefix="res" legend={p.fResults} hint={p.rowBlankHint} what={p.fResultText}>
              {(i) => (
                <>
                  <ResultText c={c} i={i} />
                  <Txt
                    id={`pf-caseStudy-results-${i}-evidenceUrl`}
                    name={`res.${i}.url`}
                    type="url"
                    label={p.fEvidence}
                    hint={p.fEvidenceHint}
                    value={v[`res.${i}.url`] ?? ''}
                    err={err[`pf-caseStudy-results-${i}-evidenceUrl`]}
                    t={t}
                  />
                  <Txt
                    id={`pf-caseStudy-results-${i}-evidenceNote`}
                    name={`res.${i}.note`}
                    label={p.fEvidenceNote}
                    hint={p.fEvidenceNoteHint}
                    value={v[`res.${i}.note`] ?? ''}
                    err={err[`pf-caseStudy-results-${i}-evidenceNote`]}
                    t={t}
                  />
                </>
              )}
            </Rows>
            <ImageList
              key={`s-${c.pickers.shots.map((i) => i.id).join()}`}
              name="keepScreenshots"
              addName={ADD_FIELDS.screenshots}
              label={p.imgShots}
              initial={c.pickers.shots}
              pool={c.pickers.images}
              returnTo={c.pickers.returnTo}
              uploadAction={c.pickers.uploadAction}
              csrf={c.csrf}
              t={t}
              emptyText={p.imgNone}
              editAlt={p.imgEditAlt}
            />
          </Section>
          <Section id="links" title={p.secLinks}>
            <Rows c={c} prefix="link" legend={p.fLinks} hint={p.rowBlankHint} what={p.fLinkUrl}>
              {(i) => (
                <>
                  <Txt
                    id={`pf-links-${i}-url`}
                    name={`link.${i}.url`}
                    type="url"
                    label={p.fLinkUrl}
                    hint={p.fUrlHint}
                    value={v[`link.${i}.url`] ?? ''}
                    err={err[`pf-links-${i}-url`]}
                    t={t}
                  />
                  <LinkLabels c={c} i={i} />
                  <Check
                    name={`link.${i}.verified`}
                    label={p.fVerified}
                    checked={v[`link.${i}.verified`] === '1'}
                  />
                  <Txt
                    id={`pf-links-${i}-checkedOn`}
                    name={`link.${i}.checkedOn`}
                    type="date"
                    label={p.fCheckedOn}
                    value={v[`link.${i}.checkedOn`] ?? ''}
                    t={t}
                  />
                </>
              )}
            </Rows>
          </Section>
        </>
      );
    case 'profile':
      return (
        <>
          <Section id="basics" title={p.secBasics}>
            <Bi c={c} base="name" label={p.fName} limit={LIMITS.name} required />
            <Check
              name="nameConfirmed"
              label={p.fNameConfirmed}
              checked={v.nameConfirmed === '1'}
            />
            <Bi c={c} base="role" label={p.fRole} limit={LIMITS.role} required />
            <Bi
              c={c}
              base="positioning"
              label={p.fPositioning}
              limit={LIMITS.positioning}
              required
            />
            <Bi
              c={c}
              base="bioShort"
              label={p.fBioShort}
              limit={LIMITS.bioShort}
              multiline
              required
            />
            <Bi
              c={c}
              base="bioLong"
              label={p.fBioLong}
              hint={p.fBioLongHint}
              limit={LIMITS.bioLong * 6}
              multiline
            />
            <Bi c={c} base="location" label={p.fLocation} limit={LIMITS.location} />
            <Bi c={c} base="availability" label={p.fAvailability} limit={LIMITS.availability} />
          </Section>
          <Section id="images" title={p.secImages}>
            <ImageField c={c} name="portraitId" label={p.fPortrait} />
            <ImageField c={c} name="shareImageId" label={p.fShareImage} />
          </Section>
        </>
      );
    case 'contact':
      return (
        <Section id="basics" title={p.secBasics}>
          <Txt
            id="pf-address"
            name="address"
            type="email"
            label={p.fAddress}
            value={v.address ?? ''}
            err={err['pf-address']}
            maxLength={254}
            required
            t={t}
          />
          <Bi
            c={c}
            base="responseTime"
            label={p.fResponseTime}
            limit={LIMITS.responseTime}
            required
          />
        </Section>
      );
  }
}
