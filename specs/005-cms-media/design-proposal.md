# Feature 005 — Design proposal

**Impeccable brief · Owner workspace: Portfolio, Media, Publishing · Approved under delegated authority 2026-12-24 (C1–C14)**

Applies [DESIGN.md](../../DESIGN.md) and its [Owner workspace](../../DESIGN.md#owner-workspace-modern-saas-minimalism)
layer (W1–W8 from [Feature 004](../004-auth-workspace/design-proposal.md)) without new tokens:
Modern SaaS Minimalism, Bright Ocean Blue, system type, Lucide, Light/Dark/System, EN/VI interface.
The public site keeps Editorial Minimalism and looks exactly as in 003. The [specification](spec.md)
holds the requirements; this brief covers only the visual and UX layer.

## 1. Job and audience

| Who | Arrives from | Needs | Mode |
| --- | --- | --- | --- |
| The owner, at a desk | Sidebar, bookmark | Write and translate content, publish with confidence, manage files | Operate |
| The owner, on a phone | Bottom bar | Fix a typo, check what is scheduled, add alt text, unpublish fast | Operate |

## 2. Outcome and proof

- **Primary tasks:** edit an item in both languages; publish, schedule or unpublish it; upload an
  image and describe it; replace the résumé.
- **Proof that it works:** the owner always knows, per item, whether the public can see it. The one
  status badge (§6.1) answers that everywhere, and Preview shows the page before anyone else can.
- **Product truth:** a handful of items per type (tens, not thousands). No search engine, bulk
  editing, revision history or autosave is pretended.

## 3. Selected direction

**Same room, more furniture.** 005 adds two working modules and the shared admin kit that 006, 007,
011 and 012 reuse. Everything is built from 004 parts: Chrome sidebar, Card panels with 1 px Rule and
10 px corners, Sunken wells, 44 px controls, tinted Alerts and Pills with icon and text, InlineConfirm,
ZonedTime, SubmitButton, Skeleton.

- **Blue** marks the current navigation item, links and the single primary action per page:
  **Save draft** in an editor until the item is saved, then **Publish** (or **Update**) in the publish panel.
- **Form-first.** Every save, publish, reorder and delete is a plain form post (works without
  JavaScript). JavaScript adds character counts, the unsaved-changes guard, upload progress and the
  media picker dialog.
- **Bilingual by layout, not by tabs.** English and Vietnamese are always visible together (C3).

**Anti-goals:** WYSIWYG toolbars, drag-only ordering, modal-first editing, toast-only feedback,
autosave, fake analytics on content rows, placeholder thumbnails for missing images, "coming soon"
modules (Blog, Library) in navigation, and public header or footer inside the workspace.

## 4. Routes and navigation

```text
/workspace/portfolio                        Portfolio overview (sections, counts, attention)
/workspace/portfolio/profile                Profile (single)
/workspace/portfolio/contact                Contact channel (single) + social profiles list
/workspace/portfolio/{experience|education|projects}           List
/workspace/portfolio/{experience|education|projects}/new       Editor (create)
/workspace/portfolio/{experience|education|projects}/{id}      Editor
/workspace/portfolio/skills                 Skill groups with their skills (nested list)
/workspace/portfolio/skills/{id}            Skill group editor
/workspace/portfolio/resume                 Résumé, one card per language
/workspace/preview/{type}/{id}?lang=en|vi   Preview — not public
/workspace/media                            Media library (grid | list), upload
/workspace/media/{id}                       Media detail: alt text, usage, replace, delete
```

All `noindex`, `Cache-Control: no-store`, outside the sitemap. Media thumbnails in the workspace use
workspace-only URLs (FR-019).

**Side rail (C1).** Groups appear once a group has two working modules; a group label is a 13 px
caption, replaced by a Rule when the rail is collapsed.

```text
┌──────────────────┐
│ [NNK] Workspace ⇤│
│ ▦ Overview       │
│ CONTENT          │
│ ▤ Portfolio      │   briefcase-business
│ ▨ Media          │   images
│ SETTINGS         │
│ ⚙ Account        │
│ ▭ Sessions       │
│ ⛨ Security       │
│──────────────────│
│ ↗ Website        │
└──────────────────┘
```

**Phone bottom bar (C2).** The roadmap rule is at most four labelled items, the fourth being
**More**. With six working modules, 005 shows **Overview · Portfolio · Media · More**. More opens the
existing navigation sheet (`<details>`, no JavaScript needed) listing Account, Sessions, Security
activity and Website; the header menu button is removed while the bottom bar is present, so there
is one way in. Priority rule for later features: daily tasks win the three slots (006 New post and
the 008 Log activity take a slot; Portfolio and Media then move into More).

**Editors on phones:** the bottom bar is replaced by the editor action bar (§5.3) so two sticky bars
never stack; navigation stays reachable through the header monogram and More inside the action bar.

## 5. Pages

### 5.1 Portfolio overview

One Card of rows, one per section, in public-site order. Each count comes from the list API.

```text
Portfolio
──────────────────────────────────────────────────────────────────────────
▤ Profile          ✓ Published · Public           Updated 23 Dec, 14:02 GMT+7  ›
▤ Contact & social 1 channel · 4 profiles                                        ›
▤ Experience       5 published · 1 draft  ⚠ 1 missing Vietnamese                 ›
▤ Education        2 published                                                    ›
◇ Skills           4 groups · 23 skills                                          ›
▦ Projects         6 published · 2 drafts · 1 scheduled  ★ 3 featured            ›
▤ Résumé           EN ✓ Published · VI ○ Draft                                   ›
──────────────────────────────────────────────────────────────────────────
```

- **Attention** is a Pill (warn) only for things the owner must act on: missing translation, missing
  alt text in a used image, a scheduled publish that failed validation. Never colour alone.
- **Empty (fresh database before import):** each row reads "Nothing yet" with a "Add experience"
  text link; the page intro says "The portfolio is empty. Add items here, or the operator can import
  the 003 content." No illustration.
- **Overview card (C13):** the workspace Overview gains a "Content" panel (drafts count, next
  scheduled item with ZonedTime, failed schedules) only if the plan exposes that API.

### 5.2 List views (experience, education, projects, social profiles, skill groups)

One **DataTable** (§6.5) per type. Default order is the public display order, because that is what
the owner arranges.

```text
Projects                                              [+ New project]
Featured  ① Alpha CMS  ② Beta Bot  ③ —               [Edit featured]
All 9 · Published 6 · Drafts 2 · Scheduled 1 · Archived 0        ← filter links, ?state=
──────────────────────────────────────────────────────────────────────────
⠿ 1  Alpha CMS        ✓ Published · Public   EN VI   Updated 23 Dec   [↑][↓]
⠿ 2  Beta Bot         ◌ Draft · Private      EN VI⚠  Updated 22 Dec   [↑][↓]
⠿ 3  Gamma Lab        ◷ Scheduled 26 Dec 09:00 GMT+7 · Public           [↑][↓]
──────────────────────────────────────────────────────────────────────────
```

- **Order (C6):** Move up / Move down buttons per row, each a form post; announced "Alpha CMS moved
  to position 2 of 9". With JavaScript, a `grip-vertical` handle also allows dragging. Ordering is
  available only in the unfiltered view.
- **Featured (projects):** three ordered slots above the table, edited inline (select per slot,
  Save). A collision from another tab is refused: "Position 1 is now Beta Bot (changed elsewhere).
  Reload to see the current featured list."
- **Languages column:** EN and VI codes; a missing required language shows `⚠` with text
  "Vietnamese incomplete" for screen readers; an omitted one shows struck "VI" plus "omitted".
- **Skills:** groups are rows; each group expands (`<details>`) to its skills in order. Deleting a
  skill used elsewhere is refused with the references listed (§6.6 refused state).
- **Phones:** rows stack: title, badge, then meta and the move buttons below.

### 5.3 Item editor

Shared by every portfolio type and, later, posts and documents. Desktop: form column plus a 320 px
sticky publish panel. Below 64 rem the panel moves above the form as a collapsible summary
("Draft · Private · Saved 14:02 GMT+7 ▾").

```text
← Projects
Alpha CMS                                    ◌ Draft · Private
Basics · Case study · Links · Media           ← in-page section links
┌ Languages ─────────────────────────────┐  ┌ Publish ──────────────────┐
│ ☐ Omit English   ☐ Omit Vietnamese     │  │ State     Draft           │
└────────────────────────────────────────┘  │ Visibility ○ Private      │
Title                                        │            ● Public       │
 English                Tiếng Việt           │ When  ● Now ○ Schedule    │
 [Alpha CMS        ]    [Alpha CMS       ]   │ Slug  /en/projects/[alpha]│
 9 / 80                 9 / 80               │ [Preview ↗]               │
Summary                                      │ [   Publish   ]           │
 [....................] [..................] │ Archive · Delete          │
 112 / 240              131 / 240            └───────────────────────────┘
──────────────────────────────────────────────────────────────────────────
Unsaved changes                     [Discard] [Save draft]   ← action bar
```

- **Bilingual field (§6.3)** for every localized field; non-localized fields (period, technologies,
  links, slug) are single fields.
- **Omit a language (C4):** a checkbox per language at the top. Omitting collapses that column's
  fields into one note: "Omitted in Vietnamese. This project is hidden on /vi pages." Both cannot be
  omitted; the second checkbox is disabled with that reason.
- **Case-study text (C5):** a plain textarea; a blank line starts a paragraph, a line starting with
  "- " is a list item (the only formatting 003 renders). A one-line hint says so. Pasted HTML is
  stored as text. Preview shows the result.
- **Results with evidence:** each result is a row of bilingual claim + evidence link (required to
  publish). The row has Remove; Add result appends a row.
- **Images:** an image field shows the thumbnail (Sunken well, fixed ratio, no layout shift), file
  name, alt-text status Pill, and **Choose image** (media picker, §6.4) / **Remove**.
- **Action bar:** sticky at the bottom of the content column; status text "Unsaved changes",
  "Saving…" (loader), "Saved 14:02 GMT+7". Save draft is the primary button until the form is
  clean. No autosave (C7): the version check stays honest and the owner decides when.
- **Unsaved-changes guard (C8):** browser navigation uses the native `beforeunload` prompt. In-app
  links show an inline bar above the action bar: "You have unsaved changes. [Save draft] [Leave
  without saving] [Stay]"; focus moves to Stay, Escape stays.
- **Changed elsewhere:** the save is refused and an error Alert opens the page: "This project was
  changed elsewhere at 14:05 GMT+7. Your edits are not saved." Actions: **Reload latest** (discards,
  confirmed inline) and **Keep editing** (leaves the owner's text in the form so it can be copied).
  Save stays refused until reload. No diff view in 005.
- **Validation summary on publish (C9):** a refused publish puts an error Alert at the top of the
  publish panel, focused and announced: "Publishing refused: 3 problems", then one link per problem
  ("Vietnamese summary is empty", "Result 2 has no evidence link", "Image hero.jpg has no
  Vietnamese alt text"). Each link moves focus to the field; each field also shows its inline error.
  Draft saves are never refused for completeness, only for format (slug characters, URL shape, limits).

### 5.4 Publish panel

| State | Panel shows | Primary | Secondary |
| --- | --- | --- | --- |
| Draft | Visibility radio, When (Now / Schedule), slug | Publish / Schedule | Preview, Archive, Delete |
| Scheduled | "Publishes 26 Dec 2026, 09:00 GMT+7", visibility | Update | Change time, Cancel schedule (→ draft), Preview |
| Published | "Published 22 Dec 2026, 10:14 GMT+7", visibility, public link ↗ | Update | Unpublish (→ draft), Archive |
| Archived | "Archived 1 Dec 2026" | Restore to draft | Delete |

- **Visibility:** Private "Only you, in the workspace" / Public "Anyone, once published". The badge
  says whether the item is on the site; the panel never hides that published + private is off-site.
- **Schedule:** native date and time inputs, minute precision, followed by the zone label from `ws_tz`
  ("GMT+7 · Asia/Ho_Chi_Minh"). Without a stored zone: "Times are in UTC" info Alert. A past time
  asks inline: "That time has passed. Publish now? [Publish now] [Change time]".
- **Dependent media (C10):** if the item uses unpublished images, the panel lists them with a
  checkbox, on by default: "Also publish 2 images used here". Unchecked, the summary warns they will
  be omitted on the page (FR-007).
- **Slug:** prefix in the Code role (`/en/projects/`) and one input. Changing it on a published item
  shows an info note: "/en/projects/old-slug and /vi/projects/old-slug will redirect here
  permanently." Earlier slugs are listed below in the Code role.
- **Unpublish, Archive, Delete** use InlineConfirm (004 UX2). Delete is offered only for drafts and
  archived items (C11); a refused delete lists the references (§6.6).

### 5.5 Preview — not public

`/workspace/preview/{type}/{id}?lang=en|vi` renders the 003 public page body (Editorial Minimalism,
1,152 px measure) from the current saved draft, under a Chrome bar (C12):

```text
[◉ Preview — not public]  Alpha CMS · saved 14:02 GMT+7   [EN|VI]  [← Back to editor]
─────────────────────────────────────────────────────────────────────────────────
                    (public page body, unchanged 003 components)
```

- The bar is a warning Pill with `scan-eye` and text; the page `<title>` starts "Preview —".
- No public header or footer; internal public links open the live site in a new tab, labelled.
- Unsaved edits are not previewed; the editor's Preview button reads "Save and preview" when dirty.
- `noindex`, `no-store`, `frame-ancestors 'none'`. An omitted language shows "Omitted in Vietnamese.
  This page does not exist on /vi." instead of a body.

### 5.6 Media library

```text
Media                                          [▦ Grid | ☰ List]  [Upload files]
┌ ⇪ Drop JPEG, PNG, WebP or PDF here, or choose files. Up to 10 MB each. ┐
└───────────────────────────────────────────────────────────────────────┘
hero.jpg        ███████████░░ 72%  4.1 MB                       [Cancel]
diagram.svg     ✗ Refused: SVG files aren't accepted. Use PNG or WebP.
scan.png        ✗ Refused: 14.2 MB is over the 10 MB limit.
portrait.jpg    ✓ Uploaded. Location and camera data removed.  [Add alt text]
All 31 · Images 29 · Documents 2 · Needs alt text 3 · Unused 4
┌────────┐ ┌────────┐ ┌────────┐ ┌────────┐
│ thumb  │ │ thumb  │ │  PDF   │ │ thumb  │
│hero.jpg│ │a.png   │ │cv-en   │ │b.webp  │
│⚠ Alt   │ │✓ Pub   │ │◌ Draft │ │Unused  │
└────────┘ └────────┘ └────────┘ └────────┘
```

- **Drop zone** is a labelled `<input type=file multiple>` styled as a dashed Sunken well (dashed is
  the one exception to solid Rule, reserved for drop targets). Drag-over adds the Accent ring.
- **Upload rows** (live region, polite): name, determinate `<progress>` with percentage and size,
  Cancel. The client refuses an obvious type or size early; the server's answer is authoritative.
  Refusal copy names the rule and the limit: type ("The file's contents aren't JPEG, PNG, WebP or
  PDF."), size, long edge ("9,600 px is over the 8,000 px limit."), rate ("Upload limit reached: 60
  files per 10 minutes. Try again at 14:32 GMT+7."), storage ("Storage is unavailable. Nothing was
  saved."), interrupted ("Upload interrupted. Nothing was saved. [Retry]").
- **Grid:** 160 px tiles, thumbnail in a fixed-ratio Sunken well, file name (truncated, full in
  `title`), status Pill. **List:** DataTable with name, type, size and dimensions (Code role), alt
  status, used-by count, updated. Filters are links (`?kind=`, `?needs=alt`, `?unused=1`); 48 per
  page with Newer/Older (004 Pager).
- **No-JavaScript:** the file input posts one form; rows render after the response.

### 5.7 Media detail

Two columns at 1,280 px (preview left, fields right), stacked below 64 rem.

- **Preview** in a Sunken well; PDFs show the first-page thumbnail if the API makes one, else the
  `file-text` icon and file name. Facts in the Code role: type, 2400 × 1600 px, 412 KB, uploaded time.
- **Alt text EN | VI** as a Bilingual field (limit 250, hint "Describe what matters in the image for
  someone who can't see it."). **Decorative** checkbox: checking it disables both alt fields with the
  note "Screen readers will skip this image." Caption EN | VI and Rights note follow.
- **Publish panel** (compact: state, visibility; no schedule, no slug).
- **Used by:** list of items with their badges and links ("Project · Alpha CMS · hero image").
  Empty: "Not used anywhere. You can delete it."
- **Replace file:** same upload row; keeps the media identity, alt text and usages; dimensions update.
- **Delete:** InlineConfirm when unused. When used, the button opens the refused state (§6.6):
  "Can't delete: used by 2 items" with the list.

### 5.8 Résumé

Two Cards, English and Vietnamese, side by side at ≥ 64 rem, stacked below. Each card: badge, file
name and size (Code role), "Updated 20 Dec 2026", download file name field (`.pdf` suffix fixed),
**Replace PDF** (upload row, PDF only, "Author and software details are removed."), View ↗ (workspace
URL), and the compact publish panel. No file yet: "No English résumé yet. Upload a PDF." The public
résumé link for a language exists only when that card is Published · Public.

### 5.9 Import summary and audit

- **Import (US4)** is an operator command; its summary is the command's output, not a workspace page
  (C14). Items imported with problems open in their editor with the validation summary already
  shown (if the API keeps the problems) and count under "Attention" on the Portfolio overview.
- **Audit:** 004's Security activity table gains content events with plain names ("Project
  published", "Image uploaded", "Upload refused") and the item as a link. No new page or filter.

## 6. Shared admin components (defined once; 006, 007, 011, 012 reuse them)

| Component | Contract |
| --- | --- |
| **6.1 StatusBadge** | Pill with state icon + "State · Visibility". Draft `circle-dashed` neutral; Scheduled `calendar-clock` info + ZonedTime; Published `circle-check`; Archived `archive` neutral. Visibility `earth` Public / `lock` Private. Success tint **only** for Published · Public; every other combination is neutral and carries hidden text "not on the website". **Visibility-only variant** (for settings with no publishing state, e.g. 008's public heatmap): `earth` "On · On the website" (success tint) / `lock` "Off" (neutral) |
| **6.2 PublishPanel** | §5.4: state, visibility, when, slug + redirect note, dependent media, validation summary, lifecycle actions via InlineConfirm. Slots for type-specific fields (e.g. 006 category) |
| **6.3 BilingualField** | One label, two columns "English" / "Tiếng Việt" (each input `lang="en"`/`lang="vi"`, accessible name "Title, English"), side by side when the field container ≥ 27 rem (container query; long text also needs a viewport ≥ 64 rem), stacked EN then VI below. Counter "112 / 240" under each; announced politely only at 90% and at the limit; over-limit is an inline error. Omitted column collapses to the note |
| **6.4 MediaPicker** | Image field + native `<dialog>` (JavaScript) with the media grid filtered to images, a name filter, and an inline upload row; Escape and Cancel return focus to the trigger. Without JavaScript: link to `/workspace/media?pick={field}&return={editor}` |
| **6.5 DataTable** | Semantic `<table>` with caption; title column is a link; StatusBadge column; filter links with counts; optional order column with Move up/down; Pager; stacked rows < 48 rem; row actions in one overflow `ellipsis` disclosure on phones |
| **6.6 States** | EmptyState (one sentence on what goes here + the primary action), Skeleton (final row height), ErrorState (Alert + Retry, nothing half-rendered), OfflineState, RefusedState (Alert listing reasons or references as links), SuccessNote (info Alert in a live region, stays until next action) |
| **6.7 ActionBar / UnsavedGuard** | Sticky save bar with status text; in-app leave bar (§5.3) |
| **6.8 UploadRow / DropZone** | §5.6 rows, refusal copy table owned by the media API's error codes |

## 7. States, input and sizes

| State | Behaviour |
| --- | --- |
| Loading | Skeleton rows and panel at final size; the action bar shows "Loading…" disabled |
| Empty | EmptyState per list; never sample content |
| Error | ErrorState with Retry; form values are kept |
| Offline / API unreachable | Warning Alert "The workspace can't reach the API. Your edits are still in this page; saving will work when it's back." Save stays enabled and reports the failure |
| Refused | Validation summary, upload refusal, delete refusal, changed elsewhere, rate limit — each names the reason |
| Success | "Published. Live at /en/projects/alpha within a minute." with the link; "Draft saved 14:02 GMT+7" |

- **Keyboard:** every action reachable by Tab in reading order; the publish panel follows the form
  in DOM order on all widths (sticky only visually). Move up/down keep focus on the moved row's
  button. The dialog traps focus; inline bars and InlineConfirm move focus to the safe choice.
- **Screen readers:** `aria-current` in navigation; StatusBadge reads its full text; validation
  summary is `role="alert"` with linked problems; upload progress uses native `<progress>` and a
  polite live region with milestones (started, 50%, done, refused), not every percent.
- **Layouts:** 1,280 px — rail + form + 320 px panel; BilingualField side by side. 768 px — collapsed
  rail, panel summary above form, BilingualField side by side for short fields, stacked for
  textareas. 320 px — bottom bar (action bar in editors), all stacked, 44 px targets, media grid two
  columns. Review Vietnamese first: "Đã xuất bản · Công khai" must fit the badge without truncation.
- **Reduced motion:** no transitions; the loader stands still; progress bars still update.

## 8. Public site

The 003 pages stay visually unchanged: same Editorial Minimalism components, URLs, structured data,
visual references and Lighthouse budgets. Only the data source changes. Images now come from
`/media/...` variants at the same rendered sizes with `width`/`height` set, so no layout shift. The
only observable differences are by design: unpublished content is absent, and old project slugs
redirect. No visual differences are expected; any diff against the 003 references is a defect.

## 9. Icons (all checked for path data in pinned Lucide 1.94.0)

| Concept | Lucide | Concept | Lucide |
| --- | --- | --- | --- |
| Portfolio | `briefcase-business` | Media | `images` |
| Draft | `circle-dashed` | Scheduled | `calendar-clock` |
| Archived / Restore | `archive` / `rotate-ccw` | Public / Private | `earth` / `lock` |
| Preview | `scan-eye` | Upload / drop | `upload` / `file-up` |
| Grid / List | `layout-grid` / `list` | Reorder | `grip-vertical`, `arrow-up`, `arrow-down` |
| Featured | `star` | Delete | `trash` |
| Save | `save` | Publish | `send-horizontal` |
| More | `ellipsis` | Link / external | `link` / `external-link` |
| Offline | `cloud-off` | Missing image | `image-off` |

Aliases without path data are avoided: `trash-2`, `link-2`, `archive-restore`, `file-check-2`,
`triangle-alert`, `history`. Reused from 004: `circle-check`, `circle-x`, `triangle-exclamation-point`,
`info`, `loader-circle`, `clock`, `arrow-left`, `file-text`.

## 10. Design decisions

| # | Decision | Recommendation |
| --- | --- | --- |
| C1 | Rail structure | Overview, then "Content" (Portfolio, Media) and "Settings" (Account, Sessions, Security) groups; groups shown only with two working modules |
| C2 | Phone bottom bar | Overview · Portfolio · Media · More; More opens the existing sheet; header menu button removed while the bar shows; daily tasks win slots in later features |
| C3 | Bilingual editing | EN and VI side by side in one field, never language tabs; stacked EN-then-VI on narrow containers |
| C4 | Omitted language | Per-item checkbox; collapses that column to a note; both cannot be omitted |
| C5 | Case-study formatting | Plain textarea: blank line = paragraph, "- " = list item; no toolbar |
| C6 | Ordering | Move up/down form posts, drag as JavaScript enhancement; unfiltered view only |
| C7 | Saving | Explicit Save draft; no autosave |
| C8 | Unsaved guard | Native `beforeunload` for browser navigation; inline leave bar for in-app links |
| C9 | Publish refusal | Focused validation summary in the publish panel linking every problem, plus inline errors |
| C10 | Draft media on publish | Publish panel offers "Also publish N images used here", on by default |
| C11 | Delete scope | Delete only drafts and archived items; published items are unpublished or archived first |
| C12 | Preview | Public page body under a Chrome "Preview — not public" bar, EN/VI switch, saved draft only, no public header or footer |
| C13 | Overview content panel | Drafts, next scheduled, failed schedules — only if the plan adds that API |
| C14 | Import summary | Operator command output; problems surface on items and the Portfolio overview, no import page |

All fourteen approved under delegated authority 2026-12-24; the owner may revise them at the 005
checkpoint.

## 11. Verification plan (design layer)

- Visual references for every page and state at 320, 768 and 1,280 px, Light and Dark, EN and VI,
  including the editor with an omitted language, the validation summary, changed elsewhere, upload
  refusals and the delete-refused state.
- axe on every page and state (SC-006); a recorded keyboard and screen-reader pass of the editor,
  publish panel, media picker and upload flow.
- The 003 public visual references and Lighthouse budgets pass unchanged after the switch (SC-004).
