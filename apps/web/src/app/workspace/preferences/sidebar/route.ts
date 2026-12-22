import { SIDEBAR_COOKIE, sidebarState } from '@/features/workspace/nav';
import { back, preferenceCookie } from '@/features/workspace/preferences';
import { field } from '@/features/workspace/server';

/** Collapse or expand the sidebar (W4): a plain form post, so it works without JavaScript. */
export async function POST(request: Request): Promise<Response> {
  const form = await request.formData();
  const state = sidebarState(field(form, 'state', 16));
  return back(field(form, 'next', 512), state && preferenceCookie(SIDEBAR_COOKIE, state, request));
}
