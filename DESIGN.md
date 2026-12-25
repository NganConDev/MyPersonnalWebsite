# Editorial Minimalism

**Impeccable design brief · Feature 002 · Editorial direction approved 2026-12-20,
refined to Bright Ocean Blue with native type 2026-12-21**

The [web shell and showcase](specs/002-design-system/spec.md) use the approved
type roles and light and dark palettes. [PRODUCT.md](PRODUCT.md) owns the audience,
identity and content decisions. The NNK brand and the icon system (Feature 003A)
are described under Brand and Icons below.

## Reading experience

**Mode — Read.** Someone opening a technical piece on a phone should see where they
are, read the title and start the first paragraph in the opening screen. A developer
reviewing the showcase should be able to judge the same composition in Vietnamese
and English. Give the writing the most space and the strongest contrast.

Use the rhythm of a typeset essay. A quiet masthead and one fine rule lead into a
bold, moderately sized sans-serif title. Align the title, opening paragraph and
section headings on the masthead's left edge. Sections carry no numbers or margin
labels; a fine rule and the heading mark each one. Leave the far margin empty.

## First screen

| Position      | English                                           | Tiếng Việt                                           |
| ------------- | ------------------------------------------------- | ---------------------------------------------------- |
| Masthead      | Design system                                     | Hệ thống thiết kế                                    |
| Navigation    | Typography · Color · Components                   | Kiểu chữ · Màu sắc · Thành phần                      |
| Page title    | Reading in two languages                          | Đọc bằng hai ngôn ngữ                                |
| Opening       | Switch languages and check how the headings wrap. | Hãy đổi ngôn ngữ và xem cách các tiêu đề xuống dòng. |
| First heading | Typography                                        | Kiểu chữ                                             |
| Footer link   | Back to top                                       | Về đầu trang                                         |

Use this copy only in the development specimen. The masthead names the document.
The current section has a persistent underline. A change of language keeps the
reader at the equivalent section, even when the heading gains a line. Show the
current language as its code (EN, VI) on a compact dropdown that lists each
language by its own name, and the selected appearance, in the active language, on
a second dropdown. New visitors start in English and follow their device's appearance.

## Type

| Role                               | Typeface    | Size / line height at default settings | Weight |
| ---------------------------------- | ----------- | -------------------------------------- | ------ |
| Page title                         | System sans | 32–48 px / 1.15                        | 700    |
| Section heading                    | System sans | 24–32 px / 1.25                        | 650    |
| Subheading                         | System sans | 18–20 px / 1.4                         | 600    |
| General body and introduction      | System sans | 16–17 px / 1.65                        | 400    |
| Long-form article text, future use | System sans | 17–19 px / 1.75                        | 400    |
| Navigation and controls            | System sans | 16 px / 1.5                            | 500    |
| Caption                            | System sans | 14 px / 1.5                            | 400    |
| Code and technical values          | System mono | 14 px / 1.55                           | 400    |

System sans is `system-ui, -apple-system, 'Segoe UI', Roboto, 'Noto Sans',
'Helvetica Neue', Arial, sans-serif`. System mono is `ui-monospace, 'SF Mono',
'Cascadia Mono', 'Segoe UI Mono', Menlo, Consolas, 'Liberation Mono', monospace`.
The page downloads no fonts and declares no font preloads. Each reader sees their
platform's interface face, which keeps the page familiar and fast.

Scale text with the reader's settings. Keep natural spacing and sentence case.
Let headings wrap freely and keep display sizes moderate. Compare “Tiếng Việt”,
“Nguyễn”, “kỹ thuật” and “HƯỚNG DẪN” in every used weight, including adjacent lines
with stacked marks. Each specimen must render from a single platform face, with no
per-letter fallback. The article style is a specimen only. Feature 002 adds no
article page.

## Semantic color tokens

Components refer to the roles below. Keep literal colors in the palette only.
System uses the same roles as the effective Light or Dark palette.

| Role             | Light          | Dark           | Use                                                                       |
| ---------------- | -------------- | -------------- | ------------------------------------------------------------------------- |
| Canvas           | `#F7FAFC`      | `#0F172A`      | Page background                                                           |
| Surface          | `#FFFFFF`      | `#1E293B`      | Open navigation or code example                                           |
| Text             | `#172B4D`      | `#F1F5F9`      | Titles, body and labels                                                   |
| Secondary text   | `#4B5D78`      | `#A7B4C7`      | Captions and supporting text                                              |
| Accent           | `#0866D9`      | `#60A5FA`      | Links, current state and primary action                                   |
| Accent emphasis  | `#0550AE`      | `#38BDF8`      | Hover and pressed action                                                  |
| Sky              | `#38BDF8`      | `#38BDF8`      | Bright fill behind dark text, such as text selection. Never text on light |
| Accent surface   | `#E8F4FF`      | `#1E3A5F`      | Selected option background                                                |
| Text on accent   | `#FFFFFF`      | `#0F172A`      | Text on any solid accent fill                                             |
| Rule             | `#DBE4EE`      | `#334155`      | Decorative separators only                                                |
| Border           | `#7A8AA3`      | `#7D8BA1`      | Required control boundaries                                               |
| Focus            | Accent         | Accent         | Outer ring separated from the control by the surrounding neutral          |
| Disabled text    | Secondary text | Secondary text | Inactive labels and explanation                                           |
| Disabled surface | Surface        | Surface        | Inactive fill                                                             |
| Disabled border  | Border         | Border         | Inactive outline                                                          |
| Error            | `#B42318`      | `#FCA5A5`      | Error label and indicator                                                 |
| Success          | `#08703F`      | `#6EE7A8`      | Success label and indicator                                               |
| Warning          | `#8A4B00`      | `#FBBF5E`      | Warning label and indicator                                               |

Calculated minimum contrast on canvas, surface and accent surface:

| Pair                            |   Light |    Dark |
| ------------------------------- | ------: | ------: |
| Text                            | 12.64:1 | 10.50:1 |
| Secondary text                  |  6.00:1 |  5.48:1 |
| Accent text and focus           |  4.81:1 |  4.52:1 |
| Feedback labels                 |  5.53:1 |  6.06:1 |
| Control borders                 |  3.14:1 |  3.33:1 |
| Text on accent, rest and hover  |  5.37:1 |  7.02:1 |
| Selection text on sky or accent |  6.58:1 |  7.02:1 |

Use blue with restraint. Reserve solid accent for a single primary action within
a group. Sky blue is a bright accent, not a text color: on the light canvas it
reaches only 2.04:1. The three feedback colors extend the base palettes for
meaning only. Place them on canvas or surface with a translated text label. Keep
illustrations, gradients, shadows, rounded cards, decorative badges and decorative
panels out of the public shell. The owner workspace has its own surface layer,
described under [Owner workspace](#owner-workspace-modern-saas-minimalism).

### Interaction states

| Control                             | Rest                              | Hover or press                        | Persistent cue                                                |
| ----------------------------------- | --------------------------------- | ------------------------------------- | ------------------------------------------------------------- |
| Prose link                          | Underlined accent                 | Accent emphasis and thicker underline | Visited links keep the same contrast                          |
| Navigation, language and disclosure | Text                              | Accent emphasis and underline         | Current link underlined, disclosure names its expanded state  |
| Language and appearance dropdown    | Icon, value and chevron           | 1 px inset ring in the border colour  | Open: ring stays, chevron turns; current option tinted accent |
| Primary button                      | Text on accent over accent        | Same label over accent emphasis       | Inset line in label color on press                            |
| Secondary button                    | Text with border                  | Accent emphasis for text and edge     | Inset edge on press                                           |
| Disabled button                     | Disabled text, surface and border | Unchanged                             | Explanation and unavailable state                             |

Add the focus ring independently to every focusable state, including hover and
selection. Check text at 4.5:1 or better and essential indicators, edges and rings
at 3:1 or better against their adjacent backgrounds. Apply the same thresholds to
disabled examples as a project choice. Never fade the whole control. Keep native
forced-color cues. Use text or shape alongside color for every state.

## Space and layout

- **Spacing scale** — 4, 8, 12, 16, 24, 32, 48, 64 and 96 px at default text size.
  Use 8 px within a control, 16–24 px between related elements and 48–96 px
  between major sections. Start with the smaller gaps on phones.
- **Measure** — Keep the shell within 1,152 px. Allow 16–48 px side gutters and
  aim for 64 characters per line of body text where space permits. Yield the
  margin column before narrowing the reading column.
- **Masthead** — Align identity left, navigation across the middle and the
  language and appearance dropdowns at the end. When that row no longer fits,
  keep identity and a labeled menu button. Expand links and preferences in the
  document flow; the two dropdowns share one row below a rule.
- **Dropdowns** — A button names its purpose and current value ("Language:
  English, EN"; "Appearance: Light") and states whether it is expanded. Its panel
  sits on the surface colour with a 1 px border and the 4 px radius, and no shadow.
  Enter or Space opens it; Escape closes it and returns focus to the button; a
  press outside or focus moving out closes it, so only one is open at a time. A
  pointer choice closes the panel; keyboard choices keep it open. Without
  JavaScript the options show inline. The palette specimen keeps its appearance
  options inline, because they belong to the content there.
  Long labels may wrap. Keep the header and footer in normal reading order.
- **Controls** — Use a 1 px edge where needed, a 4 px corner radius and at least
  44 × 44 px for standalone targets. Show a 2 px focus outline with 3 px of
  separation on the surrounding neutral. Keep it visible in forced colors.
- **Motion** — Allow 120 ms for an underline change and up to 180 ms for a
  disclosure indicator to turn, easing out. Reveal content immediately.
  Switch language and theme without a page fade. Reduced motion removes all
  transitions and smooth scrolling. Avoid moving text, parallax and entrance effects.

The main review risk is a beautiful single-line English specimen hiding collisions
in Vietnamese. Review the longer translation first at the narrowest width, then
check the wide layout for heading wrap and line length.

## Brand

- **Source** — The NNK logo is the owner-approved, AI-assisted (ChatGPT) gradient
  PNG from 2026-12-21. It is committed unchanged in `apps/web/src/brand/source/`
  with its provenance. Its geometry is never traced, redrawn or vectorised.
  `apps/web/scripts/brand.mjs` derives every variant, using only these steps:
  - colour-to-alpha against the logo's own paper;
  - cropping;
  - uniform scaling;
  - padding on a tile.

  `make check` fails if any output drifts from the source.

- **Variants**:
  - **Monogram**: used in the masthead, favicons and app icons.
  - **Lockup** (the monogram above "Nguyễn Nam Khánh"): reserved for branding surfaces such as
    the share image and the specimen.
  - **Dark lockup**: recolours only the name, to the dark text token.
- **Masthead**:
  - At 48 rem and wider, the monogram is 28 px high, followed by the owner's name in
    the subheading role as live system text.
  - Below 48 rem, the monogram stands alone, and the name stays in the link as
    visually hidden text.
  - The mark never replaces the name as text.
- **Colour** — The Bright Ocean Blue gradient is kept in both themes.
  - Its median colour reaches 5.0:1 on the light canvas and 3.4:1 on the dark one.
  - Its pale end (2.7:1 light) and deep end (2.2:1 dark) fall below 3:1. Logos are exempt, and
    identity never depends on the mark alone.
  - In forced colours, the mark is shown unchanged and the name text carries identity.
- **Clear space and size** — Leave clear space of at least half the monogram's height around it.
  Do not show the monogram below 16 px high in the interface.
- **Misuse** — Do not:
  - recolour the gradient in the light theme;
  - stretch or rotate the mark;
  - outline it;
  - set the name in the logo's raster lettering inside the interface;
  - place the mark on photographs.

## Icons

- **Family** — Lucide only. No app module imports `lucide-react`:
  - `pnpm --filter web icons` copies the inventory icons' path data from the pinned package into
    `features/design-system/icons/paths.json`, with Lucide's licence beside it in `LUCIDE-LICENSE`
    (ISC; MIT for the Feather-derived icons). `make check` fails if either file drifts;
  - `<Icon>` draws each icon from that data as a server-rendered SVG;
  - no Lucide runtime ships;
  - lint blocks imports anywhere else.
- **Drawing** — 24 px grid, 1.75 stroke, round caps and joins, `currentColor`,
  never animated.
  - Size: 1.125 em beside body text and 1.25 em in the masthead.
  - Spacing: an 8 px gap to its label.
- **One glyph, one meaning** — Each Lucide icon stands for one concept. The single exception is
  `eye`, which means "reveal" for both the résumé's View action and the password show control.
- **Labels** — Icons support text; they do not replace it.
  - Decorative icons are `aria-hidden`.
  - Primary navigation, Contact and Résumé always keep their text.
  - Icon-only controls are limited to the inventory entries marked `icon-only`. Each has an
    accessible name and a tooltip, and its purpose must be clear without the tooltip.
- **Tooltips** — A tooltip repeats the control's accessible name and is hidden from
  assistive technology, so the name is announced once. It:
  - appears on hover and keyboard focus;
  - stays visible while the pointer is over it;
  - closes with Escape;
  - never holds the only copy of information.

- **Placement** — Primary navigation links show text only in the wide masthead, which keeps
  it on one row. The compact menu list shows their icons. The Contact action, both dropdowns
  and the menu button keep their icons at every width.
  - With "Nguyễn Nam Khánh" in the masthead, the row fits from 1,200 px with standard gaps:
    the two dropdowns take a fraction of the inline rows' width.
  - The full lockup is served at `/brand/lockup.png` and `/brand/lockup-dark.png`, which the
    preview page uses as its specimen.

### Text reductions

| Where                        | Before (en / vi)                                                   | After                                                                                                                       |
| ---------------------------- | ------------------------------------------------------------------ | --------------------------------------------------------------------------------------------------------------------------- |
| Contact page                 | Button "Copy address" / "Sao chép địa chỉ"                         | Icon-only copy button. The same text is its accessible name and tooltip, and "Address copied." still appears as status text |
| Masthead language            | Links "English" and "Tiếng Việt" side by side                      | A dropdown showing "EN" / "VI". The full names are in its accessible name and in the open list                              |
| Masthead appearance          | Three radios "System", "Light", "Dark" / "Hệ thống", "Sáng", "Tối" | One dropdown showing the current mode's icon and name; the three named options are in the open panel                        |
| Project and experience lists | "Technologies: …" / "Công nghệ: …"                                 | Layers icon, then the list. "Technologies:" stays as hidden text                                                            |

### Icon inventory

| Concept            | Lucide                       | Label     | Text key                  |
| ------------------ | ---------------------------- | --------- | ------------------------- |
| `Home`             | `house`                      | visible   | `portfolio.homeTitle`     |
| `Projects`         | `folder-kanban`              | visible   | `portfolio.projects`      |
| `Experience`       | `briefcase-business`         | visible   | `portfolio.experience`    |
| `About`            | `user-round`                 | visible   | `portfolio.about`         |
| `Contact`          | `mail`                       | visible   | `portfolio.contact`       |
| `Resume`           | `file-text`                  | visible   | `portfolio.resume`        |
| `Menu`             | `menu`                       | visible   | `ds.menu`                 |
| `Close`            | `x`                          | visible   | `ds.menu`                 |
| `Language`         | `languages`                  | visible   | `ds.language`             |
| `Expand`           | `chevron-down`               | visible   | `ds.mode`                 |
| `ThemeLight`       | `sun`                        | visible   | `ds.light`                |
| `ThemeDark`        | `moon`                       | visible   | `ds.dark`                 |
| `ThemeSystem`      | `monitor`                    | visible   | `ds.system`               |
| `ResumeView`       | `eye`                        | visible   | `portfolio.view`          |
| `ResumeDownload`   | `download`                   | visible   | `portfolio.download`      |
| `Copy`             | `copy`                       | icon-only | `portfolio.copy`          |
| `Copied`           | `check`                      | visible   | `portfolio.copied`        |
| `CopyFailed`       | `circle-exclamation-point`   | visible   | `portfolio.copyFailed`    |
| `Email`            | `at-sign`                    | visible   | `portfolio.email`         |
| `External`         | `arrow-up-right`             | visible   | `portfolio.external`      |
| `BackToTop`        | `arrow-up`                   | visible   | `portfolio.back`          |
| `Role`             | `id-card`                    | visible   | `portfolio.role`          |
| `Period`           | `calendar-days`              | visible   | `portfolio.period`        |
| `Team`             | `users-round`                | visible   | `portfolio.team`          |
| `Technologies`     | `layers`                     | visible   | `portfolio.technologies`  |
| `NotFound`         | `search-x`                   | visible   | `portfolio.notFoundTitle` |
| `Overview`         | `layout-dashboard`           | visible   | `ws.overview`             |
| `Account`          | `user-round-cog`             | visible   | `ws.account`              |
| `Sessions`         | `monitor-smartphone`         | visible   | `ws.sessions`             |
| `SecurityActivity` | `shield-check`               | visible   | `ws.security`             |
| `SignOut`          | `log-out`                    | visible   | `ws.signOut`              |
| `Password`         | `key-round`                  | visible   | `ws.password`             |
| `Refresh`          | `refresh-cw`                 | visible   | `ws.overview`             |
| `Healthy`          | `circle-check`               | visible   | `ws.overview`             |
| `Failed`           | `circle-x`                   | visible   | `ws.failed`               |
| `Unknown`          | `circle-question-mark`       | visible   | `ws.overview`             |
| `Warning`          | `triangle-exclamation-point` | visible   | `ws.overview`             |
| `Private`          | `lock-keyhole`               | visible   | `ws.privateArea`          |
| `RecoveryCodes`    | `life-buoy`                  | visible   | `ws.recoveryCode`         |
| `ShowPassword`     | `eye`                        | icon-only | `ws.showPassword`         |
| `HidePassword`     | `eye-off`                    | icon-only | `ws.hidePassword`         |
| `SidebarCollapse`  | `panel-left-close`           | icon-only | `ws.collapseSidebar`      |
| `SidebarExpand`    | `panel-left-open`            | icon-only | `ws.expandSidebar`        |
| `Server`           | `server`                     | visible   | `ws.api`                  |
| `Database`         | `database`                   | visible   | `ws.database`             |
| `Loading`          | `loader-circle`              | visible   | `ws.signingIn`            |
| `Time`             | `clock`                      | visible   | `ws.checkedAt`            |
| `Info`             | `info`                       | visible   | `ws.recoveryIntro`        |
| `Back`             | `arrow-left`                 | visible   | `ws.backToWebsite`        |
| `Portfolio`        | `briefcase-business`         | visible   | `admin.portfolio`         |
| `Media`            | `images`                     | visible   | `admin.media`             |
| `Draft`            | `circle-dashed`              | visible   | `admin.stateDraft`        |
| `Scheduled`        | `calendar-clock`             | visible   | `admin.stateScheduled`    |
| `Archived`         | `archive`                    | visible   | `admin.stateArchived`     |
| `Restore`          | `rotate-ccw`                 | visible   | `admin.restore`           |
| `Public`           | `earth`                      | visible   | `admin.visPublic`         |
| `VisibilityPrivate`| `lock`                       | visible   | `admin.visPrivate`        |
| `Preview`          | `scan-eye`                   | visible   | `admin.preview`           |
| `Upload`           | `upload`                     | visible   | `admin.upload`            |
| `DropFile`         | `file-up`                    | visible   | `admin.chooseFiles`       |
| `GridView`         | `layout-grid`                | visible   | `admin.gridView`          |
| `ListView`         | `list`                       | visible   | `admin.listView`          |
| `Reorder`          | `grip-vertical`              | icon-only | `admin.orderCol`          |
| `MoveUp`           | `arrow-up`                   | icon-only | `admin.moveUp`            |
| `MoveDown`         | `arrow-down`                 | icon-only | `admin.moveDown`          |
| `Featured`         | `star`                       | visible   | `admin.featured`          |
| `Delete`           | `trash`                      | visible   | `admin.delete`            |
| `Save`             | `save`                       | visible   | `admin.saveDraft`         |
| `Publish`          | `send-horizontal`            | visible   | `admin.publish`           |
| `More`             | `ellipsis`                   | icon-only | `admin.moreActions`       |
| `Link`             | `link`                       | visible   | `admin.link`              |
| `ExternalLink`     | `external-link`              | visible   | `admin.publicLink`        |
| `Offline`          | `cloud-off`                  | visible   | `admin.offline`           |
| `MissingImage`     | `image-off`                  | visible   | `admin.missingImage`      |

## Owner workspace: Modern SaaS Minimalism

Approved 2026-12-23 (Feature 004 refinement, decisions W1–W8). Applies to `/workspace/*` only.
The public site keeps Editorial Minimalism unchanged. The workspace reuses every token above
(palette, type, focus, spacing, icons, brand) and adds only the layer below.

- **Mode** — Operate. Familiar application patterns: a sidebar, a compact header, cards for
  grouped data, inline panels. Precision over decoration: no gradients, glass, illustrations,
  decorative badges or filler copy.
- **Surface layer** (W1, W2):

  | Role    | Light            | Dark      | Use                                            |
  | ------- | ---------------- | --------- | ---------------------------------------------- |
  | Chrome  | `#FFFFFF`        | `#131C2E` | Sidebar and header, separated by Rule          |
  | Card    | Surface          | Surface   | Cards and panels, 1 px Rule border             |
  | Sunken  | `#F1F5F9`        | `#0F172A` | Wells: setup key, recovery codes, icon tiles   |
  | Canvas  | Canvas           | Canvas    | Content area and the sign-in page              |

  Calculated minimum contrast on the new layers: Secondary text 6.11:1 (light Sunken) and
  8.11:1 (dark Chrome); Accent 4.90:1 and 6.70:1; control Border 3.20:1 and 4.93:1. Tinted
  feedback fills (8% of the feedback colour over Surface) keep feedback labels above 5.5:1.
- **Shape** — Controls 6 px corners, cards and panels 10 px, pills fully rounded. Cards carry no
  shadow. Only floating layers (menus, the phone navigation sheet) take one soft shadow.
- **Controls** — 44 px in the workspace; 48 px for sign-in fields and the full-width primary
  button. Fields: label above, 1 px Border edge, Error edge plus inset line when invalid, hint
  below. Password fields have an icon-only show/hide button (named, `aria-pressed`) that appears
  only with JavaScript. Pending submit: disabled button with `loader-circle` and a label
  ("Signing in…"); the loader is the one animated icon and stands still under reduced motion.
- **Feedback** — Alerts are a tinted panel with a full border, an icon and text (error, warning,
  info). Status pills: icon plus text, tinted, never colour alone. No side stripes.
- **Sign-in layout** — No shell. A top bar with "Back to website" and the compact language and
  appearance dropdowns; one centred card (400 px, 560 px for enrollment and recovery codes) on
  Canvas. Below 48 rem the card loses its border and fills the width, top aligned.
- **Application layout** — A Chrome sidebar (248 px, collapsed 72 px) and a 56 px Chrome header
  with language, appearance and the account menu; content on Canvas, up to 1,120 px, centred.
  - The sidebar collapses by a form post that sets `ws_sidebar`, so it works without
    JavaScript. Collapsed items keep their accessible names and show a tooltip.
  - Navigation lists only modules whose pages work, in groups: Overview, then Content
    (Portfolio, Media), then Settings (Account, Sessions, Security). A group's caption shows only
    when it has two or more working modules; a collapsed sidebar shows a rule instead.
  - Below 48 rem a labelled bottom bar shows Overview · Portfolio · Media · More. More opens a
    native disclosure sheet with everything else (the other modules, preferences, the website,
    sign out). Daily-task modules take bar slots first and push the rest into More. While the bar
    shows, the header menu button is hidden; editors replace the bar with their action bar and
    bring the menu button back.
  - The header shows no page title on desktop; the page's `h1` names it.
- **Type** — Fixed sizes: page title 24 px/650, section 15–16 px/600, body 15 px, captions 13 px,
  code 13.5 px with tabular figures.
- **Time** — Every timestamp states its zone: "23 Dec 2026, 14:02 GMT+7", with the ISO value in
  `<time datetime>`. The zone is the browser's IANA zone, stored in `ws_tz` after validation;
  without it, times are shown in UTC and labelled "UTC".
- **Data** — Every value comes from a live API response. A module without an API is hidden, not
  greyed out or mocked.

### Shared admin components

Built once in `features/admin/` for every content module (Portfolio and Media now; later modules
reuse them). They add no tokens: they use the workspace layer above and the `adm-*` classes in
`admin.css`. Every control posts the session CSRF token in a hidden `csrf` field that the caller
passes in; none fetches it.

- **StatusBadge** — A pill with the state icon and "State · Visibility". Draft `circle-dashed`,
  Scheduled `calendar-clock` with its time, zone and language, Published `circle-check`, Archived
  `archive`; visibility `earth` Public or `lock` Private. Only Published · Public takes the success
  tint. Every other combination is neutral (Scheduled: info) and carries the hidden text "not on the
  website". The badge wraps onto a second line instead of truncating, which Vietnamese needs.
- **PublishPanel** — Beside the form from 64 rem, above it (as a collapsible summary line, open
  without JavaScript) below that. It holds state, visibility, when (now or scheduled, with the
  zone note), the slug with its redirect note, dependent media, the validation summary and the
  lifecycle actions. It follows the form in the DOM at every width. Its controls belong to the
  editor form through `form=`, so one form posts everything. Unpublish, archive, delete and cancel
  schedule each confirm inline, with focus on the safe choice. A compact variant shows state and
  visibility only, for cards.
- **BilingualField** — One label over two columns, English and Tiếng Việt, never language tabs.
  Each input is `lang`-tagged with the accessible name "Title, English". Side by side when the
  field's container is 640 px or wider, stacked English then Vietnamese below. A counter under each
  is announced politely only at 90 % and at the limit; over the limit is an inline error. An
  omitted language collapses its column to a note, and its text is kept and still saved so
  re-including the language brings it back. Both languages cannot be omitted.
- **MediaPicker** — An image field. With JavaScript, "Choose image" opens a native `<dialog>`
  (focus trapped; Escape and Cancel return focus to the trigger) with the image grid, a name filter
  and an inline upload. Without it, the trigger is a link to the media library in pick mode, which
  returns the chosen id. Images only.
- **DataTable** — A semantic table with a caption, a linked title column, the StatusBadge column,
  filter links with counts, an optional order column whose Move up and Move down are form posts
  (focus stays on the moved row's button; the order is changeable only in the unfiltered view), a
  pager, and stacked rows below 48 rem.
- **States** — EmptyState (one sentence about what goes here and the primary action; no
  illustration), Skeleton at the final row height, ErrorState (alert with Retry; nothing
  half-rendered), OfflineState (edits stay in the page), RefusedState (reasons or references as
  links, used for a refused delete and a refused upload) and SuccessNote (a live-region info alert
  that stays until the next action).
- **ActionBar and UnsavedGuard** — A sticky save bar with a polite status line, Discard and
  Save draft. There is no autosave. The guard warns browser navigation with the native
  `beforeunload` prompt and in-app links with an inline leave bar ("Leave without saving" or
  "Stay"), focus on Stay, Escape stays.
- **ValidationSummary and ConflictBanner** — A refused publish shows an error alert at the top of
  the panel, focused when it appears: "Publishing refused: 3 problems", one link per problem that
  moves focus to its field, plus inline errors. "Changed elsewhere" shows when a save loses to a
  newer version: Reload latest (discards, confirmed inline) or Keep editing; what was typed stays
  in the form so it can be copied.
- **UploadRow and DropZone** — A labelled multiple file input styled as a dashed well. Without
  JavaScript it posts the form; with it, files upload one by one with a native determinate
  `<progress>`, the percentage and size, Cancel, and a polite live region that reports started,
  half, done and refused rather than every percent. Refusals use the media API's reason codes.
- **Preview** — The owner's preview is the public page body under a Chrome bar reading "Preview —
  not public", with the EN and VI switch and a link back to the editor. It uses the same
  case-study component as the public site, so what the owner previews is what visitors get. It is
  never indexed, cached or framed.
- **Security activity filter** — "All activity" and "Content" filter links (the DataTable filter
  style, `aria-current`). A content event names the item and its current title, or "Deleted
  <type>" when it is gone.

Sizes and states: controls 44 px; loading, empty, error, offline, refused and success each have a
state above; reduced motion removes all transitions and the loader stands still. The icons these
components use are in the inventory above (`Draft` through `MissingImage`).
