# Merge queue

The order in which feature pull requests should be merged into `main`, and what each one is
waiting for. The order follows the technical dependencies in [the roadmap](roadmap.md), not
feature numbers or the order work finished. The rules are in
[the Git workflow](git-workflow.md#pull-requests).

Only the repository owner merges. A pull request is marked **Ready for owner review** only when
its evidence supports that; prerequisites, CI, the security review and the manual acceptance gates
are tracked separately below.

_Last updated: 2026-12-24. GitHub is the source of truth for PR and CI state; this page is
updated with every change of state._

## Queue

| Order   | Feature | Branch                           | PR                                                                                                      | Depends on                       | Implementation                                                     | CI                                                          | Security review                                              | Manual acceptance                                                            | Readiness                                                    |
| ------- | ------- | -------------------------------- | ------------------------------------------------------------------------------------------------------- | -------------------------------- | ------------------------------------------------------------------ | ----------------------------------------------------------- | ------------------------------------------------------------ | ---------------------------------------------------------------------------- | ------------------------------------------------------------ |
| MR-000  | DOCS    | `docs/merge-queue`               | [#7](https://github.com/NganConDev/MyPersonnalWebsite/pull/7)                                           | none                             | This page, the PR template, the workflow rules                     | Red: only the design-system overflow test, fixed by MR-000A | not needed                                                   | owner review of the workflow                                                 | Not ready: waits for MR-000A                                 |
| MR-000A | FIX-002 | `fix/002-appearance-option-wrap` | [#9](https://github.com/NganConDev/MyPersonnalWebsite/pull/9)                                           | none                             | Hotfix: inline appearance choices wrap (main CI red since ce2f3ca) | Green on f3c2bd0                                            | Not applicable (CSS only)                                    | None                                                                         | Ready for owner review and merge                             |
| MR-001  | 004     | `feat/004-auth-workspace`        | [#8](https://github.com/NganConDev/MyPersonnalWebsite/pull/8)                                           | MR-000A (merged into the branch) | Complete locally (all agent tasks; T092 gate run)                  | Green on e6dd919                                            | Done (`specs/004-auth-workspace/security-review.md`)         | G001–G005 owner gates pending                                                | Ready for owner review; merge waits on owner gates G001–G005 |
| MR-002  | 005     | `feat/005-cms-media`             | [#10](https://github.com/NganConDev/MyPersonnalWebsite/pull/10) (draft, base `feat/004-auth-workspace`) | MR-001                           | Complete; T047 and T043 met (9d493ee)                              | Green on 9b3d14b                                            | T046 done: N1–N4, N6, N7 fixed; N5 owner decision; N8 to 010 | G001–G004 open; SC-007 not met (re-measure in 010); T039 amendment to review | Not ready: waits on #8 and owner gates                       |
| MR-003  | 006     | `feat/006-blog`                  | —                                                                                                       | MR-002                           | Planning documents only                                            | —                                                           | —                                                            | —                                                                            | Not started                                                  |
| MR-004  | 006A    | `feat/006a-notification-center`  | —                                                                                                       | MR-001, MR-003                   | Planning documents only                                            | —                                                           | —                                                            | —                                                                            | Not started                                                  |
| MR-005  | 007     | `feat/007-knowledge-library`     | —                                                                                                       | MR-002                           | Planning plus early code, not verified                             | —                                                           | —                                                            | —                                                                            | Not started                                                  |
| MR-006  | 008     | `feat/008-activity-tracker`      | —                                                                                                       | MR-001                           | Planning plus early code, not verified                             | —                                                           | —                                                            | —                                                                            | Not started                                                  |
| MR-007  | 009     | `feat/009-insights`              | —                                                                                                       | MR-001, MR-004, MR-005           | Planning documents only                                            | —                                                           | —                                                            | —                                                                            | Not started                                                  |
| MR-008  | 010     | `feat/010-deployment`            | —                                                                                                       | MR-001, MR-007                   | Planning documents only                                            | —                                                           | —                                                            | —                                                                            | Not started                                                  |
| MR-009  | 011     | `feat/011-monetization`          | —                                                                                                       | MR-003, MR-007, MR-008           | Planning documents only                                            | —                                                           | —                                                            | —                                                                            | Not started                                                  |
| MR-010  | 012     | `feat/012-ai`                    | —                                                                                                       | MR-001, MR-007                   | Planning documents only                                            | —                                                           | —                                                            | —                                                                            | Not started                                                  |

008 depends only on 004, so it could merge any time after MR-001. It keeps its place in the
roadmap's order unless it is finished earlier.

## Blockers

- **MR-001 (004):**
  - The owner gates G001–G005 in `specs/004-auth-workspace/tasks.md` are not done.
  - Branch protection for `main` (required `ci-ok`, no direct or force pushes) is unverified;
    the workflow page says it gates 004's merge.
  - CI on #8 is green on e6dd919 (earlier failures fixed in 275bbc1 and by MR-000A).
- **MR-002 (005):** waits for MR-001, and for its own final verification and owner gates
  (`specs/005-cms-media/tasks.md`, `acceptance.md`). Its pull request is stacked on
  `feat/004-auth-workspace`.
- **MR-003 to MR-010:** not implemented yet.
