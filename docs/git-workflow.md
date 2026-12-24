# Git workflow

This is the single source of truth for branches, commits and pull requests. The constitution
sets the principles (IX, Small, Atomic Commits) and the quality gates (Development Workflow); this
document says how to apply them.

## Model

GitHub Flow with Conventional Commits.

- `main` is always deployable. There is no permanent `develop` branch.
- Every change starts on a short-lived branch created from an up-to-date `main`.
- One logical objective per branch. Unrelated fixes get their own branch.
- A branch reaches `main` only through a pull request that passes the quality gates.
- No feature development and no force pushes on `main`.

## Branch names

```text
<type>/<feature-id>-<short-description>
```

| Type        | Use for                                                    |
| ----------- | ---------------------------------------------------------- |
| `feat/`     | A Spec Kit feature or user-facing capability               |
| `fix/`      | A defect found after its feature merged                    |
| `hotfix/`   | An urgent fix to what is deployed                          |
| `refactor/` | Restructuring without a behaviour change                   |
| `perf/`     | A performance change with measured evidence                |
| `docs/`     | Documentation only                                         |
| `test/`     | Tests only                                                 |
| `chore/`    | Tooling, dependencies, housekeeping                        |
| `ci/`       | CI workflows                                               |
| `security/` | A security fix or hardening                                |
| `release/`  | Preparing a release                                        |
| `spike/`    | A time-boxed experiment; not merged unless it becomes work |

Rules:

- Lowercase kebab-case: letters, digits and single hyphens.
- Include the Spec Kit feature ID when the work belongs to a feature: three digits, plus a
  letter for a sub-feature (`004`, `003a`). Omit it otherwise.
- The part after the type matches the feature's directory, so `feat/004-auth-workspace` works
  in `specs/004-auth-workspace/`.

Examples: `feat/004-auth-workspace`, `feat/006a-notification-center`, `fix/003a-masthead-fit`,
`docs/git-workflow`, `ci/branch-protection`.

The merged historical feature branches take the convention's names without changing a commit:
`feat/001-platform-foundation`, `feat/002-design-system`, `feat/003-public-portfolio` and
`feat/003a-brand-and-icons`. On GitHub they are renamed with the native branch rename, which keeps
their pull requests and redirects the old names; until then a local branch tracks its old remote
name. A branch with an open pull request is not renamed. `feat/DesignUI_UX` carries no feature ID
and no commits of its own (it points at the merge of pull request #3), so it is left for the owner
to rename or delete. The `Branch` lines in older specs and plans record the name at the time.

## Starting work

```sh
make branch TYPE=feat ID=004 NAME=auth-workspace
```

This checks the name against the rules above, refuses a working tree with changes, fetches
`origin/main` and creates the branch from it without an upstream. Pushing is a separate step.
`node scripts/branch-name-cli.mjs --check` checks the current branch name.

For a Spec Kit feature, run `/speckit-specify` on the new branch. Spec Kit 1.4.4 does not
create or read Git branches here: it numbers the feature from the highest directory in `specs/`
and records it in `.specify/feature.json`. Give the same short name, for example
`--short-name auth-workspace`, so the directory is `specs/004-auth-workspace`. Check the number
in the command's output against the branch.

## Commits

[Conventional Commits](https://www.conventionalcommits.org/en/v1.0.0/): `<type>(<scope>): <summary>`.

- Types: `feat`, `fix`, `refactor`, `perf`, `docs`, `test`, `chore`, `ci`, `build`, `style`,
  `revert`. A security fix is `fix` with the affected scope; `!` or a `BREAKING CHANGE:` footer
  marks an incompatible change.
- Scopes in use: `web`, `api`, `db`, `infra`, `e2e`, `make`, `spec`, `plan`, `tasks`, `design`.
- One logical change per commit, with the build and tests passing. Specs, plans and tasks are
  committed apart from the implementation (constitution IX).
- The summary is imperative, lowercase and has no full stop. The body explains why.

## Pull requests

- One pull request per feature. A separate one is only for a justified hotfix or an independent
  change.
- **Title:** `[MR-NNN][FEAT-XXX] Feature name`, for example
  `[MR-001][FEAT-004] Authentication & Owner Workspace`. An independent docs change uses
  `[MR-NNN][DOCS] …`.
- **Merge order:** MR numbers follow the technical dependencies in [the roadmap](roadmap.md), not
  feature numbers or the order work finished. [The merge queue](merge-queue.md) lists the order,
  each pull request's prerequisites and why it is blocked.
- **Stacked pull requests:** when a feature depends on a branch that isn't merged yet, its pull
  request uses that branch as its base, so the review shows only its own changes. After the
  prerequisite merges:
  1. fetch `main`;
  2. bring the dependent branch up to date with a merge (no force push or history rewrite on
     shared branches);
  3. retarget the pull request to `main`, and check its diff holds only its own feature;
  4. rerun the affected checks, and update its readiness.
- Fill in [the template](../.github/pull_request_template.md): merge order, prerequisites, what
  and why, screenshots and preview, API and database changes, migration and rollback, test
  results, CI, the security review, breaking changes, pending owner gates and risks, and an
  explicit merge-readiness verdict. Never mark a check done without evidence.
- Merge with a merge commit, as pull requests #3 to #6 did, so the atomic commits stay in the
  history. Delete the branch after it merges.
- **Only the repository owner merges.** Nobody else merges into `main`, enables auto-merge,
  pushes to `main` or force pushes.
- A `hotfix/` branch follows the same path: from `main`, through a pull request, with the same
  gates.

## Gates and enforcement

The required gates are the constitution's quality gates; `make check` runs them locally. CI is
`.github/workflows/ci.yml`, with the single required check `ci-ok`.

Enforcement on GitHub is not verified. Branch protection or rulesets for `main` (required
`ci-ok`, no force pushes, no direct pushes) are deferred and gate Feature 004's merge. The current
status lives in the README's Status section and in [the roadmap](roadmap.md). Until they are
confirmed, the rules on this page are followed by convention.

## AI agents

Agents follow this page. The main agent is the only Git integrator and pull-request coordinator.
Since 2026-12-24 it may push feature branches and open and update pull requests, after checking
that the outgoing commits contain no secrets, credentials, private owner data or sensitive
artifacts (`make secrets` and a review of added files). It keeps [the merge queue](merge-queue.md)
in step with the real branches and pull requests, watches CI and fixes confirmed failures.

Agents never push to `main`, merge a pull request, enable auto-merge, force push, rewrite shared
remote history, change the repository's visibility or security settings, or deploy. Work on
independent features continues while pull requests wait for the owner.
