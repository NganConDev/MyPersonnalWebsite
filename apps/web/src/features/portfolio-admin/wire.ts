/** Owner portfolio wire shapes: aliases onto the generated client (`schema.d.ts`), never hand-written. */
import type { components } from '@platform/api-client';

type S = components['schemas'];

export type State = S['State'];
export type Visibility = S['Visibility'];
export type FieldProblem = S['FieldProblem'];
export type PortfolioOverview = S['PortfolioOverview'];
export type TransitionInput = S['TransitionInput'];
export type UsedBy = S['UsedBy'];
export type Meta = S['Meta'];
export type Loc = S['Loc'];
export type CaseStudy = S['CaseStudy'];
export type ProjectLink = S['ProjectLink'];
export type Experience = S['Experience'];
export type Education = S['Education'];
export type SocialProfile = S['SocialProfile'];
export type Project = S['Project'];
export type Skill = S['Skill'];
export type SkillGroup = S['SkillGroup'];
export type Profile = S['Profile'];
export type Contact = S['Contact'];
export type Resume = S['Resume'];

export type Item =
  Experience | Education | SocialProfile | Project | SkillGroup | Profile | Contact | Resume;
