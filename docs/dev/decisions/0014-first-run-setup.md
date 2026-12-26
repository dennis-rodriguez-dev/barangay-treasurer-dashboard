# 0014: First-run setup

- **Status:** Accepted
- **Date:** 2026-12-21 (remaining M1 plan approved 2026-12-21, D5)
- **Tasks:** M1-14 (Part 3)
- **Code:** `crates/storage/src/setup.rs`, `crates/storage/src/commands/` (`complete_first_run_setup`), `src-tauri/src/commands.rs` (`get_database_status` reports `setupNeeded`), `src/lib/screens/SetupWizard.svelte`
- **Tests:** `crates/storage/tests/first_run_setup.rs`, `crates/storage/tests/command_table.rs`, `tests/ui/setup.spec.ts`

## Context

A new installation has no account, so nobody can log in, and until now only the development accounts tool could create the first Administrator. Every command except three needs a session ([0007](0007-feature-registry-entitlements-and-command-guard.md), rule 10), so creating the first account needs one more public command. It is the app's first write without a signed-in user, so its limits are recorded here.

## Decision

1. **When.** Setup is needed while no Administrator account exists, active or not. `get_database_status` (already public) reports it as `setupNeeded`, read again at every call. The wizard is offered only then.
2. **One new public command,** `complete_first_run_setup`. It takes the barangay profile and the first Administrator's username, full name and password. In **one** audited write transaction it creates the Administrator with a recovery code and saves the profile. Inside that transaction it refuses (`SetupAlreadyDone`) if any Administrator exists or the profile was already saved, so a replayed or bypassed call changes nothing. When any step fails, nothing is saved. The public list is now `get_database_status`, `login`, `reset_password_with_recovery_code` and `complete_first_run_setup`. [0019](0019-backup-and-restore.md) (rule 18) adds the three recovery commands.
3. **Secrets.** The password and recovery code are hashed with Argon2id before the transaction and only their hashes are stored ([0006](0006-authentication-sessions-and-roles.md)). The recovery code is returned once to print, redacted in `Debug`, and never logged or audited. The Administrator chooses their own password, so it doesn't have to be changed at the first login.
4. **Audit.** The entries are system events with no acting user: `users.create`, `auth.recovery_issued` and `barangay_profile.create`. While the audit chain is broken, setup is refused like any other write.
5. **Then.** The command signs the new Administrator in (an audited login). The wizard then creates the Treasurer through the normal guarded `create_user`, with a temporary password that must be changed at the first login (M1-13). Fiscal years, funds and the account list stay the Treasurer's first steps after logging in.
6. **No master password.** The wizard says so ([0006](0006-authentication-sessions-and-roles.md), rule 6): the printed recovery code is the only way back in for an Administrator.

## Consequences

- Adding another public command, or letting setup run once an Administrator exists, needs a new decision.
- The development accounts tool still works on a disposable profile, and it refuses a profile that already has an Administrator.
