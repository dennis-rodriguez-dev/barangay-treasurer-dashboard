# 0021: Suppliers, disbursement vouchers and checks

- **Status:** Accepted
- **Date:** 2026-12-27 (M6 plan approved by the owner with all five recommendations)
- **Tasks:** M6-01 to M6-09. The [milestone plan](../../milestones/M6-disbursements-plan.md) says what is built so far
- **Code:** `crates/storage/migrations/0009_disbursements.sql`, `crates/core/src/disbursements.rs`, `crates/storage/src/{suppliers,vouchers,checks}.rs`, `crates/storage/src/commands/{suppliers,vouchers}.rs`, `src/lib/screens/{SuppliersPage,DisbursementsPage}.svelte`, `src/lib/screens/disbursements/`
- **Tests:** unit tests in `crates/core/src/disbursements.rs`; `crates/storage/tests/{suppliers,suppliers_commands,vouchers,disbursements_commands,migrations}.rs`; `tests/ui/{suppliers,disbursements}.spec.ts`

## Context

No money is paid unless an appropriation exists and is obligated ([DBM Barangay Budgeting Manual, 2026 Edition](https://www.dbm.gov.ph/wp-content/uploads/Issuances/2026/Local-Budget-Circular/LOCAL-BUDGET-CIRCULAR-NO-170-BARANGAY%20BUDGETING%20MANUAL,%202026%20EDITION.pdf), pp. 138 and 143 to 144). The roadmap asks for a disbursement voucher (DV) with a supplier, an appropriation and a check number, whose obligation is recorded when it is posted. Cash disbursements stay off ([open question 1](../open-questions.md)).

## Decision

**Suppliers**

1. A supplier has a name, address, TIN and contact number. Only the name is required, and it is used once, whatever its capitals. A supplier is deactivated, never deleted.

**The voucher and its check**

2. A DV has a date, a payee, particulars, an active bank account, one check number, and 1 to 10 lines of budget item and amount. An item appears once. The app adds up the total.
3. The payee is a supplier or is typed, because honoraria go to officials. The voucher keeps its own copy of the payee and of the names it prints, so later edits never change it.
4. The DV and its check are recorded together with one date, which is also the date of the obligation and of the bank entry. There is no draft or unpaid voucher.
5. The date is in an open month, not in the future and not before the start month.
6. The number follows the DV format in Settings. The serial restarts each fiscal year and is never reused.
7. A check number is used once per bank account, ignoring leading zeros and counting cancelled checks.
8. A posted DV is never edited or deleted. While its month is open it can be cancelled with a reason, which cancels its check and frees the budget. Both numbers stay used.
9. A spoiled check can be replaced while the month is open, with a new number and a reason. The old number stays listed as cancelled.
10. A check above the bank book balance gets a warning and is allowed, because a bank credit may be entered late.

**Budget control**

11. A line is charged to an item of the voucher's year, or to an earlier year's item marked continuing. That mark cannot be removed while a voucher of a later year uses the item.
12. What is obligated never passes the appropriation on any date. A late voucher is checked against every later date, and posting or cancelling a budget is refused if it would leave less than is obligated.
13. An annual budget that vouchers use can only be replaced in one step, by one that covers everything obligated. This answers what [0020](0020-budgets.md) left open.

**How the books follow (M6-05 to M6-07)**

- The SAOB counts the voucher lines dated up to the end of its month. A continuing item counts them from the year it was appropriated in, so its row still adds up, and it stays listed for the whole year in which it is used up.
- Each issued check is one entry out of the bank book, on the voucher's date. The balance behind the rule 10 warning is the lowest of that day and every later day.
- The check register lists every number used. Its total of issued checks is what the bank books pay out.

**Handled without new features**

14. Tax withheld is a second DV on the same item, to the BIR when it is remitted. The supplier's DV shows the net amount only.
15. A barangay that starts mid-year enters the unspent amounts as its annual budget.

**Enforcement and access**

16. The database enforces rules 5 to 9 and 11 to 13 even for direct SQL, except that a date is not in the future. For rule 13 it can check only that a draft covering the obligations exists. The app cancels the old budget and posts the new one in one transaction.
17. Suppliers use the feature `suppliers.directory` and the permission `suppliers.manage`. Vouchers use `disbursements.monitoring`, with `disbursements.post`, `checks.post`, `transactions.cancel` and, to read, `reports.view`. All are already in the compiled matrix, so it does not change. Each change is audited in the same transaction.

## Consequences

- Until a check is issued the app shows no obligation. December goods paid in January are charged to the new year unless the old item is marked continuing ([open question 15](../open-questions.md)).
- A check found wrong after its month closed needs the month reopened ([open question 14](../open-questions.md)).
- The voucher layout will be provisional until it is checked against the official COA form.
