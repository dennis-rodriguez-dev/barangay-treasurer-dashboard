# Plan template

Use these headings in this order. Leave out a section only if it truly doesn't apply, and say so in one line.

```markdown
# Plan: <task IDs and names> (PR group <n>)

Status: **awaiting approval.** No code has been written. Date: <YYYY-MM-DD>.
Starting point: `main` at `<sha>`, CI <green/red> (<which jobs>).

## 1. Scope and deliverables
For each task: deliverables and "Done when", copied from the milestone plan.
What already exists in the code, and what is missing.
Out of scope: anything nearby that the plan does not ask for.
Interpretation: <a choice where the source documents are silent>.

## 2. Files to create or modify
Table: path | new or changed | why.
Any new migration, dependency or decision record, named explicitly.

## 3. Design and security approach
How the change fits the existing architecture (crates, guard order, audit, storage).
The security checklist items that apply, and how each one is met.

## 4. Dependencies and risks
Prerequisites (merged tasks, CI state). Risks, each with its mitigation.

## 5. Branch and commits
Branch name. Ordered commits, task ID first. Each commit passes `npm run verify` on its own.
PR title and the acceptance checklist it will carry.

## 6. Tests: CI versus manual
New or changed tests, grouped by suite, all run on Linux and Windows CI.
Manual Windows check: "None", or exactly what CI cannot test and why.

## 7. Acceptance criteria
A checklist: every "Done when" line, plus `npm run verify` and green CI on Linux and Windows.

## What I need from you
Approval, plus each open decision as a yes/no or a short choice.
```
