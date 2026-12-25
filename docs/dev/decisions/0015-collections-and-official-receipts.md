# 0015: Collections and official receipts

- **Status:** Accepted
- **Date:** 2026-12-24 (M2 plan approved 2026-12-24, D1 to D8 as recommended)
- **Tasks:** M2-01 to M2-04 (built); M2-05 to M2-07 (rules agreed, not built yet)
- **Code:** `crates/core/src/receipts.rs`, `crates/storage/migrations/0003_official_receipts.sql`, `crates/storage/src/{booklets,receipts}.rs`, `crates/storage/src/commands/collections.rs`, `src/lib/screens/CollectionsPage.svelte` and `src/lib/screens/collections/`
- **Tests:** unit tests in `receipts.rs` and `navigation.rs`; `crates/storage/tests/receipts.rs`, `collections_commands.rs`, `migrations.rs`; `tests/ui/collections.spec.ts`

## Context

Official receipts are pre-numbered accountable forms, issued in strict sequence and open to audit ([PD 1445](https://www.dbm.gov.ph/wp-content/uploads/SPIB-ICIA/5.%20PD%20No.%201445.pdf), s. 67 to 69; [DBM barangay budgeting Q&A](https://www.dbm.gov.ph/wp-content/uploads/2012/03/BB-6.pdf), item 141). The app records what was written on paper, so it must account for every number and never lose what was first recorded. No official barangay RCD form could be opened while planning, so nothing here claims COA compliance.

## Decision

1. **Access.** One Collections page and its commands use `collections.receipts`. Booklets, recording and reading need `collections.post`; cancelling and correcting need `transactions.cancel`. Both belong to the Treasurer and not to the Administrator ([0006](0006-authentication-sessions-and-roles.md)); the role matrix is unchanged. Each service checks the permission again.
2. **Only official receipts** (Accountable Form 51), cash or check, one collector. Other accountable forms are outside version 1.0.
3. **Booklets.** A booklet has optional series letters, a first and last number of up to 9 digits (at most 1,000 numbers), the number it starts at in the app, and the date received. Printed zeros are kept. Ranges of the same series never overlap. A booklet is fixed once a receipt uses it, and is never deleted.
4. **Receipts.** A receipt has a number, date, payor, one payment (cash, or check with bank, number and date) and 1 to 10 lines. Each line has an active income account, an active fund and an amount above zero. The fund is on the line, so one receipt can be split between funds. Rust adds up the total.
5. **Numbers.** At most one entry is in effect per number. A number that is used or outside its booklet is refused. Skipping numbers needs a confirmation, and skipped numbers stay listed as missing until recorded or cancelled.
6. **Dates.** The date is in an open month, not in the future, not before the booklet was received, and in order with the neighbouring numbers of its booklet. A check is not dated after its receipt.
7. **Final.** A saved receipt is never edited or deleted. Triggers refuse it even for direct SQL; only the status of a posted entry can change, once, to cancelled or replaced.
8. **Cancelling** is for a spoiled, void or lost paper receipt, recorded or not. It needs a reason, counts as zero, and its number is never used again.
9. **Correcting** is for a good paper receipt that was typed wrongly. The wrong entry is kept as replaced and the right one is saved, in one transaction and with a reason. It is normally the same number. If the number itself was mistyped, the correction may change it, and the number typed by mistake becomes free, because its paper receipt was never issued.
10. **Audit.** `or_booklets.create`, `or_booklets.update`, `receipts.post`, `receipts.cancel`, `receipts.cancel_unused` and `receipts.correct` are written in the same transaction as the change ([0004](0004-audit-log-hash-chain.md)).
11. **RCD (built in M2-05 to M2-07).** An RCD takes every unreported receipt in its dates, is refused while a number is missing, keeps a snapshot for reprints, and only the newest one can be cancelled. Receipts in an active RCD can no longer be cancelled or corrected. The deposits part prints blank until M3. The layout is a provisional A4 portrait page ([open questions](../open-questions.md), 4).

## Consequences

- Funds and accounts used by a receipt lock their codes automatically ([0013](0013-funds-and-chart-of-accounts.md)).
- Later totals must count only entries with the status `posted`.
- Editing or deleting a receipt, other accountable forms, more collectors or printing receipts needs a new decision.
