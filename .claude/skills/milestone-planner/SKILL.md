---
name: milestone-planner
description: Prepares an implementation plan for the next roadmap task or PR group (for example "Plan M1-07 and M1-08") and stops for the owner's approval. Use it when the owner asks to plan, scope or estimate a milestone task. It never writes code.
argument-hint: "[task IDs, e.g. M1-07 M1-08]"
---

# Milestone planner

Write a focused plan for the tasks named in `$ARGUMENTS`. If no tasks are named, take the next unfinished PR group in the current milestone plan. Planning is read-only: don't edit files, create branches or commit.

## Steps

1. **Read the approved scope.** Use the task rows and PR grouping in `docs/milestones/` (the plan the README names as current), and the exit gate. The deliverables and "Done when" lines are the requirements. Copy them; don't reword them.
2. **Check what really exists.** Read the code the tasks touch (`crates/`, `src-tauri/`, `src/`, migrations, tests) and `git log` on `main`. Don't assume a planned item is built, or that a built item matches the plan. Note any gaps.
3. **Check dependencies.** Confirm that the earlier tasks this one needs are merged, and that CI on `main` is green (`gh api repos/{owner}/{repo}/commits/main/check-runs`). Flag anything that blocks the work.
4. **Read the rules that apply.** These are the decision records and `docs/dev/standards.md` sections for the areas touched. If the tasks touch authentication, roles, commands, encryption, keys, audit, migrations or backup, also read [../milestone-reviewer/security-checklist.md](../milestone-reviewer/security-checklist.md) and turn its relevant items into risks and tests.
5. **Write the plan** with [plan-template.md](plan-template.md). Keep it as small as the tasks allow, and leave out anything the plan doesn't ask for. Where the source documents are silent or unclear, mark your choice as **Interpretation** so the owner can check it.
6. **Deliver and stop.** Post the plan. If the project has a shared files folder, also save it there as `plans/<task-ids>-plan.md`. End with the owner's open decisions, then wait. Don't implement until the owner approves in words. If the owner asks for changes, revise the plan, add a revision note at the top, and ask again.

## Sizing rules

- Keep the PR grouping from the milestone plan. Each milestone is 1 to 3 PRs ([decision 0012](../../../docs/dev/decisions/0012-milestone-workflow-in-1-to-3-prs.md)). If a PR's estimate goes past about 2,000 changed lines (tests excluded), propose splitting along task lines.
- If the plan needs a new decision record, a new migration or a new dependency, say so explicitly in the plan.
- Tests go to CI by default. List a manual Windows check only for what CI can't do (see `docs/dev/testing.md`, "What still needs the developer").
