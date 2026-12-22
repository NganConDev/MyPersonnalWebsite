# Feature Specification: Platform Foundation

**Feature Branch**: `001-platform-foundation`

**Created**: 2026-12-18

**Status**: Approved, implemented; acceptance open

**Approval record**: The owner approved this specification (with clarification decisions Q1 and
Q2), then the plan, then the tasks for implementation, in the 2026-12-18 working session. The
tasks were checked with `/speckit-analyze` before implementation, and its findings were resolved
in `8341e3e`. Outstanding acceptance: see the "Outstanding Acceptance" section of
[tasks.md](tasks.md) and [acceptance.md](acceptance.md).

**Input**: User description: "Platform Foundation: monorepo structure; frontend and backend
applications; database and migrations; REST API with generated contract and client; local
container orchestration; reverse proxy; environment configuration; health and readiness
endpoints; CI; logging and error-handling conventions; development and production build
workflows; baseline unit, integration and smoke tests. Out of scope: authentication, CMS, blog,
AI or any other product feature."

> **Context**: the technology stack is fixed by the constitution
> (`.specify/memory/constitution.md`, "Architecture & Technology Constraints") and is not
> restated here. In this spec the "user" is the owner acting as developer and operator. Product
> users are served by later features.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - One-command local environment (Priority: P1)

From a fresh clone, the owner runs one documented command. The full stack starts locally: the
web app, the API, the database and the reverse proxy. The owner can then open the web app and
see that it is talking to the API, and that the API is talking to the database.

**Why this priority**: every later feature is built and verified on this environment.

**Independent Test**: on a machine with only the documented prerequisites, clone the repo, run
the command, and load the web app and the API status endpoints through the proxy.

**Acceptance Scenarios**:

1. **Given** a fresh clone and the documented prerequisites, **When** the owner runs the
   documented start command, **Then** all services report healthy without manual steps.
2. **Given** the stack is running, **When** the owner opens the web app through the proxy,
   **Then** a placeholder page loads and shows the API's readiness status, fetched through the
   generated client.
3. **Given** the stack is running, **When** the database is stopped, **Then** API readiness
   reports not-ready, liveness still reports alive, and the placeholder page shows a degraded
   state instead of crashing.
4. **Given** pending migrations exist, **When** the stack starts, **Then** migrations are applied
   once, in order, before the API reports ready.

   > **Amended 2026-12-22 by Feature 004** (research R10, R17): migrations are applied by a
   > one-shot `api migrate` step that connects as the schema-owning migrator role, and the API
   > starts only after it succeeds. The API itself runs as a runtime role with no DDL. `make up`
   > is still the single command. Readiness compares the applied migrations with the binary and
   > reports `ok`, `pending`, `failed` or `incompatible`.

---

### User Story 2 - Contract-first API with generated client (Priority: P1)

When the owner adds or changes an API endpoint, the machine-readable contract is regenerated
from the backend's types. The frontend client is regenerated from the contract. Any drift
between code, contract and client is caught automatically.

**Why this priority**: the constitution makes the generated contract the only coupling between
frontend and backend (Principles II and III).

**Independent Test**: change a response field in the status endpoint without regenerating
anything, then run the verification command. It must fail and name the stale artifact.

**Acceptance Scenarios**:

1. **Given** the backend's health and readiness endpoints, **When** the contract is generated,
   **Then** it describes both endpoints and the standard error format.
2. **Given** a backend change that alters the contract, **When** the drift check runs without
   regeneration, **Then** it fails and identifies the stale contract or client.
3. **Given** the generated client, **When** frontend code reads an API response, **Then** it uses
   only generated types. A hand-declared API type fails review and lint checks.

---

### User Story 3 - Automated quality gates in CI (Priority: P1)

Every push and pull request runs the quality gates the constitution requires. Frontend and
backend run as separate jobs, and a change cannot merge into `main` unless all gates pass.

**Why this priority**: as a solo developer, CI is the owner's only reviewer (Principle VI).

**Independent Test**: open a pull request containing a deliberate lint error, a failing test,
a stale contract and a fake secret. Each must fail its own gate.

**Acceptance Scenarios**:

1. **Given** a pull request, **When** CI runs, **Then** these gates run and report separately:
   format, lint, type check, backend unit and integration tests (against a real database), the
   query-metadata check, the contract/client drift check, the dependency audit, the secret
   scan, the frontend tests and the end-to-end smoke test.
2. **Given** a change that touches only the frontend, **When** CI runs, **Then** the backend build
   jobs may be skipped, but the contract drift and smoke gates still run.
3. **Given** a backend build in CI or in a container image, **When** it compiles, **Then** no live
   database is needed (offline query metadata).
4. **Given** any gate fails, **When** the owner views the pull request, **Then** merging is
   blocked.

---

### User Story 4 - Production-like build and run (Priority: P2)

The owner builds production artifacts for the frontend and the backend separately. They run
them behind the reverse proxy with production settings: HTTPS-only, security headers, no
development tooling and configuration from the environment only.

**Why this priority**: it proves the deployment shape before any feature depends on it. It
comes after P1 because nothing is deployed yet.

**Independent Test**: build both production images, run the production-mode stack locally, and
check the response headers, health endpoints and smoke test.

**Acceptance Scenarios**:

1. **Given** production-mode configuration, **When** the stack runs, **Then** the proxy redirects
   HTTP to HTTPS and sets every security header that Principle IV requires.
2. **Given** a required environment variable is missing, **When** a service starts, **Then** it
   exits immediately with an error naming the missing variable, without printing any secret
   value.
3. **Given** the production images, **When** they are inspected, **Then** they hold no source-only
   tooling, development dependencies or secrets.

---

### User Story 5 - Consistent logging and errors (Priority: P2)

Every API request produces structured logs with a correlation ID. Every error response uses one
documented format. This lets the owner trace a failure from the browser to the database.

**Why this priority**: future features inherit these conventions, so changing them later costs
more.

**Independent Test**: send a request that fails validation and one that hits an internal error.
Check the response bodies and the matching log lines.

**Acceptance Scenarios**:

1. **Given** any API request, **When** it completes, **Then** one structured log line records the
   method, route, status, duration and request ID, and the response carries the same request
   ID.
2. **Given** an internal error, **When** the API responds, **Then** the client receives the
   standard error format with a generic message and the request ID. The log records the cause
   without secrets or personal data.
3. **Given** an unknown route, **When** it is requested, **Then** the API returns the standard
   error format with a not-found status.

### Edge Cases

- The database is unreachable when the API starts: the API starts, liveness reports alive,
  readiness reports not-ready, and the API reconnects when the database returns.
- A migration fails partway through: the API does not report ready, the failure is logged, and
  the database is not left half-migrated.
- The required ports are already in use locally: the start command fails with a clear message.
- The frontend cannot reach the API: the placeholder page shows a degraded state instead of an
  unhandled error.
- Generated artifacts (contract, client, query metadata) are edited by hand: the drift checks
  fail.
- A secret is accidentally committed: the CI secret scan fails the pull request.

## Clarifications

### Session 2026-12-18

- Q: Set up locale routing in foundation? → A: No. It is deferred to the first public-site feature.
- Q: Should CI publish production images? → A: No. CI builds and tests them only, with no registry.

## Requirements *(mandatory)*

### Functional Requirements

**Repository and builds**

- **FR-001**: The repository MUST be a single monorepo. The frontend app, the backend app, the
  generated API client and the infrastructure configuration MUST each live in their own clearly
  named top-level location.
- **FR-002**: The frontend and the backend MUST each have their own build, test and container
  image, which can be built and released independently. Their only coupling is the generated
  contract.
- **FR-003**: Toolchain versions, dependency lockfiles and base image tags MUST be pinned.
- **FR-004**: The repository MUST document every development and production workflow (start,
  stop, test, regenerate, migrate, build) as named commands in one place.

**Backend, database and API**

- **FR-005**: The backend MUST expose a liveness endpoint (the process is up) that does not
  depend on the database, and a readiness endpoint that reports not-ready while the database is
  unreachable or migrations are pending.
- **FR-006**: Schema changes MUST be applied through versioned, ordered migrations. Foundation
  ships the migration mechanism and at most one baseline migration; it creates no product
  tables.
- **FR-007**: The backend MUST compile without a live database by using committed offline query
  metadata. CI MUST verify that this metadata is current.
- **FR-008**: All endpoints MUST live under a versioned API path prefix and MUST be described in
  a machine-readable contract generated from backend types. The contract is committed to the
  repository.
- **FR-009**: The frontend API client and its types MUST be generated from the contract. Only a
  thin hand-written wrapper is allowed (base URL, error mapping), and it MUST NOT redeclare API
  types.
- **FR-010**: All API error responses MUST use one documented error format containing a stable
  machine-readable code, a human-readable message and the request ID.

**Frontend**

- **FR-011**: The frontend MUST provide one non-product placeholder page that shows the API's
  readiness status, fetched through the generated client, and handles an unavailable API
  gracefully. Internationalization (English/Vietnamese locale routing, `lang`/`hreflang`) is
  deferred to the first public-site feature (decision 2026-12-18). The placeholder is **not a
  public route**: it is marked `noindex`, it is never deployed publicly (deployment is out of
  scope), and the first public-site feature MUST replace it before any public deployment, so
  constitution Principle V budgets apply from that feature onward.

**Infrastructure and configuration**

- **FR-012**: One documented command MUST start the full local stack (frontend, backend,
  database, proxy) from a fresh clone. Each service MUST declare a health check, and services
  MUST start in dependency order.
- **FR-013**: The reverse proxy MUST route frontend and API traffic under a single origin. In
  production mode it MUST serve HTTPS only and set every security header that Principle IV
  requires.
- **FR-014**: All configuration MUST come from environment variables. An example file MUST list
  every variable without real values. Services MUST validate configuration at startup and fail
  fast with a clear message that never includes secret values.

**Observability**

- **FR-015**: The backend MUST emit structured logs (machine-parseable in production, readable
  in development). The log level is configurable, and every request gets a request ID that is
  propagated to the response.
- **FR-016**: Logs MUST NOT contain secrets, credentials or request bodies by default.

**CI and testing**

- **FR-017**: CI MUST run on every push and pull request, with separate frontend and backend
  jobs, and MUST enforce every quality gate listed in the constitution's Development Workflow
  section.
- **FR-018**: The baseline test suite MUST include:
  - at least one backend unit test;
  - backend integration tests for the liveness and readiness endpoints, the error format and
    migrations, run against a real database;
  - one frontend unit test;
  - one end-to-end smoke test that loads the placeholder page through the proxy and confirms the
    readiness status.
- **FR-019**: CI MUST build both production images and run the smoke test against them.
  CI MUST NOT publish images to any registry until a hosting decision is approved (decision
  2026-12-18).

**Scope guard**

- **FR-020**: Foundation MUST NOT include authentication, sessions, a content management system,
  a blog, AI features, product pages or product data models.

### Key Entities

- **Health status**: liveness (alive) and readiness (ready or not-ready, with the state of each
  dependency, such as the database and migrations), plus the service version.
- **Error response**: code, message and request ID, with optional field-level details for
  validation errors.
- **API contract**: the versioned, machine-readable description of all endpoints and schemas,
  from which the client is generated.
- **Environment configuration**: the named variables each service needs, with required or
  optional status and default values for non-secret settings.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: From a fresh clone, the owner reaches a running, healthy local stack with one
  command and no undocumented steps in under 10 minutes on first run and under 2 minutes on
  later runs.
- **SC-002**: 100% of the deliberate-fault scenarios fail CI at their intended gate: stale
  contract, stale query metadata, lint error, failing test, committed fake secret, vulnerable
  dependency.
- **SC-003**: A CI run for a typical pull request finishes in under 15 minutes.
- **SC-004**: Status endpoints respond in p95 < 50 ms on the documented local workload (single
  client, warm stack).
- **SC-005**: When the database goes down, readiness reflects it within 10 seconds. Recovery is
  reflected within 10 seconds of the database returning, without restarting the API.
- **SC-006**: Production mode scores an A or better on a standard security-header check, and
  serves no plain-HTTP content.
- **SC-007**: Every API error observed in the tests conforms to the documented error format, and
  every request ID in a response can be found in the logs.

## Assumptions

- The owner is the only developer and operator. Running the stack needs only Docker, Git and
  `make`. Development tasks (tests, contract regeneration) also need the pinned Rust and Node
  toolchains (see quickstart prerequisites).
- Internationalization and image publishing are deferred (see FR-011 and FR-019).
- Choosing a hosting provider and deploying are out of scope. Production mode is verified
  locally and in CI.
- Local development uses the proxy with locally trusted or self-signed TLS. Production TLS
  certificates are obtained automatically by the proxy once a domain exists.
- The OpenAPI contract is generated from backend code (code-first), as the constitution
  requires.
- The placeholder page is temporary and non-product. The first public-site feature replaces it
  and follows Impeccable's design direction.
- The exact directory layout, package manager and library choices are decided in `plan.md`,
  within the constitution's constraints.
- Branch protection on `main`, which requires CI to pass, is configured manually in GitHub
  settings and documented.
