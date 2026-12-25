# Synthetic golden month: March 2027

A made-up month of collections with totals worked out by hand (M2-07). `crates/storage/tests/golden_month.rs` records [events.txt](events.txt) through the real services and compares every result with [expected.txt](expected.txt). M3 to M8 add deposits, disbursements and a bank statement to the same month.

**`expected.txt` is never copied from the app's output.** If the test fails, work the numbers out again from `events.txt` before changing either file. Every name and amount is invented.

| What | Where |
| --- | --- |
| A booklet on hand before the month and finished in it; one received during it | `0001001` to `0001015`; `0000501 A` to `0000550 A` |
| Cash and checks | Throughout |
| Receipts split between funds | `0001005`, `0000502 A`, `0000505 A` |
| Cancelled after recording; a spoiled unused form | `0001004` and `0000506 A`; `0001008` |
| A typing mistake corrected | `0001006`: 500.00, should be 50.00 |
| A skipped number recorded later | `0000503 A` |
| An RCD cancelled because a receipt was left out, then posted again | `2027-03-0002`, then `2027-03-0003` |

## Working

| RCD | Cash | Checks | Total |
| --- | --- | --- | --- |
| 0001 | 50.00 + 500.00 + (1,350.00 + 150.00) + 50.00 = 2,100.00 | 1,250.75 | 3,350.75 |
| 0002 (cancelled) | 75.25 + 33.35 = 108.60 | 10,000.00 | 10,108.60 |
| 0003 | 75.25 + 33.35 + 200.10 = 308.70 | 10,000.00 | 10,308.70 |
| 0004 | 50.00 + 500.00 + 320.40 + 50.00 = 920.40 | 2,000.00 | 2,920.40 |
| 0005 | (50.00 + 149.99 + 0.01) + 12.50 = 212.50 | 3,333.33 + (987,654.31 + 246,913.58) = 1,237,901.22 | 1,238,113.72 |
| **Month** (without 0002) | **3,541.60** | **1,251,151.97** | **1,254,693.57** |

| Fund | 0001 | 0003 | 0004 | 0005 | Month |
| --- | --- | --- | --- | --- | --- |
| GF | 3,200.75 | 10,308.70 | 2,600.00 | 991,200.13 | 1,007,309.58 |
| SK | 150.00 | | 320.40 | 0.01 | 470.41 |
| DF | | | | 246,913.58 | 246,913.58 |
| Total | 3,350.75 | 10,308.70 | 2,920.40 | 1,238,113.72 | 1,254,693.57 |
