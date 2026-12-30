# Feature Specification: Personal CMS, Media & Publishing

**Feature Branch**: `feat/005-cms-media` (local, from `feat/004-auth-workspace` at `77a755c`; rebased
onto the final verified 004 checkpoint before implementation)

**Created**: 2026-12-24

**Status**: Approved (delegated: owner's 2026-12-24 autonomous-mode authorization; recorded for the
owner's review at the 005 checkpoint)

**Input**: User description: "Feature 005 — Personal CMS, Media & Publishing. The owner manages
profile, experience, education, skills, projects (case studies) and résumé, plus media, from the
private workspace. Shared publishing states and visibility, enforced so the public site only ever
sees published, public content. Bilingual fields. Safe media handling. Portfolio content moves from
repository files into the CMS without changing the public site."

Product context is in [`PRODUCT.md`](../../PRODUCT.md); sequence, sitemap, module map and the
media and publication-safety directions are in [`docs/roadmap.md`](../../docs/roadmap.md) §2–§4.
The visual and UX layer is in [`design-proposal.md`](design-proposal.md).

## Clarifications

### Session 2026-12-24 (decided under delegated authority; owner may revise at the checkpoint)

- Q: Which content moves into the CMS? → A: Everything in the 003 content model: profile, contact
  channel, social profiles, experience, education, skill groups, projects with case studies,
  résumé files and the images they reference.
- Q: What does "approved" in 003 map to? → A: An item 003 treats as verified and approved becomes
  **published, public**. Every other imported item becomes **draft, private**. Fixtures are never
  imported.
- Q: Scheduling granularity? → A: Minute precision, stored in UTC, shown in the owner's validated
  time zone (as in 004). Due items publish within 1 minute of their time.
- Q: Media limits? → A: Images JPEG, PNG, WebP up to 10 MB and 8,000 px on the long edge; documents
  (résumé) PDF up to 10 MB. SVG, HTML, scripts and every other type are refused.
- Q: Who can see drafts on the public site? → A: Nobody, including the signed-in owner. The owner
  previews drafts inside the workspace only.
- Q: Does the workspace become bilingual? → A: The workspace UI keeps 004's languages; every
  content field the owner edits has an English and a Vietnamese value side by side.

### Session 2026-12-24 (gaps found by the design review; delegated)

- Unpublish → the item returns to **draft**; its visibility is kept.
- Visibility is independent of state. **Published + private** hides a published item from the site
  without losing its published date (a quick "take down"). A scheduled item publishes with the
  visibility it has at that moment; the publish panel defaults visibility to public.
- **Singletons** (profile, contact channel) can be published and unpublished only — never archived
  or deleted.
- **Units of publication**: profile, contact channel, each social profile, experience, education
  entry, **skill group** (its skills follow it), **project** (its links and case study follow it),
  each résumé (one per language, no "omitted language"), and each media asset.
- **Publishing with draft images**: publishing an item MAY also publish the draft images it uses
  (offered, on by default); those images pass the same validation.
- **Replace file** keeps the media item's identity, alt text, caption, rights and usages; the public
  URL changes (it contains the content hash), so caches never serve the old file.
- **A scheduled item that fails validation** at its time returns to draft, is flagged "needs
  attention" with the problems, and the failure is audited; the owner sees it on the Portfolio
  overview and the workspace Overview.
- **Import problems** are stored on the item as the same "needs attention" list, cleared by the next
  successful publish; the operator command prints the summary (no workspace page).
- **Audit events** store the action, item type, identifier and slug (if any) — never titles or text.
  The activity view looks up the current title when shown; a deleted item shows as
  "Deleted <type>" with its slug.
- **Slugs** are shared by both languages.
- **Delete** applies to drafts and archived items only, and never to singletons.
- **Media**: the rights note is required at upload; caption and alt text are bilingual.
- **Field limits** are listed in [data-model.md](data-model.md); the editor shows remaining characters.

## User Scenarios & Testing *(mandatory)*

### User Story 1 — Publish safety for every publishable item (Priority: P1)

Every item the owner can publish has a **state** (draft, scheduled, published, archived) and a
**visibility** (private, public). The public site shows an item only when it is published and
public, and when every item it depends on (for example, an image) is also publishable.

**Why this priority**: This is the guarantee that private drafts never leak. Every later feature
(006 Blog, 007 Library, 006A Notifications) builds on it.

**Independent Test**: Create one item in each state and visibility combination; request each one's
public URL and the public listing; only the published + public item appears, the rest return
"not found".

**Acceptance Scenarios**:

1. **Given** a project in draft, **When** anyone requests its public URL, **Then** the response is
   "not found" (never "forbidden") and the project is absent from listings, the sitemap and search
   metadata.
2. **Given** a published project whose visibility is changed to private, **When** the public page
   is requested again, **Then** it is "not found" within 1 minute, including any cached copy.
3. **Given** an item scheduled for a future time, **When** that time passes, **Then** it becomes
   published without owner action and appears publicly within 1 minute.
4. **Given** an archived item, **When** the public URL is requested, **Then** it is "not found";
   the owner can restore it to draft.
5. **Given** a published project that references a draft image, **When** the project page renders,
   **Then** the image is omitted (or the page shows the project without it), and the draft image's
   URL is "not found".

---

### User Story 2 — Manage the portfolio from the workspace (Priority: P1)

The owner opens **Portfolio** in the workspace and edits profile, contact and social links,
experience, education, skill groups and projects (with case studies), each with English and
Vietnamese text side by side, saves drafts, previews them, and publishes.

**Why this priority**: The core value of the CMS: the owner keeps the portfolio current without a
code change or deployment.

**Independent Test**: Sign in, create a project with both languages, preview it, publish it, and see
it on `/en/projects/<slug>` and `/vi/projects/<slug>` with the 003 layout.

**Acceptance Scenarios**:

1. **Given** the owner is signed in, **When** they create an experience entry with English text
   only and try to publish it, **Then** publishing is refused with a clear message naming the
   missing Vietnamese fields, unless the owner marks the item "omitted in Vietnamese".
2. **Given** a project, **When** the owner reorders projects or sets up to three featured projects,
   **Then** the public Home and Projects pages follow that order.
3. **Given** two browser tabs editing the same item, **When** the second saves after the first,
   **Then** the second save is refused with "changed elsewhere" and the owner can reload — no
   silent overwrite.
4. **Given** a slug change on a published project, **When** the old URL is requested, **Then** it
   permanently redirects to the new one.
5. **Given** unsaved edits, **When** the owner navigates away, **Then** they are warned.
6. **Given** a draft, **When** the owner opens Preview, **Then** they see it rendered with the
   public layout, inside the workspace, marked "Preview — not public", and the preview is never
   indexable or cacheable.
7. **Given** a project result claim, **When** it has no evidence link, **Then** it cannot be
   published (the 003 rule that public claims are evidenced is kept).

---

### User Story 3 — Upload and manage media safely (Priority: P1)

The owner uploads images and the résumé PDF in **Media**, adds alt text in both languages, sees
where each file is used, and replaces or deletes it.

**Why this priority**: Projects, the profile portrait and the résumé all need files; unsafe upload
handling is the largest new attack surface in this feature.

**Independent Test**: Upload a JPEG with location metadata, a PNG, a PDF, an SVG and a renamed HTML
file; the first three are accepted (the JPEG's metadata is gone), the last two are refused with a
reason.

**Acceptance Scenarios**:

1. **Given** an upload, **When** its real content type (not its name or declared type) is not an
   allowed image or PDF, **Then** it is refused and a security event is recorded.
2. **Given** a JPEG with camera and GPS metadata, **When** it is uploaded, **Then** the stored and
   served file contains no such metadata.
3. **Given** a published image, **When** anyone downloads it, **Then** it is served from the site's
   own origin with headers that stop browsers from sniffing or running it, and PDFs download with
   their file name.
4. **Given** an image used by a published project, **When** the owner tries to delete it, **Then**
   deletion is refused with the list of places using it; unused files can be deleted.
5. **Given** an image without alt text in both languages and not marked decorative, **When** an item
   using it is published, **Then** publishing is refused naming the image.
6. **Given** a file over the limit, **When** it is uploaded, **Then** it is refused before it is
   stored, with the limit shown.
7. **Given** a new résumé PDF for one language, **When** it is published, **Then** the public
   résumé link serves it, the file name and size shown are correct, and its document metadata
   (author, software) has been removed.

---

### User Story 4 — Move existing portfolio content into the CMS (Priority: P2)

The operator runs a one-time import that copies the 003 portfolio content (published content and
the owner's local drafts, never fixtures) into the CMS. The public site then reads from the CMS and
looks the same.

**Why this priority**: Required so the CMS becomes the single source of truth, but it only runs once.

**Independent Test**: Run the import twice on a copy of the content; the second run changes
nothing; compare public pages before and after: same text, links, order, images and metadata.

**Acceptance Scenarios**:

1. **Given** content files with verified and draft items, **When** the import runs, **Then**
   verified items become published + public, drafts become draft + private, and a summary lists
   counts per type.
2. **Given** the import already ran, **When** it runs again, **Then** nothing is duplicated or
   overwritten, and items the owner edited since are untouched.
3. **Given** the import, **When** it runs, **Then** the source files are not modified or deleted.
4. **Given** an item that fails validation, **When** the import runs, **Then** it is imported as a
   draft with the problem listed, and the import continues.
5. **Given** the CMS has content, **When** the public pages are compared with the 003 version,
   **Then** URLs, layout, structured data, sitemap entries and the Lighthouse budgets are unchanged.

---

### User Story 5 — Publishing activity is audited (Priority: P3)

Every publish, unpublish, schedule, archive, delete and upload is recorded in 004's audit log with
the item and the time, and appears in the workspace's security activity view.

**Why this priority**: Accountability and incident review; uses the existing audit trail.

**Independent Test**: Publish then archive a project; both events appear in the activity view with
the item's current title (looked up when shown; events themselves store no titles).

**Acceptance Scenarios**:

1. **Given** any state change, **When** it happens, **Then** an append-only audit event records the
   action, item type, item identifier and time — never file contents or full text.
2. **Given** a refused upload, **When** it happens, **Then** a security event records the reason and
   size, not the file.

### Edge Cases

- Scheduling a time in the past publishes immediately (after confirmation).
- A scheduled item that is edited stays scheduled; an item unpublished while scheduled is cancelled.
- The import meets a slug that already exists → the existing item wins; the import item is
  reported, not overwritten.
- An upload is interrupted → no partial file or orphan record remains.
- Disk is full or the media volume is unavailable → the upload fails with a clear message; public
  pages still render text, and missing images are omitted rather than broken.
- Two featured positions collide → the latest save is refused with the conflict named.
- Deleting a skill referenced by an experience or project → refused, with the references listed.
- A Vietnamese value is present but English is omitted → allowed only when English is explicitly
  marked omitted; the public English page then hides the item (003 behaviour).
- Very long text → field limits enforced with remaining-character counts.
- Pasted rich text or HTML in a text field → stored as plain text (projects' case-study paragraphs
  allow the same limited formatting 003 renders, no raw HTML).
- The CMS API is unreachable while rendering a public page → the page shows the same accessible
  error state 003 uses for missing content, never stale private data.

## Requirements *(mandatory)*

### Functional Requirements

**Publishing (shared by every publishable item in this and later features)**

- **FR-001**: Every publishable item MUST have a state (draft, scheduled, published, archived) and a
  visibility (private, public). New items start as draft + private.
- **FR-002**: Public reads MUST return only items that are published and public, and the rule MUST
  be enforced in the data access layer for every public query, with automated tests proving that
  drafts, scheduled, archived and private items are never returned.
- **FR-003**: Public requests for non-public items MUST return "not found", with no response
  difference that reveals the item exists.
- **FR-004**: Scheduled items MUST publish automatically within 1 minute of their scheduled time,
  once, even if more than one server instance runs.
- **FR-005**: A change that removes an item from public view MUST take effect on the public site
  within 1 minute, including cached pages.
- **FR-006**: Publishing MUST be refused when required fields for a non-omitted language are
  missing, when a referenced image lacks alt text in that language (unless decorative), or when a
  result claim lacks evidence; the refusal MUST list every problem.
- **FR-007**: A published item MUST NOT expose any referenced item that is itself not publishable
  (draft images, unverified links).
- **FR-008**: Saves MUST detect concurrent edits and refuse to overwrite a newer version.
- **FR-009**: Slug changes on published items MUST keep the old URL working as a permanent redirect.

**Portfolio management**

- **FR-010**: The owner MUST be able to create, edit, preview, publish, unpublish, schedule,
  archive, restore and delete social profiles, experience, education, skill groups (with their
  skills), projects (with links and case studies) and résumés (one per language). Profile and
  contact channel are singletons: edit, preview, publish and unpublish only. Delete applies only
  to drafts and archived items.
- **FR-011**: Every text field MUST have English and Vietnamese values edited side by side; an item
  MAY mark one language as omitted.
- **FR-012**: The owner MUST be able to set display order for every list and choose up to three
  featured projects in order.
- **FR-013**: Deleting an item referenced by another item MUST be refused with the references listed.
- **FR-014**: Preview MUST render the public layout inside the workspace only, never at a public URL,
  marked as not public, and never cached or indexed.
- **FR-015**: Leaving an editor with unsaved changes MUST warn the owner.

**Media**

- **FR-016**: Uploads MUST be accepted only when their content (not name or declared type) is JPEG,
  PNG or WebP image (≤ 10 MB, ≤ 8,000 px long edge) or PDF (≤ 10 MB). SVG and all other types MUST
  be refused.
- **FR-017**: Image metadata (EXIF, GPS, XMP, comments) and PDF document metadata MUST be removed
  before the file is stored.
- **FR-018**: Media MUST be served only through the platform, from its own origin, with headers that
  prevent content sniffing and script execution, and with a download file name for PDFs.
- **FR-019**: Draft or private media MUST return "not found" at its public URL; the owner sees it
  through workspace-only URLs.
- **FR-020**: Each media item MUST hold alt text per language (or a decorative flag), dimensions,
  size, type and a rights note, and the workspace MUST show where it is used.
- **FR-021**: Images MUST be delivered at sizes appropriate to their display so the 003 page-weight
  and Lighthouse budgets still pass.
- **FR-022**: Media files MUST be stored on the platform's own disk storage, included in backups,
  and never written to the application image.
- **FR-023**: A failed or interrupted upload MUST leave no partial file or orphan record.

**Import and public site**

- **FR-024**: A one-time operator import MUST copy 003 content (published files and the owner's
  local drafts, excluding fixtures) into the CMS; it MUST be idempotent, MUST NOT modify source
  files, and MUST NOT overwrite items edited in the CMS.
- **FR-025**: After the switch, public pages MUST read portfolio content only from the CMS through
  the public API, and keep 003's URLs, layout, structured data, sitemap, language behaviour, visual
  references and Lighthouse budgets.
- **FR-026**: The automated test environment MUST keep using fictional fixtures, loaded into its own
  database, never into the owner's.

**Security and audit**

- **FR-027**: Every CMS and media management action MUST require the owner session, CSRF protection
  and 004's authorization; the public API MUST be read-only.
- **FR-028**: Publish, unpublish, schedule, schedule failure, visibility change, archive, restore,
  delete, upload, replace and import MUST write append-only audit events (action, item type,
  identifier, slug if any, time), never titles, text or file contents.
- **FR-031**: A scheduled item that fails publish validation at its time MUST return to draft with
  a stored "needs attention" problem list, shown on the Portfolio overview and the workspace
  Overview until the next successful publish. Import problems use the same list.
- **FR-029**: Refused uploads MUST write a security event with the reason and size.
- **FR-030**: Uploads MUST be rate-limited per session (default 60 files per 10 minutes).

### Key Entities

- **Publishable** (shared): state, visibility, scheduled time, published time, version (for
  concurrent-edit detection), created/updated times. Applied to every item below.
- **Profile** (single): name, role, positioning, short and long bio, location, availability,
  portrait and share image (media) — all localized.
- **ContactChannel** (single) and **SocialProfile** (platform, link, verified flag).
- **Experience**, **Education**: localized fields, period, order, skill references.
- **SkillGroup** and **Skill**: localized area name, skill names, order.
- **Project**: slug (with slug history for redirects), localized title/summary/role, period,
  technologies, links (verified flag), featured position, order, and a **CaseStudy** (context,
  architecture text and diagrams, challenges, screenshots, results with evidence).
- **Resume**: one per language, a PDF media item, updated date, download file name.
- **MediaAsset**: kind (image, document), content type, size, dimensions, stored location, localized
  alt text or decorative flag, caption, rights note, usage references, state and visibility.
- **AuditEvent** (from 004): extended with content and media actions.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: The owner updates a published project's summary in both languages and sees it live in
  under 2 minutes, with no code change or deployment.
- **SC-002**: 0 non-public items are returned by any public page or API response across the full
  state × visibility × item-type test matrix.
- **SC-003**: 100% of the refused-upload test set (SVG, HTML, script, polyglot, renamed, oversized,
  oversized-dimension files) is refused; 0 accepted files keep location or camera metadata.
- **SC-004**: After import, every public portfolio page matches its 003 visual reference and passes
  the existing Lighthouse budgets (performance ≥ 0.9, accessibility 1.0, CLS ≤ 0.1).
- **SC-005**: Running the import a second time changes 0 items.
- **SC-006**: Every workspace CMS page passes the automated accessibility check in Light and Dark at
  320, 768 and 1,280 px.
- **SC-007**: Public portfolio pages respond within the 003 performance targets when served from the
  CMS (no page slower than before by more than 10% at p95).
- **SC-008**: Scheduled items publish within 1 minute of their time in 100% of test runs.

## Assumptions

- Feature 004 (owner sign-in, sessions, CSRF, audit log, workspace shell) is complete and is the
  base. Its open owner gates are tracked in 004 and no longer block this merge (owner decision,
  2026-12-25); this branch must contain 004's security fixes.
- One owner, one site; no roles, collaborators, comments or revision history beyond the
  concurrent-edit version (full history is out of scope).
- Rich text in case studies is limited to what 003 already renders (paragraphs and lists); no
  arbitrary HTML or embedded media.
- Image variants (resized copies) are produced on upload; no external image service.
- The roadmap's single-database, disk-volume decision holds; object storage would need a
  constitution amendment.
- The owner's real content stays out of the public repository; it reaches the CMS only through the
  import of gitignored local drafts or through the workspace.
- Blog (006), Library (007), Notifications (006A), video and public announcements are out of scope;
  the publishing model here is built to be reused by them.

## Amendment (2026-12-24): result evidence

Acceptance scenario US2-7 reads "evidence link or private evidence note": a result claim with
neither cannot be published. This keeps 003's rule (an evidence note was required and stayed
private) while allowing a public evidence link (data-model amendment of the same date).
