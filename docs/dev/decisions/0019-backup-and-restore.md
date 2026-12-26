# 0019: Encrypted backup files, and the safeguards for restore

- **Status:** Accepted
- **Date:** 2026-12-26 (M4 plan approved by the owner with all five recommendations, and with the restore safeguards in rules 11 to 18 as an added requirement)
- **Tasks:** M4-01 to M4-03 (rules 1 to 10, built). M4-04 to M4-07 (rules 11 to 21)
- **Builds on:** [0011](0011-two-role-standard-product-and-mvp-scope.md) (rule 8, what the standard product has) and the recovery strategy in [0002](0002-database-encryption-key.md). Rule 15 here replaces that strategy's step 2 where a key already exists
- **Code:** `crates/core/src/auth/backup_password.rs`, `crates/storage/src/backup.rs`, `crates/storage/src/commands/backup.rs`, `crates/storage/src/restore.rs`, `crates/storage/src/commands/restore.rs`, `src-tauri/src/folder_window.rs`, `src-tauri/src/database.rs` (`reopen`), `src/lib/screens/BackupPage.svelte`, `src/lib/screens/RestoreForm.svelte`
- **Tests:** `crates/storage/tests/backup.rs`, `crates/storage/tests/restore.rs`, `crates/storage/src/restore.rs` (a failure and a power cut at every step), `crates/storage/tests/golden_month.rs`, `crates/storage/tests/windows_credential_manager.rs`, `tests/ui/backup.spec.ts`, `tests/ui/restore.spec.ts`

## Context

The database opens only with a key kept by Windows on one computer (0002), so a lost, broken or reinstalled PC loses every record unless a copy exists that does not need that key. A backup travels on USB drives, where it can be stolen. A restore replaces financial records, so it must never be the thing that loses them.

## Decision

### The backup file

1. A backup is one file: a readable 44-byte header, then a complete SQLCipher database. The header holds the mark `BTDASHBACKUP`, the format version (1), the Argon2id cost and a random 16-byte salt, and nothing about the barangay.
2. The database part is encrypted with a key derived from a **backup password** and the salt, using Argon2id (64 MiB, 3 passes, 1 lane). It never depends on Credential Manager. The cost is read from the header but capped, so a crafted file cannot use up the PC's memory.
3. The format is **frozen** (`header_format_v1_is_pinned`, `key_derivation_v1_is_pinned`). A change needs a new format version, and version 1 must stay readable.
4. The backup password has at least 12 characters, more than a login password, because a stolen file can be guessed at with no lockout. It is typed twice for every backup and never saved, logged or audited. **Nobody can recover a forgotten one**, and the Backup page says so.

### Making a backup

5. Backup is manual. It needs the feature `backup.restore` and the permission `backup.create` (Administrator and Treasurer), as already in the compiled matrix, so the role matrix does not change.
6. The database is copied in one consistent step into a work file beside it, already encrypted with the backup key, so nothing unencrypted reaches a disk. The copy must pass the integrity check, hold the same tables and row counts, and have an intact audit chain.
7. The file is written to the chosen folder as `.partial`, flushed, read back and compared. Only then does it get its final name. **A backup never replaces an existing file**, and a failed one removes only the files it made.
8. A database that failed its start-up checks, or whose audit chain is broken, is **not backed up**, so every backup file is known to be good.
9. The final name and the audit entry `backup.create` are saved together. The entry holds the file's name, not its folder. The last-backup date is the newest such entry, shown on the Backup page and on the dashboard to users who can make a backup. No table or migration is needed.
10. The folder is picked in the normal Windows folder window, opened by Rust with the `rfd` crate. The UI is shown the folder but cannot send one, and the web view gets no file access.

### Restore: existing records are never silently overwritten

11. **Validate first.** Nothing on the PC changes until the file and its password have been checked and a prepared copy of the backup has passed every check: integrity, structure, version (a newer one is refused, an older one is upgraded on the copy) and audit chain.
12. **Preserve the existing database.** Before it is replaced, a healthy database is kept as a verified safety copy ([0003](0003-migrations-and-safety-copies.md)). No verified copy, no restore. A database that is damaged or cannot be unlocked cannot be verified, so its original files are moved aside unchanged.
13. **Never delete the preserved copy.** No code deletes it or offers to. It stays in the `safety-copies` folder until a person removes it by hand.
14. **Explicit confirmation.** The app shows which barangay the backup is for and how recent its records are, says what will be replaced and where it will be kept, and warns that accounts and passwords go back to what they were then. Nothing is replaced until the user confirms.
15. **The saved key is never replaced.** The restored database is encrypted with the key this PC already has. A new key is made only when none exists.
16. **A failed restore does not damage the existing records.** The replacement is the last step and uses only the prepared copy. A failure before it leaves the database as it was. A failure during it leaves the records in place or in the kept copy, never lost.
17. **Who.** Restore needs a signed-in Administrator (`backup.restore`), except in the cases in rule 18.
18. **Without a login** restore is allowed only during first-run setup (no Administrator exists), or when the existing database is missing or cannot be unlocked. The backup file and its password are still needed. In every other case, including a database made by a newer version, it is refused. Rust checks the situation again on every call. These public commands extend the list in [0014](0014-first-run-setup.md).
19. After a restore every session ends and everyone logs in again. The restored audit log gets a `backup.restore` entry.
20. A broken audit chain ([0004](0004-audit-log-hash-chain.md), rule 13) is recovered by restoring an earlier, intact backup. The Administrator can do this from the read-only login. There is no "accept the broken chain" option.
21. How the rules above are met:
    - **Structure** means exactly the tables, indexes and triggers that this version's migrations make, so a backup with an added or missing trigger is refused. A backup without an Administrator, a barangay profile or an audit entry is refused too.
    - "How recent" is the time of the newest audit log entry, because every change makes one.
    - The prepared copy is checked again after the confirmation, and gets its `backup.restore` entry **before** it takes the database's place, so a restored database always has the entry.
    - A healthy database is locked for the app alone before it is copied. If a second window has it open, nothing is replaced.
    - Damaged or locked files are moved aside with SQLite's own files beside them, the main file first. After a power cut in between, the database counts as missing, so the app offers the restore again.
    - The six commands are `choose_restore_file`, `check_restore_file` and `restore_backup` for the Administrator, and `choose_recovery_file`, `check_recovery_file` and `restore_recovery_file` without a login.

## Consequences

- Losing both the PC and the backup password loses the records. A backup kept only on the same PC does not protect against losing it; the app advises a USB drive but cannot enforce it.
- The app opens more than one encrypted file while running, one at a time. The [known intermittent `PRAGMA key` failure](../testing.md#known-issue-intermittent-pragma-key-failure-open) could therefore stop a backup. It would be refused with a message and change nothing.
- Preserved copies use disk space until someone removes them. Cleanup in the app, expected by 0003 (rule 11), is not in the approved scope.
- A saved key that is itself damaged is not replaced (rule 15), so nothing can be restored until a person removes it from Credential Manager.
- A database that opens but is too damaged for the Administrator to log in is outside rule 18, so the app refuses a restore. A person must move its files away first; the app then offers one.
- After a restore the last-backup date is the one in the restored records, from before that backup was made. It asks for a new backup sooner, never later.
- Changing who may back up or restore, the file format, or any safeguard in rules 11 to 18 needs a new decision.
