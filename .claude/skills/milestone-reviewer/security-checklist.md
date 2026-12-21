# Security and data-integrity checklist

Use only the sections the diff touches. Each item points to the rule it comes from, and the linked decision or standard wins if they differ. Check that the approved scope is met. Don't ask for security features the plan doesn't include. Add a new item only when a new decision is accepted.

## Authentication and sessions ([0006](../../../docs/dev/decisions/0006-authentication-sessions-and-roles.md))
- Passwords and recovery codes are hashed only with `CredentialHasher` (Argon2id). They are never stored, logged, returned or audited, and neither are their hashes or session tokens.
- Lockout (5 failures, 5 minutes), idle auto-lock (10 minutes by default) and session end reasons still hold, and each has a test. Time is passed in; tests don't sleep.
- Every login event is audited. While the audit chain is broken, login is read-only and writes nothing.

## Roles, permissions and command guards (0006, [standards](../../../docs/dev/standards.md))
- Every command checks session, then feature, then permission, before the service runs. A test calls the command with each check failing and with the UI bypassed.
- Permissions come only from `Role::allows` and the `Permission` enum. The code never compares role names and never reads `role_permissions` to decide anything.
- The matrix is unchanged, unless the PR has a new migration, a code change and a new decision. System administration stays apart from financial management. The Administrator can't post transactions. At least one active Administrator remains.
- The every-permission-by-every-role test still passes and covers any new key.

## Encryption and keys ([0002](../../../docs/dev/decisions/0002-database-encryption-key.md))
- The database is opened only through `Database::open_or_create`. No other `PRAGMA key`, no direct `rusqlite` open, and no change to the cipher or connection settings without a decision.
- No path deletes, overwrites or recreates an existing database or key. Errors are a clear `StorageError`, and the files are left alone.
- Credential Manager tests use disposable credentials, are `#[ignore]`d, and clean up after themselves. Nothing touches the owner's real key or app data folder.
- The `BTD_DEV_PROFILE` code is compiled into debug builds only ([0005](../../../docs/dev/decisions/0005-testing-workflow-and-dev-profile.md)).

## Audit log ([0004](../../../docs/dev/decisions/0004-audit-log-hash-chain.md))
- Every data change happens in `Database::write`, with `tx.record(...)` in the same transaction. Nothing writes `audit_log` with SQL.
- `before_json` and `after_json` hold no secrets. User changes use the safe field list (`user_audit_json`).
- The hash format (version 1) and the `audit.chain_head` setting are untouched. The chain still verifies after the new tests.

## Migrations ([0003](../../../docs/dev/decisions/0003-migrations-and-safety-copies.md))
- A change is a new numbered file added to `MIGRATIONS`. No merged migration was edited, renamed or removed, and the frozen-checksum tests pass.
- `docs/dev/database-schema.md` and `tests/expected_schema.sql` are updated. Tables are `STRICT`, money is in `_centavos`, and timestamps are UTC.
- The `audit_log_no_update` and `audit_log_no_delete` triggers are kept. The migration is tested on an empty database and on a copy of the previous version.

## Backup and recovery (M4; until then, only the safety copy)
- The safety copy is verified before any upgrade. No verified copy means no upgrade.
- When backups arrive, they are encrypted with a separate backup password, and restore never overwrites the live database without a verified copy. Check this against [decision 0011](../../../docs/dev/decisions/0011-two-role-standard-product-and-mvp-scope.md) and the decision written for M4.

## Web view and offline
- No new network access, remote source, CSP relaxation or extra Tauri capability. Errors returned to the UI hold no secrets.
