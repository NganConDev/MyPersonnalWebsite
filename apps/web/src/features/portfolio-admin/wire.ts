/**
 * TEMPORARY (T031): hand-typed wire layer, to be replaced by aliases onto the generated client once
 * backend-005's schema fix (camelCase, full inputs) is merged. Every use goes through this file.
 *
 * The owner portfolio wire shapes (camelCase JSON, as the Rust structs serialize and deserialize).
 *
 * TODO(backend, 005 T027/T029): the generated `schema.d.ts` renders these entities in snake_case and
 * omits `version`, `caseStudy`, `links`, `skillIds`, `projectIds` and `skills` from the inputs
 * (`serde(skip_serializing)` hides them from utoipa), so it cannot type the real traffic. This one
 * file mirrors `apps/api/src/features/portfolio/owner/*.rs`; when the OpenAPI document matches the
 * wire, replace it with aliases onto `components['schemas']`. Overview and transition shapes below
 * already come from the generated client.
 */
import type { components } from '@platform/api-client';

export type State = 'draft' | 'scheduled' | 'published' | 'archived';
export type Visibility = 'public' | 'private';

export type FieldProblem = components['schemas']['FieldProblem'];
export type PortfolioOverview = components['schemas']['PortfolioOverview'];
export type TransitionInput = components['schemas']['TransitionInput'];
export type UsedBy = components['schemas']['UsedBy'];

export type Meta = {
  state: State;
  visibility: Visibility;
  scheduledAt?: string | null;
  publishedAt?: string | null;
  version: number;
  createdAt?: string | null;
  updatedAt?: string | null;
  attention?: unknown[];
};

export type Loc = { en?: string | null; vi?: string | null };

type Omitted = { omittedLocales?: string[] };

export type Experience = Meta &
  Omitted & {
    id: string;
    organizationEn?: string | null;
    organizationVi?: string | null;
    titleEn?: string | null;
    titleVi?: string | null;
    kind: 'full-time' | 'part-time' | 'contract' | 'freelance' | 'internship';
    startMonth: string;
    endMonth?: string | null;
    locationEn?: string | null;
    locationVi?: string | null;
    remote: boolean;
    contributionsEn: string[];
    contributionsVi: string[];
    position: number;
    skillIds: string[];
    projectIds: string[];
  };

export type Education = Meta &
  Omitted & {
    id: string;
    institutionEn?: string | null;
    institutionVi?: string | null;
    qualificationEn?: string | null;
    qualificationVi?: string | null;
    fieldEn?: string | null;
    fieldVi?: string | null;
    startMonth: string;
    endMonth?: string | null;
    notesEn?: string | null;
    notesVi?: string | null;
    position: number;
  };

export type SocialProfile = Meta &
  Omitted & {
    id: string;
    platform: 'github' | 'linkedin' | 'gitlab' | 'mastodon' | 'website';
    url: string;
    labelEn?: string | null;
    labelVi?: string | null;
    verified: boolean;
    checkedOn?: string | null;
    position: number;
  };

export type ProjectLink = {
  id?: string;
  url: string;
  labelEn?: string | null;
  labelVi?: string | null;
  verified: boolean;
  checkedOn?: string | null;
};

export type CaseStudy = {
  overview?: { team?: Loc | null } | null;
  context?: Loc[];
  architecture?: { text?: Loc[]; diagrams?: string[] } | null;
  challenges?: { challenge: Loc; solution: Loc }[];
  screenshots?: string[];
  results?: { text: Loc; evidenceUrl?: string | null }[];
};

export type Project = Meta &
  Omitted & {
    id: string;
    slug: string;
    titleEn?: string | null;
    titleVi?: string | null;
    summaryEn?: string | null;
    summaryVi?: string | null;
    roleEn?: string | null;
    roleVi?: string | null;
    startMonth: string;
    endMonth?: string | null;
    featured?: number | null;
    position: number;
    caseStudy?: CaseStudy | null;
    links: ProjectLink[];
    skillIds: string[];
    /** Earlier slugs that redirect here, when the API reports them. */
    earlierSlugs?: string[];
  };

export type Skill = { id: string; name: string };
export type SkillGroup = Meta &
  Omitted & {
    id: string;
    areaEn?: string | null;
    areaVi?: string | null;
    position: number;
    skills: Skill[];
  };

export type Profile = Meta &
  Omitted & {
    nameEn?: string | null;
    nameVi?: string | null;
    roleEn?: string | null;
    roleVi?: string | null;
    positioningEn?: string | null;
    positioningVi?: string | null;
    bioShortEn?: string | null;
    bioShortVi?: string | null;
    bioLongEn?: string[];
    bioLongVi?: string[];
    locationEn?: string | null;
    locationVi?: string | null;
    availabilityEn?: string | null;
    availabilityVi?: string | null;
    nameConfirmed?: boolean;
    portraitId?: string | null;
    shareImageId?: string | null;
  };

export type Contact = Meta &
  Omitted & {
    address?: string | null;
    responseTimeEn?: string | null;
    responseTimeVi?: string | null;
  };

export type Resume = Meta & {
  id: string;
  locale: 'en' | 'vi';
  mediaId: string;
  filename: string;
  updatedOn: string;
};

export type Item =
  Experience | Education | SocialProfile | Project | SkillGroup | Profile | Contact | Resume;
