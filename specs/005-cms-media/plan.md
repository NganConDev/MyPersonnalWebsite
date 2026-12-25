# Implementation Plan: Personal CMS, Media & Publishing

**Branch**: `feat/005-cms-media` | **Date**: 2026-12-24 | **Spec**: [spec.md](spec.md)

**Input**: The approved [spec.md](spec.md) and [design-proposal.md](design-proposal.md).

**Status**: Approved (delegated: owner's 2026-12-24 autonomous-mode authorization). Base is
`77a755c`; rebased onto the final verified 004 commit before implementation starts.

## Summary

Three Rust modules: `publishing` (shared state/visibility model, public views, scheduling job,
slug history), `media` (sniffed, size-limited, metadata-stripped uploads into a disk
`MediaStore`, WebP variants, hardened byte serving) and `portfolio` (profile, contact, social,
experience, education, skills, projects with case studies, résumés; owner CRUD, publish
validation, public read API, one-time import). The public 003 pages switch from repository files
to the public API with a 30-second data cache and keep their look, URLs, SEO and budgets. The
workspace gains Portfolio and Media sections built from shared admin components that 006, 007,
011 and 012 reuse. Decisions are in [research.md](research.md) R1–R15.

## Technical Context

**Language/Version**: Rust (pinned toolchain, edition 2024); TypeScript 5.9 strict on Node 24.

**Primary Dependencies**: Existing Axum 0.8 (+ `multipart` feature), SQLx 0.9 offline, utoipa 6,
Next.js 16.5, React 19.3. New crates: `image` (jpeg/png/webp only) and `lopdf` (R7). No new npm
packages.

**Storage**: PostgreSQL 18.7 — 2 enums, 15 tables, 10 views; enum values added to
`security_event_type`. A new Docker volume `media` mounted only in `api` ([data-model.md](data-model.md)).

**Testing**: Rust unit (validation, transitions, sniffing, ingest); Rust integration against real
PostgreSQL for every endpoint, including the publication-safety matrix (state × visibility ×
entity × public endpoint) and the refused-upload corpus; Playwright journeys per story, axe on
every new page, visual references for new workspace pages, and the existing public visual +
Lighthouse suites as the no-regression proof.

**Target Platform**: Linux containers (Compose) behind Caddy.

**Project Type**: Web monorepo (`apps/api`, `apps/web`, `packages/api-client`).

**Performance Goals**: JSON endpoints p95 < 200 ms; media bytes p95 < 200 ms; uploads p95 < 5 s
(declared long operation, 30 s timeout); workload R14. Public pages within 10% of 003 p95 (SC-007).

**Constraints**: No new service or datastore; SVG never accepted; no owner content in git; public
reads only through `public_*` views; works without JavaScript for forms; WCAG 2.2 AA from 320 px.

**Scale/Scope**: 1 owner; ≤ 100 items per portfolio type; ≤ 5,000 media assets; 10 workspace
screens.

## Constitution Check

*Pre-research: PASS. Post-design: PASS.*

| Principle | Assessment |
|---|---|
| I. Simplicity | Three modules named in the roadmap; one extension point (`MediaStore`) the roadmap foresaw. Two crates, justified in R7. No queue, cache or object store |
| II. Separation | Validation, publication rules and media processing are in Rust; Next renders and forwards. No DB access from web |
| III. Contracts | All endpoints in generated OpenAPI; client regenerated; SQLx offline metadata committed |
| IV. Security | Owner endpoints deny by default with 004 session + CSRF; public API read-only; content-sniffing, metadata stripping, SVG refusal, sandbox CSP on media; upload throttle; audit events with no content |
| V. Performance / a11y / SEO | p95 targets and workload declared (R14); keyset pagination; public pages stay server-rendered with metadata and sitemap; budgets re-run |
| VI. Testing | Integration tests on real PostgreSQL for every endpoint; Playwright per story |
| VII. Modules | `publishing` ← `media`, `portfolio`; one-way; migrations named per module; identity enum extended by an identity-named migration (R11) |
| VIII. Reproducible | Versioned migrations; `media` volume declared in compose; backup note added to the runbook |
| IX. Commits | Spec, design, plan, tasks committed separately; contract changes with their client |

No violations; Complexity Tracking is empty.

## Architecture

```text
Browser ─▶ Caddy ─┬─ /api/*            ─▶ api (Rust) ─▶ PostgreSQL (public_* views for public reads)
                  ├─ /media/* /files/* ─▶ api ─▶ MediaStore(Disk) on volume `media`
                  └─ /*                ─▶ web (Next.js) ─internal fetch (revalidate 30 s)─▶ api
api jobs: publishing::scheduler (20 s, advisory lock) · media::sweep (hourly)
operator: pnpm --filter web content:export → api portfolio import
```

**Backend** (`apps/api/src/features/`):

| Module | Files |
|---|---|
| `publishing/` | `model.rs` (State, Visibility, transitions), `validate.rs` (Problem list), `scheduler.rs`, `slugs.rs`, `mod.rs` (public interface) |
| `media/` | `store.rs` (trait + DiskStore), `sniff.rs`, `ingest.rs` (image/PDF), `routes.rs` (owner API), `serve.rs` (public bytes), `sweep.rs` |
| `portfolio/` | one file per entity group (`profile.rs`, `experience.rs`, `education.rs`, `skills.rs`, `projects.rs`, `resumes.rs`, `social.rs`), `public.rs` (view queries only), `usage.rs`, `import.rs`, `routes.rs` |

**Migrations**: `<ver>_publishing_types.sql`, `<ver>_media_assets.sql`,
`<ver>_portfolio_tables.sql`, `<ver>_portfolio_public_views.sql`,
`<ver>_identity_content_event_types.sql`.

**Frontend** (`apps/web/src/`):

| Path | Contents |
|---|---|
| `features/admin/` | Shared admin components from design-proposal: StatusBadge, PublishPanel, BilingualField, MediaPicker, DataTable, EmptyState, ValidationSummary, UnsavedGuard, ConflictBanner |
| `app/workspace/(shell)/portfolio/` | overview, `[type]` list, `[type]/[id]` editor, `profile`, `resume` |
| `app/workspace/(shell)/preview/[type]/[id]/` | shared preview route (design C12), reused by 006 with `type=post` |
| `app/workspace/(shell)/media/` | library, `[id]` detail; upload route handler (R13) |
| `features/portfolio/` | data source switched from `src/content` to the public API client; `next/image` loader (R9) |
| `scripts/content-export.ts` | export for the import (R10) |

## Delivery order (vertical slices)

1. Publishing core + migrations + safety matrix tests (US1).
2. Media ingest/serve + library UI (US3).
3. Portfolio owner API + editors (US2).
4. Public API + switch public pages + import (US4), proven by unchanged public visual/Lighthouse.
5. Audit events + activity filter (US5); polish, a11y, perf, gates.

## Security verification plan

- Matrix test: every `public_*` endpoint × every state/visibility × each entity → only
  published+public returned; 404 bodies identical for missing vs private.
- Upload corpus: SVG, SVG-with-PNG-name, HTML, JS, polyglot JPEG/HTML, PDF with `/JavaScript`,
  encrypted PDF, decompression bomb PNG, 8,001-px image, 10 MB + 1 byte, truncated JPEG → all
  refused, events written, nothing left on disk.
- Metadata: JPEG with GPS/EXIF and PDF with Author/Producer → stripped (assert absence).
- Headers on every media response (nosniff, sandbox CSP, CORP, disposition).
- Owner endpoints: no session → 401; no CSRF → 403; reach-through test that public handlers never
  name base tables.
- Security agent review of the diff before acceptance (ASVS V5 input, V12 files, V13 API).

## Project Structure

### Documentation (this feature)

```text
specs/005-cms-media/
├── spec.md  design-proposal.md  plan.md  research.md  data-model.md  quickstart.md
├── contracts/ (cms-api.md, cli.md)
├── checklists/requirements.md
└── tasks.md
```

## Complexity Tracking

Empty — no constitutional violations.
