# Testing and verification

How changes are checked before they merge. The goal: automate everything CI can test reliably, and ask the developer for a manual Windows check only when CI cannot test it.

## Who does what

| Who | Does |
| --- | --- |
| Claude | Implementation, tests, `npm run verify` before every pull request, fixing CI failures before asking for review |
| CI (GitHub Actions) | Every check below marked CI, on every pull request and every push to `main` |
| Developer | A manual Windows check only when the pull request has a **Windows check needed** section; final review; merging |

Once the Windows CI jobs are green, nobody is asked to re-run on their PC a test that CI already ran, unless the pull request gives a specific reason.

## Automated checks

| Check | Where | When |
| --- | --- | --- |
| ESLint, Prettier, svelte-check / tsc, Vite build | Linux (`ci.yml`, UI job) | Every PR and push to `main` |
| The app build holds no UI test code, no debug-only component gallery and no debug-only sample dashboard widget (`npm run check:dist`) | Linux (`ci.yml`, UI job) | Every PR and push to `main` |
| **UI tests** (Playwright, Chromium at 1366 × 690): keyboard-only use, layout fit at 1366 × 768 and 1024 × 600, the sign-in screens, the auto-lock, the menu from Rust, activity at most once a minute, every component of the kit on the debug-only gallery page, the dashboard (welcome card, empty and error states, widgets from Rust, refresh on focus and after a posting, never on a timer), the Settings tabs (each tab saves by keyboard, refusals, read-only sessions, Larger text fitting 1366 × 690 and 1024 × 600) Fiscal years (adding a year by keyboard, periods from Rust), Funds (loading the template, bases shown, add, edit and deactivate by keyboard, a used fund's fixed code) the Chart of accounts (loading the standard list, search, add, rename and deactivate by keyboard, a used account's fixed code and class), the setup wizard (every step by keyboard, the one-time recovery code, a refusal from Rust, mismatched passwords, fitting 1366 × 690 and 1024 × 600), Collections (registering a booklet and recording a receipt by keyboard, the summary before posting, skipped numbers, refusals, checks, two lines, cancelling, correcting, search and pages), the RCD (posting by keyboard, what blocks it, cancelling the newest, a reported receipt that can't be changed, fitting 1366 × 690 and 1024 × 600; the printout alone on A4 portrait with one page and with several, checked in a PDF, and the same on a reprint), Deposits (adding a bank account, the opening balances and a deposit by keyboard, the summaries before saving, refusals, cancelling, a deposited RCD locked with its deposit on screen and on paper with the print date, fitting 1366 × 690 and 1024 × 600), Bank credits (posting one by keyboard, a repeated one refused, cancelling, pages) and the Cashbook (both books, changing month and account, a deposit moving money between them, the note on unreported receipts, the Administrator reading only, no old figures after a failure, closing a month by keyboard, what blocks it, reopening with a reason, the printout alone on A4 portrait with one page and with several, the same after the Treasurer changes, fitting both sizes), Backup (saving one by keyboard, the last-backup date, different or short passwords, a failure, a cancelled folder window, fitting both sizes), the Budget (drafting and posting by keyboard, supplemental budgets, continuing items, cancelling, the Administrator reading only; the statement of appropriations, obligations and balances month by month, its printout alone on A4 portrait with one page and with several, large amounts on one line, fitting both sizes), Suppliers (adding, finding, editing and deactivating by keyboard, a repeated name, fitting both sizes), Disbursements (posting, finding and cancelling a voucher and replacing its check by keyboard, a refusal, the bank balance warning, the budget of another date, the check register, the SAOB and bank book following at once, the Administrator reading only, fitting both sizes), Restore (from the Backup page by keyboard, the setup wizard and the database error screen, the confirmation, a wrong password, a failure, not offered to the Treasurer or for other database problems), Users (adding an account and its one-time temporary password, a confirmed password reset, a role Rust refuses, deactivating) and the Audit log (newest first, pages, the date filter, entry details, a failed tamper check) and About; after every test, no request left the app and no typed password reached the console or the address | Linux (`ci.yml`, UI job) | Every PR and push to `main` |
| `cargo fmt`, `cargo clippy -D warnings`, all core and storage tests | Linux (`ci.yml`, Rust core job) | Every PR and push to `main` |
| `cargo clippy` and all core and storage tests **on Windows** (SQLCipher and OpenSSL built with Strawberry Perl, Windows file behaviour, CRLF checkout) | Windows (`ci.yml`, Windows tests job) | After the Linux jobs pass |
| Windows Credential Manager tests with disposable credentials, and a check that none are left behind | Windows (`ci.yml`, Windows tests job) | After the Linux jobs pass |
| M1-03 safety copy demo and M1-04 tamper demo (temporary folders, throwaway key) | Windows (`ci.yml`, Windows tests job) | After the Linux jobs pass |
| Synthetic accounts tool on a throwaway profile, refused on a second run, then removed | Windows (`ci.yml`, Windows tests job) | After the Linux jobs pass |
| Tauri shell clippy (debug and release) on Windows | Windows (`windows-app.yml`) | Every PR and push to `main`, except documentation-only changes |
| **App smoke test**: release build starts with its network blocked, creates an encrypted database and key in the normal place, reopens it, and ignores `BTD_DEV_PROFILE`; debug build with a profile leaves the real database unchanged; an invalid profile opens nothing | Windows (`windows-app.yml`, [`scripts/ci/windows-smoke.ps1`](../../scripts/ci/windows-smoke.ps1)) | Same as above |
| Windows installer build (unsigned) | Windows (`ci.yml`) | Release tags and manual runs |

Run the Linux checks locally with one command:

```powershell
npm run verify
```

The command guard tests run every rule twice, with the default entitlements and with every feature on (including the debug-only test feature), inside the same jobs. A Rust test also fails if `src/lib/api/generated/commands.ts` is out of date with the Rust command types ([decision 0007](decisions/0007-feature-registry-entitlements-and-command-guard.md)).

The UI tests (`tests/ui/`) run the Svelte UI in a browser with the commands replaced by a synthetic stand-in (`src/test-support/mock-commands.ts`, loaded only by `vite --mode e2e`), so they check the screens, not the rules; the rules are tested in Rust ([decision 0008](decisions/0008-ui-shell-menu-and-activity.md)). They need the Playwright browser once: `npx playwright install chromium`.

New tests for each milestone task go into the same suites (unit tests in `crates/*/src`, integration tests in `crates/*/tests`) and run in both the Linux and Windows jobs automatically. Tests that need Windows are marked `#[cfg(windows)]`; tests that touch Credential Manager use disposable credentials and are `#[ignore]`d so they run only in the Windows job (with `--ignored --test-threads=1`) or by hand.

## Golden month

[`tests/fixtures/golden-month/`](../../tests/fixtures/golden-month/README.md) holds a synthetic month of events, from opening balances to the month close, and the totals worked out from it by hand. `crates/storage/tests/golden_month.rs` runs it on Linux and Windows. It is also backed up, restored with another key and compared again, both from the current version and from an older one that is upgraded (M4-07). Two years of budgets and the statement computed from them follow the close (M5-07). Later milestones add their own events and expected totals to it. Never copy the app's output into the expected file.

## Solved: intermittent `PRAGMA key` failure (M6-01)

From 2026-12-24 to 2026-12-27 a Rust storage test sometimes failed while opening its temporary database, with `An error occurred with PRAGMA key or rekey`, about once in 50 to 400 runs of a suite.

**Cause.** When the first database of a process opens, SQLite announces that it is ready just before SQLCipher finishes starting. Another thread that opens a database in that instant is refused. Nothing has been read or written at that point. `libsqlite3-sys` builds SQLCipher without `SQLITE_EXTRA_INIT_MUTEXED`, the option SQLCipher strongly recommends to close this gap.

**Fix.** `.cargo/config.toml` sets that option for every build. It changes no cipher, key or connection setting. A test in `encrypted_database.rs` fails if a build ever loses it.

| Measured on Linux, 2026-12-27 | Without the option | With it |
| --- | --- | --- |
| Scratch program: 8 threads open a database at once, 8,000 processes | 136 failed | 0 failed |
| `master_data_commands`, repeated for 9 minutes | 4 of 1,724 runs failed | 0 of 1,722 failed |

The app was not expected to be affected: it opens its first database once, in one place, at start-up. With one database already opened, the scratch program had no failure in 8,000 processes even without the option.

If the message ever appears again, it is a new problem. Don't skip or weaken a test, add a silent retry, or change how the database is opened ([decision 0002](decisions/0002-database-encryption-key.md)) to hide it.

## What still needs the developer

| What | Why CI cannot do it |
| --- | --- |
| Screens in the real window: wording, look at 1366 × 768, keyboard-only use, printing | The UI tests use Chromium and a stand-in for the commands, not WebView2 and the real app; a person checks the real window once per screen group |
| Performance: database open time, Argon2id time (about 0.5 s; `cargo run --release -p treasurer-core --example argon2_timing`, which opens no database and reads no key), cold start, memory; how to measure and the results are in [performance-log.md](performance-log.md) | Must be measured on the developer's hardware, not a CI server |
| Installer: install, start from the Start menu, uninstall, SmartScreen | Needs a real desktop session |
| Setup wizard with a non-technical tester (M1-14) | Needs a person |
| The Windows folder and file windows for backup and restore, and a restore as a second Windows user (M4) | CI has nobody to pick a folder or file, and one Windows account; the UI tests use a stand-in |
| Real-key behaviour of an installed build, when a PR changes key handling | CI never has the developer's key |

These checks are batched (see the M1 plan), so there are only a few per milestone.

## Manual check: one script

From the repository folder in PowerShell, with the app closed:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\windows-check.ps1
```

`-ExecutionPolicy Bypass` applies only to this one run; it doesn't change your PowerShell settings. Add options after the file name, for example `... windows-check.ps1 -Keep`.

The script:

1. records SHA-256 fingerprints of the real development database files and confirms the real key is in Credential Manager;
2. starts `npx tauri dev` in a **disposable development profile** (below), where you do the checks the pull request lists, then close the window with its close button;
3. confirms the profile was used, and that the real database files and key are exactly as before;
4. removes the throwaway database and key (add `-Keep` to keep them), and prints a PASS / FAIL summary to paste into the pull request.

It never reads, changes or deletes the real database or key. A pull request that needs extra steps lists them with their expected results.

Add `-WithAccounts` to skip the setup wizard: before starting the app, the script creates the two standard synthetic accounts (`admin` and `treasurer`, [decision 0011](decisions/0011-two-role-standard-product-and-mvp-scope.md)) in the disposable profile and prints their random passwords and the Administrator's recovery code. The treasurer must change the password at first login. The tool is `cargo run -p treasurer-storage --example dev_profile_accounts -- <profile>`; it accepts only a profile name and refuses a profile that already has an Administrator ([decision 0008](decisions/0008-ui-shell-menu-and-activity.md)).

## Disposable development profile

Debug builds only ([decision 0005](decisions/0005-testing-workflow-and-dev-profile.md)):

```powershell
$env:BTD_DEV_PROFILE = "check"
npx tauri dev
Remove-Item Env:BTD_DEV_PROFILE
```

- Database: `%TEMP%\btd-dev-profiles\check\treasurer.db`
- Key: Credential Manager entry `ph.dennisrodriguez.barangaytreasurer/dev-profile-check`
- The app shows a blue "Development profile" line.
- Names are 1 to 32 lowercase letters, digits or hyphens. An invalid name opens no database at all; it never falls back to the real one.
- Release builds and installers do not contain the code that reads the variable. The smoke test checks this on every PR.

To remove a profile by hand: `cmdkey /delete:ph.dennisrodriguez.barangaytreasurer/dev-profile-check` and delete its folder.

## GitHub Actions usage

- Only standard GitHub-hosted runners (`ubuntu-latest`, `windows-latest`). No larger runners, no paid services.
- They are free while the repository is public.
- If the repository becomes private, review GitHub's current billing rules, the actual minutes used and the spending limit **before** continuing. Do not change billing settings without the owner's approval.
- The Windows jobs start only after the Linux jobs pass, documentation-only changes skip the smoke test, and a newer push cancels the older run.
