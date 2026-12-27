# Database schema

The tables in the encrypted database and the migration that created them. The SQL in `crates/storage/migrations/` is the source of truth; `crates/storage/tests/expected_schema.sql` is the full current schema, checked by CI. Rules for changing the schema: [decision 0003](decisions/0003-migrations-and-safety-copies.md).

**Current version: 9** (migration 0009, M6-03).

## Conventions

| Item | Rule |
| --- | --- |
| Tables | `STRICT` (SQLite rejects a value of the wrong type); snake_case, plural |
| Ids | `INTEGER PRIMARY KEY` |
| Dates | `TEXT` `YYYY-MM-DD` |
| Timestamps | `TEXT` UTC `YYYY-MM-DDTHH:MM:SSZ`; shown in Philippine time |
| Money | `INTEGER` whole centavos, column name ends in `_centavos` (first used in M2) |
| Percentages | `INTEGER` basis points, `2000` = 20%, checked 0–10000 |
| Yes/no | `INTEGER` 0 or 1, checked |
| Fixed lists | `CHECK (column IN (...))` |
| Secrets | Only hashes are stored (passwords, recovery codes, session tokens) |

## Tables (migration 0001)

| Table | Purpose | Notes | Used from |
| --- | --- | --- | --- |
| `schema_version` | One row per applied migration: number, name, checksum, time, app version | Created by the migration runner | M1-03 |
| `barangay_profile` | Barangay name, municipality, province, region, address, contact, signatories | Exactly one row (`id = 1`), created by the first save in Settings ([decision 0010](decisions/0010-settings-fiscal-years-and-periods.md)) | M1-10, M1-14 |
| `settings` | Security, numbering and display settings as key and value | Settings reads and writes only the allow-listed keys `security.auto_lock_minutes`, `numbering.rcd_pattern`, `numbering.rcd_serial_digits`, `numbering.dv_pattern`, `numbering.dv_serial_digits` and `display.text_size` ([decision 0010](decisions/0010-settings-fiscal-years-and-periods.md)); a missing or invalid value means the default. Key `audit.chain_head` is **reserved** for the audit service (newest audit entry as `<id>:<hash>`, decision 0004); never shown or edited in Settings | M1-04, M1-10 |
| `fiscal_years` | One row per year, `open` or `closed` | A closed year must have `closed_at`. Created with its 12 periods in one audited transaction, 1 January to 31 December, years 2000 to next year; not edited or deleted in M1 | M1-10 |
| `accounting_periods` | Twelve monthly periods per fiscal year | Unique per year and month; month 1–12 | M1-10 |
| `roles` | The four fixed roles (the standard product assigns only administrator and treasurer, [decision 0011](decisions/0011-two-role-standard-product-and-mvp-scope.md)) | Seeded: administrator, treasurer, encoder, viewer; no other keys allowed | M1-06 |
| `role_permissions` | Permission keys (`module.action`) per role | Filled by migration 0002 with a copy of the compiled matrix ([decision 0006](decisions/0006-authentication-sessions-and-roles.md)); for display only, compared with the compiled matrix at every start | M1-06 |
| `users` | App users: username (unique, ignoring case), name, role, password hash, recovery code hash, lockout fields | Argon2id PHC strings only; recovery code hash on Administrators only; never deleted, only deactivated (decision 0006) | M1-05, M1-13 |
| `sessions` | Login sessions, by SHA-256 of the session token | `end_reason`: logout, timeout, locked, replaced; `last_activity_at` written when the session ends | M1-05 |
| `audit_log` | Who did what, when, with before and after values | **Append-only:** triggers refuse `UPDATE` and `DELETE`. **Hash chain:** each `hash` covers the entry and `prev_hash`; ids run 1, 2, 3 … with no gaps; written only by the audit service ([decision 0004](decisions/0004-audit-log-hash-chain.md)) | M1-04 |
| `funds` | Funds (monitoring categories, not bank accounts) with a set-aside percentage in basis points | Unique code in capitals; deactivated, never deleted; code fixed once another row refers to the fund; percentage never enforced ([decision 0013](decisions/0013-funds-and-chart-of-accounts.md)) | M1-11 |
| `accounts` | Chart of accounts | Class: asset, liability, equity, income, expense; normal balance: debit or credit. Version 1.0 writes only income (credit) and expense (debit), with no parent; deactivated, never deleted; code and class fixed once another row refers to the account ([decision 0013](decisions/0013-funds-and-chart-of-accounts.md)) | M1-12 |
| `feature_config` | Local on/off for optional features (`module.feature`) | Cannot grant what the license lacks; rows for core, platform or unknown features are ignored; written only by the audited switch ([decision 0007](decisions/0007-feature-registry-entitlements-and-command-guard.md)) | M1-07 |
| `license` | The installed license | Exactly one row (`id = 1`); empty until Milestone 10 installs a license (in M1 the development license is built into the app, [decision 0007](decisions/0007-feature-registry-entitlements-and-command-guard.md)) | M10 |

## Tables (migration 0003)

Rules: [decision 0015](decisions/0015-collections-and-official-receipts.md). Triggers refuse every delete, and every change to a saved receipt except its status.

| Table | Purpose | Notes | Used from |
| --- | --- | --- | --- |
| `or_booklets` | Booklets of official receipts: series, first and last number, first number recorded in the app, digits printed, date received | Fixed once a receipt uses it; overlaps are refused by the booklet service | M2-02 |
| `official_receipts` | One row per entry: booklet, number, date, period, payor, payment, total, status | Status `posted`, `cancelled` or `replaced`; a posted entry can only move to one of the other two, with a reason, time and user. One entry per number that is not replaced. A correction points to the entry it replaced (`replaces_id`) | M2-03, M2-04 |
| `official_receipt_lines` | What was collected: income account, fund and amount | 1 to 10 per receipt; the lines cannot add up to more than the receipt's total; never changed | M2-03 |

## Tables (migration 0004)

Rules and reasons: [decision 0016](decisions/0016-rcd-posting-snapshots-and-late-receipts.md).

| Table | Purpose | Notes | Used from |
| --- | --- | --- | --- |
| `rcds` | One row per Report of Collections and Deposits: number, yearly serial, dates, totals, the names as printed, status | Never deleted; only the newest posted one can change, once, to `cancelled`, with a reason, time and user. The number and the yearly serial are unique, cancelled ones included | M2-05 |
| `rcd_receipts` | The receipts in each RCD, with the printed description, amount and cancelled mark | A receipt is in at most one posted RCD, and cannot be cancelled or corrected while it is | M2-05 |
| `rcd_totals` | Totals by fund and by account, with their names as printed | Later renames do not change them | M2-05 |
| `rcd_booklets` | Numbers on hand, received, issued and left for each booklet | A booklet in a posted RCD cannot be edited | M2-05 |

No receipt can be dated before the last day of the newest posted RCD; a trigger on `official_receipts` enforces it.

## Tables (migration 0005)

Rules and reasons: [decision 0017](decisions/0017-bank-accounts-opening-balances-and-deposits.md). Triggers refuse every delete.

| Table | Purpose | Notes | Used from |
| --- | --- | --- | --- |
| `bank_accounts` | Bank, branch, account name and number, opening balance, active or not | Bank and number fixed once it has an opening balance, a deposit, a bank credit or a voucher | M3-01, M3-02 |
| `opening_balances` | The first day of the start month | At most one row (`id = 1`); never after the oldest receipt in effect, posted bank credit or posted voucher; fixed while a posted deposit covers an opening line | M3-02 |
| `opening_cash_items` | Undeposited cash and checks on hand at the start | Never changed; a correction sets `replaced_at` and adds new lines | M3-02 |
| `deposits` | One row per deposit: date, period, bank account, slip reference, amount, status | A posted one can change once, to `cancelled`, with a reason, time and user | M3-03 |
| `deposit_items` | What each deposit covers: the whole cash or checks of an RCD, or an opening line | The same money is in at most one posted deposit; its RCD cannot be cancelled while it is | M3-03, M3-04 |

No receipt or deposit can be dated before the start month; triggers on `official_receipts` and `deposits` enforce it.

## Tables (migration 0006)

Rules and reasons: [decision 0017](decisions/0017-bank-accounts-opening-balances-and-deposits.md). Triggers refuse every delete, and any credit dated before the start month.

| Table | Purpose | Notes | Used from |
| --- | --- | --- | --- |
| `bank_credits` | Money the bank credited directly: date, period, bank account, bank reference, source, amount, status | A posted one can change once, to `cancelled`, with a reason, time and user. The same account, date and reference is posted at most once | M3-05 |
| `bank_credit_lines` | Income account, fund and amount of each line | Never changed; never more than the credit's total | M3-05 |

Backups (M4-03) have no table: the last-backup date is the newest `backup.create` entry in `audit_log`. A restore adds a `backup.restore` entry to the restored database, with the backup file's name and the username that confirmed it (`null` without a login).

The cashbooks (M3-06) have no table. They are computed from `rcds`, `deposits`, `bank_credits` and the opening balances, or from the newest closing before the month.

## Tables (migration 0007)

Rules and reasons: [decision 0018](decisions/0018-closing-and-reopening-months.md). Triggers refuse every delete.

| Table | Purpose | Notes | Used from |
| --- | --- | --- | --- |
| `month_closings` | One row each time a month is closed: who, when and the names it prints; then who reopened it, when and why | A month has at most one closing in effect. It changes once, when it is reopened, and only the newest can be | M3-07 |
| `month_closing_balances` | The closing balance of cash in treasury (no bank account) and of every bank account, with the account as printed | Never changed. May be below zero, for later bank charges | M3-07 |

New triggers on `accounting_periods` allow `status` to change only together with a closing or a reopening. New triggers on `official_receipts`, `rcds`, `deposits`, `bank_credits`, `opening_balances`, `opening_cash_items` and the opening balance in `bank_accounts` refuse every change in a closed month.

## Tables (migration 0008)

Rules and reasons: [decision 0020](decisions/0020-budgets.md).

| Table | Purpose | Notes | Used from |
| --- | --- | --- | --- |
| `appropriations` | One budget item: a fund and an expense account in one fiscal year, with its expense class and continuing mark | Never deleted; holds no amount, which is the sum of its posted lines. Only the mark can change, and the class while nothing posted uses the item. Voucher lines refer to it (migration 0009) | M5-02, M5-05 |
| `budget_entries` | Annual and supplemental budgets: fiscal year, ordinance, funding source, status | Starts as `draft`, which can be edited and deleted and counts nowhere. A posted one can change once, to `cancelled`, with a reason, time and user. A year has at most one posted annual budget | M5-02, M5-04 |
| `budget_entry_lines` | Fund, expense account, class and amount of each item in a budget | Changed only while its budget is a draft. Below zero only where a supplemental budget reduces an item | M5-02, M5-04 |

Triggers also refuse to post a budget with no items, an annual budget that reduces an item, or a supplemental budget that is outside its year, has no posted annual budget, moves more or less than it takes, or leaves an item below zero on any date.

## Tables (migration 0009)

Rules and reasons: [decision 0021](decisions/0021-disbursements-and-checks.md). Triggers refuse every delete.

| Table | Purpose | Notes | Used from |
| --- | --- | --- | --- |
| `suppliers` | Name, address, TIN, contact number, active or not | A name is used once, whatever its capitals; deactivated, never deleted | M6-02 |
| `vouchers` | One row per disbursement voucher: number, yearly serial, date, period, payee and names as printed, particulars, bank account, total, status | A posted one can change once, to `cancelled`, with a reason, time and user, after its check is cancelled. The number and the yearly serial are unique, cancelled ones included | Part 2 of M6 |
| `voucher_lines` | The budget item and amount of each line: an obligation | 1 to 10 per voucher, adding up to its total; never changed | Part 2 of M6 |
| `checks` | Every check number used, with its voucher and bank account | A number is used once per bank account, ignoring leading zeros. A voucher has one `issued` check; a spoiled one stays as `cancelled` | Part 2 of M6 |

Triggers also refuse:

- a voucher outside its month, before the start month or in a closed month, and any change to it or its check in a closed month;
- a line on an item of another year, unless the item is of an earlier year and marked continuing;
- a voucher, or a posted or cancelled budget, that would leave more obligated than appropriated on any date;
- cancelling an annual budget that vouchers use, unless a draft for the same year covers what is obligated;
- unmarking a continuing item while a voucher of a later year uses it.

## Known gap: `INSERT OR REPLACE` with direct SQL (open)

**Status: open, not fixed.** Found on 2026-12-27 in the review of [PR #39](https://github.com/dennis-rodriguez-dev/barangay-treasurer-dashboard/pull/39). When `INSERT OR REPLACE` meets an existing row, SQLite removes that row without firing its delete or update triggers. Someone who runs their own SQL on the unlocked database can therefore overwrite some rows that the triggers are meant to keep.

**The app cannot do this.** No app code uses `REPLACE`, and no command accepts SQL. The database file is encrypted, so it takes the key as well.

Tested on 2026-12-27 by trying to overwrite each column of up to 40 rows of every table of the golden month, before and after the month was closed:

| Table | What could be overwritten |
| --- | --- |
| `audit_log` | Every column. The hash chain is what reveals a changed entry ([decision 0004](decisions/0004-audit-log-hash-chain.md)) |
| `official_receipts`, `rcds`, `deposits`, `bank_credits` | Several columns while the month is open, for example the total of a receipt, deposit or bank credit. Refused once the month is closed |
| `rcd_booklets` | Most columns, even after the month is closed |
| `or_booklets` | The series and numbers of a booklet in use |
| `opening_balances` | The row can be replaced; only its timestamps were shown to change |
| `bank_accounts` | The row can be replaced while no posted deposit uses the opening balances |
| `month_closings` | The month a closing belongs to |
| `accounting_periods`, `appropriations` | The month or year they belong to; for `appropriations` also the fund, account and continuing mark |

- `suppliers` (migration 0009) was not in that test. It has a delete trigger but no guard against `REPLACE`, so a supplier no voucher uses could be removed the same way.
- Tables whose rows the app may edit anyway, such as `funds`, `accounts` and `users`, are not listed.
- Changing a status this way was not tested.
- `official_receipt_lines`, `rcd_receipts`, `rcd_totals`, `deposit_items`, `bank_credit_lines`, `opening_cash_items`, `month_closing_balances`, `budget_entries` and `budget_entry_lines` refused every attempt. `vouchers`, `voucher_lines` and `checks` refuse it by design and have tests.

Where a decision says a rule holds "even with direct SQL", read it with this exception. A fix needs its own approved change: either a new migration with triggers like `vouchers_never_replaced`, or SQLite's `recursive_triggers` setting, which makes `REPLACE` fire delete triggers but changes a connection setting ([decision 0002](decisions/0002-database-encryption-key.md)).

## Change history

| Version | Migration | Task | Change |
| --- | --- | --- | --- |
| 1 | `0001_baseline.sql` | M1-03 | Baseline M1 tables, four roles, append-only audit log |
| 2 | `0002_role_permissions.sql` | M1-05 + M1-06 | Rows only, no schema change: the role permission matrix in `role_permissions` |
| 3 | `0003_official_receipts.sql` | M2-01 | Official receipt booklets, receipts and their lines, with triggers that keep them final |
| 4 | `0004_rcd.sql` | M2-05 | RCDs with a copy of everything they print, and triggers that keep a posted RCD, its receipts and its booklets unchanged |
| 5 | `0005_deposits.sql` | M3-01 to M3-04 | Bank accounts, opening balances and deposits, with triggers that keep a posted deposit final and lock its RCDs |
| 6 | `0006_bank_credits.sql` | M3-05 | Direct bank credits and their lines, with triggers that keep a posted credit final |
| 7 | `0007_month_closing.sql` | M3-07 | Month closings and their balances, with triggers that keep closed months unchanged |
| 8 | `0008_budget.sql` | M5-01 | Budget items, annual and supplemental budgets and their lines, with triggers that keep a posted budget final |
| 9 | `0009_disbursements.sql` | M6-03 | Suppliers, disbursement vouchers, their lines and checks, with triggers that keep a posted voucher final and every budget item within its appropriation |
