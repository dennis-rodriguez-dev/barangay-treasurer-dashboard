# 0017: Bank accounts, opening balances, deposits and computed cashbooks

- **Status:** Accepted
- **Date:** 2026-12-25 (M3 plan approved 2026-12-25, D1 to D8 as recommended)
- **Tasks:** M3-01 to M3-04 (rules 1 to 11), M3-05 (rule 12), M3-06 (rule 13)
- **Code:** `crates/core/src/{deposits,bank_credits,cashbook}.rs`, `crates/storage/migrations/{0005_deposits,0006_bank_credits}.sql`, `crates/storage/src/{bank_accounts,opening_balances,deposits,bank_credits,cashbook,rcds,receipts}.rs`, `crates/storage/src/commands/{deposits,bank_credits,cashbook}.rs`, `src/lib/screens/{DepositsPage,CashbookPage}.svelte` and `src/lib/screens/deposits/`
- **Tests:** unit tests in the three `crates/core` files; `crates/storage/tests/{deposits,deposits_commands,cashbook,cashbook_commands,migrations}.rs`; `tests/ui/{deposits,cashbook}.spec.ts`

## Context

The roadmap asks for deposits, opening balances and cashbooks "computed from postings only". [0015](0015-collections-and-official-receipts.md) left the RCD's deposits part to M3, and [0016](0016-rcd-posting-snapshots-and-late-receipts.md) left open when a deposited RCD can still be cancelled. Collections must be deposited intact ([PD 1445, s. 69](https://www.dbm.gov.ph/wp-content/uploads/SPIB-ICIA/5.%20PD%20No.%201445.pdf)).

## Decision

**Bank accounts**

1. The Treasurer keeps a list: bank, branch, account name and account number. An account is deactivated, never deleted, and is not tied to a fund ([0013](0013-funds-and-chart-of-accounts.md), rule 6). The same number at the same bank is refused, whatever its dashes and capitals.
2. An account is **used** once it has an opening balance above zero or any deposit or bank credit, cancelled ones included. A used account's bank and number are fixed.

**Opening balances**

3. There is one start month. It is open, has begun, and is not after the oldest receipt or posted bank credit in the app. No receipt, deposit or bank credit can be dated before it.
4. They hold the undeposited money on hand on its first day, as up to 50 lines of cash or checks, and the balance of every bank account. Zero is allowed. Amounts are totals only, with no split by fund.
5. They can be corrected until a **posted** deposit covers a line of the money on hand, or the start month is closed. A deposit of RCDs only does not lock them. Cancelling the deposit makes them correctable again. Replaced lines are kept with the start date they had, so a cancelled deposit never changes. A correction changes no deposit, receipt or RCD, and is audited with the balances before and after.

**Deposits**

6. A deposit has a date, an active bank account, a slip reference and what it covers. The app works out the amount, and it is never typed. Opening balances are saved before the first deposit.
7. The cash and the checks of an RCD are separate, because a bank may give a slip for each. Each is deposited whole, and is in at most one posted deposit. An opening line works the same way.
8. The date is in an open month, not in the future, and not before the last day of any RCD covered.
9. A posted deposit is never edited or deleted. It can be cancelled with a reason while its month is open. What it covered is undeposited again.
10. An RCD in a posted deposit cannot be cancelled until that deposit is cancelled. This settles the question left open in 0016.
11. The RCD on screen and on paper lists the posted deposits recorded **so far**, each with only that RCD's share. Blank rows remain when there are fewer than three. So a reprint can gain deposits. Every printout shows its print date and says that part B is as of that date; everything else on it stays as posted (this refines 0016, rule 9).

**Bank credits and cashbooks**

12. Money the bank credits directly, such as the National Tax Allotment, is recorded as a bank credit: date, active bank account, bank reference, where it is from, and 1 to 10 lines of income account, fund and amount, like a receipt. It never passes through cash in treasury, a receipt or an RCD.
    - It needs saved opening balances and an open month, and is not in the future.
    - A posted one is never edited or deleted. It can be cancelled with a reason while its month is open.
    - The same bank account, date and reference (whatever its capitals) cannot be posted twice, so one bank memo is never counted twice. A cancelled credit does not count.
13. Both cashbooks are computed from posted records each time they are opened. No balance is typed or stored while a month is open.
    - **Cash in treasury** starts from the money on hand. Each posted RCD is one entry in, on its last day, and each posted deposit one entry out. On the same day, collections come first.
    - **Cash in bank** is one book per bank account and starts from its opening balance. Each posted deposit and bank credit is one entry in. Each check issued is one entry out ([0021](0021-disbursements-and-checks.md)). Bank charges come in M7, and the page says so.
    - Cancelled records are not entries. Receipts not in an RCD yet are not entries either: cash in treasury shows their number and total in a note.
    - The months run from the start month to the current one, and each opens with the closing balance of the one before.

**Enforcement and access**

14. Triggers refuse deletes, edits to a posted deposit or bank credit, the same money in two posted deposits, part of an RCD, cancelling a deposited RCD, the same bank credit twice, a change to locked opening balances and anything dated before the start month, even for direct SQL.
15. Everything uses the feature `cashbook.computation`. Bank accounts need `bank.reconcile`, opening balances `fiscal_years.manage`, reading and posting deposits and bank credits `deposits.post`, and cancelling `transactions.cancel`. The Treasurer holds all of them and the Administrator none. Viewing the cashbooks needs `reports.view`, which both hold, so the Administrator can read them and post nothing. So the role matrix does not change. Every change is audited in the same transaction ([0004](0004-audit-log-hash-chain.md)).

## Consequences

- An error in an old RCD that was deposited is corrected by cancelling the deposit first, then the RCD.
- To fix a wrong bank or number on an account that has only an opening balance, set that balance to zero, correct the account and enter the balance again.
- A bank account added after the opening balances are locked starts at zero.
- The five-day deposit rule is not checked or warned about, because it is not in the approved scope.
