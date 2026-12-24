<!--
Title: [MR-NNN][FEAT-XXX] Feature name, e.g. [MR-001][FEAT-004] Authentication & Owner Workspace.
MR-NNN is the merge order from docs/merge-queue.md. See docs/git-workflow.md.
Never mark an item done without evidence. Only the repository owner merges.
-->

## Merge order

- **Merge order:** MR-NNN
- **Feature:** FEAT-XXX, `specs/<feature-id>-<name>/`
- **Branch:** `<type>/<feature-id>-<short-description>`, base: `main` or the prerequisite branch
  (stacked)
- **Prerequisite pull requests:** none, or #NN (MR-NNN). Say why this one is blocked until they
  merge.

## What and why

<!-- One logical objective: what was implemented and why. -->

## Screenshots and local preview

<!-- Desktop and mobile screenshots for UI changes, and how to run the preview locally. Write
"Not applicable" when there is no UI change. -->

## API and database changes

<!-- New or changed endpoints (OpenAPI), migrations, roles and grants. -->

## Migration and rollback

<!-- Migration order, whether it is reversible, and how to roll back the deploy. -->

## Verification

<!-- Commands and their real results. Unit, integration, e2e, accessibility, visual, performance,
regression. -->

- [ ] `make check` passes
- [ ] Affected tests and visual references were run and reviewed
- [ ] CI (`ci-ok`) is green on this branch

## Security review

<!-- Link the feature's security-review.md: findings, their fixes, and what is still open. -->

## Breaking changes

<!-- Write "None" if there are none. -->

## Pending

<!-- Manual or owner acceptance gates not yet done, known risks and limitations. Write "None" if
there are none. -->

## Merge readiness

<!-- One verdict, with the reason: Ready for owner review / Blocked by #NN / Not ready (what is
missing). -->

## Checklist

- [ ] Branch is `<type>/<feature-id>-<short-description>` and was created from an up-to-date base
- [ ] Commits are atomic Conventional Commits; specs, plans and tasks are separate from code
- [ ] No secrets, personal settings, private owner data or local indexes are committed
- [ ] No invented personal content, metrics or evidence
