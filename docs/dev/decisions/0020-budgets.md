# 0020: Budgets: annual, supplemental and continuing appropriations

- **Status:** Accepted
- **Date:** 2026-12-27 (M5 plan approved by the owner with all five recommendations)
- **Tasks:** M5-01 to M5-07
- **Code:** `crates/storage/migrations/0008_budget.sql`, `crates/core/src/budget.rs`, `crates/storage/src/{budget,saob}.rs`, `crates/storage/src/commands/{budget,saob}.rs`, `src/lib/screens/BudgetPage.svelte` and `src/lib/screens/budget/`
- **Tests:** unit tests in `crates/core/src/budget.rs`; `crates/storage/tests/{budget,budget_commands,golden_month,migrations}.rs`; `tests/ui/budget.spec.ts`

## Context

A barangay may spend only what an ordinance appropriates. The annual budget sets the amounts, and later ordinances change them. The rules below follow the [DBM Barangay Budgeting Manual, 2026 Edition](https://www.dbm.gov.ph/wp-content/uploads/Issuances/2026/Local-Budget-Circular/LOCAL-BUDGET-CIRCULAR-NO-170-BARANGAY%20BUDGETING%20MANUAL,%202026%20EDITION.pdf) (pp. 51 to 52, 67, 144 to 145). The app records what was enacted. It does not judge whether the money is there.

## Decision

**The budget item**

1. One budget item is one fund and one expense account in one fiscal year. It has an expense class the Treasurer picks: Personal Services, Maintenance and Other Operating Expenses, Financial Expenses or Capital Outlay. Accounts themselves stay only "income" or "expense" ([0013](0013-funds-and-chart-of-accounts.md)).
2. An item has no amount of its own. Its amount is the sum of its posted lines, so a total can never disagree with its records.

**The annual budget**

3. It has an ordinance number, an ordinance date and 1 to 200 items, each more than zero, with an account and fund only once. The date is in the budget's year or the year before, and not in the future. The budget counts from 1 January whatever that date is.
4. It starts as a **draft**. Each item is saved as it is added, because the automatic lock closes the screen and would lose a long form. A draft counts nowhere, can lack its ordinance, and is the only budget record that can be removed.
5. A year has at most one annual budget that is a draft or posted.
6. Posting shows a summary by class and by fund to confirm. The accounts and funds must still be active.
7. A posted budget is never edited or deleted, only cancelled with a reason. A cancelled one can be copied into a new draft, so nothing is typed again.
8. The annual budget cannot be cancelled while a supplemental one of its year is posted.

**Supplemental budgets**

9. A supplemental budget needs the posted annual budget, an ordinance dated inside its fiscal year and not in the future, and one of four sources: new revenue, collections above the estimate, savings, or realignment. It counts from its ordinance date.
10. New revenue and extra collections only add. For savings and realignment the additions and reductions are equal, so moving money never changes the total budget.
11. No item is below zero on any date. Posting or cancelling a supplemental budget that would break this is refused.

**Continuing appropriations and the SAOB**

12. The Treasurer can mark an item continuing and unmark it. What is left of a marked item at year end appears as continuing in the next year. The rest lapses. Nothing is entered at year end.
13. The Statement of Appropriations, Obligations and Balances (SAOB) is computed from posted records each time. No figure on it can be typed.
14. Its layout is provisional ([open question 4](../open-questions.md)). The committee chairperson's name is left blank to write by hand, and the Punong Barangay's name comes from Settings.

**Enforcement and access**

15. The database enforces rules 4, 7, 8, 10 and 11 even for direct SQL, and refuses a second posted annual budget or a second draft for a year. That a date is not in the future, and that accounts and funds are active, is checked by the app only.
16. Everything uses the feature `budget.monitoring`. Changes need `budget.manage` (Treasurer) and reading needs `reports.view` (both roles), as already in the compiled matrix, so the role matrix does not change. Each change is audited in the same transaction.
17. Budgets are separate from closing months ([0018](0018-closing-and-reopening-months.md)). A budget moves no cash, and an ordinance is often entered late.

## How rules 9 to 12 are met (M5-04 and M5-05)

- A year has one supplemental draft at a time. An item keeps the class it has in the posted budget.
- The whole year is checked, not only the ordinance's own date: a supplemental budget entered late is refused if it would leave an item below zero on the date of a later one.
- A marked item continues into every later year, not only the next, for as long as it stays marked and has a balance. The manual (p. 144) lets capital outlay continue until it is spent, reverted or completed. To end one, the Treasurer removes the mark. It is shown apart and is never part of the later year's budget total.
- The mark belongs to the item, so it stays if the budget is cancelled and posted again. The balance is what vouchers have not obligated (M6-05).

## How rules 13 and 14 are met (M5-06)

- The statement covers a fiscal year up to the end of a month the reader picks. The annual budget counts from 1 January and a supplemental one from its ordinance date.
- It has two parts, the current year and what continues from earlier years. Each lists its items by expense class with the original amount, the net change by supplemental budgets, the total, the obligations and the balance, then subtotals and totals. An item emptied by a supplemental budget stays listed, so the change can be traced.
- A continuing item shows the amounts of the year it was appropriated in, so its row still adds up to its balance.
- Obligations are the posted disbursement vouchers ([0021](0021-disbursements-and-checks.md)). The screen and the paper both say so, and that the layout has not been checked against the official COA form.
- Nothing is stored, so a late ordinance or a changed mark changes an earlier statement when it is opened again. The print date is on every copy.

## Consequences

- Two projects under the same account and fund are one item. To follow one alone, the Treasurer adds an account for it.
- Set-asides, the limit on Personal Services and the estimated income are not checked.
- Obligations are recorded when a disbursement voucher is posted (M6), which refers to the budget item. What cancelling an annual budget means once vouchers use it is in [0021](0021-disbursements-and-checks.md), rule 13.
- The standard account list has three provisional capital outlay codes. An existing database gets them only when the Treasurer loads the list again.
