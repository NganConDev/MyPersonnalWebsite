/** The portfolio entity registry: route segment ⇄ API path, and the singletons (design §4). */
import type { IconName } from '@/features/design-system/icons/inventory';

export type ListKind = 'experience' | 'education' | 'projects' | 'skills' | 'social';
export type SingletonKind = 'profile' | 'contact';
export type Kind = ListKind | SingletonKind;

export type TypeInfo = {
  kind: ListKind;
  /** `/owner/<api>` and the transition path `type`. */
  api: 'experiences' | 'education' | 'projects' | 'skill-groups' | 'social-profiles';
  /** `/workspace/portfolio/<route>`. */
  route: string;
  icon: IconName;
  /** Public path prefix of one item (without locale), when the type has its own page. */
  publicPrefix?: string;
};

export const LIST_TYPES: Record<ListKind, TypeInfo> = {
  experience: { kind: 'experience', api: 'experiences', route: 'experience', icon: 'Portfolio' },
  education: { kind: 'education', api: 'education', route: 'education', icon: 'Portfolio' },
  projects: {
    kind: 'projects',
    api: 'projects',
    route: 'projects',
    icon: 'Portfolio',
    publicPrefix: '/projects/',
  },
  skills: { kind: 'skills', api: 'skill-groups', route: 'skills', icon: 'Portfolio' },
  social: { kind: 'social', api: 'social-profiles', route: 'social', icon: 'Portfolio' },
};

export const PORTFOLIO = '/workspace/portfolio';

export function listKind(route: string): ListKind | null {
  return Object.prototype.hasOwnProperty.call(LIST_TYPES, route) ? (route as ListKind) : null;
}

export const kindOfApi = (api: string): ListKind | null =>
  (Object.values(LIST_TYPES).find((t) => t.api === api)?.kind ?? null) as ListKind | null;

export const listHref = (k: ListKind) => `${PORTFOLIO}/${LIST_TYPES[k].route}`;
export const editorHref = (k: ListKind, id: string) => `${listHref(k)}/${id}`;
export const newHref = (k: ListKind) => `${listHref(k)}/new`;

/** Where the list of a kind lives; social profiles are managed beside the contact channel. */
export const listPageHref = (k: ListKind) =>
  k === 'social' ? `${PORTFOLIO}/contact` : listHref(k);

const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/;
export const itemId = (raw: string): string | null => (UUID.test(raw) ? raw : null);
