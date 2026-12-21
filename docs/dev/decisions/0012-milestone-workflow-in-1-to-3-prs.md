# 0012: Milestones delivered in 1 to 3 PRs

- **Status:** Accepted
- **Date:** 2026-12-21 (owner approved the remaining M1 plan, decisions D1 to D3)
- **Replaces:** the PR count in [0011](0011-two-role-standard-product-and-mvp-scope.md), rule 15 ("1 or 2 PRs"). The rest of rule 15 and of 0011 is unchanged

## Context

Per-task PRs cost a review and a CI round each. The owner asked for development organized by milestone, with no extra PR for each small task, and with financial accuracy, security and data integrity kept.

## Decision

1. Each milestone is delivered in **1 to 3 development parts**, one branch and one PR per part. Small milestones use 1, medium ones 2, large ones at most 3. Each part delivers related functionality, grouped by function and dependency.
2. More than 3 parts only when security, financial integrity or technical safety needs it, and only with the owner's approval first.
3. Every task keeps its own commits (task ID first) and its own deliverables and "Done when" lines in the PR checklist. No requirement, test or security check is dropped.
4. **Size guide:** about 2,000 changed lines per PR, tests excluded. A PR past that, or one that is hard to review, is split along task lines.
5. Linux and Windows CI run on every PR, and Claude fixes failures before asking for review. There is at most **one consolidated manual Windows session per milestone**, only for what CI cannot test ([testing.md](../testing.md)). Nothing CI ran is repeated by hand.
6. No PR is merged without the owner's explicit approval, and the next part or milestone starts only when the owner asks. The docs that mark a part as done go in the next part's PR, not in a separate PR.

## Consequences

- M1-11 to M1-16 are delivered in 3 PRs ([M1 plan](../../milestones/M1-foundation-plan.md)). The roadmap's split of M2 to M11 follows this rule.
- The planner skill uses the 2,000-line guide.
