# 0005: Testing workflow, Windows CI and the disposable development profile

- **Status:** Accepted
- **Date:** 2026-12-12
- **Task:** Workflow optimization before M1-05
- **Code:** `crates/storage/src/dev_profile.rs`, `locate` in `src-tauri/src/database.rs`, `.github/workflows/ci.yml`, `.github/workflows/windows-app.yml`, `scripts/windows-check.ps1`, `scripts/ci/windows-smoke.ps1`
- **Tests:** unit tests in `dev_profile.rs`; the Windows app smoke test

## Context

Through M1-04, every task needed several rounds of manual Windows verification. Most manual steps were `cargo test` commands that use temporary folders or disposable credentials, which a GitHub-hosted Windows runner can run. The M1-03 Windows-only bug (flushing through a read-only handle) was found by hand, after Linux CI had passed. Manual checks of the app also had to back up and fingerprint the real development database first, because `npx tauri dev` used the real database and key.

## Decision

1. **Windows CI.** Every pull request and push to `main` runs the core and storage tests, clippy, the Credential Manager tests (disposable credentials) and the M1-03 / M1-04 demos on `windows-latest`, after the Linux jobs pass. A separate smoke test builds and starts the app on Windows with its network access blocked. Only standard GitHub-hosted runners are used.
2. **Manual checks only where CI cannot test.** Screens, performance on the developer's PC, the installer, the wizard tester, and real-key behaviour of an installed build. Batched, run with one script, and never a repeat of a test CI already ran.
3. **Disposable development profile, debug builds only.** If `BTD_DEV_PROFILE=<name>` is set, a debug build uses `%TEMP%\btd-dev-profiles\<name>\` and the credential `ph.dennisrodriguez.barangaytreasurer/dev-profile-<name>` instead of the real folder and key.
   - The code that reads the variable is behind `#[cfg(debug_assertions)]`, so it is not in release builds or installers. The smoke test checks that a release build with the variable set still uses the normal folder and key.
   - Names are restricted to 1 to 32 lowercase letters, digits and hyphens, so a profile cannot reach outside its folder, and its credential name can never equal the real key's.
   - An invalid name opens no database. It never falls back to the real database.
   - All other rules of [decision 0002](0002-database-encryption-key.md) apply unchanged inside a profile: the same encryption, key generation, refusal to overwrite and integrity check.

## Consequences

- Windows regressions in storage code are caught before review, not after.
- The developer's manual work shrinks to a few batched sessions per milestone.
- Manual checks no longer need a backup of the real development database; the script confirms by fingerprint that it was not touched.
- The Credential Manager tests run as the runner's account on Windows Server, not on the developer's Windows 10 or 11 PC. Real-key behaviour of an installed build is still checked by hand when a change touches key handling.
- Changing how profiles are selected, or making them available in release builds, needs a new decision.
