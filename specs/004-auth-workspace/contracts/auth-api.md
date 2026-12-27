# API contract: identity module

These are the REST endpoints under `/api/v1`. The real contract is the OpenAPI document generated
from the Rust types (Constitution III). This file is the design that document must match.

## Conventions

- **Cache**: every response carries `Cache-Control: no-store`. HTML responses also carry
  `X-Robots-Tag: noindex`.
- **Errors**: `application/problem+json`, with the existing `Problem` type and `x-request-id`.
  Authentication failures always return:

  ```json
  { "type": "about:blank#auth-failed", "status": 401, "title": "Authentication failed" }
  ```

  Rate limiting returns `429`, `type: …#rate-limited`, with `Retry-After` in seconds. It never
  says whether the credentials were right. When the hashing capacity is saturated, or a request
  waited too long for the identity lock or a row after it (R21), the response is `503`,
  `type: …#busy`, with `Retry-After`; nothing was changed. Bodies over 4 KiB return `413`.
- **Unsafe methods** (`POST`, `PUT`, `DELETE`) require:
  - `X-CSRF-Token`;
  - an `Origin` equal to `SITE_ORIGIN`;
  - `Sec-Fetch-Site: same-origin` when the browser sends it.

  On failure they return `403` with `type: …#csrf`.
- **Access levels**: `public` needs no cookie. `challenge` needs the challenge cookie. `enrollment`
  needs a session at level `enrollment` or `full`. `full` needs a full session. `recent` needs a full
  session that reauthenticated in the last 5 minutes; otherwise it returns `403` with
  `type: …#reauthentication-required`.
- **Wrong level**: a missing or invalid session returns `401` with `type: …#unauthenticated`. A valid
  session at too low a level returns `403` with `type: …#enrollment-required`.

## Endpoints

| Method and path | Level | Request | Success | Notes |
|---|---|---|---|---|
| `GET /auth/csrf` | public | — | 204, sets `__Host-nnk_csrf` | Pre-sign-in double-submit token, echoed in the `X-CSRF-Token` header |
| `POST /auth/sign-in` | public | `{ username, password }` | 200 `{ next: "second_factor" \| "enroll" }`, sets the challenge cookie or the enrollment session cookie | Generic 401 or 429 |
| `GET /auth/challenge` | challenge | — | 200 `{ csrfToken }` | Added at T053: the code form's token after a redirect (research R1 note) |
| `POST /auth/second-factor` | challenge | `{ code }` or `{ recoveryCode }` | 200 `{ next: "workspace" \| "enroll" }`, sets the session cookie and clears the challenge | A recovery code returns `next: "enroll"` |
| `POST /auth/sign-out` | enrollment | — | 204, clears the cookie | |
| `GET /auth/session` | enrollment | — | 200 `Session` | Used by Next.js before every workspace render |
| `POST /auth/reauthenticate` | full | `{ password, code }` | 200 `Session` (token rotated) | Generic 401 or 429 |
| `GET /auth/totp/enrollment` | same as `POST /auth/totp/enrollment` | — | 200 `TotpEnrollment`, 404 when this sign-in has none pending or it expired | Shows the pending setup key and QR again after a redirect; `no-store` (added by security review F13) |
| `POST /auth/totp/enrollment` | enrollment. If already verified: recent, or the enrollment session of a recovery-code sign-in (any other enrollment session gets 401 `#unauthenticated`) | — | 201 `TotpEnrollment` | Starts or restarts a pending secret, replacing one from any sign-in; only this sign-in can read or verify it (research R20) |
| `POST /auth/totp/enrollment/verify` | same as above | `{ code }` | 200 `{ recoveryCodes: string[10] }`, session rotated to full | Every other session and challenge ends, at the first enrollment too; otherwise the FR-027 effects |
| `GET /owner/account` | full | — | 200 `Account` | |
| `PUT /owner/account/password` | recent | `{ newPassword }` | 200 `{ revokedSessions: n }` | 422 `PasswordPolicy` |
| `POST /owner/account/recovery-codes` | recent | — | 201 `{ recoveryCodes: string[10] }` | Replaces the whole batch |
| `GET /owner/sessions` | full | — | 200 `SessionSummary[]` | Current session first |
| `DELETE /owner/sessions/{id}` | full | — | 204 | Ends what that session's sign-in is now, also when its token rotated since the list was read (research R21). 404 when nothing of it is live. Revoking the current session also clears the cookie |
| `POST /owner/sessions/revoke-others` | full | — | 200 `{ revokedSessions: n }` | |
| `GET /owner/security-events` | full | `?before=<cursor>&limit=25` | 200 `{ items: SecurityEvent[], nextCursor?, prevCursor? }` | Keyset on `(occurred_at, id)`; `limit` is at most 50 |

`GET /health/live` is unchanged. `GET /health/ready` stays public; its `migrations` enum gains
`incompatible`, and readiness is 200 only when the schema is compatible (R17). The Overview reads
both through Next.js.

## Schemas

```text
Session        { level: "enrollment" | "full", username, signedInAt, idleExpiresAt,
                 absoluteExpiresAt, reauthenticatedAt?, csrfToken }
TotpEnrollment { setupKey (grouped base32), otpauthUri, qr: { size, modules }, expiresAt }
Account        { username, createdAt, passwordChangedAt, totp: { verifiedAt },
                 recoveryCodes: { remaining, total } }
SessionSummary { id, browser, source, createdAt, lastSeenAt, current: boolean }
SecurityEvent  { id, occurredAt, type (enum), outcome: "success" | "failure" | "info",
                 browser?, source?, details (typed, non-secret) }
PasswordPolicy { problem + violations: ("too_short" | "too_long" | "common")[] }
```

`csrfToken`, `setupKey`, `otpauthUri`, `qr` and `recoveryCodes` are the only secret-bearing fields
(`POST /auth/sign-in` also returns the challenge's `csrfToken` with `next: "second_factor"`).
They appear only in `no-store` bodies, are never logged, and are excluded from request and response
tracing.

## Cookies

| Name (production) | Set by | Attributes |
|---|---|---|
| `__Host-nnk_session` | second-factor, enrollment verify, reauthenticate | `Path=/; HttpOnly; Secure; SameSite=Strict` (session cookie) |
| `__Host-nnk_challenge` | sign-in | as above, plus `Max-Age=300` |
| `__Host-nnk_csrf` | `GET /auth/csrf` | as above, plus `Max-Age=3600` |

In development over plain HTTP, the cookie names drop `__Host-` and the cookies drop `Secure`.
The `APP_ENV=production` configuration refuses to run without `Secure`.
