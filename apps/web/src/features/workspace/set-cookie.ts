/**
 * Parses an API `Set-Cookie` value so a Server Action can apply it with `cookies().set`. Route
 * handlers relay the raw header; only the enrollment verify step, which must render the
 * recovery codes in its own response, goes through here. Every attribute the API sends is
 * kept; an unknown one makes the cookie unusable rather than silently weaker.
 */
export type ParsedCookie = {
  name: string;
  value: string;
  options: {
    path?: string;
    httpOnly?: boolean;
    secure?: boolean;
    sameSite?: 'strict' | 'lax' | 'none';
    maxAge?: number;
  };
};

const NAME = /^[!#$%&'*+\-.^_`|~0-9A-Za-z]+$/;

export function parseSetCookie(raw: string): ParsedCookie | null {
  const [pair, ...attrs] = raw.split(';').map((s) => s.trim());
  const eq = pair?.indexOf('=') ?? -1;
  if (!pair || eq <= 0) return null;
  const name = pair.slice(0, eq);
  const value = pair.slice(eq + 1);
  if (!NAME.test(name) || /[\s",;\\]/.test(value)) return null;
  const options: ParsedCookie['options'] = {};
  for (const attr of attrs) {
    const [k = '', v = ''] = attr.split('=', 2);
    switch (k.toLowerCase()) {
      case 'path':
        options.path = v;
        break;
      case 'httponly':
        options.httpOnly = true;
        break;
      case 'secure':
        options.secure = true;
        break;
      case 'samesite': {
        const s = v.toLowerCase();
        if (s !== 'strict' && s !== 'lax' && s !== 'none') return null;
        options.sameSite = s;
        break;
      }
      case 'max-age': {
        if (!/^-?\d+$/.test(v)) return null;
        options.maxAge = Number(v);
        break;
      }
      default:
        return null;
    }
  }
  return { name, value, options };
}
