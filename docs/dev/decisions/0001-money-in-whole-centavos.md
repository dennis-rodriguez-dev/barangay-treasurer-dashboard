# 0001: Money is stored and calculated in whole centavos

- **Status:** Accepted
- **Date:** 2026-12-12
- **Task:** M1-01
- **Code:** `crates/core/src/money/`

## Context

The app records collections, deposits, disbursements and fund balances, and its cashbooks and reports must tie out to the centavo. Auditors compare totals against bank statements and official receipts, so a total that is off by ₱0.01 is a real defect.

Floating-point numbers (`f32`, `f64`, JavaScript `number`) store values in binary. Most decimal amounts, such as ₱0.10, have no exact binary form, so `0.10 + 0.20` gives `0.30000000000000004`. These tiny errors add up over thousands of postings and can round differently in different places.

## Decision

1. Every peso amount is a `Money` value holding a whole number of **centavos** in an `i64`. ₱1,234.56 is `123456`.
2. Database columns hold the same integer and end in `_centavos` (for example `amount_centavos`).
3. Addition, subtraction, negation and sums are **checked**. A result that does not fit returns `CoreError::AmountOverflow`; it never wraps or panics. The largest amount is ₱92,233,720,368,547,758.07.
4. **Percentages are integers in basis points** (1 basis point is 0.01%, so 20% is `2000`, 12.5% is `1250`). Calculations use `i128` integer arithmetic. No floating point is used for money or percentages anywhere.
5. **Rounding happens in one place only**, `Money::percent`, and rounds a result that is exactly halfway between two centavos away from zero (50% of ₱0.05 is ₱0.03; of -₱0.05 it is -₱0.03).
6. When parts must add up to a whole (for example a collection split between funds), use `Money::allocate`. Each part gets its share rounded toward zero, then the leftover centavos go one at a time to the parts that lost the most in rounding, with ties going to the earlier part. The parts always add up exactly to the original amount.
7. **Typed amounts are never rounded.** `Money::parse` refuses more than 2 decimal places and refuses misplaced commas, so a typing mistake is caught instead of silently changed.
8. Amounts are shown as `₱1,234.56` and `-₱1,234.56`. The UI shows values returned by the Rust core and never computes totals that are saved or reported.
9. Error messages never include the amount, so errors are safe for the technical log.

## Consequences

- The workspace lint `clippy::float_arithmetic = deny` enforces this in the business crates.
- Code that needs a percentage stores basis points, not a decimal fraction.
- Settings that hold set-aside percentages (M1-11) are stored in basis points.
- A different rounding rule (for example round half to even) would need a new decision record, because existing balances would change.
- Per the M1 exit gate, the Money type is frozen after Milestone 1. Later changes need a new record in this folder.
