# Data Model: Brand and Icons

There is no database. Everything is a file or a module in `apps/web`.

## LogoSource (`src/brand/source/provenance.json`)

| Field | Rule |
| --- | --- |
| `file` | `nnk-logo.png` |
| `originalName` | `Logo NNK chuyển sắc xanh đại dương.png` |
| `sha256` | Must match the committed file. |
| `origin` | `"AI-assisted (ChatGPT)"` |
| `approvedBy`, `approvedOn` | The owner, 2026-12-21. |

## Generated files

These are recorded in `src/brand/generated/manifest.json` with each file's hash and the source's
hash. `--check` fails on any drift.

## IconConcept (`features/design-system/icons/index.ts`, mirrored in a DESIGN.md table)

| Field | Rule |
| --- | --- |
| `name` | Semantic export, for example `ResumeDownload`. Each concept has exactly one icon. |
| `lucide` | The Lucide icon used. The same icon MUST NOT stand for two concepts. |
| `label` | `visible` or `icon-only`. `icon-only` is allowed only for the concepts listed under FR-008. |
| `labelKey` | A locale key that exists in both `en` and `vi`. |

The unit test checks that the exports, the DESIGN.md table and the locale keys all agree.
