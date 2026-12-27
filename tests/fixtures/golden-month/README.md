# Synthetic golden month: March 2027

A made-up month with totals worked out by hand: collections (M2-07), then deposits, a direct bank credit, both cashbooks and the month close (M3-09), then two years of budgets and their statement (M5-07). `crates/storage/tests/golden_month.rs` records [events.txt](events.txt) through the real services and compares every result with [expected.txt](expected.txt). M6 to M8 add disbursements and a bank statement to the same month.

**`expected.txt` is never copied from the app's output.** If the test fails, work the numbers out again from `events.txt` before changing either file. Every name and amount is invented.

| What | Where |
| --- | --- |
| A booklet on hand before the month and finished in it; one received during it | `0001001` to `0001015`; `0000501 A` to `0000550 A` |
| Cash and checks | Throughout |
| Receipts split between funds | `0001005`, `0000502 A`, `0000505 A` |
| Cancelled after recording; a spoiled unused form | `0001004` and `0000506 A`; `0001008` |
| A typing mistake corrected | `0001006`: 500.00, should be 50.00 |
| A skipped number recorded later | `0000503 A` |
| Opening balances; money on hand and RCDs deposited; a direct credit split between funds | Slips `DS-001` to `DS-003`; `CM-001` |
| Collections still on hand when the month closes | RCD `2027-03-0005` |
| A budget with extra collections and moved savings; an ordinance dated after the month | 2027: `Ordinance 9-2026`, then `1-2027` to `3-2027` |
| An item of the year before that continues, and one that lapses | 2026: `5-04-010 DF`; `5-02-090 GF` |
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

### Cashbooks

| Cash in treasury | Received | Deposited | Balance |
| --- | --- | --- | --- |
| Opening | | | 1,000.00 |
| RCD 0001 | 3,350.75 | | 4,350.75 |
| `DS-001`: 1,000.00 + 3,350.75 | | 4,350.75 | 0.00 |
| RCD 0003 | 10,308.70 | | 10,308.70 |
| `DS-002` | | 10,308.70 | 0.00 |
| RCD 0004 | 2,920.40 | | 2,920.40 |
| `DS-003` | | 2,920.40 | 0.00 |
| RCD 0005 | 1,238,113.72 | | 1,238,113.72 |
| **Month** | **1,254,693.57** | **17,579.85** | **1,238,113.72** |

Check: 1,000.00 + 1,254,693.57 - 17,579.85 = 1,238,113.72, which is RCD 0005, the only one not deposited.

| Cash in bank | Received | Balance |
| --- | --- | --- |
| Opening | | 50,000.00 |
| `DS-001` | 4,350.75 | 54,350.75 |
| `CM-001` | 80,000.00 + 20,000.00 = 100,000.00 | 154,350.75 |
| `DS-002` | 10,308.70 | 164,659.45 |
| `DS-003` | 2,920.40 | 167,579.85 |
| **Month** | **117,579.85** | **167,579.85** |

Check: 117,579.85 is the 17,579.85 that left the treasury plus the 100,000.00 credit. April opens with both closing balances.

### Statement of appropriations, obligations and balances

As of 31 March 2027. Obligations are 0.00 until M6, so each balance is its total.

| Item | Original | Extra collections | Savings moved | Supplemental | Total |
| --- | --- | --- | --- | --- | --- |
| Honoraria (GF), PS | 600,000.00 | | -20,000.10 | -20,000.10 | 579,999.90 |
| Office supplies (GF), MOOE | 100,000.25 | 50,000.75 | 20,000.10 | 70,000.85 | 170,001.10 |
| SK programs (SK), MOOE | 80,000.00 | | | 0.00 | 80,000.00 |
| Buildings (DF), CO | 200,000.00 | | | 0.00 | 200,000.00 |
| **Current year** | **980,000.25** | **50,000.75** | **0.00** | **50,000.75** | **1,030,001.00** |
| Buildings (DF) of 2026, continuing | 75,000.50 | | | 0.00 | 75,000.50 |
| **All** | **1,055,000.75** | | | **50,000.75** | **1,105,001.50** |

Check: 1,055,000.75 + 50,000.75 = 1,105,001.50. The 10,000.00 of repairs in 2026 is not marked, so it lapses. The 5,000.00 of `Ordinance 3-2027` counts from 1 April: supplemental 55,000.75 and a total of 1,110,001.50 at the end of April.
