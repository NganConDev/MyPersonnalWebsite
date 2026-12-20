# Feature 002 — Browser and document state

[Plan](plan.md) · [Routes and interactions](contracts/README.md)

No database entity, migration, generated type, API operation or server session
is introduced. Only the two deliberate choices below persist.

## Stored preferences

| Cookie | Valid values | Absent, invalid or unreadable | Scope |
| --- | --- | --- | --- |
| `ds_language` | `en`, `vi` | English at the unqualified entry | `/dev/design-system` |
| `ds_appearance` | `light`, `dark`, `system` | System | `/` to cover both locale prefixes |

Expire 365 days after each explicit selection (`Max-Age=31536000` seconds).
Reads, redirects and direct links never renew this lifetime. Store only an
allowlisted enum, with the paths above, no `Domain` and `SameSite=Lax`.
Omit `Secure` only for loopback HTTP development. Require `Secure` for HTTPS
and any future production use. Refuse insecure non-loopback writes. The showcase
sets no cookies in test or production, including redirects and denied requests.

The preference controls write these two non-sensitive values directly, so
they cannot use `HttpOnly`. This policy never applies to authentication cookies.
See [cookie attribute semantics](https://developer.mozilla.org/en-US/docs/Web/HTTP/Reference/Headers/Set-Cookie).
The root-scoped appearance cookie
also travels on same-origin API requests. No backend reader or new logging.
Allowlist exact values before use. Ignore malformed or duplicate ambiguous
values. Do not copy raw values to markup, paths, headers or logs.

## Reading location

| Field | Rule |
| --- | --- |
| Locale | Explicit route segment. The unqualified entry resolves the saved choice once, then English. Unsupported segments return 404. |
| Path | One fixed showcase destination in either language. The switch changes only the locale segment. |
| Search | Preserve order, repeated parameters and encoding. Never interpret search values as redirect destinations. |
| Fragment | Stable `#typography`, `#color`, `#components`, plus `#main` and `#top` for skip and return. Unknown or absent fragment starts at the top. |

A direct link, reload or Back/Forward changes the displayed location without
writing a preference. An ordinary language selection saves the target and
navigates, even if persistence fails. The browser owns the fragment. After
navigation restore the matching heading and current link. Each language
dictionary must have identical keys for content, metadata, headings, states,
guidance and accessible labels. Pass only necessary labels to client controls.
Missing entries fail validation. Use a visibly readable English fallback with
`lang=en` for an unexpected missing localized string.

## Appearance

| Event | Selected mode | Effective palette |
| --- | --- | --- |
| First response | Valid cookie or System | Fixed mode, otherwise device preference with Light fallback |
| Select Light or Dark | Set choice immediately and attempt persistence | Selected palette regardless of device |
| Select System | Remove previous override and persist System | Current device preference |
| Device preference changes | Unchanged | Update only while following System |
| Storage write fails | Keep choice in this document | On a new document use the last readable valid choice or System |

Serialize the selected mode only. Recompute the resolved palette in CSS.
A client listener can update the visible System explanation without controlling
paint. Reconcile restored documents on `pageshow` when returning from browser
history. Do not overwrite a current in-memory selection on a failed write.

## Transient controls

The compact disclosure starts closed. Opening enables its contents in tab
order. Dismissal, section selection and a switch to wide layout clear its open
state. Track current section by valid fragment, with no selected section at
the top. Focus, hover, pressed and disabled examples have no persistent state.
