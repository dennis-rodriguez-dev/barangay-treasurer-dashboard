# 0002: Database encryption, key storage and protection of existing records

- **Status:** Accepted
- **Date:** 2026-12-12
- **Task:** M1-02
- **Code:** `crates/storage/src/database.rs`, `crates/storage/src/key/`, `src-tauri/src/database.rs`

## Context

The database holds a barangay's financial records and the personal data of payors and suppliers. The threats in [standards.md](../standards.md) include a stolen or shared office PC and a copied database file. The file must be useless without a key, the key must not be typed by the treasurer every day, and nothing the app does when something goes wrong may destroy or hide existing records.

## Decision

### Encryption

1. The database is SQLite encrypted with **SQLCipher 4** (AES-256 page encryption with an HMAC-SHA512 check on every page), compiled into the app through `rusqlite` with the `bundled-sqlcipher-vendored-openssl` feature. No separate SQLCipher or OpenSSL install is needed by users.
2. The SQLCipher defaults (cipher, page size, HMAC) are not weakened.
3. The key is **32 random bytes (256 bits)** from the operating system's secure random number generator. It is passed to SQLCipher as a raw key (`x'…'`), so SQLCipher's password-stretching step is skipped. Stretching protects weak, human-chosen passwords; it adds nothing for a random 256-bit key. This is not a weakening of the encryption.
4. The app refuses to open or create a database if the SQLite library has no encryption (`PRAGMA cipher_version` is empty), so an unencrypted database can never be created by accident.
5. Every database file is marked with `application_id` `0x42544442` (`BTDB`). A file without the mark that already has tables is refused as "not a Barangay Treasurer database".

### Connection settings

WAL journal mode; `foreign_keys = ON`; `synchronous = FULL` (a committed transaction survives a power cut); `temp_store = MEMORY` (no unencrypted temporary files on disk); 5-second busy timeout.

### Location

`%LOCALAPPDATA%\ph.dennisrodriguez.barangaytreasurer\treasurer.db`, the per-user **local** (not roaming) app data folder, so the file is never synced between computers by a roaming profile. The WAL files (`treasurer.db-wal`, `treasurer.db-shm`) sit beside it and are encrypted too.

### Key storage

6. The key is saved in **Windows Credential Manager** as a generic credential named `ph.dennisrodriguez.barangaytreasurer/database-key`, with `Local` persistence (it stays on this computer and never roams). The app uses `keyring-core` and `windows-native-keyring-store`, the maintained back end of the `keyring` crate family, so no `unsafe` code is added to the business crates.
7. Windows protects the credential with DPAPI, tied to the Windows user account and the computer.
8. Key handling sits behind the `KeyProvider` interface. Tests and CI use `MemoryKeyProvider`.
9. Key bytes are wiped from memory when dropped (`zeroize`) and are never written to logs, errors or `Debug` output.

### Protection of existing records

The rules below are enforced in `Database::open_or_create` and covered by tests in `crates/storage/tests/encrypted_database.rs`:

| Situation on start | What the app does |
| --- | --- |
| No database file, no saved key | Genuine first run: generate a key, save it, read it back to confirm, then create the database |
| Database file exists, key found and correct | Open it |
| Database file exists, **no key** saved | Refuse with a clear error. **No new key is generated** and the file is not touched |
| Database file exists, key is **wrong** or the file is damaged | Refuse with a clear error. The file and the saved key are not touched |
| Credential Manager **cannot be reached** | Refuse with a clear error. Nothing is created or changed |
| **Key saved but database file missing** | Refuse with a clear error. **No empty database is created**, so an empty database never silently takes the place of real records. Putting the file back fixes it |
| Zero-byte database file | Treated as new (it holds no records). A key left by an interrupted earlier attempt is reused, never replaced |
| Opens, but the integrity check finds damage | The app opens and shows a warning: do not record transactions; restore from a backup |

Further rules:

- The app **never deletes, overwrites or recreates** a database file. A new file is created only with "create new", which fails if any file is already there.
- A saved key is **never replaced**. Saving a key when one exists is refused (`KeyAlreadyExists`).
- If opening fails, the app still starts and shows the error in plain language. It never falls back to a new, empty database.

### Startup integrity check

After opening, the app runs `PRAGMA cipher_integrity_check` (verifies every page's HMAC, so pages altered outside the app are found) and `PRAGMA quick_check` (SQLite structure). The result and timings are shown in the UI through the `get_database_status` command.

## Limitations of Windows Credential Manager

These are accepted for the MVP and must be explained in the user manual (M10):

1. **The key is bound to one Windows user on one computer.** Copying `treasurer.db` to another PC, or opening it from another Windows account, fails with "encryption key was not found". This is intended: it is what makes a copied file useless.
2. **Reinstalling Windows, deleting the Windows user profile, or moving to a new PC loses the key.** The database cannot be opened again without a backup (see recovery below).
3. **A forced password reset can lose the key.** If an administrator resets a *local* Windows account's password (instead of the user changing it), Windows may no longer be able to decrypt that account's DPAPI secrets, including the key. Users changing their own password is safe.
4. **The key can be deleted by hand** in Control Panel > Credential Manager > Windows Credentials. The app then refuses to open the database instead of creating a new one.
5. **It does not protect against someone logged in as that Windows user.** Anyone, or any program, running as that user can read the key. The app's own login (M1-05), auto-lock and audit log cover that case; encryption at rest covers a stolen or copied file.
6. **Shared Windows accounts share one database.** All app users (Treasurer, Encoder, Viewer) on one Windows account use the same database, and app roles separate them (M1-06). Different Windows accounts on one PC get separate databases.

## Recovery strategy (future backup system)

Not implemented in M1-02. The backup and restore milestone (M9) must follow this design, which the current architecture already supports:

1. **Backups do not depend on Credential Manager.** A backup is a copy of the database re-encrypted with a **backup key derived from a separate backup or recovery password** (Argon2id with a random salt stored in the backup file header), for example with SQLCipher's `sqlcipher_export` into a new file. The backup can then be opened on any computer by someone who knows that password, and by no one else.
2. **Restore on another computer:** the user picks the backup file and enters the backup password. The app checks it, generates a **new random database key** for that computer, saves it in that computer's Credential Manager, and writes the restored database encrypted with the new key. The old computer's key is never needed.
3. **Restore never overwrites silently.** If a database already exists, the restore first keeps a safety copy of it and asks for confirmation (same rule as the migration safety copy in M1-03).
4. **Losing both the Windows key and the backup password means the data cannot be recovered.** This is the cost of real encryption, and the user manual must say so plainly. The setup wizard (M1-14) and backup screens will prompt the treasurer to record the backup password and keep backups on removable media.
5. Alternatives considered for M9: (a) also wrapping the database key with the recovery code from M1-05, so the live database can be unlocked on a new PC without a backup; (b) exporting the key to a file. Either needs its own decision record. Option (a) is a candidate; option (b) is not recommended because the file would be as sensitive as the key.

## Performance

The M1 target is opening and closing in under 200 ms on the developer's PC. Security and reliability take priority: if the target is missed, the real measurement is recorded and the encryption is not weakened.

| Where | Open (key from store, unlock, configure) | Integrity check |
| --- | --- | --- |
| Developer's Windows PC, `npx tauri dev`, first run (new database) | 14.3 ms | 0.9 ms |
| Developer's Windows PC, `npx tauri dev`, second run (reopen) | 4.1 ms | 0.1 ms |
| Linux CI-class machine, release test, 5,000 rows (1.2 MB), in-memory key | 0.11 ms median | 6 ms |

The target is met with the full SQLCipher defaults. It was measured again at M1-16 ([performance log](../performance-log.md)).

## Verification on Windows (M1-02)

Run by the developer on Windows 2026-12-12, using only temporary files and disposable test credentials (the real key and database were not changed; their hash was identical before and after):

1. The ordinary `sqlite3` program (3.55.0) refused the app's database: "file is not a database".
2. Missing key: refused, file unchanged, no new key generated (`windows_credential_manager` tests).
3. Missing file with a saved key: refused, no empty database created.
4. Wrong key, damaged first page, foreign files: refused, files byte-for-byte unchanged; a saved key is never replaced; damage inside the file is found by the integrity check. All 5 Windows Credential Manager tests and all 20 encrypted-database tests passed.

## Consequences

- A developer who wants a fresh database on their own PC must delete **both** the file and the credential (see [setup.md](../setup.md)). Deleting only the file gives the "database file is missing" error by design.
- Building the bundled OpenSSL on Windows needs Strawberry Perl (see [setup.md](../setup.md)).
- Changing the cipher settings, key storage or the rules above needs a new decision record.
