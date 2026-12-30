# Research: Feature 004

Each decision cites the guidance it follows:

- **ASVS**: OWASP ASVS 5.0 chapters. V6 is Authentication, V7 Session Management, V8
  Authorization, V11 Cryptography, V16 Security Logging.
- **800-63B**: NIST SP 800-63B Revision 4, at AAL2.
- **CS**: the matching OWASP Cheat Sheet.

Crate versions are chosen at implementation: the latest stable release, pinned in `Cargo.lock` and
checked by `cargo deny`. The owner approved the plan on 2026-12-22 with refinements 1–7, which are
folded in below (R1, R3, R6, R8, R10, R11, R15, R17–R19).

## R1 Request path and where authentication lives

- **Decision**: The browser calls only same-origin URLs. Caddy sends `/api/*` to the API and the
  rest to Next.js.
  - Workspace pages are rendered by Next.js. Before rendering, Next.js forwards the session cookie
    to `GET /api/v1/auth/session` over the internal network.
  - Forms submit to Next.js Server Actions, which work without JavaScript. Each action forwards the
    request to the API with the cookie, the CSRF token, `Origin` and the client address. It relays
    the API's `Set-Cookie` and status unchanged.
  - Every decision is made in Rust: passwords, codes, sessions, CSRF, rate limits and permissions.
- **Forwarding guarantees** (refinement 6). The Next.js forwarder:
  - never mints, rewrites or reads cookie values, and relays the API's `Set-Cookie` headers byte for
    byte;
  - forwards the browser's own `Origin`, and drops the request when it is missing. It never
    substitutes a trusted value;
  - forwards the client address only from the `X-Forwarded-For` that Caddy set (R6). Any
    client-sent `X-Forwarded-*` or internal header is stripped;
  - makes `cache: 'no-store'` fetches;
  - never decides access on its own. A Next.js redirect for a missing cookie is only a shortcut.

  Every guarantee has a negative test (plan § Security verification, group F).
- **Rationale**: Constitution II allows thin forwarding. Progressive enhancement is required by the
  edge cases. A single place to decide authorization follows ASVS V8 ("enforced server-side").
- **Rejected**:
  - The browser posting forms directly to the API would put redirects and HTML flow into the API.
  - Checking the session in Next.js middleware alone duplicates authorization outside the backend.

- **Implementation note (2026-12-22, T053)**: the workspace forms post to Next.js route handlers
  (`app/workspace/sign-in/password`, `…/code`, `app/workspace/sign-out`) instead of Server
  Actions. Server Actions can only set cookies through Next's cookie API, which would re-mint the
  API's cookies; a route handler appends the API's `Set-Cookie` values byte for byte and answers
  `303`, so the forms still work without JavaScript. Every forwarding guarantee above is
  unchanged. The pre-sign-in token comes from `proxy.ts`, which calls `GET /auth/csrf` on each
  sign-in page load and relays its cookie. After the redirect to the code step, the page reads the
  challenge's token from `GET /auth/challenge`, the challenge-level counterpart of
  `GET /auth/session`.

## R2 Password hashing (FR-005)

- **Decision**: Argon2id from RustCrypto's `argon2` crate, using the PHC string format. Parameters
  are m = 19 MiB, t = 2, p = 1, the OWASP Password Storage CS minimum. They are raised if the lab
  measures under 150 ms per hash. Hashes are rehashed on sign-in when the parameters change.
  - The policy is 12–128 characters, counted as Unicode code points after NFC normalization.
  - Passwords are checked against a bundled list of the 100,000 most common passwords, from the
    MIT-licensed SecLists project, compared case-insensitively.
  - There are no composition rules.
  - Unknown usernames are verified against a dummy hash, so the verification work is equivalent. A
    regression test compares median timings (FR-004), as evidence rather than proof.
- **Rationale**: 800-63B §3.1.1.2 (a blocklist, no composition rules, salted memory-hard hashing);
  ASVS V6.2 and V11.4.
- **Rejected**: bcrypt, which truncates at 72 bytes; scrypt, which is less standard in RustCrypto
  practice; zxcvbn, which adds a dependency beyond the blocklist that NIST requires.

## R3 Session tokens and cookies (FR-006–FR-011)

- **Decision**:
  - **Token**: 32 random bytes from the operating system's random source, encoded base64url, sent
    only in the cookie. The database stores only its SHA-256 hash, as `sessions.token_hash`.
  - **Cookie**: `__Host-nnk_session` in production, `nnk_session` over plain-HTTP development.
    Attributes: `Path=/; HttpOnly; Secure (production); SameSite=Strict`. There is no `Max-Age`, so
    it is a browser-session cookie, and the server enforces expiry.
  - **Expiry**: idle 60 minutes, absolute 12 hours. `last_seen_at` is written at most once a
    minute, so reads do not turn into writes on every request.
- **Rotation keeps the original absolute expiry** (refinement 6). At the code step, at enrollment
  completion and at reauthentication:
  1. a new row is inserted that copies the old `created_at` and `absolute_expires_at`;
  2. the old row is revoked with `WHERE id = $old AND revoked_at IS NULL`, in the same transaction;
  3. if that revoke changes no row, the transaction aborts, so two concurrent rotations can never
     fork one session into two live ones.
- **No revival of revoked sessions** (refinement 6): every request validates and touches its session
  in one conditional statement:

  ```sql
  UPDATE sessions SET last_seen_at = now(), idle_expires_at = now() + interval '60 min'
  WHERE token_hash = $1 AND revoked_at IS NULL
    AND idle_expires_at > now() AND absolute_expires_at > now()
  RETURNING …
  ```

  If no row changes, the request is refused. No statement ever clears `revoked_at`. A request
  already in flight when its session is revoked can finish, but its next request is refused
  (SC-003).
- **Rationale**: ASVS V7.2–V7.4; Session Management CS; 800-63B §5.1 (reauthentication at least
  every 12 hours, and an inactivity timeout of at most 1 hour at AAL2 matches the 60-minute idle
  limit).
- **Rejected**:
  - Signed stateless tokens, because they cannot be revoked on the next request.
  - Storing the raw token, because a database read would then let someone use the session.

## R4 Pre-authentication challenge (FR-003, FR-004)

- **Decision**: A correct password creates an `auth_challenges` row. Its random token is hashed
  like a session token and sent in its own cookie `__Host-nnk_challenge` (`HttpOnly; SameSite=Strict;
  Max-Age=300`).
  - It allows 5 attempts, expires after 5 minutes and can be used once.
  - It grants nothing beyond the code step. Enrollment uses a session at level `enrollment`, not a
    challenge, so leaving the page and coming back still works within the 10-minute enrollment
    window.
  - A wrong password returns the same generic `401` body as a wrong code.
- **Rationale**: MFA CS ("bind the second step to the first"); ASVS V6.3. The code step reveals
  that the password was correct. This is an accepted, documented risk, mitigated by R6 rate limits
  and a `password_verified_code_failed` event the owner can see.
- **Rejected**:
  - One form asking for password and code together: it breaks recovery codes and enrollment.
  - Showing the code step after any password, correct or not: it confuses the real owner and
    gains little given R6.

## R5 TOTP (FR-012–FR-014)

- **Decision**:
  - The `totp-rs` crate implements RFC 6238 (SHA-1, 6 digits, 30-second step, ±1 step). Its secret
    is 20 random bytes (160 bits).
  - **Replay protection**: the code is accepted only through a conditional update,
    `UPDATE owner_totp SET last_used_step = $s WHERE owner_id = $o AND state = 'verified' AND
    (last_used_step IS NULL OR last_used_step < $s)`. If no row changes, the code is refused, which
    is atomic under concurrency.
  - **At rest**: the secret is encrypted with XChaCha20-Poly1305 (RustCrypto's `chacha20poly1305`
    crate). Each secret has a random 24-byte nonce. The associated data is
    `owner_id ‖ key_id ‖ "totp-v1"`.
  - **Key handling**: see R18.
  - **QR code**: the `qrcode` crate, without default features, builds the module matrix in Rust.
    The API returns `otpauthUri`, a grouped `setupKey` and `qr` (size plus a row-major 0/1 string)
    in a `no-store` JSON body. Next.js draws the matrix as an inline SVG path, server-rendered, with
    no third-party script and no image URL.
- **Rationale**: 800-63B §3.1.4 (single-factor OTP, replay rejected per time step); ASVS V6.6 and
  V11.3 (an approved AEAD with unique nonces).
- **Rejected**:
  - AES-GCM: also valid, but random 96-bit nonces need more care than XChaCha's 192-bit ones.
  - Hand-written HMAC-based TOTP: the brief forbids custom cryptography.
  - A QR image endpoint: it would put the secret in a URL.
  - The npm `qrcode` package: an extra frontend dependency for work Rust already does.

## R6 Rate limiting and account slow-down (FR-015)

- **Client address** (refinement 2):
  - Caddy is the only ingress. Its `reverse_proxy` to `api` and to `web` uses
    `header_up X-Forwarded-For {remote_host}`, which replaces any value the client sent. Caddy
    configures no `trusted_proxies`, so a client cannot extend the chain.
  - The API reads `X-Forwarded-For` only when the TCP peer is in `TRUSTED_PROXY_CIDRS` (the compose
    network where Caddy and web run). It then expects exactly one address and refuses to start if
    that setting is empty in production. From any other peer it uses the peer address and ignores
    the header.
  - The Next.js forwarder copies Caddy's single value unchanged.
  - The `api` and `web` ports are not published in production compose. The development ports stay
    as they are and are documented as an untrusted boundary.
  - This is configuration only; no new infrastructure.
- **Throttles**: stored in PostgreSQL, where the attempt is reserved *before* the credentials are
  checked, so concurrent requests cannot slip past a limit.

  | Scope | Reservation (one atomic statement) | Limit | When exceeded |
  |---|---|---|---|
  | Source (address, IPv6 reduced to /64) | Upsert that increments `attempts` in the current window | 10 attempts in 15 min, any outcome; a success clears the source | `429` with `Retry-After`; credentials not checked; `rate_limited` event, once per window |
  | Account (the owner) | `UPDATE owner SET next_attempt_at = now() + gap(failed_attempts) WHERE next_attempt_at IS NULL OR next_attempt_at <= now() RETURNING` | At most one attempt in flight per gap. The gap is 0 s for the first 4 failures, then 2^(n−5) s, capped at 60 s | `429` with `Retry-After`, never a sleep |
  | Account ceiling | Same row | 100 consecutive failures within 24 h | `429` for 15 min, then the gap applies again; event. `api owner reset --throttle` clears it |
  | Challenge | `UPDATE … SET attempts = attempts + 1 WHERE attempts < 5 AND consumed_at IS NULL AND expires_at > now()` | 5 | Challenge burned |

  The same reservations cover the code, reauthentication and recovery-code steps.
- **Honest limits**: this design makes online guessing slow, and keeps one source from blocking the
  owner's other networks. It does **not** prevent lockout. An attacker who knows the username and
  controls many addresses can keep the account gap at its cap (60 s per attempt) or trip the ceiling
  (a 15-minute pause). The owner then has to wait, or the operator clears the account throttle. The
  design bounds this denial of service; it does not eliminate it.
  While no gap is owed (≤ 4 failures), concurrent attempts all go ahead (D-091-1 fix, 0061b9d), so
  after a success or 24 h without failures a burst of parallel guesses is possible before the gap
  starts. The hasher (2 slots), the per-source limit (10 per 15 min) and the second factor bound it
  to roughly ten extra guesses per reset.
- **Resources** (refinement 2):
  - No database connection is held during hashing or waiting. The order is: reserve (a short
    statement, connection returned), hash in `spawn_blocking`, then record the result (a short
    statement).
  - Delays are never sleeps. They are `429` responses with `Retry-After`.
  - Argon2 runs behind a semaphore of 2 permits. A request that cannot get a permit within 2 s gets
    `503` with `Retry-After` and records an event.
  - Authentication bodies are limited to 4 KiB. Fields are length-checked before hashing: a password
    over 128 characters is rejected without being hashed.
  - The challenge and source tables are bounded by expiry and by the 24-hour cleanup (R11).
- **Rationale**: 800-63B §3.2.2 (at most 100 consecutive failures; throttling must not make denial
  of service trivial); ASVS V6.3.1 and V2.4 (anti-automation); Authentication CS; Denial of Service
  CS (no resource held while waiting).
- **Rejected**:
  - An in-memory limiter: a new crate, reset by every restart.
  - Redis: a second datastore.
  - A hard account lock: it makes denial of service easy.
  - Server-side sleeps: they hold workers and connections.

## R7 CSRF and origin (FR-018)

- **Decision**: Three layers, all checked in Rust.
  1. `SameSite=Strict` cookies.
  2. A synchronizer token: 32 random bytes per session, or per challenge. Its hash is stored and
     it is compared in constant time. Next.js receives it from `GET /auth/session`, renders it in a
     hidden field and forwards it as the `X-CSRF-Token` header.
  3. An `Origin` check: the forwarded `Origin` must equal `SITE_ORIGIN`. Where the browser sends
     `Sec-Fetch-Site`, it must be `same-origin`.

  The sign-in request carries no session, so it uses a pre-sign-in token: a random value in a
  `__Host-nnk_csrf` cookie (`SameSite=Strict`) that the form must repeat, the double-submit
  pattern, plus the `Origin` check. The code step uses the challenge's token. Enrollment uses the
  enrollment session's token.
- **Implementation note (2026-12-22, T026)**: so that `GET /auth/session` can return the token while
  only its hash is stored, a session's CSRF token is derived from its cookie token:
  `base64url(SHA-256("nnk-csrf-v1\0" ‖ cookie token))`. `csrf_hash` is the SHA-256 of that value,
  compared in constant time. The derivation is one-way, so the CSRF token, which is shown to the
  page, reveals nothing about the `HttpOnly` cookie token. Each session or challenge still has its
  own token, and a rotated session gets a new one.
- **Rationale**: CSRF Prevention CS (synchronizer token, verified origin, SameSite as defence in
  depth); ASVS V3.5 and V7.
- **Rejected**: SameSite alone, which is not sufficient per the cheat sheet; relying only on Next.js
  Server Actions' built-in origin check, which would put the protection outside the backend.

## R8 Recovery codes (FR-020–FR-023)

- **Decision**: Ten codes, each formatted `XXXX-XXXX-XXXX-XXXX-XXXX` in Crockford base32 (20
  characters, approved).
  - The first 4 characters are a non-secret lookup id. The remaining 16 are the secret.
  - Only an Argon2id hash of the secret part is stored, so each attempt costs one hash.
  - **Redemption**: verify the hash, then
    `UPDATE recovery_codes SET used_at = now() WHERE id = $1 AND used_at IS NULL`. If no row
    changes, the redemption fails. The update runs in the same transaction that creates the
    enrollment-level session and revokes the others.
  - **Regeneration**: delete the earlier batch and insert the new one in one transaction.
- **Entropy** (refinement 4): only the 16 secret characters count: 16 × 5 = 80 bits from the
  operating system's random source. The lookup is random but public, is not counted, and is
  regenerated if it collides with an unused code.
  - An online attacker gets at most 5 tries per challenge and 10 per source per 15 minutes, with the
    account gap on top.
  - Even for the whole of a 180-day retention period, the chance of success stays below 2^-50.
  - Argon2id makes guessing offline from a stolen database impractical.
- **Enrollment after recovery**: the session stays at level `enrollment` (FR-002) until a new
  authenticator is verified. The old secret is deleted when the new one is verified, not before.
- **Rationale**: 800-63B §3.1.2 requires look-up secrets under 112 bits to be stored with a salted,
  cost-factored hash and to be rate-limited, which R6 applies. ASVS V6.5. The lookup id avoids
  hashing the input against all ten codes.
- **Rejected**: 128-bit codes with plain SHA-256, because 26-character codes are too long to type
  on a phone.

## R9 Reauthentication (FR-024–FR-027)

- **Decision**: `POST /auth/reauthenticate` checks the password and a TOTP code. It sets
  `sessions.reauthenticated_at` and rotates the token (R3).
  - Sensitive endpoints require `now − reauthenticated_at ≤ 5 min`. Otherwise they return `403`
    with `type: …/reauthentication-required`.
  - `now` is the database's `now()`, returned by the statement that validates the session: the
    clock that wrote `reauthenticated_at`. The API's clock can differ from it, and the host clock
    can step (100 ms was measured on the development host), so a session reauthenticated a moment
    earlier could look newer than the check and be refused (added 2026-12-27).
  - The session effects follow the spec's table (FR-027). They run in the same transaction as the
    credential change.
- **Rationale**: ASVS V6.2.3 and V7.5 (reauthenticate before sensitive changes, and terminate
  other sessions after a credential change); 800-63B §5.2.
- **Rejected**: asking for the password inside each form, which repeats the logic and the rate
  limiting three times.

## R10 Database roles and privilege migration (FR-038–FR-041)

- **Group roles** (NOLOGIN), created by the bootstrap init script:
  - `app_migrator`: owns the schema and every object in it;
  - `app_runtime`: data access;
  - `app_retention`: purge only.
- **Login users**, from the environment:
  - `MIGRATION_DB_USER` is a member of `app_migrator`;
  - `APP_DB_USER` (the existing `platform_app`) is a member of `app_runtime`;
  - `RETENTION_DB_USER` is a member of `app_retention`.

  None is a superuser, and none can create roles or databases, replicate, or bypass row-level
  security.
- **Grants**: migrations grant privileges explicitly to the fixed group role names, so the SQL never
  needs an environment-specific name. `REVOKE CREATE ON SCHEMA public FROM PUBLIC, app_runtime,
  app_retention`.
- **Runtime**: `SELECT, INSERT, UPDATE, DELETE` on its own tables. On `security_events` it gets only
  `SELECT, INSERT` plus `USAGE` on the identity sequence. It gets `SELECT` on `_sqlx_migrations`,
  for readiness (R17).
- **Retention** (refinement 3): the role holds only `EXECUTE` on
  `public.purge_expired_security_events()`. Hardening:
  - The function takes no arguments, so the interval is fixed at `interval '180 days'`.
  - It is `SECURITY DEFINER`, owned by the NOLOGIN role `app_migrator`, and uses
    `SET search_path = pg_catalog, pg_temp`. Every object it touches is schema-qualified:
    `DELETE FROM public.security_events WHERE occurred_at < now() - interval '180 days'`.
  - `REVOKE ALL ON FUNCTION … FROM PUBLIC`, then `GRANT EXECUTE … TO app_retention` only.
  - It returns the deleted count.
  - `app_retention` has no table privileges.
  - `app_runtime` and `app_retention` both get an explicit
    `REVOKE UPDATE, DELETE, TRUNCATE, REFERENCES, TRIGGER ON public.security_events`.
- **Immutability, stated accurately**: security events are append-only *for the application*:
  - the runtime role can only insert and read;
  - the retention role can only remove rows older than 180 days, through the fixed function.

  The schema owner (`app_migrator`, used only by `api migrate`) and the database superuser can still
  change or delete events. 004 adds no tamper-evidence such as hash chaining or external log
  shipping. The guarantee protects against a compromised application, not a compromised database
  administrator.
- **Upgrading an existing volume** (`make db-roles`, which stays idempotent): in one transaction, as
  the bootstrap superuser:
  1. create any missing group and login roles;
  2. `ALTER DATABASE … OWNER TO` the migrator;
  3. `ALTER SCHEMA public OWNER TO app_migrator`;
  4. reassign every object in `public` owned by the app user to the migrator, using per-object
     `ALTER … OWNER`, not `REASSIGN OWNED`, which would also touch other databases' objects;
  5. revoke `CREATE` and re-grant the runtime privileges;
  6. run a verification query that fails the step if the runtime role still owns anything or can
     `CREATE`.

  No `DROP` or `TRUNCATE` is used and no data is rewritten.
- **Rationale**: Constitution IV and VIII; ASVS V13 and V16.4 (logs protected from modification);
  the roadmap's "least privilege" gate. `SECURITY DEFINER` with a fixed, `pg_temp`-last
  `search_path` follows the PostgreSQL documentation's guidance for safe definer functions.
- **Rejected**:
  - Keeping migrations in-process: the runtime role would need DDL.
  - Row-level security plus a `DELETE` grant for retention: it would also need `SELECT` on event
    columns, which is broader than `EXECUTE` on one function.
  - A cron container: an extra service (R11).

## R11 Background cleanup (approved)

- **Decision**: One Tokio task runs every 24 hours, and once at startup after a 1-minute delay. It
  takes a PostgreSQL advisory lock, so only one instance runs it.
  - With the retention pool, it calls `purge_expired_security_events()` and records a
    `retention_purge` event with the count. The pool has 1 connection and `min_connections = 0`,
    and is opened only for the call.
  - Then, with the runtime role, it deletes sessions and challenges that expired or were revoked more
    than 24 hours ago, and stale throttle rows.
  - A failed purge is logged and recorded, retried the next day, and never affects readiness.
- **Rationale**: the roadmap's background-work pattern; FR-011 and FR-031.

## R12 Provisioning and operator reset (FR-033–FR-036)

- **Decision**: New subcommands on the API binary, using runtime credentials:
  - `api owner create --username <name>`;
  - `api owner reset --password | --second-factor | --all | --throttle`.

  The commands are not compiled into any HTTP route. Compose runs them with
  `docker compose run --rm api owner …`.
- **Password source**, in this order:
  1. `--password-file <path>`, which must be mode 0600 or stricter;
  2. standard input when it is not a TTY;
  3. otherwise, a hidden TTY prompt asked twice, using the `rpassword` crate.

  There is no `--password` argument.
- **Transactions**: each command runs in one transaction.
  - `create` uses `INSERT … WHERE NOT EXISTS`, protected by a unique index on a constant
    (`owner_singleton`), so even concurrent runs cannot create two owners.
  - `reset` invalidates the chosen credentials, revokes all sessions and challenges, and records an
    event, all in the same transaction.
  - `--throttle` only clears the account counters and records an event.
- **Rationale**: ASVS V6.4 (secure initial passwords, no default accounts) and V14.3 (no secrets in
  arguments, which `ps` shows); 800-63B §3.1.1.2.
- **Rejected**: environment-variable provisioning (the secret persists in deployment config); a web
  setup page (the spec forbids it).

## R13 Security events and logs (FR-028–FR-032)

- **Decision**:
  - **Type**: `security_events.event_type` is a Postgres enum, and `outcome` is one of `success`,
    `failure` or `info`.
  - **Details**: a `details jsonb` field, built only from typed Rust structs that have no secret
    fields. A unit test serializes every variant and runs the secret scanner on it.
  - **Logs**: `tracing` fields are allow-listed. Every secret-bearing type uses the existing
    `Secret` wrapper, whose `Debug` output is `***`.
  - **Headers**: request logging already omits headers. 004 adds a test proving that `Cookie`,
    `Set-Cookie` and `X-CSRF-Token` never appear in logs.
  - **Browser summary**: a short, dependency-free function maps the user agent to a browser family
    and an OS family, for example "Firefox on Windows". The raw user agent is not stored.
- **Rationale**: ASVS V16.2 and V16.3; Logging CS; Constitution IV (data minimization).
- **Rejected**: a user-agent parsing crate, which is heavy for a single label.

## R14 Frontend

- **Decision**:
  - **Routes**: `app/workspace/` gets its own layout, with no public chrome. Its shell is a server
    component. Its preference cookies are separate (`ws_language`, `ws_theme`). It reuses the
    003A `Dropdown`, `Appearance` and `LanguageSwitch` components and their messages pattern.
  - **Proxy**: `proxy.ts` adds a cheap redirect when the session cookie is missing, and the
    caching headers in R19. The authoritative check runs in the layout through
    `GET /auth/session`.
  - **API calls**: the generated `@platform/api-client`. A thin wrapper (R1) forwards the cookie,
    CSRF token, `Origin` and client address.
  - **CSP**: unchanged. The QR code is an inline SVG.
  - **Dependencies**: no new npm packages.
- **Rationale**: Constitution II and III; design proposal §4–§6.

## R15 Dependencies added (approved, refinement 7)

| Crate | Purpose | Licence | Justification |
|---|---|---|---|
| `argon2` (RustCrypto) | Password and recovery-code hashing | MIT/Apache-2.0 | Never write your own KDF |
| `totp-rs` | RFC 6238 | MIT | Never write your own OTP |
| `chacha20poly1305` (RustCrypto) | Encrypting TOTP secrets | MIT/Apache-2.0 | Approved AEAD |
| `sha2` (RustCrypto) | Hashing session, challenge and CSRF tokens | MIT/Apache-2.0 | Standard hash |
| `subtle` (RustCrypto) | Constant-time comparison | BSD-3 | Avoid timing leaks |
| `rand` (OS random source) | Tokens, secrets, codes | MIT/Apache-2.0 | Cryptographic randomness |
| `qrcode` (no default features) | QR module matrix | MIT/Apache-2.0 | Keeps the secret inside the server-rendered page |
| `rpassword` | Hidden TTY prompt | Apache-2.0 | Not in the standard library |
| `unicode-normalization` | NFC before hashing | MIT/Apache-2.0 | NIST requires normalization |
| `time` (via the sqlx `time` feature) | `timestamptz` | MIT/Apache-2.0 | First timestamp columns in the project |

Each crate is added in the commit that first uses it, with its exact version pinned in `Cargo.lock`,
minimal features, and `cargo deny` (licences, advisories, bans) and `cargo audit` passing. No npm
packages are added.

## R16 Performance workload (Constitution V)

- **Workload**: 1 owner, at most 5 concurrent requests, at most 20 sessions and 50,000 events.
- **Targets**:
  - Session-checked endpoints: p95 < 200 ms.
  - Sign-in, reauthentication and recovery: p95 < 800 ms. They include Argon2, so they are
    declared as their own target, with a 2-second semaphore timeout (R6).
  - Pages of the events list: p95 < 200 ms, using an index on `(occurred_at DESC, id DESC)` and
    keyset pagination.

## R17 Migration lifecycle (refinement 1)

- **One command**: `make up` stays the single start command (Constitution VIII). Compose runs, in
  order:
  1. `db` (healthy);
  2. `migrate`, the same `platform-api` image running `api migrate` with
     `MIGRATION_DATABASE_URL`. It retries a connection for up to 60 s, then applies pending
     migrations, each in its own transaction (SQLx default);
  3. `api` (`depends_on: migrate: service_completed_successfully`), then `web` and `caddy`.

  `make dev-api` runs `api migrate` before `serve`.
- **A failed migration blocks readiness, twice over**:
  - `migrate` exits non-zero and Compose does not start `api`. `make up` fails with the migrate log.
  - Independently, readiness compares the API binary's embedded migrations with `_sqlx_migrations`,
    through the runtime role's `SELECT` grant.

  | Schema state | Detected by | `/health/ready` |
  |---|---|---|
  | Compatible: every embedded version applied, checksums equal, no newer unknown version | — | 200, `migrations: applied` |
  | Pending: an embedded version is missing | Version set difference | 503, `migrations: pending` |
  | Failed: a row has `success = false` | Row flag | 503, `migrations: failed` |
  | Incompatible: a checksum differs, or the database has a newer version this binary lacks | Comparison | 503, `migrations: incompatible` |

  The check runs on each readiness call, within the existing 1-second timeout. It keeps 001's enum
  pattern (causes go to logs only) and adds one value, `incompatible`, which is a contract change
  regenerated into the client.
- **Volumes are preserved**: there is no reset, drop or re-initialization. Old volumes are upgraded
  by `make db-roles` (R10), and the `make up` documentation tells users of an old volume to run it
  once. The `migrate` service on an un-upgraded volume fails with a clear message ("run make
  db-roles") instead of half-applying anything.
- **CI**: the api job starts its PostgreSQL service, runs the role-init script, then
  `api migrate` with the migrator URL, then `cargo test`, then
  `cargo sqlx prepare --check -- --all-targets`. The check therefore runs against an ephemeral,
  fully migrated database, as Constitution III requires.
- **Feature 001 changes** (traceable updates, not rewrites):
  - 001 spec US1.4 and quickstart AT-04, AT-20 and AT-22: "the stack applies migrations at start"
    remains true through `migrate`. AT-20 moves from the in-process migrator to the `migrate` exit
    code plus readiness `failed`. AT-22 loses its "migrator task stops" clause.
  - The 001 `migrations.rs`, `health_ready.rs` and `shutdown.rs` tests are updated, and the
    in-process retry policy tests move to `migrate`'s connection retry.
  - README and quickstart commands are updated.
  - The 001 spec gets a dated amendment note pointing to 004.
- **Constitution compatibility**:
  - III: SQLx offline and `prepare --check` against an ephemeral database: kept.
  - VIII: versioned migrations, one start command, configuration through environment variables:
    kept.
  - IV: least privilege: strengthened.

  No amendment is needed.
- **Rejected**: migrating at API startup with a second, elevated pool (the API would hold DDL
  credentials); a compose `depends_on` without the completion condition (a race).

## R18 TOTP key management (refinement 5)

- **Approved**: operator-driven authenticator reset instead of multi-key rotation.
- **Generation**: `make env` writes 32 random bytes in base64 to `TOTP_ENCRYPTION_KEY`, and
  `TOTP_KEY_ID` such as `k2026-12`. Production values go in the deployment's secret store
  (Feature 010) and are never baked into images.
- **Backup**: store the key in the owner's password manager, plus one offline copy. Keep it
  **separate from database backups**: a backup holds only ciphertext and is useless without the key.
- **Restore**: restore the database together with the same `TOTP_ENCRYPTION_KEY` and
  `TOTP_KEY_ID`. A mismatch is detected at the first code check (R5 associated data), not
  silently accepted.
- **Key lost or compromised**:
  1. Set a new key and key id.
  2. Run `api owner reset --second-factor`, which deletes the undecryptable secret and every
     recovery code and revokes every session.
  3. The owner signs in with the password and enrolls again.

  The password alone never grants full access.
- **Fail closed**:
  - A key that is missing, the wrong length or not valid base64 stops the API at startup in every
    environment. Tests use a test-only key.
  - A decryption failure or unknown `key_id` at sign-in counts as a failed code: the generic `401`,
    a `totp_decrypt_failed` event (no secret material), an error log, and no fallback path.
- **Documented in**: quickstart § Key management, and the operator runbook section of the README.

## R19 No caching of sensitive content (refinement 6)

- **API**: every `/auth/*` and `/owner/*` response, including errors, carries
  `Cache-Control: no-store` and `Pragma: no-cache`.
- **Next.js**:
  - workspace routes are dynamic (`dynamic = 'force-dynamic'`, `revalidate = 0`);
  - `proxy.ts` sets `Cache-Control: private, no-store`, `Vary: Cookie` and
    `X-Robots-Tag: noindex, nofollow` on `/workspace/*`;
  - Server Action responses are never cached.
- **Caddy**: it adds no caching.
- **Tests**: header assertions on every route, and a browser test that the back button after
  sign-out shows no workspace content.
- **Rationale**: ASVS V14.3 and V8.

## R20 Enrollment belongs to one sign-in (FR-002, FR-024, FR-026, FR-027)

Added 2026-12-25, after the first merge.

- **Who may enroll**: with no verified authenticator, any session. Once one is verified, a full
  session reauthenticated in the last 5 minutes (R9), or the enrollment session of a recovery-code
  sign-in (R8). `sessions.recovery_sign_in` records that origin and defaults to false, so a session
  of unknown origin has to sign in again.
- **The pending secret** is bound to the sign-in that started it, through `sign_in_id`. That id is
  kept when the token rotates, so confirming the password again while replacing an authenticator
  keeps the secret, and rotation needs no write to `owner_totp`. To any other sign-in the secret is
  as good as none: 404 when read, the generic 401 when verified.
- **One pending secret per owner** still, and the last start wins. The sign-in whose secret was
  replaced can tell: its page no longer finds a pending key and offers a new one, and
  `enrollment_started` is recorded with each start's session and source. It never shows the other
  sign-in's key.
- **Completing any enrollment**, the first included, ends every other session
  (`authenticator_enrolled` or `authenticator_replaced`) and cancels every challenge, in the
  transaction that promotes the secret.
- **Concurrent password sign-ins**: that transaction and the one that opens an enrollment session
  take the same transaction-level advisory lock first (R21). A sign-in that commits first is ended
  by the enrollment; one that comes second sees the verified authenticator and gets a challenge,
  which grants only the code step.
- **Promotion** names the exact secret whose code was checked. If enrollment was restarted in
  between, nothing changes and the answer is 401.
- **Upgrade**: a pending secret or a recovery-code enrollment session from the previous version is
  not carried over. The owner starts the key again, or signs in again; both last at most 10 minutes.
- **Rejected**:
  - One pending secret per session: more state for the same 10-minute window, and a start from a
    second sign-in is already visible.
  - Binding to the session id: every rotation would have to update `owner_totp` too.
  - Locking the owner row instead: other transactions lock it after `owner_totp`, so the two orders
    could deadlock.

## R21 One lock for credential and session changes (FR-009, FR-027, FR-028)

Added 2026-12-25. It widens the lock of R20.

- **Decision**: every transaction that creates, rotates or ends sessions, or changes a credential or
  a challenge along with them, begins with the same transaction-level advisory lock
  (`identity/lock.rs`): sign-in, the code step, enrollment, reauthentication, the password change,
  the recovery batch, sign-out, both revocations, `owner reset` and the daily cleanup.
- **Why**: under READ COMMITTED, a statement that ends "every other session" does not see the new
  row of a session that is rotating at that moment. With the lock, each transaction sees what the one
  before it committed.
- **Lock order**: the advisory lock is always first, so the order of the row locks after it does not
  matter. Every other write to these tables is one statement on one row (touching a session, the
  reservations, a failed attempt, a rehash, a started enrollment), at most followed by its event
  (an expired session or challenge), and cannot close a cycle with a lock holder.
- **Held briefly**: a holder never hashes, calls out or takes a second connection. The cleanup purges
  events, on its own connection, before it takes the lock. Requests take it only after their
  password, code or session was checked, so a wrong password or code never waits for it or holds it.
- **After waiting**: a request whose own session ended or rotated meanwhile gets 401 and changes
  nothing. A sign-in confirms that `password_changed_at` is what it was when the password was
  checked; if not, the answer and the record are those of a wrong password. A rehash (R2) does not
  move it, and replaces only the hash that was verified, so sign-ins that rehash at the same time all
  succeed.
- **Challenges**: one is created under the lock, so a password change or reset either cancels it or
  is seen by the sign-in. The code step consumes it under the lock too: it completes before the
  change, which then ends its session, or not at all.
- **One session of a list** may have rotated since the list was read. Revoking it ends the live
  session with the same `sign_in_id`, and signing out does the same.
- **Expired challenges**: the first use closes the challenge and records `challenge_expired`; later
  uses record nothing.
- **Bounded waits** (added 2026-12-27, security review L1): `lock::acquire` runs
  `SET LOCAL lock_timeout = '1000ms'` before `pg_advisory_xact_lock`. The advisory lock waits in the
  lock manager, so `lock_timeout` ends that wait, and every later row-lock wait of the same
  transaction, with SQLSTATE 55P03. `ApiError::internal` finds 55P03 anywhere in the cause chain and
  answers `503`, `type: …#busy`, `Retry-After: 2`; the transaction is rolled back, so nothing
  changed. Holders work for milliseconds, so a wait of a second means something outside the API
  (a forgotten `psql` transaction) holds the lock or a row. The wait is shorter than the pool's
  acquire timeout (2 s; a compile-time assertion keeps it so): when every pooled connection waits
  for the lock, one is free again before a request that only needs a connection gives up, so the
  session check and the public pages keep working. Requests read the wait from
  `identity::Settings::lock_wait` (`lock::WAIT` in production; `owner reset` and the cleanup use
  `lock::WAIT`). Integration tests that order requests by holding a lock from another connection
  use a long wait, so a slow step on a loaded host does not end their holder early; the
  bounded-wait tests use the production value.
- **Abandoned transactions**: every connection of the API pool starts with
  `idle_in_transaction_session_timeout = 30s` (`core::db::runtime_options`, a start-up parameter),
  so the server ends a runtime transaction the API leaves open, and its locks with it. 30 s is three
  times the request timeout, so a live request's transaction is never ended. It is a connection
  option, not `ALTER ROLE`: a setting on the `app_runtime` group role does not apply to the login
  user that inherits it, and the migrator cannot alter roles.
- **Not bounded here**: the session check updates its own session row outside any identity
  transaction, so a row held outside the API still blocks requests of that one session until the
  request timeout. Other requests are unaffected.
- **Rejected**:
  - Locking the owner row first: the account reservation updates that row on every attempt, so
    unauthenticated requests would queue with the lock's holders.
  - Comparing the stored hash at sign-in: a concurrent rehash would refuse a correct password.
  - SERIALIZABLE transactions: every one of them would need retries.
  - `pg_try_advisory_xact_lock` in a polling loop, or `statement_timeout`: `lock_timeout` already
    bounds the advisory lock and also covers the row waits after it, while `statement_timeout`
    would also end slow statements that wait for nothing.
  - A `lock_timeout` of 3 s: it is longer than the acquire timeout, so a pool full of waiters would
    fail unrelated requests for up to a second.
