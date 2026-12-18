---
name: windows-verification
description: Decides whether a PR needs a manual Windows check on the owner's PC and, if it does, writes the short PowerShell steps with PASS/FAIL criteria. It uses disposable data only. Use it for "prepare Windows verification", "do I need to test this on Windows", or before reporting a PR as ready.
argument-hint: "[PR number]"
---

# Windows verification

The aim is the fewest manual steps possible. Most PRs need none. The owner's real development database and Credential Manager key are never read, changed or deleted.

## 1. Decide whether a check is needed

1. Get the CI results for the PR's head commit. Wait for, or report, any job still running. Don't write manual steps for a PR whose CI is red; fix CI first.
2. List what the PR changes. Remove everything CI already covers (the table in `docs/dev/testing.md`, "Automated checks"). That covers all Rust tests on Windows, Credential Manager tests with disposable credentials, the migration and audit demos, Tauri clippy, and the app smoke test (offline start, encrypted database created, dev profile isolation).
3. Whatever is left must be in "What still needs the developer" in `docs/dev/testing.md`: screens and wording, 1366 × 768, keyboard-only use, performance on the owner's hardware, the installer, or the real-key behaviour of an installed build when key handling changed. If nothing is left, the answer is **"No manual Windows check needed"**, with one line on why. Stop there.
4. If the milestone plan batches screen checks into a later session, say which session this PR belongs to, instead of asking for a separate check now.

## 2. Write the check (only if needed)

Give the owner one block in the PR under **Windows check needed**, and the same in the reply:

- **Why:** one line naming what CI can't test here.
- **Setup:** the pull command for the branch, for example `git fetch origin; git switch <branch>; git pull`, then `npm install` only if `package-lock.json` changed.
- **Run:** with the app closed, from the repository folder:
  ```powershell
  powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\windows-check.ps1
  ```
  The script fingerprints the real database and key, starts the app in the disposable `check` profile, confirms the real files are unchanged afterwards, and removes the throwaway data. Use `-ProfileName <name>` for a second profile, `-Keep` to keep the data between runs, and `-NoApp` when no screen is needed.
- **Steps in the app:** numbered. Each step says what to do and the expected result. Use only made-up names and amounts, and disposable passwords such as `Test-Pass-2026!`.
- **Measurements:** the exact command, for example `cargo run --release -p treasurer-core --example argon2_timing`, and the accepted range.
- **PASS/FAIL:** PASS when the script prints PASS and every expected result was seen. Anything else is FAIL, and the owner should paste the script's summary plus the step that failed.

Never give a command that deletes, replaces or re-keys anything outside the disposable profile, sets `BTD_DEV_PROFILE` on a release build, or changes system settings or the execution policy permanently.

## 3. Record the result

When the owner reports back, add the result to the PR. Change a decision record only if the result changes or confirms a decision (`docs/dev/testing.md`).
