# Editorial Minimalism

**Impeccable design brief · Feature 002 · Editorial direction approved 2026-12-20**

The [web shell and showcase](specs/002-design-system/spec.md) use the approved
type roles and light and dark palettes. [PRODUCT.md](PRODUCT.md) owns the audience,
identity and content decisions. Keep the masthead neutral until personal branding
is established.

## Reading experience

**Mode — Read.** Someone opening a technical piece on a phone should see where they
are, read the title and start the first paragraph in the opening screen. A developer
reviewing the showcase should be able to judge the same composition in Vietnamese
and English. Give the writing the most space and the strongest contrast.

Use the rhythm of a typeset essay. A quiet masthead and one fine rule lead into a
large serif title. Align the title, opening paragraph and section headings on the
same left edge. On wide screens a narrow left margin holds the section label or
specimen number, aligned with the first line of the heading. On a phone that label
becomes a line above the heading. Leave the far margin empty.

## First screen

| Position | English | Tiếng Việt |
| --- | --- | --- |
| Masthead | Design system | Hệ thống thiết kế |
| Navigation | Typography · Color · Components | Kiểu chữ · Màu sắc · Thành phần |
| Page title | Reading in two languages | Đọc bằng hai ngôn ngữ |
| Opening | Switch languages and check how the headings wrap. | Hãy đổi ngôn ngữ và xem cách các tiêu đề xuống dòng. |
| First margin label | 01 | 01 |
| First heading | Typography | Kiểu chữ |
| Footer link | Back to top | Về đầu trang |

Use this copy only in the development specimen. The masthead names the document.
The current section has a persistent underline. A change of language keeps the
reader at the equivalent section, even when the heading gains a line. Show the
current language by its own name and the selected appearance in the active
language. New visitors start in English and follow their device's appearance.

## Type

| Role | Typeface | Size / line height at default settings | Weight |
| --- | --- | --- | --- |
| Page title | Newsreader | 36–64 px / 1.18 | 500 |
| Section heading | Newsreader | 28–40 px / 1.25 | 500 |
| Subheading | Geist | 20–24 px / 1.4 | 600 |
| General body and introduction | Geist | 17–18 px / 1.65 | 400 |
| Long-form article text, future use | Newsreader | 18–20 px / 1.65 | 400 |
| Navigation and controls | Geist | 16 px / 1.5 | 500 |
| Caption | Geist | 14 px / 1.5 | 400 |
| Code, technical values and specimen numbers | JetBrains Mono | 14 px / 1.55 | 400 |

Scale text with the reader's settings. Keep natural spacing and sentence case.
Let headings wrap freely. Compare “Tiếng Việt”, “Nguyễn”, “kỹ thuật” and
“HƯỚNG DẪN” in every used weight, including adjacent lines with stacked marks.
Reject any face that clips marks or silently substitutes individual Vietnamese
letters. Test the whole page again with local serif, sans-serif and monospace
fallbacks. Deliver fonts locally with their license notices. Verify the exact
shipped files for precomposed letters and combining marks. The article style is
a specimen only. Feature 002 adds no article page.

## Semantic color tokens

Components refer to the roles below. Keep literal colors in the palette only.
System uses the same roles as the effective Light or Dark palette.

| Role | Light | Dark | Use |
| --- | --- | --- | --- |
| Canvas | `#FAF8F2` | `#181C19` | Page background |
| Surface | `#F1EFE7` | `#212823` | Open navigation or code example |
| Text | `#232621` | `#F1EFE6` | Titles, body and labels |
| Secondary text | `#5B6159` | `#B5BDB3` | Captions and supporting text |
| Accent | `#20543E` | `#97D1AF` | Links, selection and primary action |
| Accent emphasis | `#153D2D` | `#B5E5C7` | Hover and pressed action |
| Text on accent | `#FFFFFF` | `#13241B` | Text on either solid accent fill |
| Rule | `#DAD9CF` | `#3A433C` | Decorative separators only |
| Border | `#757C72` | `#869288` | Required control boundaries |
| Focus | Accent | Accent | Outer ring separated from the control by the surrounding neutral |
| Disabled text | Secondary text | Secondary text | Inactive labels and explanation |
| Disabled surface | Surface | Surface | Inactive fill |
| Disabled border | Border | Border | Inactive outline |
| Error | `#96352D` | `#FFABA3` | Error label and indicator |
| Success | `#266044` | `#9BD8B0` | Success label and indicator |
| Warning | `#784B0A` | `#F1C477` | Warning label and indicator |

Use forest green sparingly. Reserve solid color for a single primary action within
a group. The three feedback colors extend the base palettes for meaning only.
Place them on canvas or surface with a translated text label. Keep illustrations,
gradients, shadows and decorative panels out of the shell.

### Interaction states

| Control | Rest | Hover or press | Persistent cue |
| --- | --- | --- | --- |
| Prose link | Underlined accent | Accent emphasis and thicker underline | Visited links keep the same contrast |
| Navigation, language and disclosure | Text | Accent emphasis and underline | Current link underlined, disclosure names its expanded state |
| Appearance choice | Text with border | Accent emphasis and border | Check mark and selected name in accent |
| Primary button | Text on accent over accent | Same label over accent emphasis | Inset line in label color on press |
| Secondary button | Text with border | Accent emphasis for text and edge | Inset edge on press |
| Disabled button | Disabled text, surface and border | Unchanged | Explanation and unavailable state |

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
- **Masthead** — Align identity left, navigation across the middle and language
  and appearance at the end. When that row no longer fits, keep identity and a
  labeled menu button. Expand links and preferences in the document flow.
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
check the wide layout for excess space between the margin label and its heading.
