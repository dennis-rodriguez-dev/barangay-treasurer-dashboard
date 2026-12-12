# 0004: Audit log service and hash chain

- **Status:** Accepted
- **Date:** 2026-12-12
- **Task:** M1-04
- **Code:** `crates/storage/src/audit.rs`, `Database::write` and `Database::verify_audit_chain` in `crates/storage/src/database.rs`, `src-tauri/src/database.rs`
- **Tests:** `crates/storage/tests/audit_log.rs`, unit tests in `audit.rs`

## Context

COA accountability and turnover between treasurers depend on a trustworthy record of who did what, when, with before and after values. Migration 0001 created `audit_log` with triggers that make SQLite refuse `UPDATE` and `DELETE` (decision 0003). But someone with the database key can still drop those triggers and edit entries directly. The app needs to notice that, and every data change must be recorded together with the change itself.

## Decision

### Writing

1. Every data change goes through `Database::write(|tx| ...)`. It opens a `BEGIN IMMEDIATE` transaction, runs the change, and commits only if the closure returns `Ok`. Any error rolls back the change **and** its audit entry together.
2. An audit entry is written only with `tx.record(&NewAuditEntry)`, which exists only inside that transaction. `IMMEDIATE` takes the write lock before the newest entry is read, so two connections can never extend the chain from the same entry (fork it).
3. The writer assigns the id (newest id + 1, never left to SQLite), the UTC time (`YYYY-MM-DDTHH:MM:SSZ`), `prev_hash` and `hash`. The first entry's `prev_hash` is 64 zeros.
4. Entries are checked before writing: `action` is `module.verb` (lowercase letters, digits, `_`); `entity_type` is one lowercase word; `entity_id` is not blank; `before_json` and `after_json` are valid JSON (SQLite `json_valid`).

### No secrets in audit entries

5. Passwords, password hashes, recovery codes and their hashes, session tokens, encryption keys and other secrets are **never** put in `before_json` or `after_json`. Callers leave those fields out. As a safety net the writer refuses JSON with a field name (at any depth, any letter case) that contains `password`, `passphrase`, `recovery_code`, `token` or `secret`, or is exactly `encryption_key`, `database_key`, `db_key`, `key_hex` or `private_key`. The net cannot catch a secret stored under an innocent name, so the rule for callers still applies.

### Hash format, version 1 (frozen)

6. `hash` = SHA-256, written as 64 lowercase hex characters, of: the bytes `barangay-treasurer-audit-v1`, then for each of `id`, `occurred_at`, `user_id`, `action`, `entity_type`, `entity_id`, `before_json`, `after_json`, `prev_hash` in that order:
   - a value: the byte `0x01`, its UTF-8 length as an 8-byte big-endian number, then its UTF-8 bytes (numbers as decimal text);
   - no value (`NULL`): the single byte `0x00`.

   The length prefixes stop text moving from one field to the next with the same hash; the `NULL` marker keeps "no value" and "empty text" apart. The hash covers the exact stored JSON text, so no JSON reformatting is needed.
7. Two test vectors pin this format (`hash_format_v1_is_pinned`). Changing the format would make every existing log fail verification, so it needs a new decision that replaces this one and a new label (`v2`), and the verifier must keep accepting `v1` entries.

### Chain head

8. A pure chain cannot see that its newest entries were deleted. So the writer also saves the newest entry as `"<id>:<hash>"` in the `settings` row `audit.chain_head`, in the same transaction. No migration was needed: `settings` is already key and value. This key is **reserved**: only the audit service writes it, and the settings screen (M1-10) must neither show nor change it.

### Verification

9. `verify_chain` reads every entry in id order, in one read snapshot, one entry at a time, never writing, and stops at the first problem. It reports:

   | Problem | Typical cause |
   | --- | --- |
   | `ProtectionMissing` | One of the append-only triggers was dropped |
   | `OutOfSequence` | An entry was deleted from the middle, or one was added with a made-up id |
   | `LinkBroken` | An entry was removed, inserted, swapped or its `prev_hash` edited |
   | `ContentChanged` | Any field of an entry was edited |
   | `HeadMissing` | Entries exist but `audit.chain_head` was deleted |
   | `HeadMismatch` | The newest entries were deleted, an entry was added outside the app, or the head was edited |

10. The app verifies the chain at every start, after the integrity check and any upgrade, and keeps the result on the open database (`Database::audit_status()`: `NotChecked`, `Intact` or `Broken`) for later modules. The startup status sent to the UI includes it (`audit` in `get_database_status`), and the technical log records it.

### When the chain is broken

11. **The app still opens and stays usable.** A clear warning is shown; there is no lockout and no automatic restriction. Locking a treasurer out of their records would do more harm than the warning.
12. **The writer refuses to extend a broken chain.** `record` returns `AuditChainBroken` unless the chain passed verification on this connection; it also re-checks the newest entry's hash and the chain head on every write. Because every data change records an audit entry, this means changes cannot be saved while the chain is broken. Records can still be viewed.
13. Recovery (how an Administrator investigates, restores a backup, or formally acknowledges a broken chain and starts a new, linked segment) is **not** designed in M1-04. It needs its own decision, at the latest with backup and restore (M9). Until then, the guidance shown to the user is: keep a copy of the database file and ask for help.

### Not audited here

14. Migrations do not write audit entries (decision 0003, rule 6): the `schema_version` row is that record. Reading data is not audited.

## Limitations (what the hash chain does not protect against)

- **A full rewrite by someone with the key.** Anyone who has the database key (it is in Windows Credential Manager of the Windows user account) and knows this documented format can drop the triggers, change entries, recompute every later hash and the chain head, and put the triggers back. Nothing stored only on the same PC can detect that. The test `limitation_a_full_consistent_rewrite_is_not_detected` pins this so nobody relies on more than the chain gives.
- **Copying a whole older database over the current one.** An older, intact database verifies as intact. Backups and their records (M9) are the protection against this.
- **What was never written.** The chain proves the log was not changed after the fact; it cannot prove that every change was recorded. That depends on every service using `Database::write` and `record` (standards, review checklist, and the command guard from M1-08).
- **Wrong clock.** `occurred_at` comes from the PC's clock. Entry order is the id, not the time.

Stronger protection, for example printing or exporting the chain head with reports (M8) or with backups (M9), so a rewrite would no longer match a copy held elsewhere, can be added later without changing the format.

## Windows verification (2026-12-12, by the developer)

All passed. The real database and its key were unchanged throughout.

1. `cargo test -p treasurer-storage` on Windows: no failures, including the pinned hash-format test and all audit tests.
2. Tamper demo with a throwaway key: the original synthetic database (20 entries) verified as intact; in the tampered copy, the change was detected at entry 7.
3. The dev database was backed up first, and the backup's SHA-256 matched the original.
4. `npx tauri dev`, started twice: both times the integrity check passed and the status showed "Audit log tamper check passed: 0 entries". No app process remained after closing.
5. Afterwards `treasurer.db` was still 126,976 bytes, its SHA-256 still matched the backup, and the Credential Manager key was unchanged.

## Consequences

- Every later task that changes data (M1-05 onward) writes through `Database::write` and records an entry in the same closure.
- The startup check takes time in proportion to the log. Expected tens of milliseconds for thousands of entries (2,000 entries are checked in the test suite in under 2 seconds on a debug build, much faster in release). If it ever passes about one second on a target PC, a later decision can verify incrementally from a checkpoint.
- The hash format, chain head key and verification rules are frozen at the M1 exit gate.
