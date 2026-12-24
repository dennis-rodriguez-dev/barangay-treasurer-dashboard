# 0006: Authentication, sessions, recovery codes and the role permission matrix

- **Status:** Accepted. Which roles can be assigned is narrowed by [0011](0011-two-role-standard-product-and-mvp-scope.md); the matrix is unchanged
- **Date:** 2026-12-18 (plan approved 2026-12-12, revision 2)
- **Tasks:** M1-05, M1-06
- **Code:** `crates/core/src/auth/`, `crates/core/src/permissions.rs`, `crates/storage/src/auth.rs`, `crates/storage/src/users.rs`, `crates/storage/src/roles.rs`, `crates/storage/migrations/0002_role_permissions.sql`, `src-tauri/src/database.rs`
- **Tests:** unit tests in `crates/core/src/auth/` and `permissions.rs`; `crates/storage/tests/authentication.rs`, `users_and_roles.rs`, `permission_matrix.rs`, `migrations.rs`

## Context

The app runs on a shared office PC. The database key protects a copied file (decision 0002), but anyone at the PC as that Windows user can start the app. Each person needs their own account, a role that limits what they can do, and an audited record of every login event. The planning document fixes the rules: Argon2id, lockout after 5 failures for 5 minutes, auto-lock after 10 minutes by default, a printed recovery code for the Administrator, four fixed roles and the permission matrix.

## Decision

### Passwords and recovery codes

1. Passwords and recovery codes are hashed with **Argon2id** (RustCrypto `argon2` 0.6), a random 16-byte salt each, stored as standard PHC strings (`$argon2id$v=19$m=…,t=…,p=…$salt$hash`). Only hashes are stored.
2. **Cost:** 64 MiB of memory, **1 pass**, 1 lane, measured at about 0.46 s on the developer's Windows PC (target about 0.5 s, accepted 0.4 to 0.7 s; see below). The plan started at 3 passes, which took 1.38 s there. This is above the [OWASP Password Storage Cheat Sheet](https://cheatsheetseries.owasp.org/cheatsheets/Password_Storage_Cheat_Sheet.html) minimum for Argon2id (46 MiB, 1 pass, 1 lane), and a test keeps it from going below. [RFC 9106](https://www.rfc-editor.org/rfc/rfc9106) recommends more (64 MiB with 3 passes, or 2 GiB with 1) where the hardware allows; on the target PCs that would take well over a second per login, so the OWASP minimum, with more memory than it requires, is the floor. Time is added as passes, not memory, so 4 GB PCs stay safe. Old hashes keep their own parameters and still verify; a hash with an older cost is re-hashed at the next successful login. If later target PCs are faster, raise the passes with a new decision.
3. A stored hash with more than 1 GiB of memory, 64 passes or 8 lanes is refused, so a hash edited outside the app cannot make a login use gigabytes or minutes.
4. **Password rules:** 8 to 128 characters. No complexity rules (the planning document: staff write complex passwords on sticky notes). The strength meter is in the UI (M1-09).
5. **Recovery codes** exist only on **Administrator** accounts. 20 characters from Crockford's Base32 (no I, L, O or U), about 100 bits, printed as `XXXXX-XXXXX-XXXXX-XXXXX`, kept sealed by the Punong Barangay. Typing ignores spaces, dashes and case and reads O as 0 and I or L as 1. A code is used once: resetting the password with it issues a new code to print. An account that becomes an Administrator gets a code; one that stops being an Administrator loses it. Other roles' passwords are reset by an Administrator (M1-13).
6. **No backdoor.** There is no master password. If the only Administrator forgets the password and loses the recovery code, the Administrator functions cannot be recovered; the other accounts and the data are unaffected. The manual (M10) and the setup wizard (M1-14) must say so.

### Login and lockout

7. Usernames are not case-sensitive (the schema's `COLLATE NOCASE`). An unknown username, a wrong password and a deactivated account get the same message, and an unknown username costs the same Argon2 work, so usernames cannot be probed.
8. **Lockout:** 5 failures in a row lock the account for 5 minutes; a success resets the count; while locked the password is not checked. A lock is never honoured for more than 5 minutes from now, so a wrong clock cannot lock someone out for days. Wrong current passwords (when changing the password) and wrong recovery codes count toward the same lockout. Fixed rules, not settings.

### Sessions and auto-lock

9. A session token is 32 random bytes. Only its SHA-256 hash is stored (`sessions.id`); the token stays in the app's memory and is wiped when dropped. The UI never receives it: the command guard (M1-08) checks the session in Rust.
10. One session at a time: a new login ends any open session as `replaced`. Logout ends it as `logout`, the lock button as `locked`, the auto-lock as `timeout`. Unlocking is a new login of the same user. Sessions left open by a crash are closed at the next start as `timeout`.
11. **Auto-lock** after the `settings` value `security.auto_lock_minutes` (1 to 60; missing or invalid gives the default of 10, so a damaged setting can never switch auto-lock off). Idle time uses a monotonic clock, so changing the PC clock cannot keep a session open. Activity is recorded in memory; `sessions.last_activity_at` is written when the session ends, so routine activity does not fill the audit log.
12. Deactivating a user ends their open session. Because a session lives in memory, the command guard (M1-08) must re-read the user (`auth::current_user`) on each command and refuse deactivated users.

### Audit

13. Every login event and account change goes through `Database::write` with its audit entry in the same transaction (decision 0004). Actions: `auth.login`, `auth.login_failed`, `auth.login_refused`, `auth.locked_out`, `auth.logout`, `auth.lock`, `auth.timeout`, `auth.session_closed`, `auth.password_changed`, `auth.password_change_failed`, `auth.recovery_used`, `auth.recovery_failed`, `auth.recovery_refused`, `auth.recovery_issued`, `users.create`, `users.change_role`, `users.deactivate`.
14. **No secrets in audit entries.** User values are built from an explicit list (username, full name, role, active, `change_required_at_login`, `recovery_set`), never from the whole row. The flag names avoid "password" and "recovery_code", which the audit writer refuses. A failed login with an unknown username records neither a user nor the typed text, because people sometimes type their password into the username box. Session ids are not put in audit entries either. A test checks that no entry contains a password, hash, code or session id.

### Broken audit chain: read-only login

15. While the audit chain is broken (decision 0004, rules 11 and 12), logins still work **read-only**: the password and the lockout are checked, nothing is written, failed attempts are counted in memory for that run, and the session exists only in memory (`Session::is_read_only`). Every change is still refused by the audit writer. Records can be viewed, as decision 0004 intends.

### Roles and permissions

16. Four fixed roles: Administrator, Treasurer, Encoder, Viewer. Permission keys are `module.action`, fixed in a Rust enum so a typo cannot compile.
17. The matrix is the planning document's, with **system administration separated from financial management** (approved 2026-12-12):

    | Permission | Administrator | Treasurer | Encoder | Viewer | Group |
    | --- | --- | --- | --- | --- | --- |
    | `dashboard.view`, `reports.view` | ✓ | ✓ | ✓ | ✓ | Shared |
    | `collections.post`, `deposits.post`, `disbursements.post`, `checks.post` | | ✓ | ✓ | | Financial |
    | `transactions.cancel`, `transactions.reverse` | | ✓ | | | Financial |
    | `bank.reconcile`, `budget.manage` | | ✓ | | | Financial |
    | `inventory.manage`, `property.manage`, `suppliers.manage` | | ✓ | ✓ | | Financial |
    | `funds.manage`, `accounts.manage`, `fiscal_years.manage` | | ✓ | | | Financial |
    | `periods.close` | | ✓ | | | Financial |
    | `periods.reopen` | ✓ | | | | Financial (approved exception) |
    | `exports.excel` | ✓ | ✓ | ✓ | ✓ | Shared |
    | `users.manage`, `settings.manage`, `license.manage`, `backup.restore` | ✓ | | | | System administration |
    | `backup.create` | ✓ | ✓ | ✓ | | Shared |
    | `audit.view` | ✓ | ✓ | | | Shared |

    - The **Administrator** holds no financial permission except reopening a closed month, so the Treasurer who closed a month cannot reopen it alone.
    - The **Treasurer** holds no system-administration permission, manages funds, the chart of accounts, fiscal years (with their accounting periods) and every financial operation, and holds every Encoder permission, so no switching accounts to encode.
    - `settings.manage` covers system configuration only (barangay profile and signatories, security, numbering, display). It does **not** cover funds, accounts, fiscal years or periods. M1-10 to M1-12 check `settings.manage` for Settings and `funds.manage`, `accounts.manage`, `fiscal_years.manage` for the rest.
    - "Encode" means record and post: there is no separate approval step (approval workflows are a Future Paid Customization).
    - `funds.manage`, `accounts.manage` and `fiscal_years.manage` are additions to the planning document's table, made for this separation.
18. **The compiled matrix is the only one used for decisions.** Migration 0002 copies it into `role_permissions` for display (the read-only role matrix screen, M1-13). At every start the app compares the two and shows a warning if they differ; an edit to the table grants nothing.
19. **At least one active Administrator:** deactivating, or changing the role of, the last active Administrator is refused. The first Administrator can be created only while no Administrator exists (setup wizard, M1-14). Account changes need `users.manage`, checked in the service as well as by the command guard (M1-08). Accounts made by an Administrator must change their password at first login.

## Argon2id timing on the developer's PC

Measured with `cargo run --release -p treasurer-core --example argon2_timing` (PR 7).

| Where | Parameters | Median time |
| --- | --- | --- |
| Developer's Windows PC, 2026-12-18 | 64 MiB, 3 passes, 1 lane | 1,380 ms (outside the range) |
| Developer's Windows PC, 2026-12-18, from the same run | 64 MiB, **1 pass**, 1 lane | about 460 ms (estimated: 1,380 ms ÷ 3 passes) |
| Developer's Windows PC (Core i5-13420H), 2026-12-24, M1-16 | 64 MiB, 1 pass, 1 lane | **125 ms** (measured; below the range) |
| Linux cloud machine (4 logical processors), for reference | 64 MiB, 3 passes, 1 lane | about 125 ms |

The 1-pass time is the timing command's estimate from the 3-pass run (time grows in proportion to passes at a fixed memory size). It was measured again at M1-16 ([performance log](../performance-log.md)).

**Accepted exception (owner, 2026-12-24):** the cost stays at 64 MiB and 1 pass although 125 ms is below the 400 ms lower limit. It is still above the OWASP minimum, the time per pass on the same PC differed almost 4 times between the two dates (cause not known), and no low-spec PC has been measured. At the slower speed, the 4 passes the tool suggests would take about 1.8 s per login. The cost is measured again on a low-spec PC before release ([hardware test lab](../../deferred-commercial-release/hardware-test-lab.md)); raising it then needs a new decision, and old hashes are upgraded at the next login (point 2).

## Consequences

- Later tasks get the signed-in user and role from `Session::actor()` and check permissions with `Role::allows`. The command guard (M1-08) checks the session (and `has_ended`), the feature, then the permission.
- Changing the matrix needs a new migration and a matching change to `treasurer_core::permissions`, plus this record's replacement.
- Changing the hashing algorithm, the lockout numbers or the session rules needs a new decision.
- The Login, Lock and Forgot password screens (M1-09), the users screen (M1-13) and the wizard (M1-14) use these services; none of them stores or shows a password, hash or token.
