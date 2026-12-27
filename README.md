# Barangay Treasurer Dashboard

An offline-first Windows desktop application for Philippine barangay treasurers. It records collections, official receipts, deposits, disbursements, budget, bank reconciliation and property, and computes cashbooks, fund balances and standard reports from that single record.

> **Status:** pre-release, in active development. **M1 - Foundation is complete**: every task and exit-gate item is done ([M1 plan](docs/milestones/M1-foundation-plan.md)). **M2 - Collections and official receipts is complete**: receipts, booklets, and posting and printing an RCD ([M2 plan](docs/milestones/M2-collections-plan.md)). **M3 - Cashbook, deposits and month close is complete**: bank accounts, opening balances, deposits, bank credits, both cashbooks with a printout, and closing and reopening months ([M3 plan](docs/milestones/M3-cashbook-plan.md)). **M4 - Backup and restore is complete**: encrypted backup files, restore on the same or a new PC, and the last-backup date ([M4 plan](docs/milestones/M4-backup-plan.md)). **M5 - Budget monitoring is complete**: annual and supplemental budgets, continuing items, and the statement of appropriations, obligations and balances (SAOB) on screen and paper, with a provisional layout ([M5 plan](docs/milestones/M5-budget-plan.md)). **M6 - Disbursements, checks and suppliers is in progress**: the suppliers directory, vouchers with their checks, the obligations and the check register are built; the voucher printout and the milestone checks come next ([M6 plan](docs/milestones/M6-disbursements-plan.md)). Not ready for use with real barangay data.

## Project overview

### Purpose

Barangay treasurers keep handwritten registries and separate Excel files, then re-total them by hand every month. This application replaces that with one entry per transaction. Cashbooks, fund balances, budget utilization and reports are computed automatically, work with no internet, and run on the low-to-mid-range Windows PCs common in barangay offices.

### Intended users

The standard product has two roles ([decision 0011](docs/dev/decisions/0011-two-role-standard-product-and-mvp-scope.md)):

| Role | Use |
| --- | --- |
| Treasurer | All treasury work with one account: collections, deposits, disbursements, budget, bank reconciliation, funds, chart of accounts, property, suppliers, reports and Excel export |
| Administrator | Settings, the Treasurer account, password reset and account recovery, backup and restore. Posts no transactions |

More roles (such as an encoder or a read-only viewer) are reserved for Future Paid Customization.

### Version 1.0 scope

Version 1.0 contains only these 18 approved requirements: Real-Time Dashboard Overview; Collections and Official Receipt Recording; Automatic Cashbook Computation; Disbursement Monitoring; Bank Records and Reconciliation; Budget Monitoring; Financial Reports; Dynamic Fund Monitoring; Inventory and Property Management; Suppliers Directory; 100% Offline App Support; Backup and Restore; Excel Export (.xlsx); Guided User Tour; Built-in User Manual; License Key Activation; Local Password Security; Smart Update System.

Each is built at the smallest size that does the daily treasury job, as listed in the [version 1.0 roadmap](docs/milestones/roadmap.md). Anything else is a **Future Paid Customization** and is not built in 1.0.

## Technology stack

| Layer | Technology |
| --- | --- |
| Desktop framework | [Tauri 2](https://v2.tauri.app/) (uses the WebView2 runtime built into Windows) |
| Application core | Rust |
| User interface | Svelte 5 + TypeScript |
| Build tool | Vite |
| Database | SQLite with SQLCipher encryption (bundled through `rusqlite`), key in Windows Credential Manager |
| Package manager | npm |
| Quality tooling | rustfmt, clippy, ESLint, Prettier, svelte-check, Playwright UI tests, GitHub Actions CI on Linux and Windows |

## Development setup

Full details, including troubleshooting, are in [docs/dev/setup.md](docs/dev/setup.md).

### Prerequisites

- Windows 10 (22H2) or Windows 11, 64-bit
- Git
- Node.js 22 LTS (see `.nvmrc`) with npm
- Rust via rustup (the exact version is pinned in `rust-toolchain.toml`)
- Microsoft C++ Build Tools with the "Desktop development with C++" workload
- Strawberry Perl (needed to build the bundled OpenSSL used by the encrypted database)
- WebView2 Runtime (preinstalled on Windows 10 and 11)

### Installation

```powershell
git clone https://github.com/dennis-rodriguez-dev/barangay-treasurer-dashboard.git
cd barangay-treasurer-dashboard
npm install
rustup toolchain install   # installs the pinned Rust version
npx playwright install chromium   # browser for the UI tests only
```

### Running locally

```powershell
npx tauri dev      # desktop app with hot reload
npm run dev        # web UI only, in a browser
npm run check      # TypeScript and Svelte checks
npm run lint       # ESLint
npm run test:ui    # UI tests (Playwright): keyboard only, 1366 x 768 layout
npm run format     # Prettier (UI code)
cargo test -p treasurer-core -p treasurer-storage   # Rust business crates
npm run verify     # everything CI's Linux jobs run, before opening a pull request
```

For a manual check of the app, use a throwaway database and key so your real development database is never touched:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\windows-check.ps1      # runs the app in a disposable profile and confirms your real files are unchanged
```

What CI tests and what still needs a person: [docs/dev/testing.md](docs/dev/testing.md).

### Building

```powershell
npm run build      # web UI only
npx tauri build    # Windows installer (unsigned during MVP development)
```

## Repository structure

| Path | Purpose |
| --- | --- |
| `src/` | Svelte 5 + TypeScript user interface |
| `src-tauri/` | Thin Tauri desktop shell: window, security configuration (`tauri.conf.json`), capabilities and command registration |
| `crates/core/` | `treasurer-core`: all business rules (money, posting, permissions, features). No Tauri or UI code |
| `crates/storage/` | `treasurer-storage`: encrypted SQLite database (SQLCipher), key storage, integrity check, migrations and safety copies, encrypted backup files and restore |
| `crates/storage/migrations/` | Numbered SQL migrations (`0001_baseline.sql` …). Frozen once merged: never edit one, add a new one |
| `docs/` | Project documentation (see the index below) |
| `public/` | Static assets served with the UI |
| `.github/workflows/` | Continuous integration: Linux and Windows tests (`ci.yml`), Windows app smoke test (`windows-app.yml`) |
| `tests/ui/` | Playwright UI tests (keyboard only, 1366 × 768 layout, sign-in screens, dashboard, settings, fiscal years, funds, chart of accounts, collections, deposits, cashbook, budget, disbursements, suppliers, backup, restore) against a synthetic stand-in for the commands in `src/test-support/` |
| `scripts/` | `windows-check.ps1` for manual Windows checks; `ci/` scripts used only by CI |
| `CLAUDE.md`, `.claude/skills/` | Project instructions and workflow skills for Claude (planning, implementing, reviewing, Windows verification, documentation) |
| `Cargo.toml`, `rust-toolchain.toml` | Rust workspace definition and pinned toolchain |

### Architectural approach

- **Offline by design.** No feature depends on the internet. Data lives in one local encrypted SQLite file.
- **Business rules live in Rust, not in the UI.** The UI calls named, permission-checked commands. All money arithmetic, validation, audit logging and security run in the Rust core.
- **Encrypted at rest.** The database is one SQLCipher-encrypted file in the per-user local app data folder, with a random 256-bit key kept in Windows Credential Manager. The app never deletes, overwrites or recreates an existing database it cannot open; it shows a clear error instead. An integrity check runs at every start and its result is shown in the UI. See [decision 0002](docs/dev/decisions/0002-database-encryption-key.md), including the limitations and the planned recovery process.
- **Safe schema upgrades.** The database structure changes only through numbered, forward-only migrations that run in one transaction: an upgrade either completes or changes nothing. Before upgrading a database that holds anything, the app saves a verified safety copy; no verified copy, no upgrade. The app refuses databases that are damaged, made by a newer version, or whose migrations were edited. See [decision 0003](docs/dev/decisions/0003-migrations-and-safety-copies.md) and the [schema reference](docs/dev/database-schema.md).
- **Tamper-evident audit log.** Every data change is saved together with its audit entry (who, what, when, before and after values) in one transaction, or neither is saved. The database refuses to change or delete audit entries, and each entry is linked to the one before it with a SHA-256 hash chain. The chain is checked at every start: if an entry was changed, deleted or added outside the app, a clear warning is shown, the app stays usable for viewing records, and no new change can be saved until it is resolved. Passwords, keys, recovery codes and session tokens are never written to the audit log. The chain detects partial tampering, not a full rewrite by someone who has the database key; see [decision 0004](docs/dev/decisions/0004-audit-log-hash-chain.md) for the limitations.
- **Local accounts and fixed roles.** Each person logs in with their own account. Passwords and the Administrator's printed recovery code are stored only as Argon2id hashes; 5 failed attempts lock an account for 5 minutes, and the app locks itself after 10 minutes idle by default. Roles keep system administration (Administrator: users, settings, license, restore) apart from financial management (Treasurer: funds, chart of accounts, fiscal years and periods, and every financial operation). The standard product assigns only these two roles. Every login event is audited. See decisions [0006](docs/dev/decisions/0006-authentication-sessions-and-roles.md) and [0011](docs/dev/decisions/0011-two-role-standard-product-and-mvp-scope.md).
- **One guard for every command.** The UI reaches the Rust core only through commands, and each one checks the session, then the feature, then the permission before anything runs, so a modified or bypassed UI gains nothing. Features come from a fixed registry of the 18 requirements and the license; before commercial licensing (Milestone 9) the app carries a development license that is never treated as a commercial one. See [decision 0007](docs/dev/decisions/0007-feature-registry-entitlements-and-command-guard.md).
- **Money is stored in whole centavos**, never as floating-point numbers. Percentages are integer basis points, and rounding happens in one documented place. See [decision 0001](docs/dev/decisions/0001-money-in-whole-centavos.md).
- **Posted records are immutable.** Corrections are made by cancellation or reversal, so the audit trail stays complete.
- **One codebase for every customer.** Differences between barangays are handled by configuration, license entitlements, feature flags and user roles, never by per-client branches or forks.
- **Workspace layout.** Business logic lives in a Cargo workspace under `crates/` (`core` and `storage` now; `reports` and `licensing` later). These crates compile and test on any platform without the UI, so CI is fast. CI also runs them on Windows, together with the Credential Manager tests and a smoke test of the app ([decision 0005](docs/dev/decisions/0005-testing-workflow-and-dev-profile.md)).
- **The UI decides nothing.** The sidebar menu comes from Rust with the session (each page names its feature and permission), the screen locks itself when Rust says the session ended, and only real keyboard or mouse input postpones the auto-lock. See [decision 0008](docs/dev/decisions/0008-ui-shell-menu-and-activity.md). Dashboard widgets are decided in Rust the same way, and the dashboard refreshes after each posting, never on a timer ([decision 0009](docs/dev/decisions/0009-dashboard-widgets-and-refresh.md)).
- **Settings are a fixed list.** The Administrator edits the barangay profile, signatories, auto-lock time, provisional RCD and DV number formats and text size; only an allow-list of settings can be changed, and each change is audited with its value before and after. The Treasurer creates fiscal years, each with 12 open monthly periods. See [decision 0010](docs/dev/decisions/0010-settings-fiscal-years-and-periods.md).
- **Funds and accounts are never deleted.** The Treasurer loads the standard funds and a provisional account list, and can add, edit and deactivate them. Funds are monitoring categories, not bank accounts; their set-aside percentages are shown with their legal basis but never enforced. Once another record refers to a fund or account, its code cannot change. See [decision 0013](docs/dev/decisions/0013-funds-and-chart-of-accounts.md).
- **Every official receipt number is accounted for.** Receipts come from registered booklets; a number is used once, skipped numbers stay listed as missing, and a saved receipt is never edited or deleted, only cancelled or corrected with a reason. See [decision 0015](docs/dev/decisions/0015-collections-and-official-receipts.md).
- **A posted RCD never changes.** It takes every unreported receipt up to one date, keeps its own copy of what it shows, and fixes its receipts. Only the newest one can be cancelled, and its number is never reused. See [decision 0016](docs/dev/decisions/0016-rcd-posting-snapshots-and-late-receipts.md).
- **Deposits are computed, not typed.** A deposit covers the whole cash or checks of posted RCDs, once, and its amount comes from them. A posted deposit is only ever cancelled with a reason, and a deposited RCD is locked until then. See [decision 0017](docs/dev/decisions/0017-bank-accounts-opening-balances-and-deposits.md).
- **Cashbooks are computed, not kept.** Cash in treasury and cash in bank are worked out from posted RCDs, deposits and bank credits each time they are opened. No screen or command can type or edit a balance (same decision, rule 13).
- **A closed month is locked.** The Treasurer closes months in order, and nothing can then be posted or cancelled in them. Only the Administrator reopens the newest one, with a reason, and every closing stays on record. See [decision 0018](docs/dev/decisions/0018-closing-and-reopening-months.md).
- **A posted budget is final.** The annual budget is drafted item by item, and a draft counts nowhere. Once posted it is only ever cancelled with a reason, and its totals are always the sum of its items. Supplemental budgets change it from their ordinance date, moving savings never changes the total, and no item goes below zero. The statement of appropriations, obligations and balances (SAOB) is computed from them each time; its layout is provisional. See [decision 0020](docs/dev/decisions/0020-budgets.md).
- **A voucher and its check are one record.** Posting a disbursement voucher obligates its budget items, pays the check out of cash in bank and adds it to the check register at once. No item is ever obligated beyond its appropriation, on any date. A posted voucher is only ever cancelled with a reason, and no check number is used twice. See [decision 0021](docs/dev/decisions/0021-disbursements-and-checks.md).
- **Backups open anywhere, with their password.** The Administrator or Treasurer saves one encrypted, verified file in a folder they choose. It is protected by its own password, never by this computer's key, and never replaces another file. A forgotten backup password cannot be recovered. See [decision 0019](docs/dev/decisions/0019-backup-and-restore.md), which also sets the safeguards for restore.
- **A restore never loses the records already here.** The backup is checked completely first, the user confirms, and the current records are kept in the `safety-copies` folder before anything is replaced. Only an Administrator can restore, except during first-run setup or when the database is missing or cannot be unlocked.
- **Locked-down web view.** A strict Content Security Policy and minimal Tauri capabilities: the UI can only reach the Rust core through the app's own commands.

## Roadmap

| Milestone | Scope | Status |
| --- | --- | --- |
| M1 | Foundation: encrypted database, users, roles, audit log, funds, chart of accounts, setup wizard | **Complete** |
| M2 | Collections and official receipts | **Complete** |
| M3 | Cashbook, deposits and month close | **Complete** |
| M4 | Backup and restore | **Complete** |
| M5 | Budget monitoring | **Complete** |
| M6 | Disbursements, checks and suppliers | In progress |
| M7 | Bank reconciliation | Planned |
| M8 | Reports, dashboard and Excel export | Planned |
| M9 | Inventory and property | Planned |
| M10 | Licensing and update | Planned |
| M11 | User manual, first-login checklist and release | Planned |

What each milestone builds and keeps simple: [version 1.0 roadmap](docs/milestones/roadmap.md) (revised 2026-12-21). The current milestone plan is [M5 - Budget monitoring](docs/milestones/M5-budget-plan.md).

## Deferred commercial release items

This is an independent, solo-developer project building a working MVP first. Commercial and enterprise steps are documented, marked **Deferred Until Commercial Release**, and do not block development:

- Business registration
- Code-signing certificate
- Legal review and EULA
- Commercial licensing infrastructure
- Commercial update hosting
- Pilot barangays
- Dedicated test lab
- Team hiring

Details, the standard procedure for each, and the temporary approach in use: [docs/deferred-commercial-release/](docs/deferred-commercial-release/).

## Contributing guidelines

### Branch strategy

- `main` must always build and pass checks.
- Work on short-lived branches: `feat/<milestone>-<topic>`, `fix/<topic>`, `chore/<topic>`, or `docs/<topic>`. Example: `chore/m1-00-repository-hardening`.
- No per-client branches or long-lived forks.
- Releases are tagged `vMAJOR.MINOR.PATCH`.

### Commit conventions

- Short, imperative subject that starts with the roadmap task ID when there is one: `M1-02: open encrypted database`.
- One logical change per commit; explain the "why" in the body when it is not obvious.

### Pull request workflow

1. Open a pull request into `main` for every change, including solo work. Closely related tasks may share one pull request when the milestone plan groups them; each task keeps its own commits and acceptance criteria.
2. Run `npm run verify` first. Fill in the summary and link the roadmap tasks.
3. Go through the self-review checklist in [docs/dev/solo-development-policy.md](docs/dev/solo-development-policy.md).
4. Merge only when CI is green on Linux and Windows, and only with the repository owner's approval. A manual Windows check is needed only when the pull request asks for one ([docs/dev/testing.md](docs/dev/testing.md)).

### README policy

This README is the first document a new developer reads. Update it in the same branch whenever the architecture, setup steps, workflow or current milestone changes, and review it at the end of every milestone.

## Documentation index

| Folder | Contents |
| --- | --- |
| [docs/dev/](docs/dev/) | Setup guide, testing and verification, performance log, development standards, solo development policy, project identity, open business-rule questions |
| [docs/dev/decisions/](docs/dev/decisions/) | Decision records for rules that must not change silently: money in whole centavos ([0001](docs/dev/decisions/0001-money-in-whole-centavos.md)), database encryption and key storage ([0002](docs/dev/decisions/0002-database-encryption-key.md)), migrations and safety copies ([0003](docs/dev/decisions/0003-migrations-and-safety-copies.md)), audit log hash chain ([0004](docs/dev/decisions/0004-audit-log-hash-chain.md)), testing workflow and disposable development profile ([0005](docs/dev/decisions/0005-testing-workflow-and-dev-profile.md)), authentication, sessions and roles ([0006](docs/dev/decisions/0006-authentication-sessions-and-roles.md)), feature registry, development licenses and the command guard ([0007](docs/dev/decisions/0007-feature-registry-entitlements-and-command-guard.md)), app shell menu, session screens and activity ([0008](docs/dev/decisions/0008-ui-shell-menu-and-activity.md)), dashboard widgets and refresh ([0009](docs/dev/decisions/0009-dashboard-widgets-and-refresh.md)), settings, fiscal years and periods ([0010](docs/dev/decisions/0010-settings-fiscal-years-and-periods.md)), two-role standard product and version 1.0 scope ([0011](docs/dev/decisions/0011-two-role-standard-product-and-mvp-scope.md)), milestones in 1 to 3 PRs ([0012](docs/dev/decisions/0012-milestone-workflow-in-1-to-3-prs.md)), funds and the chart of accounts ([0013](docs/dev/decisions/0013-funds-and-chart-of-accounts.md)), first-run setup ([0014](docs/dev/decisions/0014-first-run-setup.md)), collections and official receipts ([0015](docs/dev/decisions/0015-collections-and-official-receipts.md)), RCD posting, snapshots and late receipts ([0016](docs/dev/decisions/0016-rcd-posting-snapshots-and-late-receipts.md)), bank accounts, opening balances and deposits ([0017](docs/dev/decisions/0017-bank-accounts-opening-balances-and-deposits.md)), closing and reopening months ([0018](docs/dev/decisions/0018-closing-and-reopening-months.md)), backup and restore ([0019](docs/dev/decisions/0019-backup-and-restore.md)), budgets ([0020](docs/dev/decisions/0020-budgets.md)) |
| [docs/milestones/](docs/milestones/) | Version 1.0 roadmap and task plans per milestone |
| [docs/deferred-commercial-release/](docs/deferred-commercial-release/) | Commercial procedures deferred until release |

## License

Proprietary. All rights reserved. Not open source.
