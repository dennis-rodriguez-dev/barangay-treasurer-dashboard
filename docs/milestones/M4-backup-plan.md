# Milestone 4: Backup and restore, task plan

Approved 2026-12-26, with all five recommendations and the restore safeguards added by the owner. **Goal:** if the PC is lost, stolen, broken or reinstalled, the barangay gets its records back from a file and a password, and no restore can lose the records already on a PC. Scope: the M4 row of the [roadmap](roadmap.md). Rules: decision [0019](../dev/decisions/0019-backup-and-restore.md).

| ID | Deliverables | Done when | Status |
| --- | --- | --- | --- |
| M4-01 | Backup file: a complete copy of the database, encrypted with a key made from the backup password | The file opens with its password on any PC and with nothing else; it holds no readable text; it is verified before the app says it succeeded | Done ([PR #32](https://github.com/dennis-rodriguez-dev/barangay-treasurer-dashboard/pull/32)) |
| M4-02 | Backup page (Administrator and Treasurer): choose a folder, type the backup password twice, save | A backup never replaces an existing file; a failed one leaves no file that looks complete, and the database is unchanged | Done (PR #32) |
| M4-03 | Last-backup date on the Backup page and the dashboard welcome card | It shows the last backup that succeeded, or "Never" | Done (PR #32) |
| M4-04 | Restore engine: check the file, prepare it, keep the current records, then replace | The live database is replaced only by a copy that has already passed every check; a failure at any step leaves the current records usable or set aside, never lost; the preserved copy is never deleted | Done ([PR #33](https://github.com/dennis-rodriguez-dev/barangay-treasurer-dashboard/pull/33)) |
| M4-05 | Restore while signed in (Administrator) | It shows which barangay the backup is for and how recent its records are, and asks for confirmation; everyone must log in again afterwards | Done (PR #33) |
| M4-06 | Restore during first-run setup, or when the database is missing or cannot be unlocked | It works with only the file and its password; it is refused in every other case without an Administrator login | Done (PR #33) |
| M4-07 | Golden month through a backup and restore; milestone verification; documentation | Every golden-month total is the same after a restore on "another PC"; the exit gate is ticked | Done (PR #33) |

## Pull requests

| PR | Tasks | Migration | Manual Windows check |
| --- | --- | --- | --- |
| 1. Encrypted backup and last-backup date, merged 2026-12-26 ([PR #32](https://github.com/dennis-rodriguez-dev/barangay-treasurer-dashboard/pull/32)) | M4-01 to M4-03 | None | None; the folder window is checked in the one M4 session |
| 2. Restore and completion, merged 2026-12-27 ([PR #33](https://github.com/dennis-rodriguez-dev/barangay-treasurer-dashboard/pull/33)) | M4-04 to M4-07 | None | The one M4 session, passed 2026-12-27: a backup with the real folder window, a restore as a second Windows user, and a restore after a lost key |

## Exit gate

Shown by automated tests, CI and the Windows session of 2026-12-27.

- [x] Every "Done when" line above
- [x] A backup made on one PC restores on another with only the file and its password
- [x] No path deletes the preserved records or replaces a saved key
- [x] The Treasurer can back up but cannot restore over existing records
- [x] A restored older backup is upgraded, with identical totals
- [x] No password or key in the audit log, technical log, errors or responses
- [x] No network request, migration, role matrix change or extra feature
- [x] CI is green on Linux and Windows, and the Windows session passes
- [x] README and documentation updated

The app is still pre-release: use synthetic data only.
