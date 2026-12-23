# Feature 005: design review of the shared admin components

**Scope:** commit `11d387d` (T004, T022, T030): `apps/web/src/features/admin/**`, the icon
inventory, and the new DESIGN.md rows. I checked them against `design-proposal.md` §5–§7, §9 and
C1–C14, the DESIGN.md workspace layer, and the 004 parts they reuse (`ws-pill`, `ws-alert`,
`Alert`, `InlineConfirm`, `SubmitButton`, `ZonedTime`, `ws-empty`, `ws-pager`).
**Method:** static review only. I didn't run Docker, Playwright or `next build`. I worked out
contrast from the token values in `design-system/tokens.css`.
**Reviewer:** ui-ux, 2026-12-24.

## Summary

The kit follows the proposal's structure. It reuses 004 parts, works as plain form posts, adds no
new `--ds-*` or `--ws-*` tokens, and every text pair passes WCAG AA contrast in Light and Dark (see
the table at the end). These components will be reused by 006, 007, 011 and 012, but four problems
would carry into every editor:

- an HTML form nested inside another form (media picker);
- the publish panel and the editor post separate forms;
- Discard and the media picker don't stay in step with React state;
- counter announcements read the wrong message once the text goes over the limit.

Fix 1–8 before any page uses these components. Fixes 9–20 can follow in the same task series.

## Ordered list of material fixes

### Blocking (fix before the editor and media pages are built on the kit)

**1. Media picker puts a form inside the editor form**
`components/MediaPicker.tsx:154` renders `DropZone`, and `components/DropZone.tsx:120` renders a
`<form>`. `MediaPicker` always sits inside the editor `<form>`, and HTML does not allow one form
inside another. The parser drops the inner form tag, so without JavaScript the "Upload" button
submits the whole editor form to the editor action. With JavaScript, the hidden `csrf` and
`file` inputs join the editor's form data.
*Change:* add a `bare` prop to `DropZone` (or detect when it sits inside a picker). When set,
render a `<div>` in place of the `<form>`, keep the XHR upload path, and leave out the
`<noscript>` submit button. The no-JavaScript path is already covered by the picker link
(`/workspace/media?pick=…`). Also render the `<dialog>` through `createPortal(…, document.body)`
so no form controls in the dialog (the filter field, tiles) belong to the editor form.

**2. Publish panel and editor are separate forms, so two blue buttons show and unsaved edits can
be lost**
`components/PublishPanel.tsx:157` posts its own form `adm-publish-form`.
`components/UnsavedGuard.tsx:137–143` makes Save draft primary while the form has unsaved
changes, and `PublishPanel.tsx:292` is always `ws-btn primary`. This causes three problems:

- While the editor has unsaved changes the page has two primary buttons. The proposal (§3) allows
  one: Save draft until the item is saved, then Publish.
- Clicking Publish publishes the last saved draft and drops the unsaved edits. A submit button
  is not a link, so the guard never sees the click.
- Slug and visibility changes in the panel are not saved by Save draft.

*Change:*

- (a) Give every control in the panel `form={editorFormId}` (radios, date, time, slug,
  `publishMedia`, slot children) and the primary button `form={editorFormId} name="intent"
  value={model.primary}`. One form then posts both the fields and the intent, and the server
  saves first, then publishes.
- (b) Remove the separate `<form id="adm-publish-form">`.
- (c) Let `UnsavedGuard` set `data-dirty` on the form. Add CSS
  `.adm-panel:has(~ * [data-dirty]) …`, or read it from a small client island, to show the
  primary as `secondary` while unsaved changes exist, so only one button is blue.

  If the API needs separate save and publish calls, keep one form and branch on `intent` in the
  server action.

**3. Discard and the media picker don't update React state or the unsaved-changes flag**
- `UnsavedGuard.tsx:134` uses `type="reset"`. `BilingualField.tsx:112` keeps `value` in React
  state, so a native reset does not set the state back. The text and the counter keep the
  edited value while the guard reports "No changes".
- `MediaPicker.tsx:52, 95` change the hidden input through React. That fires no `input` or
  `change` event, so choosing or removing an image never marks the form as unsaved. The owner
  can then leave without the guard and lose the change.

*Change:*

- `BilingualField`: make the inputs uncontrolled (`defaultValue`). Derive the counter from an
  `onInput` ref, and listen for the form's `reset` event to set the count back.
- `MediaPicker`: after each `setChosen`, dispatch
  `new Event('change', { bubbles: true })` on the hidden input (use a ref and `useEffect` on
  `chosen`). Also listen for `reset` on the closest form to restore `value`.

**4. Counter announcements read "near" when the text goes over the limit**
`BilingualField.tsx:136–144`: `shouldAnnounce` is true when the level moves into `over`, but the
template chosen is `l === 'at' ? counterAt : counterNear`. Pasting past the limit, or typing one
character past it, therefore announces "Title, English: 241 of 240 characters". Deleting from
`at` back to `near` also announces again.
*Change:* map each level to its own message: `near` → `counterNear`, `at` → `counterAt`,
`over` → `counterOver` with the label and language added (the inline error already shows it).
Announce only rising changes (`rank(next) > rank(prev)`), as the proposal asks: "only at 90%
and at the limit". Add this case to `admin.test.ts`.

**5. Moving a row gives no announcement, loses focus, and shows a drag handle that doesn't
work**
`components/DataTable.tsx:109–131` posts Move up and Move down, and the page reloads with focus
at the top. `movedPosition` and the `moved` copy exist but nothing renders them. §5.2 and §7
require the announcement "Alpha CMS moved to position 2 of 9" and focus kept on the moved row's
button. At `DataTable.tsx:97–100` the `grip-vertical` icon shows with no drag support. C6 says
the handle appears only with JavaScript drag, so for now it promises something that doesn't
work.
*Change:*

- Have the move action redirect to `?moved={id}&dir={up|down}`.
- Add `moved?: { id: string; dir: 'up' | 'down' }` to `DataTable`. Render
  `<p role="status" className="adm-sr">{fill(t.moved, …)}</p>` and `autoFocus` the same-direction
  button on that row. If that button is now disabled at the first or last position, focus the
  other one.
- Hide the grip until a drag enhancement mounts. Show only the position number.

**6. The publish panel uses fixed ids, and the compact variant is missing**
`PublishPanel.tsx:125–126, 157, 189, 253` hard-code `adm-publish-title`, `adm-publish-form`,
`adm-when` and `adm-slug`. The Résumé page (§5.8) shows two compact panels on one page (EN and
VI), so the ids repeat and the labels point at the wrong panel. The proposal's compact panel
(state and visibility only; no schedule, no slug: §5.7, §5.8) does not exist, because the When
fieldset always shows for unpublished items.
*Change:*

- Take an `idBase` prop, or use `useId` in a small client wrapper, and build every id from it.
- Add `compact?: boolean`. When it is set, drop the When fieldset, the slug, and the
  dependent-media block, and render the heading at the level the caller passes
  (`headingLevel`), so two cards can nest under the page's own h2.

**7. Draft primary never says "Schedule", and the date and time show when "Now" is chosen**
`publish.ts:27` takes `scheduleChosen`, but `PublishPanel.tsx:106` never passes it, so a draft
always says **Publish**, even with Schedule selected. `PublishPanel.tsx:209–229` show the date
and time inputs whatever the radio says.
*Change (works without JavaScript):*

- Render both labels in the primary button:
  `<span className="adm-when-now">{t.publish}</span><span className="adm-when-later">{t.schedule}</span>`.
  Toggle them with
  `.adm-panel-form:has(input[name=when][value=schedule]:checked) .adm-when-now { display:none }`
  and the inverse rule.
- Hide the fields with the same pattern:
  `.adm-radios:has(input[value=now]:checked) .adm-when-fields { display:none }`.
- Give the zone note an id and point both inputs' `aria-describedby` at it, so screen readers
  hear "Times are in GMT+7" with each one.

**8. Below 64 rem the panel has no collapsible summary, and long text fields stay side by side at
768 px**
§5.3 asks for the panel to show "above the form as a collapsible summary ('Draft · Private ·
Saved 14:02 GMT+7 ▾')" below 64 rem, while the DOM keeps it after the form. `admin.css:267–273`
only removes the sticky position, so at 768 px and 320 px the owner has to scroll past the whole
form to publish. §7 asks for long text fields to stack at 768 px; `admin.css:211–215` puts every
field side by side from 640 px.
*Change:*

- Wrap the panel body in `<details open>` with a `<summary>` that holds the StatusBadge and
  saved time. Below 64 rem, place it first with CSS: make the editor layout a grid and give the
  panel `order: -1` only *visually*. Keep the DOM order, as §7 requires. Above 64 rem, force it
  open and hide the summary.
- For textareas, add
  `@container (min-width: 40rem) { .ds .adm-bilingual:has(textarea) .adm-bi-grid { grid-template-columns: 1fr } }`
  and give them a separate side-by-side rule at `@container (min-width: 52rem)`.

### Important

**9. Status badge: move the info tone into the 004 Pill, and let long badges wrap**
`StatusBadge.tsx:30` and `admin.css:10–14` add `.ws-pill.adm-info`. Its tint is
`color-mix(accent 8%)`, while 004's `ws-alert.info` uses `--ds-accent-surface`, so there are now
two "info" blues. Since 006, 007, 011 and 012 will use the badge, info is a Pill tone and belongs
next to `ok`, `bad`, `warn` and `unknown`. Separately, `admin.css:15–18` sets
`flex-wrap: nowrap` on top of `.ws-pill`'s `line-height: 1` and 999 px radius. "Đã lên lịch 26
thg 12, 2026 09:00 GMT+7 · Riêng tư" then overflows a 288 px stacked table cell at 320 px, or
wraps inside a span into a cramped blob.
*Change:*

- Move the rule into `workspace.css` as `.ds .ws-pill.info { color: var(--ds-accent);
  border-color: color-mix(in srgb, var(--ds-accent) 30%, transparent); background:
  var(--ds-accent-surface); }`. Contrast is 4.81 : 1 Light and 4.52 : 1 Dark, both passing. Add
  `'info'` to `Pill`'s `kind` in `workspace/components/Alert.tsx` and have `StatusBadge` use
  `ws-pill info`. Delete `.adm-info`.
- In `.adm-badge`, use `flex-wrap: wrap; row-gap: 0.125rem; line-height: 1.3;
  padding-block: 0.1875rem; border-radius: var(--ws-r-ctl)`. The capsule only reads correctly on
  one line.
- Wrap the scheduled time in `ws-time` so its numbers align.
- Make `zone` and `lang` required when `state === 'scheduled'`, using a discriminated prop type.
  At the moment a scheduled badge with no time is possible.

**10. Upload copy states things that aren't true for some files, and the done row has no next
step**
- `locales/en.ts:65`: `uploadedClean` ("Location and camera data removed") is shown for PDFs
  too. For PDFs the proposal says "Author and software details are removed." (§5.8). A privacy
  claim must be accurate. Add `uploadedCleanPdf` and choose it by MIME type in
  `UploadRow`/`DropZone`.
- `locales/en.ts:59` and `MediaPicker.tsx:154`: the picker accepts images only, but its drop label
  says "JPEG, PNG, WebP or PDF". Add `dropLabelImages` and pass `label` to `DropZone`.
- `DropZone.tsx:84` sets `{ kind: 'done' }` with no `altHref`, so the "Add alt text" link in
  `UploadRow.tsx:49` never appears. Build it from `u.id`: `/workspace/media/{id}#alt`.
- Refused rows can't be removed and pile up. Add a `t.dismiss` button; the copy already exists.

**11. Focus is lost when a button that removes itself is pressed**
- `MediaPicker.tsx:95`: Remove unmounts itself. Move focus to `trigger.current`.
- `DropZone.tsx:75` and `UploadRow.tsx:39`: Cancel removes the row without telling the live
  region. Announce "{name} cancelled" and focus the file input.
- `UnsavedGuard.tsx:126`: Stay closes the leave bar and focus falls to `<body>`. Store the
  clicked anchor in a ref inside `click`, and focus it again on Stay or Escape.

**12. Leave bar: Save draft doesn't continue to the link, and the bar's position is a fixed
guess**
`UnsavedGuard.tsx:109` saves and stays on the page, so the owner has to find the link again. The
bar offers three choices, so Save draft should mean "save, then go".
`admin.css:372` uses `bottom: 4.5rem`, assuming a one-row action bar. At 320 px the action bar
wraps to two rows, and with the phone bottom bar (C2) it sits higher, so the leave bar overlaps
it.
*Change:*

- Add `<input type="hidden" name="next" value={pending} form={formId} />` while the bar is
  open. The save action redirects to `next` only when it starts with `/workspace/`. Reuse the
  `pickerHref` rule.
- Render the leave bar *inside* `.adm-actionbar` as its first row, using `flex-basis: 100%`, so
  no offset is needed.

**13. Dialog backdrop uses a shadow value as a background**
`admin.css:436–438` sets `background: var(--ws-overlay)`, but `--ws-overlay` is a `box-shadow`
value (`workspace.css:13`). The declaration is invalid, so the backdrop falls back to the
browser default and the dialog has no raised edge.
*Change:* `.adm-dialog { box-shadow: var(--ws-overlay); }` and
`.adm-dialog::backdrop { background: color-mix(in srgb, var(--ds-canvas) 72%, transparent); }`.
Both use existing tokens only.

**14. A dashed border appears outside drop targets**
`admin.css:251` gives `.adm-omitted` a `1px dashed` border. §5.6 reserves dashed for drop
targets, the one exception to the solid Rule.
*Change:* `border: 1px solid var(--ds-rule)`.

**15. A filtered empty list says the whole list is empty**
`DataTable.tsx:77–78` renders the same `empty` node for "no projects yet" and for "no archived
projects". The second tells the owner something false and offers "+ New project" in the wrong
context.
*Change:* add `emptyFiltered?: ReactNode`. When `!canReorder(query)` and there are no rows,
render it with a link to the unfiltered view (`filterHref(base, query, filterKey, null)`). Copy:
`filteredEmpty: 'Nothing matches this filter.'` / `'Không có mục nào khớp với bộ lọc này.'` and
`showAll: 'Show all'` / `'Hiện tất cả'`.

**16. Stacked rows: the table's width decides the layout, cells stay usable, and the order
matches the proposal**
- `admin.css:110` uses a viewport `@media (max-width: 47.99rem)` even though `.adm-table-wrap`
  is already a container (`admin.css:42`). With the 768 px rail, the content column is narrower
  than 48 rem while the viewport is not, so rows don't stack. Use
  `@container (max-width: 47.99rem)`.
- `admin.css:73–83` sets `display:flex` on the `<td>` elements themselves (`.adm-grip`,
  `.adm-actions`). That breaks table-cell layout, which shows as misaligned borders and row
  heights. Put a `<div>` inside the cell and put the flex rule on that.
- Stacked order: §5.2 asks for title, badge, then meta and the move buttons. The order cell
  currently comes first. In the stacked rule, make the `tr` a grid and give `.adm-grip`
  `order: 2`, or show the position number inline with the title.
- Row actions: §6.5 asks for the `ellipsis` overflow menu *on phones*. From 48 rem up, render
  `rowActions(row)` inline and keep the disclosure for stacked rows only.

### Copy (EN/VI)

**17. Copy fixes**

| File:line | Now | Change |
| --- | --- | --- |
| `en.ts:124` | `Also publish {n} images used here` ("1 images") | Add `dependentMediaOne: 'Also publish 1 image used here'` and pick by `n` |
| `vi.ts:52` | `Vượt giới hạn {limit} ký tự {n} ký tự.` (says the number twice; reads badly) | `Vượt quá {n} ký tự so với giới hạn {limit}.` |
| `vi.ts:53` / `en.ts:56` | `Đã bỏ qua ở {language}. Ẩn trên các trang /{code}.` | `Không có bản {language}. Mục này bị ẩn trên các trang /{code}.` · EN `Omitted in {language}. Hidden on /{code} pages.` stays |
| `vi.ts:56, 79, 105` | `Huỷ`, `Huỷ lịch` | 004 writes `Hủy`: use `Hủy`, `Hủy lịch` (and `Hủy lịch? …` at `vi.ts:113`) |
| `vi.ts:5` | `Hồ sơ năng lực` | 004 uses `Hồ sơ` for Profile (`workspace/locales/vi.ts:141`), so the two nav items look alike. Use `Dự án & kinh nghiệm`, or keep `Portfolio`, a loanword Vietnamese professionals use; confirm with the owner |
| `vi.ts:90` | `Ngay` | `Ngay bây giờ` |
| `vi.ts:37` | `… đến vị trí {n} trên {total}` | `{name} đã chuyển đến vị trí {n}/{total}` |
| `vi.ts:43` | `{language} chưa đủ` | `Bản {language} chưa hoàn chỉnh` |
| `vi.ts:69–71` | `Chưa lưu gì.` | `Không có gì được lưu.` (the action has finished; "chưa" means "not yet") |
| `vi.ts:28` | `Chưa có gì bị thay đổi.` | `Không có gì bị thay đổi.` |
| `vi.ts:17` | `…; lưu được khi API hoạt động lại.` | `…; bạn có thể lưu khi API hoạt động trở lại.` |
| `vi.ts:74` / `en.ts:79` | `Gỡ` / `Remove` | `Gỡ ảnh` / `Remove image`, so the button makes sense out of context |
| `vi.ts:86` | `Hiển thị` | `Chế độ hiển thị` ("Hiển thị" on its own reads as a verb, "display") |

### Accessibility and inventory details

**18. Icon inventory marks icon-only buttons as "visible"**
`design-system/icons/inventory.ts:94–96, 101` (`Reorder`, `MoveUp`, `MoveDown`, `More`) are used
as icon-only buttons (`DataTable.tsx:113–139`), but the inventory says `label: 'visible'`. The
icon gate then doesn't require the accessible-name check that 004 applies to `Copy` and
`ShowPassword`.
*Change:* set `'icon-only'` on all four and update the matching DESIGN.md rows (lines 311–313
and 318). Also fix the column alignment of the `VisibilityPrivate` row at `DESIGN.md:305`.

**19. Language of parts, a new-tab link, and repeated labels**
- `BilingualField.tsx:163` and `:124`: the column heading "Tiếng Việt" in the EN workspace, and
  "English" in VI, need `lang="vi"` / `lang="en"` (WCAG 3.1.2). Add `lang={code}` to the
  `.adm-bi-head` element.
- `PublishPanel.tsx:153`: `target="_blank"` with no notice. Add
  `<span className="adm-sr"> ({t.opensNewTab})</span>` with the copy "opens in a new tab" /
  "mở trong thẻ mới".
- `PublishPanel.tsx:142–144`: a visually hidden `<dt>` says "Published" and the `<dd>` repeats
  "Published …", so screen readers hear it twice. Make the `<dt>` visible (`t.stampLabel`:
  "Published" / "Since") and keep only the `ZonedTime` in the `<dd>`.
- `BilingualField.tsx:56`: "required" exists only in hidden text, and the inputs carry no
  `aria-required`. Add `aria-required` to each input that isn't omitted. Show the marker
  visibly if the 004 fields do; `workspace/components/fields.tsx` is the reference.

**20. Media picker details**
- `admin.css:444`: `minmax(10rem, 1fr)` gives one column inside the 320 px dialog. §7 asks for
  two. Use `repeat(auto-fill, minmax(min(10rem, calc(50% - 0.375rem)), 1fr))`.
- `MediaPicker.tsx:120`: the name filter gives no result count to screen readers. Add a polite
  `adm-sr` status with "{n} images" / "{n} ảnh".
- `MediaPicker.tsx:130`: the tile's `aria-label` hides the "No alt text" pill. Add
  `aria-describedby` that points at the pill.
- `MediaPicker.tsx:62`: the field label is a plain `span`. Make the picker a
  `role="group" aria-labelledby` group, so the Choose and Remove buttons announce which image
  field they belong to.

## Verified as matching the proposal

- StatusBadge uses the success tint only for Published · Public (`status.ts:28, 36`). Every other
  combination carries hidden ", not on the website" text and reads in full. Icons match §9.
- BilingualField: the container query is at 40 rem (640 px), each input has `lang="en"` /
  `lang="vi"`, the accessible name is "Title, English" (which includes the visible "English", so
  2.5.3 Label in Name passes), and characters are counted as code points the way the API counts
  them. Hint and counter are linked through `aria-describedby`.
- ValidationSummary is `role="alert"`, takes focus, has one link per problem that moves focus to
  its field, and its plain anchors still work without JavaScript.
- MediaPicker: native `<dialog>` with `showModal()`, Escape, Cancel and backdrop click all return
  focus to the trigger, and the no-JavaScript link goes through `pickerHref`, which accepts
  workspace paths only.
- Lifecycle actions use 004 `InlineConfirm`. Delete is offered only for drafts and archived items
  (C11).
- Upload milestones are announced only at started, 50%, done and refused, and the rows use native
  `<progress>`.
- `prefers-reduced-motion` turns off transitions on every `adm-` element.
- No new tokens. The only new colour mix is `.adm-info`, which fix 9 replaces with
  `--ds-accent-surface`.

## Contrast check (token values, WCAG 2.2 AA)

| Pair | Light | Dark |
| --- | --- | --- |
| Info pill text (`adm-info`, current) | 4.79 | 5.02 |
| Info pill text on `--ds-accent-surface` (fix 9) | 4.81 | 4.52 |
| Success pill (`ok`) | 5.50 | 7.90 |
| Neutral pill (`unknown`, muted on Sunken) | 6.11 | 8.50 |
| Counter near/at (warning on surface) | 6.80 | 8.86 |
| Field error / over (error on surface) | 6.57 | 7.71 |
| Validation summary text (error on 7% tint) | 5.86 | 6.73 |
| Drop zone dashed border vs Sunken (non-text, 3 : 1) | 3.20 | 5.17 |
| Focus ring (accent) vs Sunken | 4.90 | 7.02 |

All pass. The tile border (Rule on surface, 1.28 / 1.41) is below 3 : 1, but the thumbnail and
the file name mark out each tile, and the focus ring passes, so this is not a 1.4.11 failure.

## Applied (frontend, 2026-12-24)

Fixes 1–8 and 10–20 are in `apps/web/src/features/admin/**`, with fix 18 also touching the icon
inventory, its test allow-list and `DESIGN.md`. Checks: web unit tests (115 pass), typecheck, lint
and prettier on the admin and design-system folders. Nothing has been run in a browser.

| Fix | Status | Notes |
| --- | --- | --- |
| 1 | Done | `DropZone` has `bare` (a `<div>`, no `<noscript>` submit); `MediaPicker` uses it and portals its `<dialog>` into the nearest `.ds`, outside the editor form. |
| 2 | Done | One form: every panel control, the hidden `csrf` and `hidden` fields, and the primary button carry `form={editorFormId}`. The editor form must not render its own `csrf` or the panel's `hidden` fields. `UnsavedGuard` sets `data-dirty` on the form and CSS demotes the panel's primary while it is set. The server saves first, then acts on `intent` (use `resolveIntent`). |
| 3 | Done | `BilingualField` inputs are uncontrolled and re-count on the form's `reset`; `MediaPicker` dispatches `change` on its hidden input and restores `value` on `reset`. |
| 4 | Done | Each level has its own message (`counterMessageKey`, new `counterOverLive`), and only rising changes announce. Unit-tested. |
| 5 | Done | `DataTable` takes `moved` (announces `t.moved`, `autoFocus` on the same-direction button, flipping via `moveFocusTarget` when it is disabled); the grip icon is gone. The move action must redirect to `?moved={id}&dir=up\|down`. |
| 6 | Done | `idBase` (default from `useId`), `compact` (visibility only) and `headingLevel` on `PublishPanel`. |
| 7 | Done | The draft button holds both labels and CSS swaps them with the `when` radio; the date and time fields hide for "Now"; both inputs point `aria-describedby` at the zone note. |
| 8 | Done | `PanelDetails` (client island: open from 64rem, collapsed summary below). Pages put form and panel in `.adm-editor` (the panel shows first below 64rem, DOM order is unchanged). Textarea fields stack until 52rem. |
| 9 | **Partly deferred** | Only the badge wrap, line height, radius and `ws-time` are done, and `StatusBadge` now requires time, zone and lang when scheduled. `.adm-info` stays; the move into 004's `Pill` waits until 005 is rebased onto the final 004. |
| 10 | Done | `uploadedCleanPdf` by MIME type, `dropLabelImages` in the picker, the alt link from `u.id`, and a Dismiss button on refused rows. |
| 11 | Done | Remove focuses the trigger; Cancel announces and focuses the file input; Stay and Escape focus the link that was clicked. |
| 12 | Done | The leave bar sits inside the action bar as a full-width first row, and carries `name="next"`. The save action must redirect only to `safeReturnPath(next, …)`. |
| 13 | Done | Shadow on the dialog, `color-mix` on the backdrop. |
| 14 | Done | Solid border on `.adm-omitted`. |
| 15 | Done | `emptyFiltered` (default: note plus "Show all" link). |
| 16 | Done | Container query, flex moved to inner `.adm-cell` divs, stacked order via grid `order`, inline row actions from 48rem (the disclosure only for stacked rows). |
| 17 | Done except one | Plurals, `counterOver`, `omittedGeneric`, `Hủy`, `Ngay bây giờ`, moved, incomplete, "nothing saved", `Không có gì bị thay đổi`, offline, `Gỡ ảnh`, `Chế độ hiển thị`. **`Hồ sơ năng lực` is left as it is (owner decision).** |
| 18 | Done | Four icons are `icon-only` in the inventory, the `iconOnly` allow-list and DESIGN.md; the `VisibilityPrivate` row is realigned. |
| 19 | Done | `lang` on the column headings, "opens in a new tab", a visible `<dt>` with the date alone in the `<dd>`, `aria-required` on the inputs. No visible required marker, since 004's fields have none. |
| 20 | Done | Two-column picker grid, the polite result count, `aria-describedby` to the "No alt text" pill, and a labelled `role="group"`. |
