# Development standards

These standards apply to every pull request. CI enforces the ones marked **(CI)**.

## Toolchain

- Rust is pinned in `rust-toolchain.toml` (currently 1.100.1, with rustfmt and clippy). Run `rustup toolchain install` once after cloning (rustup may also install it automatically on the first `cargo` command). Upgrade it only in its own pull request.
- Node.js 22 LTS (`.nvmrc`) and **npm** only. Commit `package-lock.json`; never commit `pnpm-lock.yaml` or `yarn.lock`.

## Coding standards

### Rust

- Format with `cargo fmt --all` **(CI)**: 4-space indentation, 100-character lines (`rustfmt.toml`).
- Lint the business crates with `cargo clippy -p treasurer-core -p treasurer-storage --all-targets -- -D warnings` **(CI)**.
- Workspace lints for `crates/*` **(CI)**:
  - `unsafe_code` is forbidden.
  - `clippy::float_arithmetic` is denied. Money is always the `Money` type in whole centavos.
  - `unwrap`, `expect`, `panic!`, `todo!` and `dbg!` produce warnings (errors in CI) outside tests. Return `Result` with a meaningful error instead.
  - Every crate under `crates/` must declare `[lints] workspace = true`. `src-tauri` declares an empty `[lints]` table on purpose: it keeps Rust's default lints, because its generated startup code is outside these rules. Cargo should print no `missing [lints]` warning.
- Business rules live only in `crates/core`. `src-tauri` registers commands and calls services. It contains no accounting logic.
- Every command checks the session, then the feature, then the permission, before calling a service, following [decision 0007](decisions/0007-feature-registry-entitlements-and-command-guard.md):
  - Add each command to `treasurer_storage::commands::table` with its access, write its function in `treasurer_storage::commands` (through `CommandContext::run`), and register a one-line Tauri command in `src-tauri/src/commands.rs` and `lib.rs`. A test fails if the shell and the table differ. Never add a public command without a new decision.
  - Request and response types live in `crates/storage/src/commands/types.rs`. After changing them, regenerate the TypeScript with `BTD_UPDATE_TYPESCRIPT=1 cargo test -p treasurer-storage --lib typescript` and commit `src/lib/api/generated/commands.ts`; never edit that file by hand.
  - Typed passwords and codes use `Secret`; responses never carry a password, hash, session token or key.
  - Features are `Feature` values; check them only through the guard (`Entitlements::is_enabled`). Development licenses are never treated as commercial, and development private keys never enter the repository.
- Users, roles and logins follow [decision 0006](decisions/0006-authentication-sessions-and-roles.md):
  - Check permissions with `Role::allows` and the `Permission` enum; never compare role names or read `role_permissions` to decide anything. The compiled matrix is the only one used.
  - Keep system administration and financial management apart: Settings checks `settings.manage`; funds, the chart of accounts and fiscal years and periods check `funds.manage`, `accounts.manage` and `fiscal_years.manage` (Treasurer). Changing the matrix needs a new migration, a matching code change and a new decision.
  - The feature each Settings and Fiscal years command uses is listed in [decision 0010](decisions/0010-settings-fiscal-years-and-periods.md), and for funds and accounts in [decision 0013](decisions/0013-funds-and-chart-of-accounts.md). Master data is deactivated, never deleted, and a row another row refers to keeps its code. A new setting is a `SettingKey` with its validator; never read or write the `settings` table by key elsewhere.
  - Passwords and recovery codes are hashed only with `CredentialHasher`; never store, log, return or audit them, their hashes or session tokens. The only exceptions are a new recovery code and a temporary password made by Rust (`TemporaryPassword`) after an account is created or its password reset (M1-13): each is returned once to be handed over, and never stored readable, logged or audited.
  - Only the roles in `Role::ASSIGNABLE` (Administrator and Treasurer, [decision 0011](decisions/0011-two-role-standard-product-and-mvp-scope.md)) can be given to an account; `users` refuses the others. An Administrator's password reset changes only the account and its sessions.
  - Audit user changes with the safe field list in `users` (`user_audit_json`), never by serialising a whole `users` row.
- Every data change writes its audit entry in the same database transaction, following [decision 0004](decisions/0004-audit-log-hash-chain.md):
  - Make every data change inside `Database::write(|tx| ...)` and record it there with `tx.record(&NewAuditEntry::new("module.verb", "entity_type")...)`. Never commit a change without its entry, and never write `audit_log` with SQL.
  - Never put passwords, password hashes, recovery codes, session tokens, encryption keys or other secrets in `before_json` or `after_json`. Leave those fields out of the JSON. The writer's refusal of secret-looking field names is only a safety net.
  - The `settings` key `audit.chain_head` is reserved for the audit service. No other code writes it, and the settings screen never shows or edits it.
  - Do not change the hash format (version 1) without a new decision.
- Dates are stored as ISO 8601 dates (`YYYY-MM-DD`); timestamps as UTC and shown in Philippine time (UTC+08:00). Use the helpers in `treasurer_core::dates` (`today_ph`, `to_ph_time`, `parse_iso_date`, `format_iso_date`); never rely on the computer's own time zone setting.
- The database follows [decision 0002](decisions/0002-database-encryption-key.md):
  - Open it only through `treasurer_storage::Database::open_or_create`. Never open the database file with `rusqlite` directly, and never pass a key or `PRAGMA key` anywhere else.
  - Never delete, overwrite or recreate an existing database file, and never replace a saved key. When something is wrong, return a clear `StorageError` and leave the files alone.
  - Do not change the connection settings (WAL, `foreign_keys`, `synchronous = FULL`, `temp_store = MEMORY`) or the SQLCipher cipher settings without a new decision record.
  - Storage tests use `MemoryKeyProvider` and temporary folders, never the real app data folder or Credential Manager. Windows-only tests that need Credential Manager use disposable credentials and are `#[ignore]`d; CI runs them on Windows.
  - Manual app checks use a disposable development profile (`BTD_DEV_PROFILE`, debug builds only, [decision 0005](decisions/0005-testing-workflow-and-dev-profile.md)), never the real development database. Never make the profile available in release builds.
- Schema changes follow [decision 0003](decisions/0003-migrations-and-safety-copies.md):
  - Every change is a new numbered file in `crates/storage/migrations/`, added to `MIGRATIONS`. Never edit, rename or remove a migration that is in `main`; add a frozen-checksum test for it when it merges.
  - Use the schema conventions in [database-schema.md](database-schema.md) (`STRICT` tables, `_centavos`, basis points, UTC timestamps) and update that file and `tests/expected_schema.sql` in the same pull request.
  - Never `UPDATE` or `DELETE` audit log entries, and never drop the `audit_log_no_update` and `audit_log_no_delete` triggers. A restructure of `audit_log` must copy every entry unchanged and recreate both triggers in the same migration.
  - Never upgrade without the runner (`Migrator`), so the safety copy, checks and single transaction always apply.
- Backups follow [decision 0019](decisions/0019-backup-and-restore.md):
  - Make a backup only with `backup::create_backup`. Never change file format version 1, never replace an existing file, and never save, log or audit the backup password.
  - A folder or file picked by the user comes from a window Rust opened. No command accepts a path from the UI.
  - Restore only with `restore::prepare`, then `restore::replace` after the user confirms. Never delete a file in `safety-copies`, never replace a saved key, and never replace the database file in any other way.
- Money follows [decision 0001](decisions/0001-money-in-whole-centavos.md):
  - Use `treasurer_core::Money` for every amount and its checked methods (`checked_add`, `checked_sub`, `checked_sum`) for arithmetic.
  - Percentages are `u32` basis points (20% is `2000`). Use `Money::percent` for a single percentage and `Money::allocate` when parts must add up to the whole.
  - Read typed amounts with `Money::parse` and show them with `Display` (`₱1,234.56`).

### TypeScript and Svelte

- TypeScript strict mode; `npm run check` must pass **(CI)**.
- Lint with `npm run lint` (ESLint with typescript-eslint and eslint-plugin-svelte) **(CI)**.
- Format with `npm run format`; `npm run format:check` **(CI)**. Prettier settings are in `.prettierrc.json`.
- The UI never computes money totals that are saved or reported. It shows values returned by the Rust core.
- The UI never decides who may see or do something. The sidebar is `SessionInfo.menu`, decided in Rust by `treasurer_core::menu_for`; a new screen adds its `Page` with its feature and permission, and a test ([decision 0008](decisions/0008-ui-shell-menu-and-activity.md)). Never compare role names or permission keys in the UI.
- Dashboard widgets work the same way: each is a `treasurer_core::Widget` with its feature and permission, listed by `get_dashboard`, with its component in `src/lib/dashboard/widgets.ts`. A screen that saves or posts calls `notifyDataChanged()` after the command succeeds, so the dashboard refreshes; never add a refresh timer ([decision 0009](decisions/0009-dashboard-widgets-and-refresh.md)).
- Show command errors with their `message`; handle an ended session through the session store (`session.handle`), which locks the screen. Call `recordActivity` only through the session store, from real input.
- Clear password and code fields right after submitting them, and never put them in the address, storage or console.
- Build screens from the component kit in `src/lib/components/`: `PesoField` passes the amount as typed (Rust parses it with `Money::parse`), `DateField` sends `YYYY-MM-DD`, `DataTable` shows values Rust already formatted and computes no totals, `Dialog` for any modal, and `ConfirmPost` before every posting. The debug-only component gallery (`#/component-gallery`, with the test feature on) shows each one.
- Every screen works with the keyboard alone (visible focus, labelled fields, Enter submits, focus moves to the new page's title) and fits a 1366 × 690 page with no sideways scrolling. Add a UI test in `tests/ui/` for each new screen.
- No network calls, CDNs, remote fonts or remote images. Everything is bundled.

## Naming conventions

| Item | Convention | Example |
| --- | --- | --- |
| Database tables | snake_case, plural | `official_receipts` |
| Database columns | snake_case; money columns end in `_centavos` | `amount_centavos` |
| Rust crates | kebab-case package, snake_case import | `treasurer-core` / `treasurer_core` |
| Rust types and traits | PascalCase | `OfficialReceipt` |
| Rust functions, modules, variables | snake_case | `post_receipt` |
| Tauri commands | verb_noun, snake_case | `post_receipt`, `list_funds` |
| TypeScript variables and functions | camelCase | `postReceipt` |
| Svelte components | PascalCase file names | `ReceiptForm.svelte` |
| Permission keys | `module.action` | `collections.post` |
| Feature keys | `module.feature` | `property.physical_count` |
| Branches | `feat/`, `fix/`, `chore/`, `docs/` + milestone and topic | `feat/m1-02-encrypted-database` |
| Commits | Task ID + imperative subject | `M1-02: open encrypted database` |

## Logging standards

There are two separate channels, and they must never be mixed:

| Channel | Purpose | Where | Contents |
| --- | --- | --- | --- |
| Technical log | Troubleshooting by the developer or support | Rotating log files in the app's log folder | Levels `error`, `warn`, `info` (default) and `debug` (development only); module and event names; counts and durations |
| Audit log | Accountability for COA and turnover | `audit_log` table, hash-chained | Who, what, when, record, before and after values |

Never write passwords, recovery codes, encryption keys (including the database key or its hex form), license private data, or money amounts and payor names to the technical log.

## Security standards

- **Threats considered:** a stolen or shared office PC, a copied database or backup, forged licenses, tampered updates, and malicious content in the web view.
- **Passwords:** Argon2id, tuned to about 0.5 seconds on the developer's PC; lockout for 5 minutes after 5 failed attempts; auto-lock after 10 minutes of inactivity by default; a hashed, single-use recovery code for Administrators ([decision 0006](decisions/0006-authentication-sessions-and-roles.md)).
- **Data at rest:** SQLCipher-encrypted database with a random 256-bit key kept in Windows Credential Manager ([decision 0002](decisions/0002-database-encryption-key.md)); backups encrypted with a separate backup password ([decision 0019](decisions/0019-backup-and-restore.md)).
- **Web view:** strict Content Security Policy (no remote sources, no `eval`); Tauri capabilities grant only the permissions the UI needs; prototype freezing enabled.
- **Keys:** development signing keys live outside the repository; production keys are generated only at commercial release (see `docs/deferred-commercial-release/commercial-licensing.md`).
- **Dependencies:** add a crate or npm package only when it is clearly needed; prefer well-maintained, widely used packages; review new dependencies in the pull request description.
- **Data:** synthetic test data only. No real barangay records in the repository or on the development PC.
