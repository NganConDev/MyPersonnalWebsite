export const modes = ['system', 'light', 'dark'] as const;
export type Mode = (typeof modes)[number];
export const languages = ['en', 'vi'] as const;
const preferences = {
  language: { choices: languages, path: '/dev/design-system', cookie: 'ds_language' },
  appearance: { choices: modes, path: '/', cookie: 'ds_appearance' },
  // Feature 003 R4: the public site's language, separate from the preview's.
  site: { choices: languages, path: '/', cookie: 'site_language' },
  // Feature 004 R14: the owner workspace's language, independent of the site's.
  workspace: { choices: languages, path: '/workspace', cookie: 'ws_language' },
};
type Key = keyof typeof preferences;

export function readPreference<K extends Key>(
  key: K,
  ...values: (string | undefined)[]
): (typeof preferences)[K]['choices'][number];
export function readPreference(key: Key, ...values: (string | undefined)[]) {
  const { choices } = preferences[key];
  return choices.find((choice) => values.length === 1 && choice === values[0]) ?? choices[0];
}

type Origin = Pick<Location, 'hostname' | 'protocol'>;
export const cookieName = (key: Key) => preferences[key].cookie;

export function preferenceCookie(key: Key, value: string, origin: Origin) {
  if (readPreference(key, value) !== value) return null;
  const secure = origin.protocol === 'https:';
  if (
    !secure &&
    !(origin.protocol === 'http:' && ['localhost', '127.0.0.1', '[::1]'].includes(origin.hostname))
  )
    return null;
  return (
    preferences[key].cookie +
    '=' +
    value +
    '; Max-Age=31536000; Path=' +
    preferences[key].path +
    '; SameSite=Lax' +
    (secure ? '; Secure' : '')
  );
}

export function savePreference(
  key: Key,
  value: string,
  target: { location: Origin; cookie: string } = document,
) {
  const cookie = preferenceCookie(key, value, target.location);
  if (!cookie) return;
  try {
    target.cookie = cookie;
  } catch {
    // The current page still works when the browser blocks storage.
  }
}
