# Milestone 5: Budget monitoring, task plan

Approved 2026-12-27, with all five recommendations. **Complete, 2026-12-27.** **Goal:** the Treasurer records the annual budget and the ordinances that change it, and prints the Statement of Appropriations, Obligations and Balances (SAOB) from those records. Scope: the M5 row of the [roadmap](roadmap.md). Rules: decision [0020](../dev/decisions/0020-budgets.md).

Obligations are recorded when a disbursement voucher is posted, which is M6. Until then every obligation is 0.00, and the SAOB says so. Its layout stays provisional until it is checked against the official COA form ([open question 4](../dev/open-questions.md)).

| ID | Deliverables | Done when | Status |
| --- | --- | --- | --- |
| M5-01 | Budget tables, rules and protection | A posted budget cannot be changed or deleted, even with direct SQL; the upgrade leaves every existing record as it was | Done ([PR #35](https://github.com/dennis-rodriguez-dev/barangay-treasurer-dashboard/pull/35)) |
| M5-02 | Annual budget: draft, post, cancel, start again from a cancelled one | The posted totals equal the sum of the items to the centavo; a draft counts nowhere; a year has at most one posted annual budget | Done ([PR #35](https://github.com/dennis-rodriguez-dev/barangay-treasurer-dashboard/pull/35)) |
| M5-03 | Budget page: the year's items, and the annual budget form | The Treasurer posts a budget by keyboard alone; the Administrator can read it and change nothing | Done ([PR #35](https://github.com/dennis-rodriguez-dev/barangay-treasurer-dashboard/pull/35)) |
| M5-04 | Supplemental budgets: draft, post, list, cancel | Moving savings leaves the total budget unchanged; no item goes below zero on any date | Done ([PR #36](https://github.com/dennis-rodriguez-dev/barangay-treasurer-dashboard/pull/36)) |
| M5-05 | The continuing mark on an item | A marked item carries over to the next year and an unmarked one does not; each change is audited | Done ([PR #36](https://github.com/dennis-rodriguez-dev/barangay-treasurer-dashboard/pull/36)) |
| M5-06 | SAOB on screen and its printout | Every figure comes from a posted record; it prints correctly in A4 portrait on one page and on several | Done ([PR #37](https://github.com/dennis-rodriguez-dev/barangay-treasurer-dashboard/pull/37)) |
| M5-07 | Golden month extended; milestone verification; documentation | The SAOB matches hand-worked totals to the centavo; the exit gate is ticked | Done ([PR #37](https://github.com/dennis-rodriguez-dev/barangay-treasurer-dashboard/pull/37)) |

## Pull requests

| PR | Tasks | Migration | Manual Windows check |
| --- | --- | --- | --- |
| 1. Annual budget, merged 2026-12-27 ([PR #35](https://github.com/dennis-rodriguez-dev/barangay-treasurer-dashboard/pull/35)) | M5-01 to M5-03 | `0008_budget.sql`, new tables only, for all of M5 | None |
| 2. Supplemental and continuing, merged 2026-12-27 ([PR #36](https://github.com/dennis-rodriguez-dev/barangay-treasurer-dashboard/pull/36)) | M5-04, M5-05 | None | None |
| 3. SAOB and completion, merged 2026-12-27 ([PR #37](https://github.com/dennis-rodriguez-dev/barangay-treasurer-dashboard/pull/37)) | M5-06, M5-07 | None | None |

## Exit gate

Shown by automated tests and CI on 2026-12-27. No Windows session was needed.

- [x] Every "Done when" line above
- [x] The annual, supplemental and SAOB totals agree to the centavo: the [golden month](../../tests/fixtures/golden-month/README.md), the worked example of the approved plan, and random budgets compared with a second calculation at the end of every month
- [x] The Administrator can view and print, and change nothing: every command is tried with each role and the UI bypassed
- [x] Existing records, accounts, users and backups are unchanged and usable after the upgrade: a version 7 database is compared before and after, and an older backup of the golden month is restored, upgraded and gives the same totals
- [x] No network request, new dependency, role matrix change or extra feature
- [x] `npm run verify` passes and CI is green on Linux and Windows
- [x] README and documentation updated
