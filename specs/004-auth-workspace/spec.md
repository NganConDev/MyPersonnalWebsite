# Feature Specification: Authentication, Database Security & Owner Workspace

**Feature Branch**: `feat/004-auth-workspace` (from `main` at `ce2f3ca`)

**Created**: 2026-12-22

**Status**: Approved (owner, 2026-12-22)

**Input**: User description: "Feature 004 — Authentication, Database Security & Owner Workspace.
Secure single-owner authentication and the first functional private workspace: owner login and
logout, no registration, secure provisioning and recovery, password change, session expiry,
revocation and sign-out-everywhere-else, backend authorization, CSRF protection, login rate
limiting, security audit events, separate database migration and runtime roles, a protected
workspace (sidebar, header, mobile navigation), an Overview from real liveness/readiness data,
and account, session and security-activity pages. Reuses the 002/003A design system, EN/VI,
Light/Dark/System; hides unavailable modules; no fake metrics."

Product context is in [`PRODUCT.md`](../../PRODUCT.md); sequence, sitemap and security gates are in
[`docs/roadmap.md`](../../docs/roadmap.md). The visual and UX layer is in
[`design-proposal.md`](design-proposal.md).

## Clarifications

### Session 2026-12-22

- Q: Sign-in method (D1)? → A: Password plus a required time-based one-time code (TOTP) from an
  authenticator app. Full owner access requires a verified TOTP enrollment.
- Q: Initial provisioning (D2)? → A: A one-time operator command on the server. It is never
  reachable from the web.
- Q: Recovery (D3)? → A: One-time recovery codes issued at enrollment, which replace only the
  TOTP step, plus an operator reset command on the server.
- Q: Defaults? → A: Approved: 60-minute idle and 12-hour absolute session limits, 12–128 character
  passwords, username sign-in, 180-day security-event retention, bilingual workspace.
- Q: Design? → A: UX1–UX5 approved as recommended.
- Refinements 1–10 from the owner (TOTP enrollment, recovery-code handling, secret protection,
  reauthentication, pre-authentication bounds, append-only audit, role separation and upgrade,
  provisioning, Overview states, design preservation) are incorporated below.

### Session 2026-12-23 (design refinement)

- Q: Workspace look? → A: Approved W1–W8 (design-proposal §8): Modern SaaS Minimalism for the
  owner workspace only, on the shared tokens; the public site keeps Editorial Minimalism.
- Navigation lists only working modules; the labelled phone bottom bar returns once three or more
  primary modules work. Collapsed sidebar items keep accessible names. Times show a validated
  IANA zone, or UTC labelled "UTC". All production UI shows real data only.
- Authentication, CSRF, session, MFA and no-JavaScript behaviour are unchanged by the refinement.

Fixed by the owner's request: exactly one account, no registration route in any environment, and
server-managed sessions in the platform's existing database with no new service.

## User Scenarios & Testing *(mandatory)*

### User Story 1 — Owner signs in and out (Priority: P1)

The owner opens `/workspace`, is sent to sign in, enters username and password, then a 6-digit
code from their authenticator app, and lands back on the page they asked for. Signing out ends
the session at once.

**Why this priority**: Without sign-in, nothing else in the workspace can exist or be protected.

**Independent Test**: With a provisioned, enrolled owner, sign in with password and code, reach
the Overview, sign out, and confirm the old session opens no workspace page or owner API.

**Acceptance Scenarios**:

1. **Given** no session, **When** any `/workspace` page is opened, **Then** the visitor is
   redirected to `/workspace/sign-in` and no workspace content or data is sent.
2. **Given** no session, **When** any owner API is called, **Then** it is refused as
   unauthenticated and returns no owner data.
3. **Given** a correct password, **When** it is submitted, **Then** the code step appears, backed by
   a short-lived challenge that grants no access to anything else.
4. **Given** the code step, **When** a valid, unused code is entered, **Then** a full session
   starts with a new identifier and the owner arrives at the requested page or the Overview.
5. **Given** wrong credentials, an unknown username or a wrong code, **When** submitted, **Then**
   the same generic message appears, with no hint about which part failed.
6. **Given** a code that was already accepted, **When** it is entered again (in the same or a
   later sign-in), **Then** it is refused.
7. **Given** a signed-in owner, **When** they sign out, **Then** the session ends on the server and
   its cookie is refused afterwards.
8. **Given** a return path that leaves the workspace or the site, **When** sign-in succeeds,
   **Then** the owner lands on the Overview.

---

### User Story 2 — First sign-in requires TOTP enrollment (Priority: P1)

After provisioning, the owner signs in with the password and must enroll an authenticator before
anything else. They scan a QR code or type the setup key, confirm with a code, and save the
recovery codes shown once.

**Why this priority**: Owner access without a second factor is not allowed (refinement 1).

**Independent Test**: Provision a fresh owner, sign in with the password, confirm every workspace
page and owner API except enrollment and sign-out is refused, complete enrollment, then confirm
full access.

**Acceptance Scenarios**:

1. **Given** an owner with no verified TOTP, **When** the password is accepted, **Then** an
   enrollment-only session starts that can reach only enrollment and sign-out.
2. **Given** enrollment, **When** the setup key is displayed, **Then** it appears only in the page
   body, never in a URL, log, event or cached response.
3. **Given** enrollment, **When** the owner enters a valid code from the new authenticator,
   **Then** enrollment is verified, recovery codes are shown once, and the session is replaced by a
   full session with a new identifier.
4. **Given** enrollment, **When** the owner leaves without verifying, **Then** the pending secret is
   discarded after 10 minutes and no access is granted.

---

### User Story 3 — Workspace shell and real Overview (Priority: P1)

The owner sees a workspace clearly separate from the public portfolio: a collapsible sidebar on
desktop, a navigation sheet or labelled bottom bar on phones, and a header with the compact language
and appearance dropdowns and the account menu. The Overview reports the platform's real liveness and readiness.

**Why this priority**: It is where the owner works and proves the session protects real data end
to end.

**Independent Test**: Sign in at 320 px, 768 px and 1,280 px, navigate every item, and compare the
Overview with the health endpoints while the platform is healthy, the database is stopped, and the
API is stopped.

**Acceptance Scenarios**:

1. **Given** a signed-in owner, **When** the workspace loads, **Then** navigation shows only the
   working modules among Overview, Account, Sessions and Security activity, plus Sign out in the
   account menu.
2. **Given** checks in progress, **When** the Overview loads, **Then** it shows a loading state
   with no values.
3. **Given** the API is alive and ready, **When** checked, **Then** the Overview shows **healthy**,
   with the API version and the time of the check.
4. **Given** the API is alive but reports not ready, **When** checked, **Then** the Overview shows
   **degraded** and names the failed check as the API reported it.
5. **Given** the API does not respond, **When** checked, **Then** the Overview shows the API as
   **unavailable** and the database as **unknown**, never as a confirmed outage.
6. **Given** a response that cannot be interpreted, or no check yet, **When** displayed, **Then**
   the affected item shows **unknown**.
7. **Given** a phone width, **When** the owner navigates, **Then** a navigation sheet (or, with three
   or more working primary modules, a labelled bottom bar) replaces the sidebar and nothing scrolls
   horizontally.
8. **Given** a language or appearance change, **When** the owner switches, **Then** the workspace
   follows it and keeps it, using the same compact dropdowns as the public site.

---

### User Story 4 — Session management (Priority: P2)

The owner reviews where they are signed in, ends any one session, or ends all others.

**Why this priority**: Revocation contains a lost phone or a shared computer.

**Independent Test**: Sign in from two browsers, revoke one from the other, confirm the revoked
browser is refused next request, then use "Sign out other sessions".

**Acceptance Scenarios**:

1. **Given** several sessions, **When** Sessions opens, **Then** each shows a browser and system
   summary, start time, last activity, and which one is current.
2. **Given** another session, **When** the owner revokes it, **Then** its next request is refused.
3. **Given** several sessions, **When** the owner confirms "Sign out other sessions", **Then**
   every session except the current one ends.
4. **Given** a session past the idle or absolute limit, **When** used, **Then** it is refused and
   the owner is sent to sign in with an "expired" message.

---

### User Story 5 — Security-sensitive account changes (Priority: P2)

From Account, the owner changes the password, replaces the authenticator, or regenerates recovery
codes. Each first asks them to confirm their identity again.

**Why this priority**: Credentials must be rotatable without server access, and a stolen session
must not be enough to take over the account.

**Independent Test**: For each operation, confirm it is refused without recent reauthentication,
succeeds with it, and applies the session effects in the revocation table (FR-027).

**Acceptance Scenarios**:

1. **Given** no reauthentication in the last 5 minutes, **When** a sensitive operation is
   requested, **Then** the owner is asked for their password and a current code first.
2. **Given** a valid reauthentication, **When** the password is changed, **Then** the old password
   stops working and the session effects in FR-027 apply.
3. **Given** a valid reauthentication, **When** the authenticator is replaced and the new one is
   verified, **Then** the old one stops working, existing recovery codes are replaced, and the
   effects in FR-027 apply.
4. **Given** a valid reauthentication, **When** recovery codes are regenerated, **Then** every
   earlier code stops working and the new codes are shown once.
5. **Given** a new password that fails the policy, **When** submitted, **Then** the rule that
   failed is explained in the active language and nothing changes.

---

### User Story 6 — Provisioning, recovery codes and operator reset (Priority: P2)

An operator with server access creates the single owner once. If the owner loses the
authenticator, a recovery code replaces the code step. If the owner loses the password, or both
factors, the operator resets the affected credentials on the server.

**Why this priority**: An account that cannot be created or recovered safely is either a lockout
or a backdoor.

**Independent Test**: On a fresh database, provision the owner; confirm a second run is refused;
sign in with a recovery code and confirm it works once; run each operator reset and confirm the
affected credentials and all sessions are invalidated.

**Acceptance Scenarios**:

1. **Given** no owner, **When** provisioning runs with input from a safe source, **Then** exactly
   one owner exists, created in one transaction, with no TOTP yet, and nothing secret is printed,
   logged or stored readably.
2. **Given** an existing owner, or a failure partway through, **When** provisioning runs, **Then**
   it is refused or rolled back, and nothing is left half-created.
3. **Given** the password step passed, **When** a valid unused recovery code is entered instead of
   a TOTP code, **Then** sign-in proceeds, the code is spent, every other session ends, and the
   owner must enroll a new authenticator before full access.
4. **Given** the same recovery code, **When** two sign-ins redeem it at the same moment, **Then**
   at most one succeeds.
5. **Given** an operator password reset, **When** it completes, **Then** the old password stops
   working and every session ends.
6. **Given** an operator second-factor reset, **When** it completes, **Then** the TOTP secret and
   every recovery code stop working, every session ends, and the next sign-in requires enrollment.
7. **Given** the web application, **When** anyone looks for sign-up, provisioning or reset pages,
   **Then** none exist.

---

### User Story 7 — Security activity (Priority: P3)

The owner reviews recent security events to spot attempts against the account.

**Why this priority**: It is evidence the controls work, but sign-in does not depend on it.

**Independent Test**: Trigger every event type, then confirm each appears once, newest first, with
no secret values.

**Acceptance Scenarios**:

1. **Given** recorded events, **When** Security activity opens, **Then** events appear newest first,
   in pages, each with type, time, outcome, and source address and browser summary where relevant.
2. **Given** any event, **When** displayed, stored or logged, **Then** it contains no password,
   hash, session identifier, CSRF token, TOTP secret or code, or recovery code.
3. **Given** no events, **When** the page loads, **Then** an empty state explains what will appear.

---

### User Story 8 — Database credentials are separated (Priority: P1)

The running application can read and write data but cannot change the schema or rewrite security
history. Migrations and retention each run with their own, narrower credentials.

**Why this priority**: It limits what a compromised application can do, and it gates the release
of any authenticated feature.

**Independent Test**: The privilege regression suite tries every forbidden action with each role
and expects each to be refused; migrations and the retention purge still succeed with their roles.

**Acceptance Scenarios**:

1. **Given** runtime credentials, **When** any schema change or role creation is attempted,
   **Then** the database refuses it.
2. **Given** runtime credentials, **When** a security event is updated or deleted, **Then** the
   database refuses it.
3. **Given** retention credentials, **When** the purge runs, **Then** it deletes only events older
   than 180 days and can do nothing else.
4. **Given** migration credentials, **When** migrations run, **Then** they apply, and the running
   application never holds those credentials.
5. **Given** an existing database volume from Features 001–003A, **When** the documented upgrade
   runs, **Then** it ends with the same privileges as a fresh database, loses no data, and can be
   run again safely.

### Edge Cases

- An expired session opens a deep workspace link: the owner signs in and returns to it (same-origin
  workspace paths only).
- Sign-in while the database is down: a generic "unavailable, try again" message, never a
  credentials error, and no session.
- The password step succeeds but the challenge expires or runs out of attempts: the owner starts
  again from the password step; the failure is recorded.
- Repeated failures from one source: that source is refused for a cooling period. Other sources
  are still evaluated.
- Failures spread across many sources: the account slow-down and its ceiling apply and are recorded.
  An attacker who knows the username and controls many addresses can still delay the owner's
  sign-in, for at most the documented gap and ceiling. The operator can clear the account throttle.
  The design bounds this denial of service but does not prevent it (research R6).
- A code from the previous or next 30-second step is accepted once (clock drift); a code from an
  already used or earlier step is refused.
- A state-changing request without valid CSRF proof, or from another origin: refused and recorded.
- The owner revokes the current session from Sessions: treated as sign-out, after confirmation.
- Two sign-ins at once: distinct sessions; neither reuses an identifier.
- A pre-sign-in identifier is presented after sign-in: refused (identifiers are replaced at every
  privilege change).
- The TOTP encryption key is missing or malformed at startup, in any environment: the API refuses
  to start rather than run without second-factor checks.
- JavaScript disabled: sign-in, enrollment (setup key as text), sign-out, password change and
  revocation still work as form posts.
- Workspace pages never appear to search engines or the public sitemap, and are never stored by
  shared caches.
- All recovery codes are spent: Account shows "0 remaining" and recommends regenerating them.

## Requirements *(mandatory)*

### Functional Requirements

**Sign-in, challenges and sessions**

- **FR-001**: The system MUST authenticate exactly one owner with username, password and a TOTP
  code (or a recovery code in place of the TOTP code). No registration or second-account route
  may exist.
- **FR-002**: Full owner access MUST require a verified TOTP enrollment. Without one, a correct
  password yields only an enrollment-only session that can reach enrollment and sign-out.
- **FR-003**: After a correct password, the system MUST issue a pre-authentication challenge that
  is server-held, bound to that browser, valid for 5 minutes, allows at most 5 code attempts, is
  single-use, and grants access to nothing but the code step.
- **FR-004**: Every authentication failure (unknown username, wrong password, wrong or reused
  code, expired challenge) MUST produce the identical generic response and perform equivalent
  password-verification work, so an unknown username is checked against a dummy hash. In a
  controlled test environment, over 50 comparable attempts of each failure kind, the median
  response times MUST be within 20% of one another. This measurement is regression evidence, not
  proof that no timing difference exists. The code step appears only after a correct password;
  this accepted disclosure is limited by FR-015 and recorded as an event.
- **FR-005**: Passwords MUST be 12–128 characters, any characters allowed, MUST NOT be on a list
  of commonly used passwords, and MUST be stored only as salted, memory-hard one-way hashes.
- **FR-006**: Sessions MUST be server-managed and referenced by an opaque, unguessable identifier
  stored server-side only as a hash, in a cookie that scripts cannot read, sent only over HTTPS in
  production, and restricted to same-site requests.
- **FR-007**: The session identifier MUST be replaced at every privilege change: completing the
  code step, completing enrollment, and reauthentication.
- **FR-008**: Sessions MUST expire after 60 minutes without activity or 12 hours after sign-in,
  whichever comes first; sign-out MUST end the session on the server.
- **FR-009**: After sign-in the owner MUST return only to a same-origin `/workspace` path.
- **FR-010**: The owner MUST be able to list active sessions, revoke any one, and revoke all except
  the current one.
- **FR-011**: Revoked, expired and spent challenges and sessions MUST be invalid immediately and
  refused on their next use. During normal operation of the cleanup job, they MUST be physically
  removed from storage within 48 hours.

**Second factor**

- **FR-012**: TOTP MUST follow the standard algorithm (6 digits, 30-second step) and accept at most
  one step of clock drift either side.
- **FR-013**: The system MUST prevent replay: once a code is accepted, that time step and every
  earlier one MUST be refused for the owner.
- **FR-014**: TOTP secrets MUST be encrypted at rest with a key managed separately from database
  credentials and data (supplied through the secret environment, never stored in the database or
  repository), and MUST NOT appear in logs, URLs, events, analytics, error reports or cached
  responses. A pending enrollment secret MUST expire after 10 minutes unverified.

**Rate limiting and request protection**

- **FR-015**: Password attempts, code attempts, reauthentication and recovery-code attempts MUST be
  rate-limited per source and slowed per account. A source exceeding its limit MUST be refused
  without its credentials being evaluated until the cooling period ends. Limits are set in the
  plan and documented.
- **FR-016**: Every owner API MUST deny by default and require a full session. The only exceptions
  accept an enrollment-only session: `GET /auth/session`, `POST /auth/sign-out`,
  `GET /auth/totp/enrollment`, `POST /auth/totp/enrollment` and
  `POST /auth/totp/enrollment/verify` (contracts/auth-api.md).
  Authorization is decided by the backend.
- **FR-017**: Every workspace page MUST check the session on the server before rendering and
  redirect when it is missing, invalid or not full, without sending workspace data.
- **FR-018**: Every state-changing request MUST carry valid CSRF proof bound to the session (or
  challenge) and come from the site's own origin.
- **FR-019**: Workspace pages and owner and authentication responses MUST be marked not to be
  indexed and not to be stored by any cache.

**Recovery codes**

- **FR-020**: Enrollment and regeneration MUST issue 10 high-entropy recovery codes, shown once and
  stored only as one-way hashes.
- **FR-021**: A recovery code MUST replace only the TOTP step; it never bypasses the password.
- **FR-022**: Redemption MUST be atomic and single-use: two concurrent redemptions of one code
  result in at most one success.
- **FR-023**: Regeneration MUST invalidate every earlier code in the same transaction that stores
  the new ones.

**Reauthentication and revocation**

- **FR-024**: Password change, authenticator replacement and recovery-code regeneration MUST
  require reauthentication (password and a current TOTP code) within the previous 5 minutes.
- **FR-025**: Password change MUST verify the current password as part of reauthentication and
  apply the policy in FR-005.
- **FR-026**: Authenticator replacement MUST verify a code from the new authenticator before the
  old secret is discarded.

- **FR-027**: Each security-sensitive operation MUST apply these session effects:

  | Operation | Current session | Other sessions | Credentials invalidated |
  |---|---|---|---|
  | Sign-out | Ended | Kept | — |
  | Revoke one session | Kept (or ended, if it is the one revoked) | That one ended | — |
  | Sign out other sessions | Kept | Ended | — |
  | Password change | Kept, identifier replaced | Ended | Old password |
  | Authenticator replacement | Kept, identifier replaced | Ended | Old TOTP secret, all recovery codes (new ones issued) |
  | Recovery-code regeneration | Kept, identifier replaced | Kept | All earlier recovery codes |
  | Sign-in with a recovery code | Enrollment-only until a new authenticator is verified | Ended | That code; old TOTP secret once the new one is verified |
  | Operator password reset | — | All ended | Old password |
  | Operator second-factor reset | — | All ended | TOTP secret and all recovery codes |

**Security events**

- **FR-028**: The system MUST record: sign-in success; password failure; code failure; challenge
  expired or exhausted; rate limit triggered; sign-out; session revoked; other sessions revoked;
  session expired on use; enrollment started and completed; authenticator replaced; recovery codes
  regenerated; recovery code used; reauthentication success and failure; password changed; CSRF
  rejection; owner provisioned; operator password reset; operator second-factor reset.
- **FR-029**: Each event MUST record type, time, outcome, the related session where known, and the
  source address and browser summary where relevant, and MUST NOT contain any secret listed in
  US7 scenario 2. Application logs follow the same rule.
- **FR-030**: Security events MUST be append-only for the runtime credentials: insert and read
  only.
- **FR-031**: Events older than 180 days MUST be purged by a separate retention mechanism with its
  own least-privilege credentials, which can delete only events past retention and nothing else.
  The purge MUST record how many events it removed.
- **FR-032**: The owner MUST be able to view events newest first, in pages of a fixed size.

**Provisioning and operator reset**

- **FR-033**: The owner account MUST be created by an operator command run on the server, which
  refuses to run when an owner exists.
- **FR-034**: Provisioning MUST run in one transaction, validate the password policy, and read the
  password only from a safe source: an interactive hidden prompt, standard input, or a secret file.
  It MUST NOT accept the password as a command-line argument and MUST NOT print, log or persist it
  readably.
- **FR-035**: The operator reset command MUST offer password reset, second-factor reset, or both;
  each MUST invalidate the affected credentials and end every session in one transaction, and
  record an event.
- **FR-036**: Provisioning and reset MUST NOT be reachable through any HTTP route.
- **FR-037**: Development credentials, keys and fixtures MUST be excluded from release images and
  artifacts, and release checks MUST fail if any are present.

**Database roles**

- **FR-038**: The running application MUST use runtime credentials that can read and write
  application data but cannot create, alter or drop schema objects, create roles, own objects,
  bypass row security, or update or delete security events.
- **FR-039**: Migrations MUST run with separate migration credentials that own the schema and are
  never given to the running application.
- **FR-040**: Existing database volumes MUST reach the same privileges through one documented,
  idempotent, non-destructive upgrade step that keeps all data and the migration history.
- **FR-041**: A privilege regression suite MUST verify, against a real database, every allowed and
  forbidden action for each role, on both a fresh and an upgraded database.

**Workspace**

- **FR-042**: The workspace MUST reuse the Feature 002 and 003A design system (NNK brand, Bright
  Ocean Blue, system fonts, Lucide icons, Light/Dark/System, the compact language and appearance
  dropdowns) with the DESIGN.md owner-workspace layer, while remaining distinct from the public
  portfolio: no public header or footer in its chrome, and only one "Back to website" link (sign-in
  top bar, sidebar and account menu). The public site's design is unchanged.
- **FR-043**: The workspace MUST be complete in English and Vietnamese, with the correct language
  attribute.
- **FR-044**: Navigation MUST show only working modules (of Overview, Account, Sessions and Security
  activity), with Sign out in the account menu. Desktop uses a sidebar that collapses without
  JavaScript and keeps accessible names when collapsed; tablets start collapsed; phones use a
  navigation sheet, or a bottom bar of labelled items once three or more primary modules work.
- **FR-045**: The Overview MUST show only data from the existing liveness and readiness checks,
  with the time of the check and a manual refresh, in exactly these states:

  | State | Condition | Database shown as |
  |---|---|---|
  | Loading | No response yet | — |
  | Healthy | Liveness and readiness both succeed | Ready |
  | Degraded | Liveness succeeds, readiness reports not ready | As reported: database unavailable, migrations pending, migrations failed, or schema incompatible |
  | Unavailable | The API does not respond or returns no health body | Unknown |
  | Unknown | A response cannot be interpreted | Unknown |

  It MUST NOT report API unavailability as a confirmed database outage, nor show earlier values as
  current, nor show sample or invented figures.
- **FR-046**: Every workspace page MUST have loading, empty, error and success states, and every
  failure message MUST say what the owner can do next.
- **FR-047**: The workspace MUST meet WCAG 2.2 AA and work from 320 px without horizontal
  scrolling.
- **FR-048**: Destructive actions MUST ask for confirmation inline and report the result.

**Contracts and verification**

- **FR-049**: Every new endpoint MUST appear in the generated API contract, and the web application
  MUST use the generated client and types.
- **FR-050**: Each acceptance scenario MUST be covered by automated tests: unit tests for session,
  challenge, TOTP, replay, recovery-code and rate-limit rules; integration tests against a real
  database for every endpoint, the concurrency cases and the privilege suite; browser tests for
  each user story's primary journey.
- **FR-051**: Feature 004 MUST NOT merge to `main` until the roadmap security gates pass: required
  CI checks, branch protection on `main`, and a recorded security review of sessions, cookies,
  CSRF, rate limits, revocation, TOTP and recovery, and audit logging.

- **FR-052**: Every displayed timestamp MUST state its time zone. The zone MUST be a validated IANA
  zone reported by the owner's browser; without one, times MUST be shown in UTC, labelled "UTC".
- **FR-053**: Workspace pages MUST show only values from live API responses; a module or panel whose
  API does not exist MUST be hidden, and no user-facing page shows implementation-progress copy.

### Key Entities

- **Owner** (`owner`): the single account. Username, password hash, password changed time, created time.
- **TotpCredential** (`owner_totp`): encrypted secret with the identifier of the key that encrypted it, state
  (pending or verified), created and verified times, last accepted time step.
- **RecoveryCode** (`recovery_codes`): one-way hash, batch identifier, issued time, used time.
- **AuthChallenge** (`auth_challenges`): pre-authentication state after the password step, used only
  for the code step. Hashed identifier, CSRF hash, attempts used, expiry, consumed time.
- **Session** (`sessions`): hashed identifier, level (enrollment-only or full), start, last activity, expiries,
  last reauthentication time, browser and system summary, source address, revoked time.
- **SecurityEvent** (`security_events`): append-only record. Type, time, outcome, related session, source address,
  browser summary, non-secret details.
- **Database roles**: migration (owns the schema), runtime (data access, append-only events),
  retention (deletes expired events only).

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: An enrolled owner signs in from the sign-in page to the Overview in under 30 seconds
  on a phone.
- **SC-002**: 100% of workspace pages and owner endpoints refuse access without a full session in
  the automated access test, which enumerates every route, including with an enrollment-only
  session.
- **SC-003**: A revoked, expired or replaced session, a spent challenge and a reused code are each
  refused on their next use in 100% of tests.
- **SC-004**: Concurrent redemption of one recovery code succeeds at most once in 100 repeated
  integration runs.
- **SC-005**: Zero secret values are found when the suite scans stored events, captured logs, URLs
  and response caches after exercising every event type.
- **SC-006**: 100% of forbidden actions in the privilege suite are refused for every role, on fresh
  and upgraded databases.
- **SC-007**: After the rate limit triggers, no attempt from that source is evaluated until the
  cooling period ends.
- **SC-008**: The Overview's state matches the table in FR-045 in 100% of healthy, degraded,
  unavailable and unknown test runs.
- **SC-009**: Automated accessibility checks report zero violations on every workspace page in both
  languages and palettes, and the manual keyboard and screen-reader pass is recorded.
- **SC-010**: Every workspace page renders without horizontal scrolling at 320 px, 768 px and
  1,280 px.

## Assumptions

- Implementation decisions follow NIST SP 800-63B (Revision 4) at Authenticator Assurance Level 2,
  OWASP ASVS 5.0 (authentication, session management, authorization, cryptography, logging) and
  the OWASP Authentication, Session Management, Multifactor Authentication, Password Storage, CSRF
  Prevention and Logging cheat sheets. The plan cites the relevant item for each decision.
- Cryptography uses established, maintained libraries for password hashing, TOTP, authenticated
  encryption and random generation. No custom cryptography.
- The 12-character minimum meets NIST guidance because a second factor is always required.
- Source address and browser summary are stored only for the owner's sessions and events, for
  180 days; the visitor analytics rule (never store addresses) is unchanged.
- The common-password list is a static file shipped with the backend, not an online lookup.
- No email address or outbound mail is needed.
- The workspace has its own route group, so public pages stay statically generated and keep their
  Lighthouse budgets.
- Owner endpoints follow the constitution's p95 < 200 ms target under the plan's workload;
  deliberately slow password hashing is excluded from that target and given its own.
- Carried forward unchanged: Feature 003 TC01–TC10, D4 and `SITE_URL`; 003A TC01–TC03; Feature 002
  T032; the manual screen-reader checks; deferred GitHub CI and branch protection, now merge gates
  for 004.

## Out of Scope

CMS, blog, media uploads, notification center, advanced analytics and Insights, activity tracker,
monetization, AI prompt management, multiple users or roles, passkeys, social or third-party
sign-in, email, and public deployment (Feature 010).
