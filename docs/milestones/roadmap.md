# Version 1.0 roadmap

Approved 2026-12-21 ([decision 0011](../dev/decisions/0011-two-role-standard-product-and-mvp-scope.md)). All 18 approved requirements, each at the smallest size that does the daily treasury job, with two roles: Administrator and Treasurer. Anything not listed here is outside version 1.0. Each milestone gets a one-page plan when it starts, and is delivered in 1 to 3 PRs, with at most one manual Windows session ([decision 0012](../dev/decisions/0012-milestone-workflow-in-1-to-3-prs.md)).

| # | Milestone | Must build | Kept simple | Manual Windows check | Est. days |
| --- | --- | --- | --- | --- | --- |
| M1 | Foundation | Remaining tasks in [M1-foundation-plan.md](M1-foundation-plan.md) | Flat accounts list; two-role users screen; short wizard | One session: M1 screens, wizard, cold start | 4 to 6 |
| M2 | Collections and official receipts ([plan](M2-collections-plan.md)) | Official receipts, OR booklets (range, next number, gap and duplicate warning), cancelling a spoiled OR, RCD with printout; synthetic golden-month test data | Cash and check only; one collector (the Treasurer) | Printing the RCD | 5 to 7 |
| M3 | Cashbook, deposits and month close ([plan](M3-cashbook-plan.md)) | Cash in treasury and cash in bank cashbooks, deposits, opening balances, close month (Treasurer) and reopen (Administrator), cashbook printout | Cashbooks computed from postings only | Printing | 5 to 7 |
| M4 | Backup and restore ([plan](M4-backup-plan.md)) | Encrypted backup file, restore on the same or a new PC, last-backup date | Manual backup only | Restore on a second Windows user or VM | 2 to 3 |
| M5 | Budget monitoring ([plan](M5-budget-plan.md)) | Appropriations per account, supplemental entries, SAOB printout | Obligation recorded when the DV is posted; continuing appropriations as a manual flag | None expected | 3 to 5 |
| M6 | Disbursements, checks and suppliers ([plan](M6-disbursements-plan.md)) | DV with supplier, appropriation and check number, check register, suppliers directory, DV printout | DV printed on plain paper; cash disbursements off | Printing | 5 to 7 |
| M7 | Bank reconciliation | Monthly reconciliation: statement balance, cleared items, bank charges and interest, printout | Items ticked by hand | None expected | 3 to 4 |
| M8 | Reports, dashboard and Excel | Fund summary, reports menu, Excel export of every report and register, 3 or 4 dashboard widgets | Numbers only, no charts | Open an export in Excel | 4 to 5 |
| M9 | Inventory and property | Property register, supplies stock card, two printouts | No depreciation | None expected | 3 to 4 |
| M10 | Licensing and update | Commercial licensing as approved ([commercial-licensing.md](../deferred-commercial-release/commercial-licensing.md)); signed update installed from a file | No online feed | Activation and update install | 4 to 6 |
| M11 | Manual, checklist and release | Built-in manual pages, first-login checklist, installer, final verification | Checklist instead of a tour library | Install on a clean PC or VM | 3 to 5 |

Total: about 41 to 59 working days (9 to 12 weeks), depending mostly on review and manual-check turnaround.

New dependencies to expect, each justified in its PR: an `.xlsx` writer (M8), and possibly a print helper (M2).

What stays outside the standard product: see [decision 0011](../dev/decisions/0011-two-role-standard-product-and-mvp-scope.md), "Outside the standard product".
