# Route contract

`{l}` ∈ `en | vi`. The **Prod** column shows the response when `APP_ENV=production`.
The **Dev and test** column shows the response elsewhere. In production, a page
whose content isn't published returns 404. Every HTML response keeps
the existing nonce CSP and Caddy security headers.

| Route | Dev and test | Prod | Cache-Control | Indexing |
| --- | --- | --- | --- | --- |
| `/` | 307 → `/{cookie or en}` | same | `private, no-store`, `Vary: Cookie` | — |
| `/{l}` | 200 Home | 200 | Next default (`private, no-cache…`) | index in prod only |
| `/{l}/about` | 200 | 200 (404 if no published About) | default | prod only |
| `/{l}/experience` | 200 | 200 or 404 when empty | default | prod only |
| `/{l}/projects` | 200 | 200 or 404 when empty | default | prod only |
| `/{l}/projects/{slug}` | 200 when a case study exists, else 404 | same | default | prod only |
| `/{l}/resume` | 200 | 200 or 404 when no approved file | default | prod only |
| `/media/{file}` | 200 only for images the loaded content shows, else 404 | same | `no-store` outside production, `public, max-age=3600` in production | CSP `default-src 'none'; sandbox`, `nosniff`, not proxied |
| `/{l}/resume/file[?download=1]` | 200 PDF, `inline` or `attachment` | same, approved files only | `public, max-age=3600` | `X-Robots-Tag: noindex` |
| `/{l}/contact` | 200 | 200 | default | prod only |
| unknown `/{l}/…` | 404, localized | same | default | noindex |
| unknown locale `/xx/…` | 404, English | same | default | noindex |
| `/status` | 200 foundation status | 404 | unchanged | noindex |
| `/dev/design-system`, `/{l}/dev/design-system` | unchanged (Feature 002) | 404 | `private, no-store` | noindex |
| `/sitemap.xml` | public routes, request origin | public routes on `SITE_URL` | default | — |
| `/robots.txt` | `Disallow: /` | allow public routes; disallow `/dev/`, `/status`, `/api/`; sitemap URL | default | — |
| `/api/v1/health/*` | unchanged | unchanged | unchanged | — |

**Prefetch and RSC requests** for any public route never carry content the document
request would not show. Next first normalizes the cache key with a same-path 307
(`?_rsc=…`), then answers with 200. For a route whose document is 404, the payload is
the not-found tree (`NEXT_HTTP_ERROR_FALLBACK;404`), never page content.

**Language switch.** `/{l}/x#section` becomes `/{other}/x#section`, keeping the
query. When the target page is omitted in the other locale, the switch goes to that
locale's home.

**Cookies.** `site_language` takes `en` or `vi`, with Path `/`, Max-Age 31536000,
`SameSite=Lax` and `Secure` on HTTPS, and is set client-side on explicit choice
only. `ds_appearance` is unchanged from Feature 002. The server never sets cookies on
public responses.
