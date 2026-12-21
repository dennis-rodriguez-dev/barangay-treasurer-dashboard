//! The money type.
//!
//! Every peso amount in the app is a [`Money`] value: a whole number of
//! centavos stored in an `i64`. ₱1,234.56 is stored as `123456`. There is no
//! floating point anywhere, so amounts are exact and totals always tie out.
//!
//! Arithmetic is checked: a result that would not fit returns
//! [`CoreError::AmountOverflow`] instead of a wrong number or a crash. The
//! only place where rounding happens is [`Money::percent`]; use
//! [`Money::allocate`] when the parts must add up exactly to the whole.
//!
//! Amounts are read from text with [`Money::parse`] (or `str::parse`) and
//! shown with `Display`, which gives `₱1,234.56`.
//!
//! See `docs/dev/decisions/0001-money-in-whole-centavos.md` for the reasons.

use crate::error::{CoreError, CoreResult};

mod format;
mod parse;
mod percent;

pub use percent::{format_percent, parse_percent, percent_number};

/// One hundred percent, in basis points. 1 basis point is 0.01%, so 20% is
/// `2_000` and 12.5% is `1_250`.
pub const FULL_PERCENT_BASIS_POINTS: u32 = 10_000;

/// An exact amount of Philippine pesos, held as whole centavos.
///
/// Amounts may be negative (for balances and adjustments). Values compare
/// exactly, so `Money` can be used with `==`, `<`, `max` and sorting.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Money {
    centavos: i64,
}

impl Money {
    /// Zero pesos.
    pub const ZERO: Self = Self { centavos: 0 };

    /// Creates an amount from whole centavos. `Money::from_centavos(123_456)`
    /// is ₱1,234.56.
    #[must_use]
    pub const fn from_centavos(centavos: i64) -> Self {
        Self { centavos }
    }

    /// The amount in whole centavos, as stored in `_centavos` database columns.
    #[must_use]
    pub const fn centavos(self) -> i64 {
        self.centavos
    }

    /// Whether the amount is exactly zero.
    #[must_use]
    pub const fn is_zero(self) -> bool {
        self.centavos == 0
    }

    /// Whether the amount is below zero.
    #[must_use]
    pub const fn is_negative(self) -> bool {
        self.centavos < 0
    }

    /// Whether the amount is above zero.
    #[must_use]
    pub const fn is_positive(self) -> bool {
        self.centavos > 0
    }

    /// Adds two amounts.
    ///
    /// # Errors
    /// [`CoreError::AmountOverflow`] if the result does not fit.
    pub fn checked_add(self, other: Self) -> CoreResult<Self> {
        self.centavos
            .checked_add(other.centavos)
            .map(Self::from_centavos)
            .ok_or(CoreError::AmountOverflow)
    }

    /// Subtracts `other` from this amount.
    ///
    /// # Errors
    /// [`CoreError::AmountOverflow`] if the result does not fit.
    pub fn checked_sub(self, other: Self) -> CoreResult<Self> {
        self.centavos
            .checked_sub(other.centavos)
            .map(Self::from_centavos)
            .ok_or(CoreError::AmountOverflow)
    }

    /// The same amount with the opposite sign.
    ///
    /// # Errors
    /// [`CoreError::AmountOverflow`] for the single most negative value,
    /// which has no positive counterpart.
    pub fn checked_neg(self) -> CoreResult<Self> {
        self.centavos
            .checked_neg()
            .map(Self::from_centavos)
            .ok_or(CoreError::AmountOverflow)
    }

    /// Adds up a list of amounts. An empty list totals zero.
    ///
    /// # Errors
    /// [`CoreError::AmountOverflow`] if the total does not fit.
    pub fn checked_sum<I>(amounts: I) -> CoreResult<Self>
    where
        I: IntoIterator<Item = Self>,
    {
        amounts
            .into_iter()
            .try_fold(Self::ZERO, |total, amount| total.checked_add(amount))
    }

    /// A percentage of this amount, rounded to the nearest centavo.
    ///
    /// The percentage is given in basis points (20% is `2_000`) and must be
    /// between 0 and [`FULL_PERCENT_BASIS_POINTS`]. A result exactly halfway
    /// between two centavos is rounded away from zero, so 20% of ₱0.03 is
    /// ₱0.01 and 50% of ₱0.05 is ₱0.03.
    ///
    /// Use [`Money::allocate`] instead when several parts must add up to the
    /// original amount exactly.
    ///
    /// # Errors
    /// [`CoreError::InvalidPercentage`] if the percentage is above 100%.
    pub fn percent(self, basis_points: u32) -> CoreResult<Self> {
        if basis_points > FULL_PERCENT_BASIS_POINTS {
            return Err(CoreError::InvalidPercentage);
        }
        let product = i128::from(self.centavos) * i128::from(basis_points);
        let rounded = divide_round_half_away_from_zero(product, FULL_PERCENT_BASIS_POINTS.into());
        // The result is never larger in size than the original amount, so it
        // always fits; the check is kept so no `unwrap` is needed.
        i64::try_from(rounded)
            .map(Self::from_centavos)
            .map_err(|_| CoreError::AmountOverflow)
    }

    /// Splits this amount into parts in proportion to `shares`, so that the
    /// parts always add up exactly to the original amount.
    ///
    /// Each part first gets its exact share rounded toward zero. The centavos
    /// left over (fewer than the number of parts) go one at a time to the
    /// parts that lost the most in rounding; ties go to the earlier part.
    /// Shares can be basis points, peso amounts, or any other weights.
    ///
    /// For example, splitting ₱100.00 three ways (`[1, 1, 1]`) gives
    /// ₱33.34, ₱33.33 and ₱33.33.
    ///
    /// # Errors
    /// [`CoreError::InvalidAllocation`] if `shares` is empty or all zero.
    pub fn allocate(self, shares: &[u64]) -> CoreResult<Vec<Self>> {
        let total_shares: u128 = shares.iter().map(|&share| u128::from(share)).sum();
        if total_shares == 0 {
            return Err(CoreError::InvalidAllocation);
        }

        // Work on the size of the amount and put the sign back at the end, so
        // negative amounts split the same way as positive ones.
        let size = u128::from(self.centavos.unsigned_abs());
        let mut parts: Vec<u128> = Vec::with_capacity(shares.len());
        let mut remainders: Vec<(u128, usize)> = Vec::with_capacity(shares.len());
        for (index, &share) in shares.iter().enumerate() {
            let exact = size * u128::from(share);
            parts.push(exact / total_shares);
            remainders.push((exact % total_shares, index));
        }

        let given: u128 = parts.iter().sum();
        let left_over = size - given;
        // Largest remainder first; for equal remainders, the earlier part first.
        remainders.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        for &(_, index) in remainders
            .iter()
            .take(usize::try_from(left_over).unwrap_or(0))
        {
            if let Some(part) = parts.get_mut(index) {
                *part += 1;
            }
        }

        let negative = self.is_negative();
        parts
            .into_iter()
            .map(|part| {
                let signed = i128::try_from(part).map_err(|_| CoreError::AmountOverflow)?;
                let signed = if negative { -signed } else { signed };
                i64::try_from(signed)
                    .map(Self::from_centavos)
                    .map_err(|_| CoreError::AmountOverflow)
            })
            .collect()
    }
}

/// Divides `numerator` by a positive `denominator`, rounding a result that is
/// exactly halfway to the value further from zero.
fn divide_round_half_away_from_zero(numerator: i128, denominator: i128) -> i128 {
    let quotient = numerator / denominator;
    let remainder = numerator % denominator;
    if remainder.abs() * 2 >= denominator {
        quotient + numerator.signum()
    } else {
        quotient
    }
}

#[cfg(test)]
mod tests {
    use super::{FULL_PERCENT_BASIS_POINTS, Money};
    use crate::error::CoreError;

    fn php(centavos: i64) -> Money {
        Money::from_centavos(centavos)
    }

    // --- Construction, zero and sign ---

    #[test]
    fn stores_whole_centavos() {
        assert_eq!(php(123_456).centavos(), 123_456);
        assert_eq!(Money::default(), Money::ZERO);
    }

    #[test]
    fn zero_is_neither_positive_nor_negative() {
        assert!(Money::ZERO.is_zero());
        assert!(!Money::ZERO.is_positive());
        assert!(!Money::ZERO.is_negative());
    }

    #[test]
    fn reports_sign_of_negative_and_positive_amounts() {
        assert!(php(-1).is_negative());
        assert!(!php(-1).is_positive());
        assert!(php(1).is_positive());
        assert!(!php(1).is_zero());
    }

    // --- Comparison ---

    #[test]
    fn compares_exactly() {
        assert!(php(-1) < Money::ZERO);
        assert!(php(10_000) > php(9_999));
        assert_eq!(php(500), php(500));
        assert_eq!(php(-200).max(php(-300)), php(-200));

        let mut amounts = vec![php(300), php(-50), php(0), php(125)];
        amounts.sort();
        assert_eq!(amounts, vec![php(-50), php(0), php(125), php(300)]);
    }

    // --- Addition and subtraction ---

    #[test]
    fn adds_and_subtracts_exactly() {
        // The classic floating-point failure: 0.10 + 0.20 must be exactly 0.30.
        assert_eq!(php(10).checked_add(php(20)), Ok(php(30)));
        assert_eq!(php(100_000).checked_sub(php(25_050)), Ok(php(74_950)));
    }

    #[test]
    fn handles_negative_amounts() {
        assert_eq!(php(1_000).checked_sub(php(2_500)), Ok(php(-1_500)));
        assert_eq!(php(-1_500).checked_add(php(-500)), Ok(php(-2_000)));
        assert_eq!(php(-1_500).checked_sub(php(-1_500)), Ok(Money::ZERO));
        assert_eq!(php(-75).checked_neg(), Ok(php(75)));
        assert_eq!(php(75).checked_neg(), Ok(php(-75)));
    }

    #[test]
    fn zero_is_the_identity() {
        assert_eq!(php(4_321).checked_add(Money::ZERO), Ok(php(4_321)));
        assert_eq!(php(4_321).checked_sub(Money::ZERO), Ok(php(4_321)));
        assert_eq!(Money::ZERO.checked_neg(), Ok(Money::ZERO));
    }

    #[test]
    fn overflow_is_an_error_not_a_wrong_number() {
        let max = php(i64::MAX);
        let min = php(i64::MIN);
        assert_eq!(max.checked_add(php(1)), Err(CoreError::AmountOverflow));
        assert_eq!(min.checked_sub(php(1)), Err(CoreError::AmountOverflow));
        assert_eq!(min.checked_add(php(-1)), Err(CoreError::AmountOverflow));
        assert_eq!(max.checked_sub(php(-1)), Err(CoreError::AmountOverflow));
        assert_eq!(min.checked_neg(), Err(CoreError::AmountOverflow));
        // Right at the limits still works.
        assert_eq!(max.checked_add(Money::ZERO), Ok(max));
        assert_eq!(min.checked_add(php(1)), Ok(php(i64::MIN + 1)));
        assert_eq!(max.checked_neg(), Ok(php(-i64::MAX)));
    }

    #[test]
    fn sums_a_list() {
        assert_eq!(Money::checked_sum([]), Ok(Money::ZERO));
        assert_eq!(Money::checked_sum([php(10), php(20), php(-5)]), Ok(php(25)));
        // Ten payments of ₱0.10 make exactly ₱1.00.
        assert_eq!(Money::checked_sum([php(10); 10]), Ok(php(100)));
        assert_eq!(
            Money::checked_sum([php(i64::MAX), php(1)]),
            Err(CoreError::AmountOverflow)
        );
    }

    // --- Percentages and rounding ---

    #[test]
    fn percent_of_round_amounts_is_exact() {
        // 20% Development Fund of ₱1,000,000.00.
        assert_eq!(php(100_000_000).percent(2_000), Ok(php(20_000_000)));
        // 5% of ₱1,234.00.
        assert_eq!(php(123_400).percent(500), Ok(php(6_170)));
        // 12.5% of ₱80.00.
        assert_eq!(php(8_000).percent(1_250), Ok(php(1_000)));
    }

    #[test]
    fn percent_edges() {
        assert_eq!(php(98_765).percent(0), Ok(Money::ZERO));
        assert_eq!(
            php(98_765).percent(FULL_PERCENT_BASIS_POINTS),
            Ok(php(98_765))
        );
        assert_eq!(Money::ZERO.percent(2_000), Ok(Money::ZERO));
        assert_eq!(php(1).percent(1), Ok(Money::ZERO));
    }

    #[test]
    fn percent_rounds_to_nearest_centavo() {
        // 20% of ₱0.03 = 0.6 centavo -> ₱0.01.
        assert_eq!(php(3).percent(2_000), Ok(php(1)));
        // 20% of ₱0.02 = 0.4 centavo -> ₱0.00.
        assert_eq!(php(2).percent(2_000), Ok(Money::ZERO));
        // 20% of ₱123.47 = 2469.4 centavos -> ₱24.69.
        assert_eq!(php(12_347).percent(2_000), Ok(php(2_469)));
        // 20% of ₱123.48 = 2469.6 centavos -> ₱24.70.
        assert_eq!(php(12_348).percent(2_000), Ok(php(2_470)));
    }

    #[test]
    fn percent_rounds_halves_away_from_zero() {
        // 50% of ₱0.05 = 2.5 centavos -> ₱0.03.
        assert_eq!(php(5).percent(5_000), Ok(php(3)));
        // 50% of -₱0.05 = -2.5 centavos -> -₱0.03.
        assert_eq!(php(-5).percent(5_000), Ok(php(-3)));
        // 10% of ₱0.15 = 1.5 centavos -> ₱0.02.
        assert_eq!(php(15).percent(1_000), Ok(php(2)));
        // 0.5% of ₱1.00 = 0.5 centavo -> ₱0.01.
        assert_eq!(php(100).percent(50), Ok(php(1)));
    }

    #[test]
    fn percent_of_negative_mirrors_positive() {
        for centavos in [1, 2, 3, 5, 15, 12_347, 12_348, 999_999] {
            for basis_points in [1, 50, 1_000, 2_000, 3_333, 5_000, 10_000] {
                let positive = php(centavos).percent(basis_points);
                let negative = php(-centavos).percent(basis_points);
                assert_eq!(
                    negative,
                    positive.and_then(Money::checked_neg),
                    "{centavos} centavos at {basis_points} bp"
                );
            }
        }
    }

    #[test]
    fn percent_works_at_the_limits() {
        assert_eq!(
            php(i64::MAX).percent(FULL_PERCENT_BASIS_POINTS),
            Ok(php(i64::MAX))
        );
        assert_eq!(
            php(i64::MIN).percent(FULL_PERCENT_BASIS_POINTS),
            Ok(php(i64::MIN))
        );
        assert_eq!(php(i64::MAX).percent(5_000), Ok(php(i64::MAX / 2 + 1)));
    }

    #[test]
    fn percent_above_100_is_refused() {
        assert_eq!(
            php(100).percent(FULL_PERCENT_BASIS_POINTS + 1),
            Err(CoreError::InvalidPercentage)
        );
        assert_eq!(
            php(100).percent(u32::MAX),
            Err(CoreError::InvalidPercentage)
        );
    }

    // --- Allocation ---

    fn total(parts: &[Money]) -> Money {
        Money::checked_sum(parts.iter().copied()).unwrap()
    }

    #[test]
    fn allocate_splits_evenly_when_possible() {
        assert_eq!(
            php(30_000).allocate(&[1, 1, 1]),
            Ok(vec![php(10_000), php(10_000), php(10_000)])
        );
    }

    #[test]
    fn allocate_gives_leftover_centavos_without_losing_any() {
        // ₱100.00 three ways: ₱33.34, ₱33.33, ₱33.33.
        assert_eq!(
            php(10_000).allocate(&[1, 1, 1]),
            Ok(vec![php(3_334), php(3_333), php(3_333)])
        );
        // ₱0.02 three ways: the first two parts get a centavo each.
        assert_eq!(
            php(2).allocate(&[1, 1, 1]),
            Ok(vec![php(1), php(1), Money::ZERO])
        );
    }

    #[test]
    fn allocate_gives_leftovers_to_largest_rounding_loss() {
        // ₱1.00 split 20% / 80% by basis points is exact.
        assert_eq!(
            php(100).allocate(&[2_000, 8_000]),
            Ok(vec![php(20), php(80)])
        );
        // ₱0.10 split 1:2: exact shares 3.33 and 6.67 centavos. The second
        // part lost more to rounding, so it gets the leftover centavo.
        assert_eq!(php(10).allocate(&[1, 2]), Ok(vec![php(3), php(7)]));
        // A 20% set-aside of ₱123.47 with 80% left over.
        assert_eq!(
            php(12_347).allocate(&[2_000, 8_000]),
            Ok(vec![php(2_469), php(9_878)])
        );
    }

    #[test]
    fn allocate_handles_zero_shares_and_zero_amount() {
        assert_eq!(
            php(1_001).allocate(&[0, 1, 0, 1]),
            Ok(vec![Money::ZERO, php(501), Money::ZERO, php(500)])
        );
        assert_eq!(
            Money::ZERO.allocate(&[1, 2, 3]),
            Ok(vec![Money::ZERO, Money::ZERO, Money::ZERO])
        );
    }

    #[test]
    fn allocate_negative_mirrors_positive() {
        assert_eq!(
            php(-10_000).allocate(&[1, 1, 1]),
            Ok(vec![php(-3_334), php(-3_333), php(-3_333)])
        );
    }

    #[test]
    fn allocate_parts_always_add_up() {
        let share_sets: [&[u64]; 5] = [
            &[1],
            &[1, 1, 1],
            &[2_000, 8_000],
            &[7, 11, 13, 17, 19],
            &[1, u64::MAX],
        ];
        for centavos in [0, 1, -1, 99, -99, 100_003, -100_003, i64::MAX, i64::MIN] {
            for shares in share_sets {
                let parts = php(centavos).allocate(shares).unwrap();
                assert_eq!(parts.len(), shares.len());
                assert_eq!(total(&parts), php(centavos), "{centavos} by {shares:?}");
            }
        }
    }

    #[test]
    fn allocate_refuses_empty_or_all_zero_shares() {
        assert_eq!(php(100).allocate(&[]), Err(CoreError::InvalidAllocation));
        assert_eq!(
            php(100).allocate(&[0, 0]),
            Err(CoreError::InvalidAllocation)
        );
    }
}
