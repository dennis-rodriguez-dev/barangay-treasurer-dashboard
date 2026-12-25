# 0018: Closing and reopening months, and the printed cashbook

- **Status:** Accepted
- **Date:** 2026-12-25 (M3 plan approved 2026-12-25, D1 to D8 as recommended, rules 13 to 16)
- **Tasks:** M3-07 (rules 1 to 9), M3-08 (rules 10 and 11)
- **Code:** `crates/storage/migrations/0007_month_closing.sql`, `crates/storage/src/{month_closing,cashbook,profile,rcds}.rs`, `crates/storage/src/commands/month_closing.rs`, `src/lib/screens/CashbookPage.svelte` and `src/lib/screens/cashbook/`
- **Tests:** `crates/storage/tests/{month_closing,cashbook_commands,golden_month,migrations}.rs`; `tests/ui/cashbook.spec.ts`

## Context

The cashbooks are computed from posted records ([0017](0017-bank-accounts-opening-balances-and-deposits.md), rule 13). Once a month is printed and signed, nothing in it may change silently, but a mistake must still be correctable.

## Decision

**Closing**

1. The Treasurer closes months in order from the start month, with none left out, and only after the month's last day in Philippine time.
2. Closing is refused while a receipt dated up to the month's last day is not in a posted RCD, cancelled receipts and spoiled forms included, or while the barangay's or the Treasurer's name is blank.
3. Collections still on hand give a warning and do not stop the closing. They are deposited in the next month.
4. A closing keeps the balance of cash in treasury and of every bank account, inactive ones included, with the names and account details its printout shows. The next month opens with those balances. An account added later opens at zero.
5. In a closed month no receipt, RCD, deposit or bank credit can be posted, corrected or cancelled. Once the start month is closed, the opening balances are fixed too.

**Reopening**

6. Only the Administrator reopens a month, always with a reason, and only the newest closed one. To reach an older month, the later ones are reopened first, newest to oldest.
7. The Administrator still posts nothing. The Treasurer corrects the month and closes it again. That adds a new closing with its own balances; the old one stays on record with who closed and reopened it, when and why. While a month is open its books are computed from the records again.

**Enforcement and access**

8. Triggers enforce rules 1 (the order), 2 (the receipts), 5 and 6 even for direct SQL. They also refuse to change or delete a closing or its balances, and to close or open an accounting period without its closing record. Whether the month has ended is checked by the app only, because SQLite's clock is not the app's.
9. Everything uses the feature `cashbook.computation`. Closing needs `periods.close` (Treasurer) and reopening `periods.reopen` (Administrator), as already in the compiled matrix, so the role matrix does not change. Listing the months needs `reports.view`. Each change is audited in the same transaction, a closing with its balances.

**Printout**

10. Each book prints on its own, for one month, on A4 portrait. An open month says "Month open, figures may change". A closed month prints the date it was closed and the names and account details kept by its closing, so a reprint differs only in its print date.
11. The layout and the certification are provisional ([open question 4](../open-questions.md)). They are in one component and can change without touching any record.

## Consequences

- A wrong closing is corrected by reopening, never by editing a balance.
- A signed copy printed before a reopening is out of date. The app says to print again, but cannot take the paper back.
- Closing the last months needs their fiscal year to exist, like any posting.
- When payments (M6) and bank charges (M7) arrive, their tables need the same closed-month triggers.
