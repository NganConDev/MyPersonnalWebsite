# Personal Engineering Platform Constitution

## Core Principles

### I. Simplicity & Maintainability

- The system MUST stay a modular monolith: one Rust API, one Next.js app and one PostgreSQL
  database. New services, queues, caches or brokers MUST NOT be added without a written
  justification in the feature's `plan.md` Complexity Tracking table, showing why the simpler
  option fails a measured requirement.
- A new dependency (crate or npm package) MUST be justified in the plan. Before it is added,
  check the standard library, the framework and dependencies the project already uses.
- Code MUST solve today's specified requirement. Speculative abstractions, plugin systems and
  configuration for unrequested cases are prohibited (YAGNI).
- Product features MUST NOT be assumed. Only features with an approved Spec Kit specification
  may be planned or built.

Rationale: a solo developer can only maintain what they can hold in their head.

### II. Strict Frontend/Backend Separation

- The Rust backend is the single source of truth for business logic, authorization and data.
  The frontend MUST NOT hold business rules that the backend does not also enforce.
- The frontend MUST NOT connect to PostgreSQL directly and MUST NOT import backend code. It talks
  to the backend only through the documented REST API.
- Next.js server features MAY be used for rendering, SEO and thin request forwarding. They MUST
  NOT duplicate backend domain logic or persistence.
- Next.js and Rust MUST keep separate build and deployment boundaries within the monorepo:
  - separate Dockerfiles and images;
  - separate CI jobs;
  - independent build, test and release.
  The OpenAPI contract is their only coupling.

Rationale: keeping the two apart lets the backend showcase engineering work on its own terms,
and keeps each side replaceable.

### III. Type Safety & Explicit API Contracts

- Every HTTP endpoint MUST be described in an OpenAPI 3.x document that is generated from Rust
  types and committed to the repository. The generated document is the contract.
- Frontend API types and the client MUST be generated from that document. Thin frontend
  wrappers (base URL, credentials, error mapping, caching) are allowed, but they MUST use the
  generated types and MUST NOT redefine or re-declare API shapes.
- CI MUST fail if the committed OpenAPI document or the generated client is out of date with
  the code.
- TypeScript MUST run in `strict` mode. `any`, `@ts-ignore` and non-null assertions require an
  inline justification comment.
- Rust MUST pass `clippy -D warnings`. Fallible operations return `Result`, and
  `unwrap`/`expect` are banned outside tests and startup code where failing fast is intended.
- Queries MUST use SQLx compile-time checked macros in offline mode:
  - `.sqlx/` query metadata is committed.
  - Builds (local images, CI, production) MUST compile with `SQLX_OFFLINE=true` and MUST NOT
    need a live database.
  - CI MUST verify the metadata is current with `cargo sqlx prepare --check`, run against its
    own ephemeral database.
- Breaking API changes MUST be versioned (`/api/v{n}`) or land in one atomic change that updates
  the contract, the generated client and every caller.

Rationale: types and contracts stop errors at compile time instead of in production.

### IV. Security & Privacy by Design (NON-NEGOTIABLE)

- Credentials, tokens and keys MUST NOT appear in source code, commits, logs, test fixtures or
  client bundles. Secrets come only from environment variables or a secret store, and
  `.env.example` documents names without values. CI MUST run secret scanning.
- Any authenticated surface, once approved by a spec, MUST:
  - enforce authentication and authorization on the backend, denying by default;
  - use cookies that are `HttpOnly` and `Secure` in production, with a `SameSite` policy chosen
    per cookie purpose (`Strict` or `Lax`, never `None` without a documented need);
  - enforce idle and absolute session expiry;
  - support server-side session revocation;
  - protect state-changing requests against CSRF;
  - rate-limit authentication endpoints.
- All input MUST be validated at the API boundary. SQL MUST be parameterized, and string
  concatenation in queries is prohibited.
- In production, Caddy MUST serve HTTPS only and set these security headers: HSTS, a
  Content-Security-Policy, `X-Content-Type-Options: nosniff`, `Referrer-Policy`, a frame-ancestors
  restriction and `Permissions-Policy`.
- Collect only the personal data that is needed. Logs MUST NOT contain secrets, tokens or
  personal content.
- Dependencies MUST be audited in CI (`cargo deny` or `cargo audit`, and `npm audit` or an
  equivalent). Known high or critical vulnerabilities block merges.

Rationale: one leak would undermine the trust the platform is meant to build.

### V. Performance, Accessibility, SEO & Responsiveness

- Public pages MUST meet these budgets on mobile in Lighthouse (lab): Performance ≥ 90,
  Accessibility ≥ 95, SEO ≥ 95, Best Practices ≥ 95. They MUST also stay in the "good" range of
  Core Web Vitals: LCP ≤ 2.5 s, CLS ≤ 0.1, INP ≤ 200 ms.
- API latency targets are p95 values measured under a workload documented in the feature's
  `plan.md` (request mix, concurrency, data volume):
  - Standard request/response endpoints MUST meet p95 < 200 ms.
  - Long-running operations (for example imports or batch jobs) and calls to external
    integrations are excluded from that target. Each MUST declare its own target and its timeout
    behavior in its plan.
- Unbounded queries and N+1 patterns are prohibited, and list endpoints MUST paginate.
- The public site MUST conform to WCAG 2.2 AA:
  - Automated checks (axe) MUST pass.
  - Criteria that automation cannot establish MUST be verified manually, and the results MUST be
    recorded with the feature. These include keyboard-only navigation, focus order and
    visibility, screen-reader output for key journeys, meaningful alt text, reflow at 320 px and
    `prefers-reduced-motion`.
- Public content MUST be server-rendered or statically generated, with per-page metadata,
  canonical URLs, Open Graph tags, `sitemap.xml` and `robots.txt`.
- Public routes MUST support English and Vietnamese, with correct `lang` and `hreflang`, as
  defined in `PRODUCT.md`.
- Layouts MUST work from 320 px wide to large desktop screens without horizontal scrolling.

Rationale: clients judge the owner by the quality of the site itself.

### VI. Automated Testing & Evidence-Based Verification

- Every feature MUST ship with automated tests covering the acceptance scenarios in its
  `spec.md`:
  - Rust unit tests for domain logic.
  - Rust integration tests for every endpoint, run against a real PostgreSQL database. Mocking
    the database in integration tests is prohibited.
  - Playwright tests for each user story's primary journey.
- Defects:
  - A reproducible logic defect MUST get a regression test that fails before the fix and passes
    after it.
  - A visual-only defect MAY instead be verified by documented evidence: before and after
    screenshots at the affected widths, recorded with the fix.
- No task, feature or PR may be declared complete without evidence: the commands that were run
  and their passing output. "Should work" is not evidence.
- UI changes MUST be verified in a real browser at mobile and desktop widths.

Rationale: a solo developer has no reviewer to catch regressions, so tests and recorded
evidence take that role.

### VII. Modular, Feature-Based Architecture

- Code MUST be organized by feature module, named after its Spec Kit feature, not by technical
  layer. This applies to the backend and the frontend.
- Each backend module owns its routes, handlers, domain types, queries and migrations. It
  exposes a narrow public interface, and other modules MUST NOT reach into its internals or
  tables.
- Shared code lives in explicit shared modules, and only once a second feature needs it.
- Dependencies between modules MUST be one-way and free of cycles. A module boundary MUST be
  drawn so the module could be extracted later, without extracting it now.

Rationale: feature modules keep the monolith easy to navigate, and leave a clean path to split
it if growth ever demands it.

### VIII. Reproducible Environments

- One documented command MUST bring up the full local stack from a fresh clone, with no
  undocumented manual steps.
- Toolchains MUST be pinned: `rust-toolchain.toml`, the Node version, one package manager with a
  committed lockfile, `Cargo.lock`, and container image tags.
- Builds MUST be hermetic with respect to the database (see SQLx offline mode, Principle III).
- Schema changes MUST go through versioned SQLx migrations. Manual schema edits are prohibited.
- CI uses the same pinned toolchains as local development. Production images are built by CI,
  not on a developer machine.
- Configuration MUST differ between environments only through environment variables.

Rationale: if the build cannot be reproduced, neither can the verification evidence.

### IX. Small, Atomic Commits

- Each commit MUST make one logical change, leave the build and tests passing, and use
  Conventional Commits.
- Specs, plans and tasks are committed separately from implementation. A contract change and
  the client regenerated from it are committed together.
- Feature work happens on a branch named for its Spec Kit feature and merges to `main` only
  after CI passes. `main` MUST always be deployable.
- Generated artifacts (the OpenAPI document, the API client, `.sqlx/` metadata) are committed
  with the change that produced them. Build outputs and secrets are never committed.

Rationale: small commits make bisecting, reverting and reviewing easy.

### X. Token-Efficient AI-Assisted Development

- AI agents MUST load only the context the current task needs: the active feature's Spec Kit
  artifacts, the files being changed and the skill that owns the step. Reading unrelated skill
  files or whole directories is prohibited.
- Each fact has one canonical home. Other documents link to it instead of copying it.
- Agents MUST prefer targeted search and partial reads, and SHOULD batch independent
  operations.
- AI output is held to the same gates as human code (Principles III, IV and VI).

Rationale: context is a finite budget. Spending it on noise lowers quality and raises cost.

## Architecture & Technology Constraints

**Fixed stack**:
- Frontend: Next.js, TypeScript and Tailwind CSS.
- Backend: Rust, Axum, Tokio and SQLx.
- Database: PostgreSQL.
- API: REST with OpenAPI 3.x.
- Infrastructure: Docker, Caddy and GitHub Actions.
- Testing: Cargo test and Playwright.

Changing any fixed item requires a MINOR amendment.

**Prohibited unless justified by an amendment**: microservices, GraphQL, an ORM on top of SQLx,
a second datastore, message brokers and Kubernetes.

**Monorepo boundaries**: the frontend app, the backend app, the generated API client and the
infrastructure configuration each live in their own top-level location. Each app has its own
toolchain, Dockerfile and CI job. The exact layout is defined in the platform foundation feature
plan.

**Product context**: `PRODUCT.md` is the canonical record of users, purpose and approved scope.
Specs reference it and do not restate it.

## Development Workflow & Skill Orchestration

Spec Kit is the single source of truth for specifications, plans and tasks. No other tool
creates or keeps competing versions of these artifacts.

| Concern | Owner | Canonical artifacts |
|---|---|---|
| Requirements, specifications, plans, tasks | Spec Kit | `specs/<feature>/` |
| Product truth | Impeccable (`init`) | `PRODUCT.md` |
| Visual direction, UI/UX quality | Impeccable | `DESIGN.md`, `.impeccable/` |
| Implementation, debugging, verification discipline | Superpowers | Code and tests only |
| Frontend engineering practices | Vercel skills | Code in the frontend app |
| Browser behavior verification | Agent Browser | Evidence attached to tasks or PRs |

**Rules:**
- Superpowers brainstorming and plan-writing MUST NOT produce spec or plan files for work that
  Spec Kit covers. They execute from `tasks.md`.
- Impeccable design briefs cover only the visual and UX layer, and link to the feature spec for
  requirements.
- Skills are invoked only when their step is active (Principle X).

**Feature lifecycle**: `/speckit-specify` → `/speckit-clarify` (when ambiguous) →
`/speckit-plan` (includes the Constitution Check) → `/speckit-tasks` → `/speckit-analyze` →
implementation (Superpowers TDD and verification) → browser verification → merge.

**Quality gates (CI, all required to merge)**:
- format checks;
- lint (`clippy -D warnings`, ESLint);
- type check;
- `cargo test`, including integration tests against PostgreSQL;
- `cargo sqlx prepare --check`;
- Playwright and axe tests;
- the OpenAPI/client drift check;
- dependency audit;
- secret scan.

## Governance

- This constitution supersedes conflicting practices, templates and skill defaults.
- Every `plan.md` MUST pass the Constitution Check before research and again after design. Any
  violation MUST be recorded in Complexity Tracking with a justification and the rejected
  simpler option, or the plan is not approved.
- Amendments are made with `/speckit-constitution`, approved by the owner and committed on their
  own.
- Versioning follows semantic versioning:
  - MAJOR: a principle is removed or redefined incompatibly.
  - MINOR: a principle or section is added, or a fixed stack item changes.
  - PATCH: clarifications and wording changes.
- Compliance is reviewed at every `/speckit-analyze` run and before every merge to `main`.

**Version**: 1.0.0 | **Ratified**: 2026-12-18 | **Last Amended**: 2026-12-18
