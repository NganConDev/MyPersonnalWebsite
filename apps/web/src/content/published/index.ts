/**
 * Owner-approved content (status 'verified' with approvedOn). Empty until the owner
 * supplies and approves it (specs/003-public-portfolio/tasks.md, Track C).
 * Never add drafts here: the repository is public. See CONTENT.md.
 */
import { emptySet, type ContentSet } from '../schema.ts';

export const published: ContentSet = emptySet();
