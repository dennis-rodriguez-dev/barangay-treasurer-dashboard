# Milestone 3: Cashbook, deposits and month close, task plan

Approved 2026-12-25, D1 to D8 as recommended. **Complete, 2026-12-25.** **Goal:** the Treasurer records where collections are deposited, sees both cashbooks computed from posted records, and closes and prints each month. Scope: the M3 row of the [roadmap](roadmap.md), plus money the bank credits directly, such as the National Tax Allotment (approved with the plan). Rules: decisions [0017](../dev/decisions/0017-bank-accounts-opening-balances-and-deposits.md) and [0018](../dev/decisions/0018-closing-and-reopening-months.md) (closing and reopening).

| ID | Deliverables | Done when | Status |
| --- | --- | --- | --- |
| M3-01 | Bank accounts list: add, edit, deactivate | A used account's bank and number cannot change; no account can be deleted | Done ([PR #26](https://github.com/dennis-rodriguez-dev/barangay-treasurer-dashboard/pull/26)) |
| M3-02 | Opening balances: start month, money on hand, balance per bank account | Nothing can be dated before the start month; every change is audited | Done ([PR #26](https://github.com/dennis-rodriguez-dev/barangay-treasurer-dashboard/pull/26)) |
| M3-03 | Deposits: tick undeposited collections, post, list, open, cancel | The deposit equals what it covers to the centavo; nothing is deposited twice | Done ([PR #26](https://github.com/dennis-rodriguez-dev/barangay-treasurer-dashboard/pull/26)) |
| M3-04 | RCD link: a deposited RCD is locked; the RCD's deposits part is filled in | A deposited RCD cannot be cancelled, even with direct SQL | Done ([PR #26](https://github.com/dennis-rodriguez-dev/barangay-treasurer-dashboard/pull/26)) |
| M3-05 | Direct bank credits: record, list, cancel | A credit appears in cash in bank only, and never in cash in treasury or an RCD | Done ([PR #28](https://github.com/dennis-rodriguez-dev/barangay-treasurer-dashboard/pull/28)) |
| M3-06 | Cash in treasury and cash in bank books for any month | Every line comes from a posted record; each balance equals opening plus receipts minus payments, to the centavo | Done ([PR #28](https://github.com/dennis-rodriguez-dev/barangay-treasurer-dashboard/pull/28)) |
| M3-07 | Close month (Treasurer) and reopen (Administrator) | No receipt, RCD, deposit or credit can be posted or cancelled in a closed month, even with direct SQL; closing again with no changes gives identical balances | Done ([PR #30](https://github.com/dennis-rodriguez-dev/barangay-treasurer-dashboard/pull/30)) |
| M3-08 | Cashbook printout | Prints correctly in A4 portrait; a closed month reprints with the same content | Done ([PR #30](https://github.com/dennis-rodriguez-dev/barangay-treasurer-dashboard/pull/30)) |
| M3-09 | Golden month extended; milestone verification; documentation | Both books match the hand-computed values to the centavo; the exit gate is ticked | Done ([PR #30](https://github.com/dennis-rodriguez-dev/barangay-treasurer-dashboard/pull/30)) |

## Pull requests

| PR | Tasks | Migration | Manual Windows check |
| --- | --- | --- | --- |
| 1. Bank accounts, opening balances and deposits, merged 2026-12-25 ([PR #26](https://github.com/dennis-rodriguez-dev/barangay-treasurer-dashboard/pull/26)) | M3-01 to M3-04 | 0005 | None |
| 2. Automatic cashbooks, merged 2026-12-25 ([PR #28](https://github.com/dennis-rodriguez-dev/barangay-treasurer-dashboard/pull/28)) | M3-05, M3-06 | 0006 | None |
| 3. Month close, printout and completion, merged 2026-12-25 ([PR #30](https://github.com/dennis-rodriguez-dev/barangay-treasurer-dashboard/pull/30)) | M3-07 to M3-09 | 0007 | The one M3 session, passed 2026-12-25 |

Each part starts only when the owner asks for it.

## Exit gate

Shown by automated tests, CI and the Windows session of 2026-12-25.

- [x] Every "Done when" line above
- [x] Cancelling a deposit makes its collections available again, and the cancelled deposit stays readable
- [x] A deposit lowers cash in treasury and raises cash in bank by the same amount
- [x] No screen or command can type or edit a cashbook balance
- [x] The Administrator can view the cashbooks and reopen a month with a reason, and post nothing
- [x] The Treasurer can go from an RCD to a printed, closed month without help (see the note below)
- [x] Every upgrade keeps existing records and their totals unchanged
- [x] Every change has an audit entry in the same transaction, and the chain verifies
- [x] No network request, new dependency, role change or extra feature
- [x] CI is green on Linux and Windows, and the Windows session passes
- [x] README and documentation updated

There is no backup until M4: use synthetic data only.

**Note on the Windows session.** The owner completed the whole path by following written steps. Twice a record was dated December instead of November, because the date boxes start at today's date. Each was caught and corrected by cancelling, which stays on record. Dates of a past month are the likeliest slip for a real Treasurer.
