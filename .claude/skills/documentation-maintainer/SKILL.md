---
name: documentation-maintainer
description: Keeps the project docs accurate and free of duplication. This covers the README status, milestone progress, decision records, development standards, the testing guide and the deferred commercial items. Use it for "update milestone documentation", when a PR changes behaviour, setup or workflow, or at the end of a milestone.
---

# Documentation maintainer

Docs describe what is **merged** (or what the PR being written makes true). Planned work stays labelled as planned. Before you change a statement, check it against the code.

## Where each fact lives (write it once, link everywhere else)

| Fact | Home | Others only link to it |
| --- | --- | --- |
| Current milestone and status | `README.md` status line and roadmap table | |
| Task list, PR groups, estimates, exit gate | `docs/milestones/<milestone>-plan.md` | README |
| Rules that must not change silently | `docs/dev/decisions/NNNN-*.md`, plus the index in `decisions/README.md` | README index, `docs/README.md`, standards |
| How to code (day-to-day rules) | `docs/dev/standards.md` | CLAUDE.md, skills |
| What CI tests and what needs a person | `docs/dev/testing.md` | README, PRs |
| Schema | `docs/dev/database-schema.md` and `crates/storage/tests/expected_schema.sql` | |
| Setup steps | `docs/dev/setup.md` (summary in the README) | |
| Business questions for a pilot | `docs/dev/open-questions.md` | |
| Commercial steps not done yet | `docs/deferred-commercial-release/` | README list |
| Claude's workflow and rules | `CLAUDE.md` and `.claude/skills/` | |

## When updating

1. **Milestone progress:** mark a task **Done.** in the milestone plan only after its PR is merged. Update the README status line in the same change. Record the actual effort if the plan asks for it.
2. **Decisions:** add a new numbered record for any new rule, and never rewrite the decision in an accepted record (write a new record that replaces it). Add each new record to every decision index: `docs/dev/decisions/README.md`, the README documentation index and `docs/README.md`.
3. **Standards and testing:** change them only when the rule or the CI setup really changed, and in the same PR as that change.
4. **Deferred commercial items:** keep them. Update a file there only when its temporary approach changes, and never drop one because it isn't needed yet.
5. **No duplication:** if the same paragraph appears in two places, keep it in its home and replace the other copy with a link. Keep each document's existing style: plain sentences, tables, no marketing language.
6. **Check links:** every relative link you touched must resolve. For example, for each link in the changed files, confirm the target file exists with `test -e`.

Docs-only changes still go through a PR. The Windows app smoke test skips them by design.
