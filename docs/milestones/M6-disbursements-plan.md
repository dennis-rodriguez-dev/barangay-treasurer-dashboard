# Milestone 6: Disbursements, checks and suppliers, task plan

Approved 2026-12-27, with all five recommendations. **In progress.** **Goal:** the Treasurer records each payment by check once, and the budget, the statement of obligations, cash in bank and the check register all follow from it. Scope: the M6 row of the [roadmap](roadmap.md). Rules: decision [0021](../dev/decisions/0021-disbursements-and-checks.md).

| ID | Deliverables | Done when | Status |
| --- | --- | --- | --- |
| M6-01 | Fix for the [intermittent `PRAGMA key` failure](../dev/testing.md#solved-intermittent-pragma-key-failure-m6-01) | The database library is built with SQLCipher's recommended start-up option on Linux and Windows, and a test fails if the option is ever lost | Done (PR #39) |
| M6-02 | Suppliers directory: add, edit, search, deactivate | The Treasurer does it by keyboard alone; a supplier is never deleted; renaming one never changes a posted voucher | Done (PR #39) |
| M6-03 | Voucher and check tables, rules and protection | A posted voucher cannot be changed or deleted, even with direct SQL; the upgrade leaves every existing record as it was | Done (PR #39) |
| M6-04 | Disbursements page: post, list, search and cancel a DV | A DV is posted by keyboard alone, with its number, check and obligation saved together or not at all; the Administrator can read it and change nothing | Done (PR #42) |
| M6-05 | Obligations in the budget and SAOB | Every obligation comes from a posted DV; no budget item is ever over-obligated, on any date | Done (PR #42) |
| M6-06 | Checks in cash in bank and in month closing | Each check issued is one entry out; a closed month refuses any voucher change | Done (PR #42) |
| M6-07 | Check register, and replacing a spoiled check | Every check number used in the app is listed once, cancelled ones included, and the total agrees with cash in bank to the centavo | Done (PR #42) |
| M6-08 | DV printout; replacing an annual budget that vouchers already use | It prints on A4 portrait; a replacement that does not cover what is obligated is refused and changes nothing | Planned |
| M6-09 | Golden month extended, milestone verification, documentation | All totals match hand-worked figures to the centavo; the exit gate is ticked | Planned |

## Pull requests

| PR | Tasks | Migration | Manual Windows check |
| --- | --- | --- | --- |
| 1. Suppliers and voucher rules | M6-01 to M6-03 | `0009_disbursements.sql`, new tables and triggers only, for all of M6 | None |
| 2. Vouchers, budget and bank | M6-04 to M6-07 | None | None |
| 3. Printout and completion | M6-08, M6-09 | None | One session: post a DV and print it |

PR 1 added no command that posts a voucher. PR 2 adds it together with the budget, the SAOB and cash in bank, so none of them can miss a voucher.

Two fixes were merged between PR 1 and PR 2: #40 (a dialog) and #41 (migration 0010, so that a protected row cannot be replaced).

## Exit gate

- [ ] Every "Done when" line above
- [ ] Obligations, SAOB, check register and cash in bank agree to the centavo
- [ ] No budget item can be over-obligated, on any date
- [ ] The Administrator can read and print, and change nothing
- [ ] Existing records, accounts, users and backups are unchanged and usable after the upgrade
- [ ] The SAOB and DV layouts are marked provisional
- [ ] No network request, new dependency, role matrix change or extra feature
- [ ] `npm run verify` passes, CI is green on Linux and Windows, and the printing check passes
- [ ] README and documentation updated
