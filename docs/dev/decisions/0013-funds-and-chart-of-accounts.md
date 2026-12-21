# 0013: Funds and the chart of accounts

- **Status:** Accepted
- **Date:** 2026-12-21 (M1-11 plan approved 2026-12-19, D7, D8 and I6 to I9; remaining M1 plan approved 2026-12-21, D4)
- **Tasks:** M1-11, M1-12 (Part 1)
- **Code:** `crates/core/src/money/percent.rs`, `crates/core/src/funds.rs`, `crates/core/src/accounts.rs`, `crates/core/seeds/accounts.txt`, `crates/core/src/navigation.rs` (`Page::Funds`, `Page::ChartOfAccounts`), `crates/storage/src/{funds,accounts,references}.rs`, `crates/storage/src/commands/` (ten commands), `src/lib/screens/FundsPage.svelte`, `src/lib/screens/ChartOfAccountsPage.svelte`
- **Tests:** unit tests in `percent.rs`, `funds.rs`, `accounts.rs`, `references.rs` and `navigation.rs`; `crates/storage/tests/funds.rs`, `accounts.rs`, `master_data_commands.rs`; Playwright tests in `tests/ui/funds.spec.ts` and `accounts.spec.ts`

## Context

The Treasurer sets up funds and the chart of accounts before any money is recorded. Migration 0001 already has the `funds` and `accounts` tables, so no migration is needed. Later milestones (receipts, vouchers, appropriations) will refer to these rows, so a used row must keep its identity. Fund set-asides come from law and DBM circulars, but their bases differ and the barangay may meet some by attribution, so the app must not pretend to check them.

## Decision

1. **Access.** The Funds and Chart of accounts pages and their commands use the `funds.monitoring` feature (no new feature key), with `funds.manage` and `accounts.manage` (the Treasurer, [0006](0006-authentication-sessions-and-roles.md)). Reading needs the same permission as changing. Each service checks the permission again. Reads are not activity.
2. **Never deleted.** No command or service deletes a fund or an account. Both can be deactivated and reactivated, each audited (`funds.deactivate`, `funds.reactivate`, `accounts.deactivate`, `accounts.reactivate`).
3. **Used rows keep their identity.** A row is **used** when any row in any table refers to it through a foreign key, read from SQLite (`pragma_foreign_key_list`), so tables added later are covered without a code change. A used fund's code, and a used account's code and class, cannot change. Names and titles can always change.
4. **Audit.** Every create, update, deactivate and reactivate goes through `Database::write` with its entry in the same transaction ([0004](0004-audit-log-hash-chain.md)). Updates record only the changed fields, before and after. A save that changes nothing writes nothing.
5. **Percentages** are typed as text and held as whole basis points, 0 to 100% with at most two decimals, shown as `20.00%` ([0001](0001-money-in-whole-centavos.md)). They are **never enforced**: no minimum is checked, nothing is blocked or warned about, and percentages with different bases are never added or compared.
6. **Funds are monitoring categories, not bank accounts.** In version 1.0 a fund has no bank account, balance or separate book. The manual treats the DF and BDRRMF as special accounts within the General Fund, and lets GAD and BCPC be met by attribution; the pilot accountant is asked how to show them ([open questions](../open-questions.md), 6).
7. **Fund template.** "Load standard funds" adds only template codes that are missing and never changes an existing fund. Defaults are provisional and editable. Each template fund carries its calculation base, kind and legal reference as descriptive text, shown in the list and on the form, never computed. Funds the user adds have none.

   Source: DBM *Barangay Budgeting Manual, 2026 Edition* (Local Budget Circular No. 170, 4 May 2026), pages 39 to 42. This records what the manual says; it doesn't claim any setting is compliant.

   | Code | Name | Default | Calculation base | Kind in the manual | Legal reference (as cited) |
   | --- | --- | --- | --- | --- | --- |
   | GF | General Fund | 0.00% | n/a | n/a | n/a |
   | DF | 20% Development Fund | 20.00% | Annual NTA | Minimum ("no less than") | LGC s. 287; DBM-DOF-DILG JMC No. 1 s. 2020, supplemented by JMC No. 1 s. 2023 |
   | SK | Sangguniang Kabataan | 10.00% | General funds of the barangay | Fixed ("shall set aside") | LGC s. 329; RA 10742 s. 20(a), as amended by RA 11768 |
   | BDRRMF | Barangay Disaster Risk Reduction and Management Fund (the roadmap's "LDRRMF") | 5.00% | Estimated revenue from regular sources | Minimum; 30% Quick Response Fund, 70% other DRRM | RA 10121 s. 21; NDRRMC-DBM-DILG JMC No. 2013-1 |
   | GAD | Gender and Development | 5.00% | LGU's total budget appropriations | Minimum ("at least"); may be by attribution | RA 7192; RA 9710; PCW-DILG-DBM-NEDA JMC No. 2016-01 |
   | SCPWD | Senior Citizens and PWD | 0.00% | None set | Programmes required; no percentage in the manual | RA 7432 as amended by RA 9257 and RA 9994; RA 7277 as amended by RA 9442 and RA 10524 |
   | BCPC | Barangay Council for the Protection of Children | 1.00% | NTA of the barangay | Required; may be by attribution | RA 9344 s. 15, as amended by RA 10630 |

8. **Chart of accounts** ([0011](0011-two-role-standard-product-and-mvp-scope.md), rule 12). A flat list: only the `income` and `expense` classes are offered; the normal balance follows the class (income: credit, expense: debit); `parent_id` stays empty. Codes are 1 to 20 letters, digits, `-` or `.`, stored in capitals. Search by code or title runs in Rust, is not case-sensitive and treats `%` and `_` literally; it takes under 200 ms on 5,000 accounts (tested).
9. **Standard account list.** `crates/core/seeds/accounts.txt` is bundled in the app. It is **synthetic and provisional**, not an official chart, until a pilot accountant reviews it ([open questions](../open-questions.md), 7). Loading it adds only missing codes and never changes an existing account.

## Consequences

- Later tables that refer to `funds (id)` or `accounts (id)` lock those rows' codes automatically.
- Enforcing or computing a set-aside, adding balances to funds, or offering other account classes or a hierarchy needs a new decision.
- Replacing the seed list after the accountant's review is a data change in a PR; existing databases keep their accounts and get only the missing codes.
