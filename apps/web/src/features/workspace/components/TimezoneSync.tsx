'use client';

import { useRouter } from 'next/navigation';
import { useEffect } from 'react';

/**
 * Stores the browser's IANA zone in `ws_tz` (W5) and re-renders once when it changes. The server
 * validates the value before use; without JavaScript, times stay in labelled UTC. The sign-in
 * pages store it without re-rendering, so the workspace normally opens with the zone known.
 */
export function TimezoneSync({ current, refresh = true }: { current: string; refresh?: boolean }) {
  const router = useRouter();
  useEffect(() => {
    let zone = '';
    try {
      zone = Intl.DateTimeFormat().resolvedOptions().timeZone ?? '';
    } catch {
      return;
    }
    if (!zone || zone === current || zone.length > 64) return;
    const secure = location.protocol === 'https:' ? '; Secure' : '';
    try {
      document.cookie = `ws_tz=${encodeURIComponent(zone)}; Path=/workspace; Max-Age=31536000; SameSite=Lax${secure}`;
    } catch {
      return;
    }
    if (refresh) router.refresh();
  }, [current, refresh, router]);
  return null;
}
