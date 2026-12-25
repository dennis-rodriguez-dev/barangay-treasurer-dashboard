# Milestone 2: Collections and official receipts, task plan

Approved 2026-12-24. **Goal:** the Treasurer registers a booklet, records each receipt as it is issued, cancels a spoiled one, and posts and prints an RCD whose totals come from those receipts. Scope: the M2 row of the [roadmap](roadmap.md). Rules: decisions [0015](../dev/decisions/0015-collections-and-official-receipts.md) and [0016](../dev/decisions/0016-rcd-posting-snapshots-and-late-receipts.md).

| ID | Deliverables | Done when | Status |
| --- | --- | --- | --- |
| M2-01 | Receipt and booklet rules in `treasurer-core`; migration 0003 | An upgrade from version 2 keeps every row; a stored receipt cannot be altered or deleted, even with direct SQL | Done ([PR #21](https://github.com/dennis-rodriguez-dev/barangay-treasurer-dashboard/pull/21)) |
| M2-02 | Collections page, OR booklets tab: register a booklet, see its next number and remaining receipts | Overlapping ranges are refused; a used booklet's range cannot change | Done ([PR #21](https://github.com/dennis-rodriguez-dev/barangay-treasurer-dashboard/pull/21)) |
| M2-03 | Receipts tab: record a receipt, list, search by number or payor, filter by date | A receipt saves with its audit entry or not at all; a duplicate number is refused; a skipped number gives a warning | Done ([PR #21](https://github.com/dennis-rodriguez-dev/barangay-treasurer-dashboard/pull/21)) |
| M2-04 | Cancel a spoiled receipt; correct an encoding mistake | The number stays used; the original entry stays readable; both changes need a reason and are audited | Done ([PR #21](https://github.com/dennis-rodriguez-dev/barangay-treasurer-dashboard/pull/21)) |
| M2-05 | RCD tab: preview, post, list, cancel the newest RCD; migration 0004 | RCD totals equal the sum of its receipts to the centavo; no receipt is in two active RCDs | In review |
| M2-06 | RCD printout | Prints correctly in A4 portrait; a reprint shows the same content as the first print | Not started |
| M2-07 | Synthetic golden month, milestone verification, documentation | Every total matches the hand-computed expected values; the exit gate is ticked | Not started |

## Pull requests

| PR | Tasks | Manual Windows check |
| --- | --- | --- |
| 1. Official receipts, merged 2026-12-25 ([PR #21](https://github.com/dennis-rodriguez-dev/barangay-treasurer-dashboard/pull/21)) | M2-01 to M2-04 | None |
| 2. Record the RCD, in review | M2-05 and the two findings below | None |
| 3. Print the RCD and close M2 | M2-06, M2-07 | The one M2 session, before merge: the Collections page in the real window, and the RCD on paper or Print to PDF |

The RCD was split into two PRs on 2026-12-25, because PR 1 came out larger than estimated.

## Exit gate

- [ ] Every "Done when" line above
- [ ] The Treasurer can go from a new booklet to a printed RCD without help
- [ ] The Administrator cannot see or run any collection function
- [ ] Every RCD total equals the sum of its receipts, and matches the golden month to the centavo
- [ ] Every number in a booklet is unused, issued, cancelled or listed as missing; no RCD posts with a missing number
- [ ] Posted receipts and RCDs cannot be edited or deleted; cancelled and replaced entries stay readable
- [ ] Every change has an audit entry in the same transaction, and the chain verifies
- [ ] No network request, new dependency, role change or extra feature
- [ ] CI is green on Linux and Windows, and the Windows session passes
- [ ] README and documentation updated

## Carried into PR 2

Small findings from the PR #21 review, fixed in PR 2:

- The payor and check number fields accept more characters than Rust does; match the limits.
- If a cancellation saves but the list then fails to reload, show the error on the page.

Open, not tied to a task: the [intermittent `PRAGMA key` test failure](../dev/testing.md#known-issue-intermittent-pragma-key-failure-open).

There is no backup until M4: use synthetic data only.
