/**
 * Portfolio content model (specs/003-public-portfolio/data-model.md).
 * Pure types: no imports, so Node can load content modules for the content check.
 */
export const locales = ['en', 'vi'] as const;
export type Locale = (typeof locales)[number];

/** Localized text. Published items need both locales unless the item omits one. */
export type Text = { en?: string; vi?: string };
/** YYYY-MM-DD. */
export type ISODate = string;

export type Approval = {
  status: 'verified' | 'draft';
  approvedOn?: ISODate;
  /** Fictional test persona. Never published. */
  fixture?: true;
};
/** Every entity carries approval and may omit a locale entirely. */
export type Item = Approval & { omit?: Locale[] };

export type Link = { url: string; label: Text; verified: boolean; checkedOn?: ISODate };

/** `file` is relative to `src/content/`, or `local/…` for `content.local/assets/`. */
export type Media = Approval & {
  file: string;
  alt: Text;
  width: number;
  height: number;
  rights: string;
  kind: 'screenshot' | 'diagram' | 'portrait' | 'share';
  decorative?: true;
  caption?: Text;
  /** Set when the image comes from the public API (FR-025): its served URL and width variants. */
  url?: string;
  variants?: { width: number; url: string }[];
};

/** YYYY-MM. `end` is absent or 'present' for ongoing periods. */
export type Period = { start: string; end?: string };

export type Profile = Item & {
  name: Text;
  /** D4: the owner confirmed how the name is displayed. */
  nameConfirmed?: true;
  role: Text;
  positioning: Text;
  bioShort: Text;
  bioLong?: Text[];
  location?: Text;
  availability?: Text;
  portrait?: Media;
  shareImage?: Media;
};

export type SkillId = string;

export type Experience = Item & {
  organization: Text;
  title: Text;
  type: 'full-time' | 'part-time' | 'contract' | 'freelance' | 'internship';
  period: Period;
  location?: Text;
  remote?: boolean;
  /** 1–5 entries. */
  contributions: Text[];
  skills: SkillId[];
  projects?: string[];
};

export type Education = Item & {
  institution: Text;
  qualification: Text;
  field?: Text;
  period: Period;
  notes?: Text;
};

export type SkillGroup = Item & {
  id: string;
  area: Text;
  skills: { id: SkillId; name: string }[];
};

export type CaseStudy = {
  overview?: { team?: Text };
  context?: Text[];
  architecture?: { text: Text[]; diagrams: Media[] };
  challenges?: { challenge: Text; solution: Text }[];
  screenshots?: Media[];
  results?: { text: Text; verified: true; evidence: string }[];
};

export type Project = Item & {
  /** kebab-case, unique. */
  slug: string;
  title: Text;
  summary: Text;
  role: Text;
  period: Period;
  technologies: SkillId[];
  links: Link[];
  /** 1–3, unique. */
  featured?: number;
  caseStudy?: CaseStudy;
};

export type Resume = Item & {
  locale: Locale;
  file: string;
  /** Computed by the content check; from the API for the public site. */
  bytes?: number;
  /** Public API: the attachment URL; `file` is then the inline view URL. */
  downloadUrl?: string;
  updatedOn: ISODate;
  filename: string;
  metadataReviewed: boolean;
};

export type ContactChannel = Item & { kind: 'email'; address: string; responseTime?: Text };

export type SocialProfile = Item & {
  platform: 'github' | 'linkedin' | 'gitlab' | 'mastodon' | 'website';
  link: Link;
};

export type ContentSet = {
  profile?: Profile;
  experience: Experience[];
  education: Education[];
  skills: SkillGroup[];
  projects: Project[];
  resumes: Resume[];
  contact?: ContactChannel;
  social: SocialProfile[];
};

export const emptySet = (): ContentSet => ({
  experience: [],
  education: [],
  skills: [],
  projects: [],
  resumes: [],
  social: [],
});
