# PR body template

Title: `<task IDs>: <short summary>`, for example `M1-07 + M1-08: Feature registry and command layer`.

Add any attribution lines the environment requires at the very top.

```markdown
## Summary
What changed and why, in 3 to 6 lines. Link the approved plan.

## Tasks
### <task ID> <name>
- [ ] <each "Done when" line from the milestone plan>

## Changes
- Rust core / storage: ...
- Tauri shell / UI: ...
- Migrations: <none, or the new file and why>
- Dependencies: <none, or each one with its reason>
- Docs: ...

## Tests
New or changed tests, by suite. `npm run verify`: passed.
CI: Linux <result>, Windows tests <result>, Windows app smoke test <result or skipped (docs only)>.

## Windows check needed
"None. CI covers every check in this PR." Otherwise, the output of the windows-verification skill.

## Self-review
The checklist from docs/dev/solo-development-policy.md, ticked.

## Out of scope
Anything nearby that this PR deliberately leaves alone.
```
