# Feature 004 — Design proposal

**Impeccable brief · Owner workspace · Approved 2026-12-22 (UX1–UX5)**

Applies [DESIGN.md](../../DESIGN.md) tokens, type, controls, brand and icon rules
unchanged: Bright Ocean Blue, native system type, Lucide, Light/Dark/System,
English and Vietnamese. The [specification](spec.md) holds the requirements;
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
- **Product truth:** one owner and a small, honest surface. Five navigation
  items is the whole product today, and the design does not pretend otherwise.

## 3. Selected direction

**Same family, different room.** The public site is a typeset essay: one column,
no layers. The workspace uses the same tokens but a different structure, so it
is never mistaken for a public page:

- A **side rail** on the Surface token, separated by a Rule line, holds the
  monogram, the word "Workspace" / "Không gian làm việc" and navigation. The
  public site has no rail and no Surface layer in its shell.
- A **work header** names the current page in the page-title role at a reduced,
  fixed size (24 px). It holds the language and appearance dropdowns and the
  account menu. There is no owner name masthead and no public link in the chrome.
- **Content** sits on Canvas in a 960 px column. Lists are rows divided by rules,
  matching the 003 entry rows, never cards or tiles.
- **Fixed type scale** (Operate): 24 / 18 / 16 / 14 px, no fluid sizes. The
  Code role shows technical values: version, times, addresses.
- **Blue** marks the current navigation item (Accent surface fill plus a 2 px
  accent bar), links and the single primary action on each page.
- **Feedback colours** (success, warning, error) appear only with a text label
  and a shape icon, never as colour alone.

**Anti-goals:** fake KPI tiles, charts without data, sparkline decoration,
"coming soon" items, greyed-out future modules, gradients, shadows, rounded cards,
avatar placeholders, welcome hero, modal-first confirmations, and public header
or footer in the workspace.

## 4. Routes and navigation

```text
/workspace/sign-in                  Sign in: password, then code (no shell)
/workspace/enroll                   Authenticator enrollment (enrollment-only session, no shell)
/workspace                          Overview
/workspace/settings/account         Account (password; second factor if D1)
/workspace/settings/sessions        Sessions
/workspace/settings/security        Security activity
```

All are `noindex`, outside the sitemap, and never statically cached.

**Desktop (≥ 64 rem):** fixed side rail, 240 px.

```text
┌────────────────┬───────────────────────────────────────────────┐
│ [NNK] Workspace│ Overview              [EN ▾] [◐ System ▾] [⏻ ▾]│
│────────────────│───────────────────────────────────────────────│
│▌▦ Overview     │                                               │
│                │  content column (≤ 960 px)                    │
│ SETTINGS       │                                               │
│  ⚙ Account     │                                               │
│  ▭ Sessions    │                                               │
│  ⛨ Security    │                                               │
│                │                                               │
│────────────────│                                               │
│  ⏻ Sign out    │                                               │
└────────────────┴───────────────────────────────────────────────┘
```

**Tablet (48–64 rem):** the rail narrows to icons with tooltips. Its labels stay
available as accessible names. A "Show labels" toggle is not added (YAGNI).

**Phone (< 48 rem):** no rail. The header keeps the monogram, page title and the
account menu. A bottom bar holds four items, each with icon and visible label:

```text
┌─────────────────────────────┐
│ [NNK]  Sessions        [⏻ ▾]│
│─────────────────────────────│
│                             │
│  content                    │
│                             │
│─────────────────────────────│
│ ▦        ⚙        ▭       ⛨ │
│Overview Account Sessions Security│
└─────────────────────────────┘
```

With four items, "More" is not needed. The account menu holds the language and
appearance dropdowns and Sign out on phones. Future features replace items as
the roadmap defines (Overview, Log activity, New post, Insights, More).

**Account menu** (header, every width): owner username, "Signed in since 14:02",
then Account, Sign out. It uses the 003A dropdown behaviour.

## 5. Pages

### 5.1 Sign in

No shell, no navigation. One 360 px column, centred vertically on desktop and
top-aligned on phones, so the keyboard never covers the button.

```text
                       [EN ▾] [◐ ▾]
          [NNK]
          Sign in to the workspace
          Private area. Owner only.

          Username
          [______________________]
          Password                [👁 Show]
          [______________________]

          [      Sign in      ]          ← single primary button

          ⓘ Your session expired. Sign in again.   (only when relevant)
```

- Fields use `autocomplete="username"` and `current-password`, so password
  managers fill them. No "remember me" and no "forgot password" link: a lost
  password is an operator reset, and a link would lead nowhere.
- **Code step** (same page, after a correct password): "Enter the 6-digit code
  from your authenticator app", one numeric field with `inputmode="numeric"` and
  `autocomplete="one-time-code"`. Below it, a text link "Use a recovery code"
  swaps the field for a recovery-code field. "Start over" returns to the password
  step. The challenge lasts 5 minutes; on expiry the page returns to the password
  step with "That took too long. Sign in again."
- **Messages** sit under the heading in a live region, with icon and text:
  - any failed step: "Those details didn't work. Try again." (identical for
    username, password, code and recovery code);
  - rate limited: "Too many attempts. Try again in 10 minutes." (no credential hint);
  - expired session: neutral info, not an error;
  - unavailable: "The workspace can't be reached right now. Try again shortly.";
  - submitting: button reads "Signing in…" and stays disabled, without a spinner
    on its own.

### 5.1a Enrollment (first sign-in, after a recovery code, or after an operator reset)

The same no-shell layout as sign-in, in three steps on one page. Only Sign out is
available.

```text
          [NNK]
          Set up your authenticator           Step 1 of 3
          The workspace needs a second step at every sign-in.

          [  QR code  ]   Can't scan? Enter this key:
                          JBSW Y3DP EHPK 3PXP …     [Copy]

          Code from the app
          [______]
          [  Verify  ]                         Sign out
```

1. **Scan.** The QR code and the grouped setup key are rendered in the page body
   only, never in a URL or image request. The key's copy button is icon-only and
   named.
2. **Verify.** A wrong code shows the generic code message. After 10 minutes the
   key expires: "This setup key expired. A new one is shown."
3. **Save recovery codes.** Ten codes in the Code role, two columns, with Copy and
   Download as text. "I have saved these codes" is a required checkbox before
   Continue. The codes are never shown again.

### 5.1b Confirm it's you (reauthentication)

Password change, authenticator replacement and recovery-code regeneration open an
inline panel in place of the section's form, not a modal: "Confirm it's you" with
password and code fields and a Confirm button. It is skipped if the owner
confirmed in the last 5 minutes. Failures use the generic message and count toward
the rate limit.

### 5.2 Overview

Shows only what the health checks report. Two rows, no tiles.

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
- Times show local time, with the full ISO time in a tooltip and `<time>`.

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
  enrollment step 3, with "Your earlier codes no longer work."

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
| Brand monogram | 003A | Reuse in the rail and on sign-in |
| **WorkspaceShell** | New | Rail, header, main, bottom bar, skip link |
| **NavRail / BottomBar** | New | One item list rendered two ways, `aria-current="page"` |
| **AccountMenu** | New, built on the dropdown | Username, session start, Account, Sign out |
| **TextField / PasswordField** | New | Label, hint, inline error, show/hide toggle |
| **StatusRow** | New | Health row: icon, label, state, detail |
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

`history`, `circle-help` and `triangle-alert` are avoided: they are aliases with
no path data, like `circle-alert`.

## 7. States and ranges

- **Sessions:** 1–10 typical, with no fixed cap. Browser summaries up to about 30
  characters.
- **Events:** 0 to thousands over 180 days, always paged.
- **Vietnamese** strings run 15–30% longer. The rail is 240 px so that "Hoạt động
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
([specification](spec.md#clarifications)).

## 9. Verification plan (design layer)

- Visual references for each page at 320, 768 and 1,280 px, in Light and Dark,
  EN and VI.
- axe on every page and state. Manual keyboard, focus and screen-reader pass
  recorded, including the account menu and inline confirmations.
- The public pages' visual references and Lighthouse budgets stay unchanged.
