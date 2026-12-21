# 0011: Two-role standard product and the simplified version 1.0 scope

- **Status:** Accepted. The PR count in rule 15 is replaced by [0012](0012-milestone-workflow-in-1-to-3-prs.md)
- **Date:** 2026-12-21 (owner approved the MVP scope reduction plan, decisions D1 to D9)
- **Tasks:** applies to M1-12 onward. Role assignment is implemented in M1-13, the wizard in M1-14
- **Narrows:** [0006](0006-authentication-sessions-and-roles.md) (which roles can be assigned) and the M1 plan rows for M1-12 to M1-16. The permission matrix, migrations 0001 and 0002, and every other rule in 0001 to 0010 are unchanged

## Context

Version 1.0 was taking longer than planned. The owner decided to finish a lightweight, sellable product: the same 18 approved requirements, each built at the smallest size that does the daily treasury job, with two roles. The four-role system already exists in code and in the database, and the Treasurer already holds every Encoder permission.

## Decision

### Roles (D1, D2)

1. The standard product assigns only two roles: **Administrator** and **Treasurer**.
2. `Role::Encoder` and `Role::Viewer` stay in `treasurer-core`, in the compiled matrix and in the `roles` and `role_permissions` tables. They are reserved for Future Paid Customization. No migration removes them.
3. `treasurer-core` lists the assignable roles (Administrator, Treasurer). The account service refuses to create an account with, or change an account to, any other role. The rule is in the service, so a bypassed UI can't assign one. The user form shows only the roles Rust returns. A later paid customization may allow the other roles through an entitlement. Nothing for that is built in 1.0.
4. **The permission matrix does not change.** The Administrator keeps its current permissions: system administration, read-only dashboard, reports, Excel export and audit log, backup and restore, and reopening a closed month. The Administrator posts nothing and manages no financial master data. The Treasurer keeps every financial permission and needs no second account.
5. **Account recovery never touches financial records.** The Administrator resets the Treasurer's password (M1-13), and the Treasurer must change it at the next login. The Administrator recovers with the printed recovery code. A reset changes only the `users` row and writes only `users.*` and `auth.*` audit entries. A test checks that no financial table changes. There is still no master password (0006, rule 6).
6. Accounts with the Encoder or Viewer role that already exist (development profiles only) keep working. No data changes.

### Setup (D6)

7. The first-run wizard creates the barangay profile, the Administrator with its recovery code, and the Treasurer account. Creating the fiscal year, loading the fund template and loading the account list are the Treasurer's first-login steps, because only the Treasurer holds `fiscal_years.manage`, `funds.manage` and `accounts.manage`.

### Backup and restore: essential protection only (D3)

8. The standard product has:
   - a manual **Back up now** that writes an encrypted backup file (for example to a USB drive), protected by a separate backup password, following the design in [0002](0002-database-encryption-key.md);
   - **Restore** on the same or a new PC, which keeps a verified copy of the current database before replacing it;
   - the date of the last backup, shown to the user.
9. The migration safety copy ([0003](0003-migrations-and-safety-copies.md)) stays as it is.

### Updates, tour and other simplifications (D5, D7, D9)

10. **Smart Update System** is a signed update file installed offline. The migrations make their safety copy first. The online update feed stays deferred ([update-hosting.md](../../deferred-commercial-release/update-hosting.md)).
11. **Guided User Tour** is a short first-login checklist built from the existing components, with no tour library.
12. The **chart of accounts** is a flat list of income and expense codes from the bundled seed: search, add, edit the title, deactivate. There is no ledger posting and no hierarchy editor. The schema columns stay.
13. **Inventory and property** is a property register plus a simple supplies stock card.
14. Each module ships its own printout. The reports milestone adds the fund summary, the reports menu and Excel export.

### Outside the standard product (Future Paid Customization)

Encoder and Viewer roles and approval workflows; scheduled, rotating, network or cloud backup and synchronization; printing official receipts; printing checks or printing on pre-printed forms; bank statement import and auto-matching; depreciation, physical count workflows and labels; municipality-specific report layouts; multi-PC use. The read-only role matrix screen is dropped.

### Milestone numbers (D4)

The roadmap is in [roadmap.md](../../milestones/roadmap.md). Records 0001 to 0010 and some code comments use the old numbers. They map as follows:

| Old | Topic | New |
| --- | --- | --- |
| M2 | Collections and official receipts | M2 |
| M3 | Cashbook and deposits | M3 |
| M9 (backup part) | Backup and restore | M4 |
| M5 | Budget monitoring | M5 |
| M4 | Disbursements and suppliers | M6 |
| M6 | Bank reconciliation | M7 |
| M8 | Reports and Excel export | M8 |
| M7 | Inventory and property | M9 |
| M9 (licensing and update part) | Licensing and update | M10 |
| M10 | Manual, guided tour and deployment | M11 |

### Process (D8)

15. Plans are one page. A new decision record is written only for a rule that must not change silently (money, security, data integrity, roles, licensing). Each milestone is delivered in 1 or 2 PRs, with at most one manual Windows session.

## Consequences

- M1-13 adds the assignable-role list and the refusal in the service, with tests. The every-permission-by-every-role test is unchanged. The development accounts tool and the Forgot password wording change with it.
- Re-enabling more roles later needs an entitlement, a code change and a new decision. Changing the matrix still needs a new migration and a new decision (0006).
- No migration and no new dependency come from this decision.
