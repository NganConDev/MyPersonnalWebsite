# Merge queue

The order in which feature pull requests should be merged into `main`, and what each one is
waiting for. The order follows the technical dependencies in [the roadmap](roadmap.md), not
feature numbers or the order work finished. The rules are in
[the Git workflow](git-workflow.md#pull-requests).

Only the repository owner merges. A pull request is marked **Ready for owner review** only when
its evidence supports that; prerequisites, CI, the security review and the manual acceptance gates
are tracked separately below.

_Last updated: 2026-12-28. GitHub is the source of truth for PR and CI state; this page is
updated with every change of state._

## Queue

| Order   | Feature | Branch                           | PR                                                                                   | Depends on                            | Implementation                                                                  | CI                                                                     | Security review                                                                                    | Manual acceptance                                                                        | Readiness                                               |
| ------- | ------- | -------------------------------- | ------------------------------------------------------------------------------------ | ------------------------------------- | ------------------------------------------------------------------------------- | ---------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------- | ------------------------------------------------------- |
| MR-000  | DOCS    | `docs/merge-queue`               | [#7](https://github.com/NganConDev/MyPersonnalWebsite/pull/7)                        | none                                  | This page, the PR template, the workflow rules                                  | Red on 204105e: only the design-system overflow test, fixed by MR-000A | not needed                                                                                         | owner review of the workflow                                                             | **Merged** 2026-12-24 (613bc9f)                         |
| MR-000A | FIX-002 | `fix/002-appearance-option-wrap` | [#9](https://github.com/NganConDev/MyPersonnalWebsite/pull/9)                        | none                                  | Hotfix: inline appearance choices wrap (main CI red since ce2f3ca)              | Green on f3c2bd0                                                       | Not applicable (CSS only)                                                                          | None                                                                                     | **Merged** 2026-12-24 (6cccd63)                         |
| MR-001  | 004     | `feat/004-auth-workspace`        | [#8](https://github.com/NganConDev/MyPersonnalWebsite/pull/8)                        | MR-000A (merged into the branch)      | Complete (all agent tasks; T092 gate run)                                       | Green on 508594b, and on `main` at 8b44f95                             | Agent-prepared review done (`specs/004-auth-workspace/security-review.md`); owner sign-off is G001 | G001–G005 owner gates still unticked                                                     | **Merged** 2026-12-24 (8b44f95) with G001–G005 unticked |
| MR-001A | FIX-004 | `fix/004-enrollment-session`     | [#11](https://github.com/NganConDev/MyPersonnalWebsite/pull/11)                      | MR-001                                | Enrollment hardening from the G001 review                                       | Green on 650bf30                                                       | Fixes one High and one related Low finding                                                         | None of its own; 004's gates stay open                                                   | **Merged** 2026-12-25 (2a95eda)                         |
| MR-001C | FIX-004 | `fix/004-session-races`          | [#13](https://github.com/NganConDev/MyPersonnalWebsite/pull/13)                      | MR-001A                               | Session and password race fixes from the G001 review                            | Green on 6893578, and on `main` at 8728401                             | Fixes four Low findings (N2, N3, N4, FU-2)                                                         | None of its own; 004's gates stay open                                                   | **Merged** (8728401)                                    |
| MR-002  | 005     | `feat/005-cms-media`             | [#10](https://github.com/NganConDev/MyPersonnalWebsite/pull/10) (draft, base `main`) | MR-001, MR-001A, MR-001C (all merged) | Complete; all agent tasks done, T047 and T043 met; only owner gate G003 is left | Green on ca085ef                                                       | T046 done: N1–N4, N6, N7 fixed; N5 owner decision; N8 to 010                                       | G001 approved, G002 dropped, G004 met; **G003 open**. SC-007 not met (re-measure in 010) | Not ready: G003 open                                    |
| MR-003  | 006     | `feat/006-blog`                  | —                                                                                    | MR-002                                | Planning documents only                                                         | —                                                                      | —                                                                                                  | —                                                                                        | Not started                                             |
| MR-004  | 006A    | `feat/006a-notification-center`  | —                                                                                    | MR-001, MR-003                        | Planning documents only                                                         | —                                                                      | —                                                                                                  | —                                                                                        | Not started                                             |
| MR-005  | 007     | `feat/007-knowledge-library`     | —                                                                                    | MR-002                                | Planning plus early code, not verified                                          | —                                                                      | —                                                                                                  | —                                                                                        | Not started                                             |
| MR-006  | 008     | `feat/008-activity-tracker`      | —                                                                                    | MR-001                                | Planning plus early code, not verified                                          | —                                                                      | —                                                                                                  | —                                                                                        | Not started                                             |
| MR-007  | 009     | `feat/009-insights`              | —                                                                                    | MR-001, MR-004, MR-005                | Planning documents only                                                         | —                                                                      | —                                                                                                  | —                                                                                        | Not started                                             |
| MR-008  | 010     | `feat/010-deployment`            | —                                                                                    | MR-001, MR-007                        | Planning documents only                                                         | —                                                                      | —                                                                                                  | —                                                                                        | Not started                                             |
| MR-009  | 011     | `feat/011-monetization`          | —                                                                                    | MR-003, MR-007, MR-008                | Planning documents only                                                         | —                                                                      | —                                                                                                  | —                                                                                        | Not started                                             |
| MR-010  | 012     | `feat/012-ai`                    | —                                                                                    | MR-001, MR-007                        | Planning documents only                                                         | —                                                                      | —                                                                                                  | —                                                                                        | Not started                                             |

008 depends only on 004, so it could merge any time after MR-001. It keeps its place in the
roadmap's order unless it is finished earlier.

The branches of MR-003 to MR-010 are not on GitHub. Their Implementation entries are as recorded on
2026-12-24.

## Blockers

- **MR-002 (005), next to merge:**
  - `main` at 8728401 (with MR-001, MR-001A and MR-001C) is merged into the branch at f70799f, the
    base is `main`, and CI is green on ca085ef.
  - G003 in `specs/005-cms-media/tasks.md` (on the feature branch) is the only owner gate left: a
    manual keyboard and screen-reader pass. The pull request stays a draft until it is done.
  - Owner decisions: whether SC-007 may wait for the re-measure in 010, and security finding N5.
- **MR-003 to MR-010:** not implemented yet.

## Open after merge

- **MR-001 (004):**
  - The owner gates G001–G005 in `specs/004-auth-workspace/tasks.md` were unticked when it merged,
    and still are.
  - G002: `ci-ok` passed on the merged head (508594b), in a run that finished after the merge. That
    is evidence for the gate; the owner ticks it.
  - G003: branch protection for `main` (required `ci-ok`, no direct or force pushes) is off, as
    checked on 2026-12-28: the ruleset `Main_Rule` holds these rules but is disabled. The workflow page and the roadmap say it gates 004's merge.
