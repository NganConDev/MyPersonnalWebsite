// Branch names: `<type>/<feature-id>-<short-description>` (docs/git-workflow.md).
export const TYPES = [
  'feat',
  'fix',
  'hotfix',
  'refactor',
  'perf',
  'docs',
  'test',
  'chore',
  'ci',
  'security',
  'release',
  'spike',
];

const KEBAB = /^[a-z0-9]+(?:-[a-z0-9]+)*$/;
// Spec Kit feature IDs: three digits, optionally one letter for a sub-feature (003a).
const FEATURE_ID = /^\d{3}[a-z]?$/;
const PATTERN = new RegExp(`^(${TYPES.join('|')})/(?:(\\d{3}[a-z]?)-)?([a-z0-9]+(?:-[a-z0-9]+)*)$`);
// GitHub's limit on a branch name, as in Spec Kit's create-new-feature.sh.
const MAX_BYTES = 244;

/** Builds a branch name, or throws with the rule it breaks. */
export function branchName({ type, id = '', description }) {
  if (!TYPES.includes(type)) throw new Error(`type must be one of: ${TYPES.join(', ')}`);
  if (id && !FEATURE_ID.test(id))
    throw new Error('feature ID must be three digits, e.g. 004 or 003a');
  if (!KEBAB.test(description ?? '') || FEATURE_ID.test(description))
    throw new Error('description must be lowercase kebab-case, e.g. auth-workspace');
  const name = `${type}/${id ? `${id}-` : ''}${description}`;
  if (Buffer.byteLength(name) > MAX_BYTES)
    throw new Error(`branch name exceeds ${MAX_BYTES} bytes`);
  return name;
}

/** Splits a conforming name into its parts; null when it does not conform. */
export function parseBranch(name) {
  const m = PATTERN.exec(name);
  // A bare feature ID ("feat/004") has no description.
  if (!m || FEATURE_ID.test(m[3]) || Buffer.byteLength(name) > MAX_BYTES) return null;
  return { type: m[1], id: m[2] ?? '', description: m[3] };
}

/** The Spec Kit feature directory a branch maps to, e.g. specs/004-auth-workspace. */
export function specDirectory(name) {
  const parts = parseBranch(name);
  return parts?.id ? `specs/${parts.id}-${parts.description}` : null;
}
