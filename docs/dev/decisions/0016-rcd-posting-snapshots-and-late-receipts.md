# 0016: RCD posting, snapshots and late receipts

- **Status:** Accepted
- **Date:** 2026-12-25 (RCD plan approved 2026-12-25, R1 to R3 as recommended)
- **Tasks:** M2-05 (built); M2-06 (the printout) uses the stored copy
- **Code:** `crates/core/src/rcd.rs`, `crates/storage/migrations/0004_rcd.sql`, `crates/storage/src/{rcds,receipts}.rs`, `crates/storage/src/commands/rcds.rs`, `src/lib/screens/collections/RcdTab.svelte`
- **Tests:** unit tests in `rcd.rs`; `crates/storage/tests/rcds.rs`, `collections_commands.rs`, `migrations.rs`; `tests/ui/rcd.spec.ts`

## Context

[0015](0015-collections-and-official-receipts.md) agreed that a Report of Collections and Deposits (RCD) takes every unreported receipt in its dates, is refused while a number is missing, keeps a copy for reprints, and that only the newest can be cancelled. It did not say which missing numbers block, what the copy holds, or what happens to a receipt found after its day was reported. This record adds those rules and leaves 0015 unchanged.

## Decision

1. **Contents.** The Treasurer chooses only an "up to" date. The RCD starts at the oldest unreported receipt and takes every one up to that date, cancelled ones at zero. Entries replaced by a correction are left out. Nothing is hand-picked.
2. **Dates** stay within one month and are not in the future, so an earlier month is reported first.
3. **Totals** are computed in Rust: cash, check and grand total, by fund and by account. An RCD holding only cancelled receipts is allowed. One with no receipts is refused.
4. **What blocks posting,** each shown in the preview: a number missing below the highest number being reported from the same booklet (a later gap does not block), a blank barangay profile or Treasurer's name, and a closed month.
5. **Number.** It is assigned inside the posting transaction, in the format saved in Settings ([0010](0010-settings-fiscal-years-and-periods.md)). The serial counts up within the fiscal year and is never reused, even after a cancellation. `{MM}` is the month of the receipts. If a changed format would repeat an existing number, posting is refused.
6. **Reported receipts are fixed.** A receipt in a posted RCD cannot be cancelled or corrected, and a booklet in one cannot be edited, until that RCD is cancelled.
7. **Late receipts are refused.** No receipt can be recorded, cancelled as unused, or corrected to a date before the last day of the newest posted RCD. That day itself is allowed and goes to the next RCD. To add an older receipt, cancel the newest RCD, record it, and post again.
8. **Cancelling.** Only the newest posted RCD, with a reason, while its month is open. Its receipts become unreported again. The cancelled report stays readable and its number stays used.
9. **The stored copy** holds the printed names, each receipt's description, amount and cancelled mark, the totals with their fund and account names, and the booklet balances. A receipt's number, date, payor and payment can never change, so they are read from the receipt. Renaming anything later never changes a posted RCD.
10. **Accountability** lists, for each booklet, the numbers on hand before the RCD, received, issued (cancelled ones included) and left. A booklet the previous RCD did not list counts as received in this one. In the first RCD, a booklet received before its first date counts as already on hand.
11. **Enforcement and access.** Triggers refuse deleting or changing an RCD, a receipt in two posted RCDs, and rules 6 and 7, even for direct SQL. All commands use `collections.receipts`; reading and posting need `collections.post`, and cancelling needs `transactions.cancel`. `rcds.post` and `rcds.cancel` are audited in the same transaction ([0004](0004-audit-log-hash-chain.md)).

## Consequences

- Every receipt is in exactly one posted RCD or none, so RCD totals can be added up in M3 without counting one twice.
- Finding an old receipt after several RCDs means cancelling each of them, newest first, and posting them again with new numbers.
- Once M3 records deposits against an RCD, it must also decide when a deposited RCD can still be cancelled.
- The layout and the rules for numbering are provisional until the municipal accountant confirms them ([open questions](../open-questions.md)).
