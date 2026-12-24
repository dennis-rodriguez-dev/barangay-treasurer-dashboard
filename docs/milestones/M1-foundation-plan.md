# Milestone 1: Foundation, task plan (solo developer)

> **Revised 2026-12-21** ([decision 0011](../dev/decisions/0011-two-role-standard-product-and-mvp-scope.md)): two roles in the standard product, and M1-12, M1-13, M1-14 and M1-16 simplified. The rest of version 1.0 is in [roadmap.md](roadmap.md).

**Goal:** a barangay can install the app, run the setup wizard, configure its profile, funds and chart of accounts, create the Administrator and Treasurer accounts, and log in securely. Every action is audited, and every command passes the feature and permission checks. No money is recorded yet.

**Estimate:** about 41 working days, roughly 8 weeks full-time for one developer. The roadmap's 4 weeks assumed two developers. Re-estimated after M1-03: the remaining tasks (M1-04 to M1-16) total 31 working days in the table below, about 6 weeks full-time. No scope changed: migration 0001 already holds every table M1-04 to M1-14 needs, so no extra migration task is expected in M1. Record actual days per task to refine this at M1-16.

**Requirements covered:** Local Password Security (complete); Dynamic Fund Monitoring (fund set-up); Real-Time Dashboard (shell); License Key Activation (feature registry with a development license); 100% Offline (enforced from the start).

## Target structure after M1-00

```
barangay-treasurer-dashboard/
  src/                  Svelte 5 + TypeScript UI (from the scaffold)
  src-tauri/            Thin Tauri shell: commands, capabilities, window
  crates/
    core/               Business rules: Money, permissions, features, services (no Tauri, no UI)
    storage/            Encrypted database, migrations, repositories
  docs/                 This documentation
  tests/fixtures/       Synthetic golden month and sample databases
```

Extra crates (for example for reports or licensing) are added only if a later milestone clearly needs one. Rule: `core` must compile and test on Linux without Tauri, so CI stays fast and free.

## Tasks in order

M1-00 to M1-04 were one pull request each. From M1-05, closely related tasks share a pull request (see [Pull request groups](#pull-request-groups-from-m1-05)). Do not start a pull request until the previous one is merged, unless it is marked **parallel**.

| ID | Task | Deliverables | Done when | Est. days |
| --- | --- | --- | --- | --- |
| M1-00 | **Done.** Repository hardening (Phase 0 carry-over) | **Part A:** permanent app identifier `ph.dennisrodriguez.barangaytreasurer`; window defaults; Cargo package metadata; `.gitignore` for keys, local databases and backups; `.nvmrc`; documentation (`docs/dev`, `docs/milestones`, `docs/deferred-commercial-release`); npm-only setup guide; new README. **Part B (needs approval):** Cargo workspace with `crates/core` and `crates/storage`; pinned Rust toolchain; rustfmt and clippy settings; ESLint and Prettier; strict CSP and capabilities; GitHub Actions CI | `npm run check` passes; `npx tauri dev` still starts the app offline; CI green on `main` after Part B | 3 |
| M1-01 | **Done.** Money type and core errors | `Money` in whole centavos with safe add, subtract and compare; peso parsing and formatting (₱1,234.56); shared error type; date helpers in Philippine time | Unit tests cover rounding, negative values, overflow and formatting | 1 |
| M1-02 | **Done.** Encrypted database ([decision 0002](../dev/decisions/0002-database-encryption-key.md)) | SQLite with SQLCipher bundled in the build; WAL mode; foreign keys on; database path in the per-user app data folder; key provider abstraction (Windows machine-bound protection in the app, a test key in CI); startup integrity check | The file cannot be opened by a plain SQLite tool; open and close under 200 ms on your PC; integrity check result reported to the UI | 3 |
| M1-03 | **Done.** Migration runner and baseline schema ([decision 0003](../dev/decisions/0003-migrations-and-safety-copies.md), [schema](../dev/database-schema.md)) | Numbered forward-only migrations in a transaction; `schema_version`; safety copy of the database before migrating; migration 0001 with the M1 tables (barangay_profile, settings, fiscal_years, accounting_periods, users, roles, role_permissions, sessions, audit_log, funds, accounts, feature_config, license) | Tests apply all migrations to an empty database and to a copy of the previous state; a failing migration leaves data unchanged | 3 |
| M1-04 | **Done.** Audit service ([decision 0004](../dev/decisions/0004-audit-log-hash-chain.md)) | Append-only writer with a hash chain; audit entry written in the same transaction as each change; chain verification | Altering or deleting a row in a test copy is detected | 2 |
| M1-05 | **Done.** Authentication ([decision 0006](../dev/decisions/0006-authentication-sessions-and-roles.md)) | Argon2id hashing tuned to about 0.5 s on your PC; login, logout, lockout after 5 failures for 5 minutes; sessions; inactivity auto-lock (default 10 min); change password; recovery code (hashed) | Unit tests for lockout and hashing; every login event audited | 3 |
| M1-06 | **Done.** Roles and permissions ([decision 0006](../dev/decisions/0006-authentication-sessions-and-roles.md)) | Four fixed roles (Administrator, Treasurer, Encoder, Viewer); permission keys `module.action`; matrix from the planning document, with system administration separated from financial management (Treasurer manages funds, accounts, fiscal years and periods; Administrator only reopens months); rule that the Administrator cannot post transactions; at least one active Administrator | A test calls every permission as every role and matches the matrix | 2 |
| M1-07 | **Done.** Feature registry and entitlements ([decision 0007](../dev/decisions/0007-feature-registry-entitlements-and-command-guard.md)) | Static registry of feature keys (all 18 requirements as core features of the Standard edition); local enable or disable for optional features; entitlement reader using a development license signed with a local development key | Turning off a test feature blocks its commands; CI runs with default entitlements and with all features on | 2 |
| M1-08 | **Done.** Command layer ([decision 0007](../dev/decisions/0007-feature-registry-entitlements-and-command-guard.md)) | Every Tauri command goes through one guard: session check, then feature check, then permission check, then the service; typed request and response objects shared with TypeScript | A command called without permission is refused even if the UI is bypassed | 2 |
| M1-09 | **Done.** UI shell and component kit ([decision 0008](../dev/decisions/0008-ui-shell-menu-and-activity.md)) | App layout (sidebar built from the registry, header with barangay name, user and lock button); routing; minimal components (button, text field, peso field, date field, table, dialog, confirm-post pattern); Login, Lock and Forgot password screens | Keyboard-only navigation works; layout fits 1366 × 768 | 4 |
| M1-10 | **Done.** Settings, fiscal years and periods ([decision 0010](../dev/decisions/0010-settings-fiscal-years-and-periods.md)) | Settings tabs (Barangay profile, Signatories, Security, Numbering, Display); fiscal years list; 12 open periods per year | Settings changes are audited with before and after values | 3 |
| M1-11 | **Done.** Funds ([decision 0013](../dev/decisions/0013-funds-and-chart-of-accounts.md)) | Funds list and form; standard fund template (General Fund, 20% Development Fund, SK, LDRRMF, GAD, Senior Citizens and PWD, BCPC) with configurable set-aside percentages; deactivate-only rule | Template loads; a used fund cannot be deleted or recoded | 2 |
| M1-12 | **Done.** Chart of accounts (simplified, [0011](../dev/decisions/0011-two-role-standard-product-and-mvp-scope.md), [0013](../dev/decisions/0013-funds-and-chart-of-accounts.md)) | Flat list of income and expense codes; form (add, edit title, deactivate); import of a standard account list from a bundled seed file (synthetic and provisional until a pilot accountant reviews it). No ledger posting, no hierarchy editor | Search by code or title under 200 ms; used accounts cannot be deleted | 2 |
| M1-13 | **Done.** Users, audit log viewer, About (simplified, [0011](../dev/decisions/0011-two-role-standard-product-and-mvp-scope.md)) | Users list and form for the Administrator and Treasurer accounts, reset password, deactivate; only Administrator and Treasurer can be assigned, refused in the service otherwise; audit log viewer (newest first, date filter, paging); short About screen with version and license | Each role sees exactly the allowed menus; assigning Encoder or Viewer is refused even if the UI is bypassed; a password reset changes no financial record | 3 |
| M1-14 | **Done.** First-run setup wizard ([0014](../dev/decisions/0014-first-run-setup.md), simplified, [0011](../dev/decisions/0011-two-role-standard-product-and-mvp-scope.md)) | Welcome, Barangay profile, Administrator account, Recovery code (printable), Treasurer account, Finish; runs only when no Administrator exists. Fiscal year, fund template and account list are the Treasurer's first-login steps | The owner finishes it in the manual session without help; the non-technical tester moves to the pilot | 3 |
| M1-15 | **Done.** Dashboard shell ([decision 0009](../dev/decisions/0009-dashboard-widgets-and-refresh.md)) | Widget host and registry, welcome card, refresh hook for later postings | Dashboard renders with no widgets and no errors | 1 |
| M1-16 | **Done.** Milestone verification | Full test run; performance check (cold start, idle memory of all app processes in Task Manager, hashing time) recorded in [`docs/dev/performance-log.md`](../dev/performance-log.md). Manual drafts move to M11 ([roadmap](roadmap.md)) | All exit-gate items below are ticked | 2 |

Total: about 41 working days (roughly 8 weeks full-time). Part-time work stretches this proportionally.

## Pull request groups (from M1-05)

M1-05 to M1-10 and M1-15 were delivered in 7 pull requests (PRs 1 to 4 below). The remaining 5 tasks are delivered in 3 parts, one pull request each (revised 2026-12-21, [decision 0012](../dev/decisions/0012-milestone-workflow-in-1-to-3-prs.md)). Every task keeps its own commits (task ID first), its deliverables and its "Done when" criteria above, copied into the pull request checklist. No requirement, test or security check is dropped. Automated tests run on Linux and Windows CI ([testing.md](../dev/testing.md)); the last column lists the only manual checks.

| PR | Tasks | Why grouping is low-risk | Manual Windows check |
| --- | --- | --- | --- |
| 1 | M1-05 Authentication + M1-06 Roles and permissions | Roles are a small fixed matrix in Rust, fully covered by the every-permission-by-every-role test; authentication needs the role on each user ("at least one active Administrator"). No UI | Argon2id timing on your PC (one command) |
| 2 | M1-07 Feature registry + M1-08 Command layer | The guard (session, then feature, then permission) can only be tested with both. Pure Rust; every rule is a CI test, including calls that bypass the UI | None |
| 3a | M1-09 part 1: app shell, routing, Login, Lock, Forgot password and Change password screens | Revised 2026-12-18 (owner's approval of the M1-09 plan): M1-09 alone was estimated at about 1,900 lines, so it is split along its deliverables, and M1-15 gets its own pull request. The menu and the activity rule are in Rust ([decision 0008](../dev/decisions/0008-ui-shell-menu-and-activity.md)); keyboard-only use and the 1366 × 768 layout are UI tests in CI | Session 1: login, lock, forced and forgotten password with printing, keyboard-only, 1366 × 768, offline |
| 3b | M1-09 part 2: the rest of the component kit (peso field, date field, table, dialog, confirm-post pattern) | Components only, shown on a debug-only gallery page; keyboard use is covered by UI tests | None (seen in session 2) |
| 3c | M1-15 Dashboard shell | The empty dashboard is the shell's landing page (no data) | None expected |
| 4 | M1-10 Settings, fiscal years and periods ([decision 0010](../dev/decisions/0010-settings-fiscal-years-and-periods.md)) | Kept alone: the period model is frozen at the exit gate and deserves a focused review | In session 2 |
| Part 1 (PR #17, merged) | M1-11 Funds + M1-12 Chart of accounts | Revised 2026-12-21 ([decision 0012](../dev/decisions/0012-milestone-workflow-in-1-to-3-prs.md)): the remaining M1 work is 3 parts. Both are Treasurer master data with the same pattern: list, form, deactivate-only, the "used" rule and a bundled template. No security mechanism changes | In the consolidated session |
| Part 2 (PR #18, merged) | M1-13 Users, audit log viewer, About | Kept alone: password reset and role assignment are security-sensitive | In the consolidated session |
| Part 3 (PR #19, merged) | M1-14 First-run setup wizard + M1-16 Milestone verification | The wizard needs M1-13; the verification needs everything. The one consolidated Windows session runs on this PR before merge | Consolidated session: every M1 screen by role, the wizard, cold start, memory, hashing time |

If a grouped pull request grows past about 2,000 changed lines (tests excluded) or becomes hard to review, it is split along the task line ([decision 0012](../dev/decisions/0012-milestone-workflow-in-1-to-3-prs.md)).

**Revised estimate (2026-12-12):** M1-01 to M1-04 (9 planned days) took about one day of elapsed time, with most of the waiting spent on manual Windows rounds. With Windows CI and the groups above, the remaining M1 work is estimated at about 7 to 10 working days, depending on review time and the wizard tester. The per-task day estimates in the table are kept for reference.

## Exit gate before Milestone 2

- [x] All M1 tasks merged and CI green (M1-16 closes with the M1 completion PR)
- [x] Encrypted database, migrations with a safety copy, integrity check and audit chain all work (CI on Linux and Windows: `encrypted_database`, `migrations`, `audit_log` and the Windows demos and smoke test)
- [x] The Administrator and the Treasurer each see and can do exactly what the matrix allows, and no other role can be assigned (`permission_matrix`, `command_guard`, `user_commands`, `navigation` tests)
- [x] Turning off a test feature hides it everywhere and blocks its commands (`command_guard` test-feature tests, `navigation` gallery test)
- [x] Setup wizard completed by the owner without help (Windows check on PR #19, 2026-12-24, disposable profile; a non-technical tester repeats it at the pilot)
- [x] Cold start under 5 seconds and idle memory recorded on your PC (and in a 4 GB virtual machine if available): release build 0.5 to 1.0 s, Dashboard 141.6 MB ([performance log](../dev/performance-log.md), 2026-12-24). No 4 GB virtual machine was used; low-spec testing stays in the [hardware test lab](../deferred-commercial-release/hardware-test-lab.md)
- [x] Money type, period model and audit service frozen; later changes need a written decision in `docs/dev/decisions/` (decisions [0001](../dev/decisions/0001-money-in-whole-centavos.md), [0004](../dev/decisions/0004-audit-log-hash-chain.md), [0010](../dev/decisions/0010-settings-fiscal-years-and-periods.md))

## Not in M1

Collections, deposits, disbursements, budget, bank, property, reports, Excel export, backup and restore screens, real licensing and updates. These belong to later milestones. Future Paid Customizations are not started at all.
