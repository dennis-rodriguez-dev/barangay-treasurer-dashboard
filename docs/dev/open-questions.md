# Open business-rule questions

Questions for a future pilot municipal accountant or barangay treasury adviser. Until answered, each is a configurable setting with a conservative default.

| # | Question | Affects | Current default |
| --- | --- | --- | --- |
| 1 | Which cash disbursements may a barangay treasurer make, given the rule that collections are deposited intact? | M6 cash payments | Cash disbursements off |
| 2 | How are continuing appropriations treated at year end? | M5 fiscal year closing | Unobligated balances lapse unless the item is flagged continuing |
| 3 | What cost threshold separates PPE from semi-expendable property for barangays? | M9 property classification | Configurable; confirm the current COA threshold before release |
| 4 | Do report layouts differ between municipalities for RCD, RAAF, cashbooks, RAO and SAOB? | M8 reports | Use publicly posted municipal forms as provisional layouts. The cashbook columns (date, particulars, reference, in, out, balance) are provisional, pending verification against the applicable COA requirements. They can change without touching any posted record, because the books are computed ([decision 0017](decisions/0017-bank-accounts-opening-balances-and-deposits.md)) |
| 5 | What number format do municipalities expect for the report of collections and deposits (RCD) and the disbursement voucher (DV)? | M2 RCD numbers, M6 DV numbers | Configurable in Settings, Numbering tab: `{YYYY}-{MM}-{SERIAL}` with a 4-digit serial, restarting each fiscal year ([decision 0010](decisions/0010-settings-fiscal-years-and-periods.md)) |
| 6 | Should the DF, BDRRMF, SK, GAD, SCPWD and BCPC set-asides be shown as separate funds, or as General Fund accounts and attributions? | M1-11 funds, M5 budget, M8 reports | Separate monitoring categories with provisional, editable percentages that are never enforced ([decision 0013](decisions/0013-funds-and-chart-of-accounts.md)) |
| 7 | Which income and expense codes and titles should the standard account list hold? | M1-12 chart of accounts, M5 appropriations | A synthetic, provisional list bundled in `crates/core/seeds/accounts.txt` ([decision 0013](decisions/0013-funds-and-chart-of-accounts.md)) |
| 8 | Which RCD layout and paper size do municipalities accept from barangays, and how should its deposits part be filled in? | M2-06 RCD printout | Provisional A4 portrait layout (`RcdPrintout.svelte`); the deposits part lists the deposits recorded so far, and blank rows up to three ([decision 0017](decisions/0017-bank-accounts-opening-balances-and-deposits.md)) |
| 9 | Do barangays need other accountable forms in the app, such as community tax certificates or cash tickets? | M2 collections | Official receipts only |
