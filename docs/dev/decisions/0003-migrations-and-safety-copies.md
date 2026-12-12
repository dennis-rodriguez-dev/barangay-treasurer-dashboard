# 0003: Schema migrations, safety copies and audit log protection

- **Status:** Accepted
- **Date:** 2026-12-12
- **Task:** M1-03
- **Code:** `crates/storage/src/migrations.rs`, `crates/storage/src/safety_copy.rs`, `crates/storage/migrations/`, `src-tauri/src/database.rs`
- **Tests:** `crates/storage/tests/migrations.rs`

## Context

The database structure will change in every milestone, and each treasurer's PC upgrades on its own when a new version is installed. An upgrade must never lose or silently change records, must never leave a database half-upgraded, and must leave a way back if something unexpected happens. The audit log must stay append-only through every upgrade.

## Decision

### Migrations

1. Schema changes are SQL files in `crates/storage/migrations/`, named `NNNN_short_name.sql` and numbered 1, 2, 3 … with no gaps. They are embedded in the app at build time and listed in `MIGRATIONS` in `migrations.rs`.
2. **Forward-only and frozen.** A migration merged into `main` is never edited, renamed or removed. A mistake is fixed by a new migration. Migration 0001 is frozen from the merge of M1-03; the test `migration_0001_is_frozen` pins its checksum, and each later migration gets the same kind of test.
3. Each database has a `schema_version` table with one row per applied migration: number, name, SHA-256 checksum of the SQL, time applied (UTC) and app version. Line endings are normalised to `\n` before hashing, and `.gitattributes` keeps `*.sql` files LF, so Windows and Linux checkouts agree.
4. **One transaction.** All pending migrations and their `schema_version` rows run in one `BEGIN IMMEDIATE` transaction. Before commit the runner checks `PRAGMA foreign_key_check` and the audit log triggers (below). Any failure rolls back everything, so the database is either at the old version or at the new one, never in between.
5. **Refusals.** The runner changes nothing and returns a plain-language error when:
   - the database has a migration this app does not know (made by a newer version): `DatabaseTooNew`;
   - an applied migration's checksum differs from the shipped file: `MigrationChanged`;
   - the recorded history has a gap or is out of order: `MigrationHistoryInvalid`;
   - the audit log triggers are missing: `AuditProtectionMissing`;
   - the startup integrity check found damage: `NotMigratedBecauseDamaged` (the app checks first, and never upgrades a database whose health is unknown);
   - another connection changed the database between the safety copy and the upgrade: `ChangedDuringMigration` (detected with `PRAGMA data_version` under the write lock).
6. A migration does not write audit log entries. The `schema_version` row is the record of a schema change. Data changes made by the app's services are audited from M1-04.

### Safety copy

7. **No verified copy, no migration.** Before upgrading a database that holds any table, the app makes a safety copy and verifies it. If the copy cannot be made or does not verify, the upgrade does not start.
8. A database with no tables at all (a brand-new one, or an M1-02 database that was never used) has nothing to protect, so no copy is made.
9. How the copy is made and why each step is there:

   | Step | Protects against |
   | --- | --- |
   | Create `safety-copies\treasurer-vNNNN-<UTC time>.db.partial` with "create new" (fails if any file is there) | Overwriting anything |
   | Copy with SQLite's online backup API, all pages in one step, encrypted with the same key | **Active connections:** the backup reads one consistent snapshot; readers on other connections keep working. **WAL:** committed changes still in the write-ahead log are included, so no checkpoint is needed and a checkpoint failure cannot affect the copy |
   | Close the copy and flush it to disk (`sync_all` on a handle opened for writing, because Windows refuses to flush a read-only handle) | A power cut just after the copy |
   | Verify: open with the key, `cipher_integrity_check`, `quick_check`, `application_id`, identical structure and identical row count in every table | A copy that is incomplete or damaged |
   | Rename `.partial` to `.db` (only if no file has that name; retried for up to about 1 second if Windows reports the file in use, for example by an antivirus scan) | **Interrupted copies:** a file without `.partial` is always complete and verified |
   | Upgrade under the write lock, checking `data_version` first | A change by another window between copy and upgrade |

10. If a step fails, the `.partial` file made by that attempt is removed and the database is not touched. If the app is interrupted (crash or power cut), a `.partial` file may remain. It is never used as a copy; it can be deleted by hand.
11. Safety copies are **never deleted by the app**. Managed cleanup, with confirmation, is designed with backup and restore in M9.
12. A safety copy is **not a backup.** It is encrypted with this computer's key from Windows Credential Manager and sits on the same disk. If the key or the disk is lost, the copies are lost too. Backups that survive that are M9 ([decision 0002](0002-database-encryption-key.md), recovery strategy).

### Audit log protection

13. Migration 0001 creates two triggers, `audit_log_no_update` and `audit_log_no_delete`, that make SQLite refuse any `UPDATE` or `DELETE` on `audit_log`, whoever asks: app code, a migration, or a person with the key and a SQLite tool. Only `INSERT` is possible.
14. Every migration must leave both triggers in place. The runner checks after the migration SQL runs and rolls everything back if either is missing. It also refuses to upgrade a database whose triggers were removed outside the app.
15. Changing the audit log's structure later is allowed only through a reviewed, numbered migration that keeps every entry exactly as it was:
    - Adding a column: `ALTER TABLE audit_log ADD COLUMN …` (triggers are kept automatically).
    - Anything `ALTER TABLE` cannot do: create `audit_log_new`, `INSERT INTO audit_log_new SELECT * FROM audit_log`, `DROP TABLE audit_log`, rename, then recreate the indexes and **both triggers** in the same migration. (`DROP TABLE` does not fire `DELETE` triggers.) Both patterns are covered by tests.
16. The triggers do not stop someone who has the key and edits the file with another tool. The hash chain added in M1-04 detects that.

### Schema conventions (from migration 0001)

`STRICT` tables; `INTEGER PRIMARY KEY` ids; dates `TEXT` `YYYY-MM-DD`; timestamps `TEXT` UTC `YYYY-MM-DDTHH:MM:SSZ`; percentages in basis points with `CHECK` 0–10000; money columns end in `_centavos`; yes/no columns `INTEGER` 0 or 1 with `CHECK`; fixed value lists enforced with `CHECK (… IN (…))`. Table reference: [database-schema.md](../database-schema.md).

### Later migrations that need foreign keys off

Some changes (rebuilding a table other tables point to) need `PRAGMA foreign_keys = OFF`, which SQLite ignores inside a transaction. M1 does not need this. When it is first needed, it gets its own decision record extending the runner with SQLite's documented 12-step procedure, still in one transaction, still checked with `foreign_key_check` before commit.

## Startup order

1. Open the database ([decision 0002](0002-database-encryption-key.md)).
2. Integrity check. If it fails or cannot finish, do not upgrade; show a warning.
3. If migrations are pending: verified safety copy, then upgrade in one transaction.
4. Show the result: schema version, the version upgraded from, and where the safety copy is. If the upgrade fails, show the error and do not use the database.

## Windows notes

- The first Windows run (2026-12-12) failed in 17 tests with "Access is denied" while saving the safety copy. All 17 had the same cause: the copy was flushed through a read-only file handle. Linux allows that, so the Linux CI did not catch it. Windows `FlushFileBuffers` needs write access. The copy is now flushed through a handle opened for writing (it is not truncated or changed). The regression tests are in `safety_copy.rs`.
- No step needs Administrator rights. Everything happens in the user's own `%LOCALAPPDATA%` folder (or a temporary folder in tests).

## Verification on Windows (M1-03)

Run by the developer on Windows on 2026-12-12, after the fix described in "Windows notes":

1. All 29 migration tests passed (1 ignored: the demo), and so did the existing core and storage tests.
2. The real database's SHA-256 and the Credential Manager key were recorded before testing. They were unchanged through every isolated test.
3. Demo in a temporary folder with a throwaway key: a synthetic database was upgraded from version 0 to 1. Exactly one verified `treasurer-v0000-….db` safety copy was made, with no `.partial` left over. The copy has no SQLite header, and `sqlite3` reported "file is not a database".
4. Before the app run, the development database (`treasurer.db`, `-wal`, `-shm`) was backed up and every file matched by SHA-256.
5. `npx tauri dev`: "Database OK", schema upgraded from 0 to 1. No safety copy was made, because the database had no tables. The key was unchanged.
6. Second start: schema version 1, no repeated migration, integrity check passed. After closing with the window button, the WAL was folded into the main file: `treasurer.db` went from 4,096 to 126,976 bytes, and `-wal` and `-shm` were removed.

Observation: after the first run the main file was still 4,096 bytes and the migration sat in `treasurer.db-wal` (127,752 bytes), because the app was stopped with Ctrl+C before its exit handler could close the database. That is normal WAL behaviour: the commit was already flushed to the WAL (`synchronous = FULL`), and it was folded in on the next clean close. The `-wal` file must never be deleted or copied without the main file (see [setup.md](../setup.md)).

## Consequences

- Each new migration needs: the SQL file, an entry in `MIGRATIONS`, a frozen-checksum test once merged, an update of `tests/expected_schema.sql` (`UPDATE_EXPECTED_SCHEMA=1`), and an entry in [database-schema.md](../database-schema.md).
- Developers who want a fresh database must also clear the `safety-copies` folder if they want no old copies (see [setup.md](../setup.md)).
- Changing these rules needs a new decision record.
