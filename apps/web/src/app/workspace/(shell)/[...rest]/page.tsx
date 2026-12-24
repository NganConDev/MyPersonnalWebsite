import { notFound } from 'next/navigation';

/**
 * Any workspace URL without a page: the shell layout's session check runs first, so a visitor
 * without a full session is redirected before learning whether the page exists (FR-016).
 */
export default function WorkspaceNotFound() {
  notFound();
}
