# Pilot deployment

**Status: Deferred Until Commercial Release**

## What it is

Installing the near-final product at 2 to 3 real barangays, running at least one full month in parallel with their paper records, and having their municipal or city accountant accept the reports.

## Why the procedure exists

- Treasury rules and report layouts vary between municipalities. Only real use proves the cashbooks and reports are right.
- It reveals usability problems that developers cannot see.
- The parallel month proves the software matches the trusted paper records before anyone relies on it.

## Industry-standard procedure (when triggered)

1. Complete business registration, code signing and the legal review first.
2. Approach barangays (ideally through a municipal accountant or the DILG municipal office) with a written proposal and a data-privacy agreement.
3. Collect the municipality's current report templates, chart of accounts, fund list and one month of real (or anonymised) transactions.
4. Install, configure and enter opening balances with the treasurer.
5. Run one full month in parallel with paper; compare cashbooks, fund balances and reports weekly.
6. Close the month, produce the report pack, and get the accountant's feedback.
7. Run a backup and restore drill on site.
8. Fix issues, then release 1.0.

## Interim approach during MVP development

- Build a **synthetic golden month**: a hand-computed month of ORs, deposits, DVs, checks and a bank statement, based on publicly available barangay forms and the planning document. It is used as the automated test fixture in place of pilot data.
- Base report layouts on publicly posted municipal barangay report forms, and treat them as provisional until a pilot accountant reviews them.
- Keep the three open questions (cash payments, continuing appropriations, property cost threshold) as configurable settings with conservative defaults.

## Trigger to un-defer

Milestone 8 (reports) is complete and step 1 of the procedure is done.
