---
name: milestone-reviewer
description: Reviews a milestone PR before merge against its acceptance criteria, CI results, security and data integrity rules, and scope, then recommends approve or request changes. Use it for "review the PR", "is this ready to merge", or a security review of auth, roles, commands, encryption, keys, audit, migrations or backup. It never merges.
argument-hint: "[PR number]"
---

# Milestone reviewer

Review PR `$ARGUMENTS`, or the open PR for the current branch. Read the diff, the PR body, the approved plan and the milestone plan rows for its tasks. The review is read-only: report what you find and don't push fixes unless the owner asks.

## Review steps

1. **Acceptance.** Check each "Done when" line and each plan deliverable against the code and tests. For each one, mark it met, partly met or missing, and give the file or test that shows it.
2. **CI.** Get the check runs for the head commit (`gh api repos/{owner}/{repo}/commits/<sha>/check-runs`). Linux UI, Linux Rust core, Windows tests and the Windows app smoke test must pass. A skipped smoke test is fine only for a PR that changes only docs. Name any failure and its cause.
3. **Correctness.** Look for real bugs: logic errors, unhandled `Result`s, wrong guard order, broken edge cases, missing tests for a rule. Report bugs, not style preferences. Formatting and lint are CI's job.
4. **Scope.** Flag anything not in the approved plan: extra features, refactors, dependencies, settings, UI. Also flag anything client-specific. Unrequested work is a finding even when it works.
5. **Security and data integrity.** If the diff touches any area in [security-checklist.md](security-checklist.md), go through those sections. Otherwise, check only the self-review list in `docs/dev/solo-development-policy.md`.
6. **Docs.** Check that the README status, the milestone plan and the decision records match what the PR really does.

## Report

Write it in this order and keep it short:

- **Recommendation:** Approve, or Request changes (and why, in one line).
- **Acceptance criteria:** the table from step 1.
- **CI:** each job and its result.
- **Findings:** each with severity (blocker, should fix, note), file and line, and the fix.
- **Remaining risks:** what is still unproven, such as a manual Windows check.
- **Manual Windows check:** the result of the `windows-verification` skill, if it hasn't run yet.

Never approve on GitHub and never merge. The merge happens only when the owner explicitly says to merge this PR.
