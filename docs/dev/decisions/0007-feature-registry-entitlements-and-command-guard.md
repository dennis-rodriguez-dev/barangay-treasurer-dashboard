# 0007: Feature registry, development licenses, entitlements and the command guard

- **Status:** Accepted. The public command list in rule 10 is extended by [0014](0014-first-run-setup.md) (first-run setup)
- **Date:** 2026-12-18 (plan approved 2026-12-18)
- **Tasks:** M1-07, M1-08
- **Code:** `crates/core/src/features.rs`, `crates/core/src/license.rs`, `crates/core/dev-license/`, `crates/core/examples/dev_license.rs`, `crates/storage/src/features.rs`, `crates/storage/src/commands/`, `src-tauri/src/commands.rs`, `src/lib/api/`
- **Tests:** unit tests in `features.rs`, `license.rs` and `commands/types.rs`; `crates/storage/tests/features.rs`, `command_guard.rs`, `command_table.rs`

## Context

Every barangay runs the same codebase. What a barangay may use is decided by its license (editions now, paid add-ons later), and a few optional features may be switched on or off locally. Every command the UI can call must check who is signed in, whether the feature is on and whether the role allows it, in Rust, so a modified or bypassed UI gains nothing (decision 0006). Commercial licensing (production keys, activation, PC binding) is Milestone 9; Milestone 1 needs the same checks working with a development license.

## Decision

### Feature registry

1. Every feature is a `Feature` in `treasurer-core`, fixed in code so a typo cannot compile. Keys are `module.feature`. The registry is the 18 approved version 1.0 requirements, one feature each:

   | Key | Requirement | Kind |
   | --- | --- | --- |
   | `dashboard.overview` | Real-Time Dashboard Overview | Core |
   | `collections.receipts` | Collections and Official Receipt Recording | Core |
   | `cashbook.computation` | Automatic Cashbook Computation | Core |
   | `disbursements.monitoring` | Disbursement Monitoring | Core |
   | `bank.reconciliation` | Bank Records and Reconciliation | Core |
   | `budget.monitoring` | Budget Monitoring | Core |
   | `reports.financial` | Financial Reports | Core |
   | `funds.monitoring` | Dynamic Fund Monitoring | Core |
   | `property.inventory` | Inventory and Property Management | Core |
   | `suppliers.directory` | Suppliers Directory | Core |
   | `offline.support` | 100% Offline App Support | Platform |
   | `backup.restore` | Backup and Restore | Core |
   | `export.excel` | Excel Export (.xlsx) | Core |
   | `help.user_tour` | Guided User Tour | Core |
   | `help.user_manual` | Built-in User Manual | Core |
   | `license.activation` | License Key Activation | Platform |
   | `security.local_password` | Local Password Security | Platform |
   | `updates.smart_update` | Smart Update System | Core |

2. **Platform** features are always on, even if the license cannot be read, so the user can always log in, log out and lock. **Core** features are on when the license includes them and cannot be switched off locally. **Optional** features are on only when the license includes them *and* the local switch is on; they are off by default.
3. Version 1.0 has **no optional feature**: the **Standard** edition contains all 18, all on (owner's decision, 2026-12-18). Debug builds and tests have one optional feature, `test.sample_feature`, compiled only with `debug_assertions`, so the switch and the guard are tested through the real path and a release build contains no test feature.

### Local switches

4. `feature_config` holds the switch for optional features. Switching needs `settings.manage`, is refused for core and platform features and for a feature the license lacks, and is audited (`features.enable`, `features.disable`) with the before and after state in the same transaction (decision 0004). When reading, rows for unknown, core or platform features, and for features the license lacks, are ignored, so editing the table outside the app grants nothing.

### Development licenses

5. **Development licensing only.** A license is a small versioned text (`BTD-LICENSE 1`, then `kind`, `edition`, `licensee`, `issued`, an optional `expires`, in that order) with an **Ed25519** signature (`ed25519-dalek`) over every line before it. Carriage returns are ignored, and `*.license` files are kept with LF endings.
6. The only accepted kind is `development`, checked against a development public key. A license that says any other kind, such as `commercial`, is refused, and `License::is_commercial()` is always false. A development license is never sold, issued to a barangay or treated as a commercial license.
7. The app has one development public key (`DEVELOPMENT_PUBLIC_KEY_HEX`) and one signed Standard development license (`crates/core/dev-license/standard-development.license`), both built in. The private key was generated outside the repository for this PR and deleted (owner's decision, 2026-12-18); the repository never holds a private key. To issue more development licenses, make a new key pair with `cargo run -p treasurer-core --example dev_license -- new-key <folder outside the repository>` and replace the built-in key and license in a pull request. The issuer refuses a folder inside the repository and never overwrites a key.
8. In Milestone 1 the license is not written to the `license` table, and nothing installs or changes a license (`license.manage`). If the built-in license fails its check, only platform features are on and a warning is logged.
9. **Milestone 9 replaces this** before any release: production keys from a key ceremony, commercial license kinds, activation codes, PC and PSGC binding, installing a license, and the read-only fallback ([commercial-licensing.md](../../deferred-commercial-release/commercial-licensing.md)). The format carries a version number so M9 can add fields.

### Command guard

10. Every command the UI can call is listed once in `treasurer_storage::commands::table` with its access: **public** (no session), **signed in** (session and feature) or **permitted** (session, feature and permission). Only `get_database_status`, `login` and `reset_password_with_recovery_code` are public. A test fails if the shell registers a command that is not in the table, or the other way round.
11. A guarded command runs through `CommandContext::run`, which checks, in this order, and runs the service only if all pass:
    1. **Session:** someone is signed in; a session idle past the auto-lock time is ended as `timeout` (audited); the user is re-read from the database on every command, and a deactivated user or a session ended in the database (replaced, deactivated) is refused (decision 0006, rule 12). The user's current role is used. A user who must change the password can only read the session, change the password, log out or lock.
    2. **Feature:** the license, then the local switches.
    3. **Permission:** `Role::allows` with the compiled matrix.
12. The guard lives in `treasurer-storage`, not the Tauri shell, so CI tests every rule on Linux and Windows. Each Tauri command is a one-line call into it. Calling these functions directly, without the UI, is refused in exactly the same way.
13. Reading the session (`get_session`) does not count as activity, so a screen that refreshes cannot keep a session open.
14. Request, response and error types are Rust structs with `serde`. Their TypeScript copies in `src/lib/api/generated/commands.ts` are generated by a test with `ts-rs` (a dev-dependency, never built into the app), and the test fails if the committed file is out of date. Passwords arrive as a `Secret` that is wiped from memory, hidden from `Debug` and never sent back. No response holds a password, a hash, a session token or a key; the one secret returned is a new recovery code after a reset, which must be printed (decision 0006, rule 5). Error messages are fixed plain language.

### Tests with two configurations

15. The guard tests run every rule twice, with the default entitlements and with every feature on, inside the existing `cargo test` jobs on Linux and Windows (owner's decision, 2026-12-18). There is no separate CI run.

## Consequences

- A new command is added to the table, the shell's `generate_handler!` list and, if the UI calls it, `src/lib/api/commands.ts`. Its access is written only in the table.
- A new feature needs a new `Feature` variant and a new decision if it changes an edition. A paid add-on is an optional feature granted by a license (M9).
- Changing the guard order, the public list or the license format needs a new decision.
- Until M9, every build, including installers, carries the development key and license.
