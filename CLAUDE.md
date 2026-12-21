# Barangay Treasurer Dashboard: project instructions

Offline Windows desktop app for Philippine barangay treasurers: collections, official receipts, deposits, disbursements, budget, bank reconciliation and property, with cashbooks, fund balances and reports computed from one record. Proprietary, pre-release, solo-developer MVP.

The repository is the source of truth. Check the code before you assume a planned feature exists. Current status is in the [README](README.md), and the task list is in [docs/milestones/](docs/milestones/).

## Roles

- **Aid (repository owner, `dennis-rodriguez-dev`)** decides scope, approves plans, runs manual Windows checks when a PR asks for one, and approves every merge.
- **Claude** plans, implements, tests, documents and reviews. Claude never merges, and never starts a milestone the owner has not requested.

## Workflow

1. The owner requests a milestone. Use the `milestone-planner` skill, present the plan, and **stop until the owner approves it**.
2. After approval, use `milestone-developer` to implement it on a branch, run `npm run verify`, and open a PR.
3. Linux and Windows CI run. Use `windows-verification` to decide whether a manual check is needed at all.
4. Use `milestone-reviewer` to review the PR and post its summary and test results.
5. **Merge only after the owner explicitly says to merge that PR.** Then wait for the next instruction.

`documentation-maintainer` keeps the docs accurate. It runs within steps 2 and 4, or on request.

The skills are in `.claude/skills/<name>/SKILL.md`. If a skill isn't available in your session (for example, the session started outside the repository folder), read its `SKILL.md` and follow it.

## Stack

Tauri 2, Rust (pinned in `rust-toolchain.toml`), Svelte 5 + TypeScript, Vite, SQLite with SQLCipher through `rusqlite` (key in Windows Credential Manager), and **npm only**. Don't add a dependency unless it is clearly needed, and justify it in the PR.

## Layout

| Path | Holds |
| --- | --- |
| `crates/core/` | `treasurer-core`: every business rule (money, dates, auth, permissions). No Tauri, no UI |
| `crates/storage/` | `treasurer-storage`: encrypted database, key storage, migrations, audit log, users, sessions |
| `crates/storage/migrations/` | Numbered forward-only SQL. Never edit a merged migration; add a new one |
| `src-tauri/` | Thin shell: window, CSP, capabilities, command registration. No business logic |
| `src/` | Svelte UI. Shows values from Rust and never computes saved or reported money |
| `scripts/` | `windows-check.ps1` for manual checks, and `ci/` for CI only |
| `docs/` | `dev/` (standards, testing, decisions, schema), `milestones/`, `deferred-commercial-release/` |

## Non-negotiable rules

The details are in [docs/dev/standards.md](docs/dev/standards.md) and the [decision records](docs/dev/decisions/). Don't restate them in other files; link to them.

- **Scope.** Only the 18 approved version 1.0 requirements, at the size set in [docs/milestones/roadmap.md](docs/milestones/roadmap.md), and the tasks in the current milestone plan. The standard product has two roles, Administrator and Treasurer ([0011](docs/dev/decisions/0011-two-role-standard-product-and-mvp-scope.md)). No unrequested features, no extras "while we're here". Client-specific work is a Future Paid Customization and stays out of the base product. Use one codebase with no per-client branches.
- **Offline.** No network calls, CDNs, telemetry, remote fonts or images.
- **Money** is `treasurer_core::Money` in whole centavos, and percentages are basis points. No floats ([0001](docs/dev/decisions/0001-money-in-whole-centavos.md)).
- **Commands** check session, then feature, then permission, before calling a service. Permissions come only from the compiled matrix (`Role::allows`). Don't change the role matrix without a new migration, a code change and a new decision ([0006](docs/dev/decisions/0006-authentication-sessions-and-roles.md)).
- **Audit.** Every data change goes through `Database::write` with its audit entry in the same transaction. No secrets in audit entries or logs ([0004](docs/dev/decisions/0004-audit-log-hash-chain.md)).
- **Database.** Open it only through `Database::open_or_create`. Never delete, overwrite or recreate an existing database or key ([0002](docs/dev/decisions/0002-database-encryption-key.md), [0003](docs/dev/decisions/0003-migrations-and-safety-copies.md)).
- **The owner's real data is untouchable.** Tests use `MemoryKeyProvider` and temporary folders. Manual checks use the disposable profile (`scripts/windows-check.ps1`, [0005](docs/dev/decisions/0005-testing-workflow-and-dev-profile.md)). Use synthetic data only, and never commit keys or secrets.
- **Frozen decisions.** A change to an accepted decision needs a new decision record approved by the owner.

## GitHub

- Use short-lived branches (`feat/<milestone>-<topic>`, `fix/`, `chore/`, `docs/`) and open a PR into `main` for every change. Follow the PR grouping in the milestone plan.
- Each commit is one logical change, with the task ID first: `M1-07: add the feature registry`.
- Before a PR is ready: `npm run verify` passes, the self-review checklist in [solo-development-policy.md](docs/dev/solo-development-policy.md) is done, and CI is green on Linux and Windows. Fix CI failures yourself. Never skip or weaken a test to get green.

## Testing

What CI covers and what needs a person is in [docs/dev/testing.md](docs/dev/testing.md). Add tests to the existing suites (unit tests in `crates/*/src`, integration tests in `crates/*/tests`). Don't ask the owner to re-run on Windows a test that CI already ran.

## Documentation

- Update the README, the relevant `docs/dev` file and the milestone plan in the same PR as the change.
- Write each fact once and link to it elsewhere.
- Mark only merged work as done, and keep it separate from planned work.
- Deferred commercial items stay documented in `docs/deferred-commercial-release/`.
