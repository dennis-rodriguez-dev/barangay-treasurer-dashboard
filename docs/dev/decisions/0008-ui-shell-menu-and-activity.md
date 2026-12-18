# 0008: The app shell's menu, session screens and activity for the auto-lock

- **Status:** Accepted
- **Date:** 2026-12-18 (plan approved 2026-12-18, decisions D1 to D7)
- **Task:** M1-09 (part 1, PR 3a)
- **Code:** `crates/core/src/navigation.rs`, `crates/storage/src/commands/` (`SessionInfo`, `record_activity`), `crates/storage/examples/dev_profile_accounts.rs`, `src/lib/session.svelte.ts`, `src/lib/router.svelte.ts`, `src/lib/shell/`, `src/lib/screens/`, `src/test-support/`, `tests/ui/`
- **Tests:** unit tests in `navigation.rs`; `crates/storage/tests/command_guard.rs` (session info, `record_activity`), `command_table.rs`; Playwright tests in `tests/ui/`

## Context

M1-09 builds the app shell: a sidebar "built from the registry", a header with the barangay name, the user and a lock button, routing, and the Login, Lock and Forgot password screens. Decisions 0006 and 0007 fix the rules behind them, but leave four things open: who decides which menu entries a role sees, where the barangay name comes from before anyone can read the profile, what counts as activity for the auto-lock when the user is typing but no command runs, and how to log in for a manual check before the setup wizard (M1-14) can create accounts.

## Decision

### Menu

1. Every sidebar page is a `Page` in `treasurer-core` (`navigation.rs`), fixed in code, with the feature that must be on and, if any, the permission the role must hold. `menu_for(role, entitlements)` decides the menu with `Role::allows` and `Entitlements::is_enabled`. The UI never decides who sees a page, and never compares role names or permission keys.
2. `login` and `get_session` return the menu in `SessionInfo.menu` (key and label, in order). The UI draws only those entries; its router opens only menu pages and the signed-in user's own account pages (Change password). Hiding a page is a convenience: every command behind it is still checked by the command guard (decision 0007).
3. A page is added to the registry by the task that builds its screen, with a test. Pages that do not exist yet are not listed. In debug builds, a component gallery page sits behind the debug-only `test.sample_feature`, so switching that feature off hides it; release builds contain neither.

### Barangay name

4. `SessionInfo.barangayName` carries `barangay_profile.barangay_name`, or `null` until the profile is set up (M1-10, M1-14). The header shows "Barangay profile not set up" until then. The Login screen shows only the app name: there is no new public command (decision 0007, rule 10).

### Activity and the auto-lock

5. `record_activity` is a signed-in command (feature `security.local_password`) that counts as activity and does nothing else: it reads and changes no data and writes no audit entry. The UI calls it only from real keyboard or pointer input, at most once a minute, and never from a timer, a session check or a focus change, so an idle screen still locks after the configured time (decision 0006, rule 11). It cannot revive a session that has already timed out.
6. `record_activity` joins `get_session`, `change_password`, `logout` and `lock` as a command a user who must change the password may run (decision 0007, rule 11), so typing the new password keeps the session open. It gives no other access.
7. The UI checks the session with `get_session` (which is not activity) every 30 seconds and when the window regains focus. When any command answers `sessionEnded` or `notSignedIn` while someone was signed in, the shell discards the page and shows the Lock screen for that user. Unlocking is a new login of the same user (decision 0006, rule 10); "Sign in as someone else" goes to the Login screen.

### Screens

8. A user who must change the password sees only the Change password screen until it is changed (or they log out). Signed-in users can also change their password from the header.
9. Passwords and codes are cleared from the form right after each submit, are never put in the address, storage or console, and are sent only to the existing commands. The strength meter is advisory (decision 0006, rule 4); Rust's 8 to 128 character rule decides.
10. After a recovery reset, the new code is shown once, with a Print button that prints only the code, the username, the date and the instructions. Continue stays disabled until the user ticks "I have printed this code and will keep it sealed", and the code is cleared when the screen closes.

### Window and layout

11. The window starts maximized and can still be restored, resized and minimized. Its restored size is 1280 × 680, so a restored window still fits above the taskbar on a 1366 × 768 screen; the minimum stays 1024 × 600. Screens are designed and tested for a 1366 × 690 page (a 1366 × 768 screen less the taskbar and title bar).

### Testing and manual checks

12. UI tests run with Playwright (`@playwright/test`, dev dependency only) in Chromium on Linux CI, against a synthetic stand-in for the commands (`src/test-support/mock-commands.ts`, built on Tauri's `mockIPC`). The stand-in loads only in `vite --mode e2e`; `npm run check:dist` fails if it reaches the app build. The real rules stay tested in Rust.
13. For manual checks before the wizard exists, `cargo run -p treasurer-storage --example dev_profile_accounts -- <profile>` creates one synthetic account per role, with random passwords, in a disposable development profile (decision 0005), through the normal audited services. It takes only a profile name, so it cannot reach the real database or key, and refuses a profile that already has an Administrator. It is a Cargo example: not part of the app or the installer. `scripts/windows-check.ps1 -WithAccounts` runs it before starting the app, and the Windows CI job runs it on a throwaway profile and removes it.

## Consequences

- Each screen task (M1-10 onwards) adds its `Page` with its feature and permission, and a test. M1-13's "each role sees exactly the allowed menus" is a Rust test of `menu_for`.
- Adding a page or a field to `SessionInfo` regenerates `src/lib/api/generated/commands.ts`.
- Changing what counts as activity, the session check, or the list of commands allowed before a password change needs a new decision.
- The UI tests see a stand-in, not WebView2: one short manual Windows session per screen group still checks the real window, printing and the real display size.
