# Feature 004 — Design proposal

**Impeccable brief · Owner workspace · Approved 2026-12-22 (UX1–UX5), refined 2026-12-23 (W1–W8)**

Applies [DESIGN.md](../../DESIGN.md) tokens, type, controls, brand and icon rules,
plus its [Owner workspace](../../DESIGN.md#owner-workspace-modern-saas-minimalism)
layer: Modern SaaS Minimalism for `/workspace/*`, with Bright Ocean Blue, native
system type, Lucide, Light/Dark/System, English and Vietnamese. The public site
keeps Editorial Minimalism unchanged. Comps: the "Feature 004 workspace and
sign-in refinement" design canvas (desktop and phone, light and dark). The [specification](spec.md) holds the requirements;
this brief covers only the visual and UX layer.

## 1. Job and audience

| Who | Arrives from | Needs | Mode |
| --- | --- | --- | --- |
| The owner, at a desk | Bookmark, typed URL | Sign in fast, check platform health, manage sessions | Operate |
| The owner, on a phone | Bookmark, possibly on mobile data | The same, one-handed, in under 30 seconds | Operate |

The workspace is an **Operate** surface. The public site is Read. Ambition shows
as precision, density where it helps and complete states, not decoration.

## 2. Outcome and proof

- **Primary tasks:** sign in; read health at a glance; revoke a session; change
  the password.
- **Proof that it works:** every figure on screen comes from a real response with
  the time of that response. Nothing is shown for a module that does not exist.
- **Product truth:** one owner and a small, honest surface. Navigation lists only
  the modules that work (at most Overview, Account, Sessions and Security activity
  in 004), and the design does not pretend otherwise.

## 3. Selected direction

**Same tokens, a different room (refined, W1–W8).** The first build read as a
debug page: unframed fields, no surface hierarchy, progress copy. The workspace now
uses Modern SaaS Minimalism on the shared tokens:

- **Surfaces.** A Chrome sidebar and header, content on Canvas, grouped data in
  bordered cards and panels (10 px corners, no shadow), wells on Sunken. Only
  floating layers (menus, the phone sheet) cast a soft shadow.
- **Sign-in family.** One layout for sign-in, the code step, enrollment, recovery
  codes and reauthentication: a top bar ("Back to website", language, appearance)
  and a centred card with the monogram.
- **Controls.** 48 px sign-in fields and primary button, 44 px elsewhere, 6 px
  corners, an icon-only show/hide password button, tinted alerts with icon and
  text, and a pending state with a loader.
- **Fixed type scale** (Operate): 24 / 15–16 / 15 / 13 px. The Code role shows
  technical values: version, times, keys, codes.
- **Blue** marks the current navigation item (Accent surface fill), links and the
  single primary action on each page.
- **Feedback colours** appear only with a text label and an icon.
- **Real data only.** Each value comes from a live response; modules without an
  API are hidden; no progress or "coming soon" copy.

**Anti-goals:** fake KPI tiles, charts without data, latency or uptime figures the
API does not report, "coming soon" items, greyed-out future modules, gradients,
glass, side stripes, avatar placeholders, welcome hero, modal-first confirmations,
and the public header or footer in the workspace.

## 4. Routes and navigation

```text
/workspace/sign-in                  Sign in: password, then code (no shell)
/workspace/enroll                   Authenticator enrollment (enrollment-only session, no shell)
/workspace                          Overview
/workspace/settings/account         Account (password, authenticator, recovery codes)
/workspace/settings/sessions        Sessions
/workspace/settings/security        Security activity
```

All are `noindex`, outside the sitemap, and never statically cached. A route
appears in navigation only once its page and API work (W3).

**Desktop (≥ 64 rem):** Chrome sidebar, 248 px, collapsible to 72 px (W4).

```text
┌────────────────┬───────────────────────────────────────────────┐
│ [NNK] Workspace ⇤│                       [文A EN ▾] [☀ ▾] │ (◯ owner ▾)│
│────────────────│───────────────────────────────────────────────│
│ ▦ Overview     │  Overview                Checked 14:32 GMT+7 [↻]│
│ ⚙ Account      │  ┌ API ──────────┐ ┌ Database ─────┐            │
│ ▭ Sessions     │  └───────────────┘ └───────────────┘            │
│ ⛨ Security     │  ┌ Account security ───────────────┐            │
│────────────────│  └─────────────────────────────────┘            │
│ ↗ Website      │                                                 │
└────────────────┴───────────────────────────────────────────────┘
```

- **Collapse** is a form post to `/workspace/preferences/sidebar`, which sets the
  `ws_sidebar` cookie and returns to the page, so it works without JavaScript.
  Collapsed items keep their accessible names and show a tooltip.
- **Tablet (48–64 rem):** the sidebar starts collapsed unless the owner expanded it.
- **Phone (< 48 rem):** no sidebar. The header holds a menu button, the monogram
  and the account menu. The menu button opens the navigation sheet (a `<details>`
  disclosure, so it works without JavaScript). Once three or more primary modules
  work, a labelled bottom bar returns (UX3, restored by rule): Overview, Account,
  Sessions, Security, each with icon and visible label.
- **Account menu** (header, every width): username and "Signed in 23 Dec 2026,
  14:02 GMT+7"; on phones also language and appearance; then Back to website and
  Sign out. It uses the 003A dropdown behaviour.

## 5. Pages

### 5.1 Sign in

No shell, no navigation. The sign-in layout (§3): top bar with "Back to website"
and the compact dropdowns, one 400 px card centred on desktop, borderless and
top-aligned on phones, so the keyboard never covers the button.

```text
                       [EN ▾] [◐ ▾]
          [NNK]
          Sign in
          Owner workspace

          Username
          [______________________]
          Password
          [__________________ 👁]       ← icon-only show/hide, JavaScript only

          [      Sign in      ]          ← single primary button

          ⓘ Your session expired. Sign in again.   (only when relevant)
```

- Fields use `autocomplete="username"` and `current-password`, so password
  managers fill them. No "remember me" and no "forgot password" link: a lost
  password is an operator reset, and a link would lead nowhere.
- **Code step** (same page, after a correct password): "Enter the 6-digit code
  from your authenticator app", one numeric field with `inputmode="numeric"` and
  `autocomplete="one-time-code"`. Below it, a text link "Use a recovery code"
  swaps the field for a recovery-code field (shown once US6 ships). "Start over" returns to the password
  step. The challenge lasts 5 minutes; on expiry the page returns to the password
  step with "That took too long. Sign in again."
- **Messages** sit under the heading in a live region, with icon and text:
  - any failed step: "Those details didn't work. Check them and try again." (identical for
    username, password, code and recovery code);
  - rate limited: "Too many attempts. Try again in 10 minutes." (no credential hint);
  - expired session: neutral info, not an error;
  - unavailable: "The workspace can't be reached right now. Try again shortly.";
  - submitting: button reads "Signing in…" with the loader icon and stays
    disabled (W7).

### 5.1a Enrollment (first sign-in, after a recovery code, or after an operator reset)

The sign-in layout with a 560 px card, in two steps (W6): **Connect app** (scan or
enter the key, then verify) and **Save recovery codes**. Only Sign out is
available.

```text
          [NNK]
          Set up your authenticator   ① Connect app ─ ② Save recovery codes
          The workspace needs a second step at every sign-in.

          [  QR code  ]   Can't scan? Enter this key:
                          JBSW Y3DP EHPK 3PXP …     [Copy]

          Code from the app
          [______]
          [  Verify  ]                         Sign out
```

1. **Connect app.** The QR code (always on white) and the grouped setup key in a
   Sunken well are rendered in the page body only, never in a URL or image request.
   The key's copy button is icon-only and named. "Key expires at 14:12 GMT+7".
   A wrong code shows the generic code message. After 10 minutes the key expires:
   "This setup key expired. A new one is shown."
2. **Save recovery codes.** An info alert ("Each code signs you in once if you lose
   your phone. This is the only time they are shown."), ten numbered codes in a
   Sunken well, two columns (one on phones), Copy and Download .txt. "I have saved
   these codes somewhere safe" is a required checkbox before "Continue to
   workspace". The codes are never shown again.

### 5.1b Confirm it's you (reauthentication)

Password change, authenticator replacement and recovery-code regeneration open an
inline panel (Canvas inset in the card, lock icon) in place of the section's form, not a modal: "Confirm it's you" with
password and code fields and a Confirm button. It is skipped if the owner
confirmed in the last 5 minutes. Failures use the generic message and count toward
the rate limit.

### 5.2 Overview

Shows only what the health checks and the session report: two health cards
(API, Database) and an Account security panel. No other figures.

```text
Overview                                     Checked 14:32:05  [↻ Refresh]
──────────────────────────────────────────────────────────────────────────
✓ API             Alive            Version 0.4.0
──────────────────────────────────────────────────────────────────────────
✓ Database        Ready            Migrations applied
──────────────────────────────────────────────────────────────────────────
```

- **States** (spec FR-045), each with icon and text, never colour alone:

  | State | API row | Database row | Page message |
  | --- | --- | --- | --- |
  | Loading | Skeleton | Skeleton | — |
  | Healthy | ✓ Alive | ✓ Ready | — |
  | Degraded | ✓ Alive | ✗ Not ready, as reported: "Unavailable", "Migrations pending", "Migrations failed" or "Schema incompatible" | Warning: "The database isn't ready. Sign-in and saving may fail." |
  | Unavailable | ✗ Not responding | ? Unknown | Error: "The API isn't responding, so the database state is unknown." Retry |
  | Unknown | ? Unknown | ? Unknown | "The health check returned something unexpected." Retry |

  Unknown uses the `circle-question-mark` icon and secondary text, so it never
  reads as a failure. When the API is down, the database row never says "down".
- **Refreshing:** the previous rows stay visible but are marked "Checking…" in
  place of the time, and they are all replaced by the new response.
- **Refresh:** manual, and once when the tab regains focus. No polling (UX1).
- Times show the owner's zone with its label (W5), the ISO value in `<time>`.
- **Account security panel** (from `GET /auth/session` and, once US5 ships,
  `GET /owner/account`): two-step verification "On · Authenticator app"; this
  session "Signed in 23 Dec 2026, 14:02 GMT+7"; "Session ends 24 Dec 2026, 02:02
  GMT+7 or after 60 min idle"; recovery codes remaining once the account API
  reports them; Sign out. Recent security activity (latest 5 events, link to the
  full page) appears once US7's API ships.

### 5.3 Account

Two sections divided by a rule. Changing the password is the only primary action.

- **Profile, read only:** username and account created date. There is no
  editable profile in 004.
- Each sensitive action opens "Confirm it's you" (5.1b) first.
- **Change password:** current password, new password, confirm new password.
  - The rules are shown before typing: "At least 12 characters. Avoid common
    passwords." The rule that failed is announced inline.
  - On success: "Password changed. 2 other sessions were signed out."
- **Authenticator:** status "On, set up 22 Dec 2026" and "Replace
  authenticator", which runs the enrollment steps without leaving Account. The old
  app keeps working until the new one is verified. It cannot be turned off.
  On success: "Authenticator replaced. New recovery codes are below. Other sessions
  were signed out."
- **Recovery codes:** "7 of 10 remaining" and "Generate new codes". With 2 or fewer
  remaining, a warning recommends generating new codes. New codes show once, as in
  enrollment step 2 (Save recovery codes), with "Your earlier codes no longer work."

### 5.4 Sessions

Rows, newest activity first. The current session is pinned at the top.

```text
Sessions                                    [Sign out other sessions]
──────────────────────────────────────────────────────────────────────
▭ Safari on macOS          This device
  Signed in 22 Dec, 14:02 · Active now · 203.0.113.4
──────────────────────────────────────────────────────────────────────
▭ Chrome on Android                                     [Sign out]
  Signed in 21 Dec, 08:15 · Active 3 hours ago · 198.51.100.7
──────────────────────────────────────────────────────────────────────
```

- **Confirmation is inline, not modal.** The row expands: "Sign out Chrome on
  Android? [Sign out] [Cancel]". Focus moves to Cancel and Escape cancels. The
  result is announced, and the row leaves the list.
- "Sign out other sessions" follows the same pattern at the top. It is hidden
  when only the current session exists.
- **Empty other sessions:** "This is your only active session."
- **Phones:** the same rows stack, with the action below the details.

### 5.5 Security activity

A dense, paged table on desktop, stacked rows on phones. 25 events per page,
with Newer and Older links. No filters in 004.

| Column | Content |
| --- | --- |
| Event | Icon and plain-language name: "Sign-in failed", "Session signed out" |
| Outcome | Success, Refused or Info, with icon and text |
| When | Relative time, absolute in `<time>` and tooltip |
| Source | Browser summary and address (Code role), where relevant |

- **Empty:** "No security events yet. Sign-ins, password changes and session
  changes will appear here."
- **Error:** message and Retry. The table is not half rendered.
- Events never show token, code or password fields, because none are stored.

## 6. Component inventory

| Component | Source | Use in 004 |
| --- | --- | --- |
| Appearance, LanguageSwitch (dropdowns) | 003A | Reuse unchanged |
| Icon | 003A | Reuse. New inventory entries below |
| Button, TextLink, Feedback | 002 | Reuse |
| Heading, Caption | 002 | Reuse, fixed workspace sizes |
| Brand monogram | 003A | Reuse in the sidebar, sheet and sign-in card |
| **AuthLayout** | New | Top bar (back link, dropdowns) and centred card for every no-shell page |
| **WorkspaceShell** | New | Sidebar (collapsible), header, main, phone sheet or bottom bar, skip link |
| **Sidebar / NavSheet / BottomBar** | New | One item list of working modules, `aria-current="page"` |
| **HealthCard / SecurityPanel** | New | Overview cards from live responses only |
| **Alert / StatusPill** | New | Tinted feedback with icon and text |
| **Stepper** | New | Two enrollment steps |
| **ZonedTime** | New | `<time>` with the zone label (W5) |
| **AccountMenu** | New, a native disclosure | Username, session start, Account (once it works), Back to website, Sign out; shows the name and works without JavaScript |
| **TextField / PasswordField** | New | Label, hint, inline error, show/hide toggle |
| **OtpField** | New | Six-digit code input, recovery-code variant |
| **Enrollment** | New | QR, grouped setup key, verify, recovery-code sheet |
| **ReauthPanel** | New | Inline "Confirm it's you" before sensitive actions |
| **InlineConfirm** | New | Row-level confirmation for destructive actions |
| **DataRows / Pager** | New | Sessions and events, with Newer and Older links |
| **Skeleton** | New | Loading rows at final height |

New icons (all checked for path data in the pinned Lucide 1.94.0):

| Concept | Lucide | Label |
| --- | --- | --- |
| Overview | `layout-dashboard` | visible |
| Account | `user-round-cog` | visible |
| Sessions | `monitor-smartphone` | visible |
| Security activity | `shield-check` | visible |
| Sign out | `log-out` | visible |
| Password / credentials | `key-round` | visible |
| Show / hide password | `eye` / `eye-off` | icon-only, named |
| Refresh | `refresh-cw` | visible |
| Healthy / success | `circle-check` | visible |
| Failed / refused | `circle-x` | visible |
| Private area (sign-in) | `lock-keyhole` | decorative |
| Unknown state | `circle-question-mark` | visible |
| Warning (degraded) | `triangle-exclamation-point` | visible |
| Recovery codes | `life-buoy` | visible |
| Collapse / expand sidebar | `panel-left-close` / `panel-left-open` | icon-only, named |
| API / Database | `server` / `database` | visible |
| Pending | `loader-circle` | visible, animated only without reduced motion |
| Time, info, back | `clock`, `info`, `arrow-left` | visible |

`history`, `circle-help` and `triangle-alert` are avoided: they are aliases with
no path data, like `circle-alert`.

## 7. States and ranges

- **Sessions:** 1–10 typical, with no fixed cap. Browser summaries up to about 30
  characters.
- **Events:** 0 to thousands over 180 days, always paged.
- **Vietnamese** strings run 15–30% longer. The sidebar is 248 px so that "Hoạt động
  bảo mật" fits on one line. Review the narrowest width in Vietnamese first.
- **No JavaScript:** sign-in, sign-out, password change and revocation work as
  plain form posts. Dropdowns show inline, as in 003A. The Overview shows its
  server-rendered check and time.
- **Reduced motion:** no transitions. Otherwise the 120–180 ms DESIGN.md timings
  apply.

## 8. Design decisions for approval

| # | Decision | Recommendation |
| --- | --- | --- |
| UX1 | Overview refresh | Manual, plus once on tab focus. No background polling |
| UX2 | Destructive confirmations | Inline row confirmation, not a modal |
| UX3 | Phone navigation | Four labelled items (Overview, Account, Sessions, Security). Language, appearance and Sign out in the account menu |
| UX4 | Workspace distinction | A Surface-coloured side rail plus the "Workspace" label, with no new colours |
| UX5 | Tablet rail | Icon-only rail with tooltips from 48 to 64 rem |

All five were approved as recommended on 2026-12-22, together with D1–D3
([specification](spec.md#clarifications)). UX3 is now conditional (W3), UX4 gains the Chrome
layer (W2) and UX5 is adjusted (W4).

**Refinement, approved 2026-12-23:**

| # | Decision |
| --- | --- |
| W1 | Workspace cards and panels with a 1 px Rule border, 10 px corners; controls 6 px. Public site unchanged |
| W2 | New neutral layers Chrome (dark `#131C2E`) and Sunken (light `#F1F5F9`); shadows only on floating layers |
| W3 | Navigation lists only working modules; phones use a menu sheet, and the labelled bottom bar returns once three or more primary modules work |
| W4 | Collapsible sidebar, state in `ws_sidebar` via a form post (no JavaScript needed), accessible names kept when collapsed; tablets start collapsed |
| W5 | Every time states its zone: the browser's validated IANA zone in `ws_tz`, else UTC labelled "UTC" |
| W6 | Enrollment in two steps: Connect app, Save recovery codes |
| W7 | Icons added: eye, eye-off, panel-left-close/open, server, database, loader-circle, clock, info, arrow-left; the loader is the only animated icon |
| W8 | Copy: "Owner workspace", "Private area · owner only", "Those details didn't work. Check them and try again.", "This is the only time they are shown."; progress copy removed |

## 9. Verification plan (design layer)

- Visual references for each page at 320, 768 and 1,280 px, in Light and Dark,
  EN and VI, including the collapsed sidebar, phone sheet and bottom bar.
- axe on every page and state. Manual keyboard, focus and screen-reader pass
  recorded, including the account menu and inline confirmations.
- The public pages' visual references and Lighthouse budgets stay unchanged.
