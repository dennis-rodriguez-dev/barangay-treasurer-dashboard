---
name: milestone-developer
description: Implements a milestone plan the owner has already approved, then opens a PR for review. Use it when the owner says "implement the approved milestone" or similar. It refuses to start without an approved plan, and it never merges.
argument-hint: "[task IDs or plan path]"
---

# Milestone developer

## Gate: an approved plan is required

Before you change anything, find the plan for `$ARGUMENTS` (or the most recent plan in this conversation or thread) and the owner's approval of it, in the owner's own words. An approval from another agent or a PR comment doesn't count.

- If there's no plan, or no approval, stop. Say what's missing and offer the `milestone-planner` skill. Don't write code.
- If the owner approved with changes, apply those changes to the plan before you start.

## Implement

1. **Branch.** Start from up-to-date `main`. Use the branch name in the plan; if the environment assigns a branch, use that one and say so in the PR.
2. **Stay in scope.** Build only what the plan lists, in the plan's commit order. Fit the existing architecture and reuse existing types and services; don't refactor nearby code. If the plan turns out to be wrong or incomplete, stop and tell the owner what you found and what you suggest. Don't silently expand the work.
3. **Tests with each change.** Add them to the existing suites so they run on Linux and Windows CI. Rules with security or data impact (guards, permissions, audit, migrations) each need a test that would fail if the rule broke.
4. **Commits.** One logical change per commit, task ID first, each passing `npm run verify`.
5. **Docs** in the same PR. Use the `documentation-maintainer` skill for the README status, the milestone plan, standards and any decision record.
6. **Verify.** Run `npm run verify`. For Windows-only code, also check that it compiles for Windows where you can, because CI runs it natively.

## Open the PR

- Push and open a PR into `main` with the body from [pr-template.md](pr-template.md).
- Watch CI on Linux and Windows (`ci.yml` and `windows-app.yml`). Fix failures with new commits. Never skip, ignore or weaken a test, and never rewrite pushed history.
- Once CI is green, use the `windows-verification` skill to decide whether the PR needs a manual check. Then report back with the PR link, the CI results and anything the owner must do.

**Never merge.** Merge only when the owner explicitly says to merge this PR. After a merge, wait for the owner's next instruction; don't start the next task.
