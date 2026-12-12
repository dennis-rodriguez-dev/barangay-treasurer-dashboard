//! Showing peso amounts as text.

use std::fmt;

use super::Money;

impl fmt::Display for Money {
    /// Shows the amount the way it appears in Philippine government forms:
    /// peso sign, comma thousands separators and exactly 2 decimal places.
    /// `₱1,234.56`, `₱0.05`, `-₱1,234.56`.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let sign = if self.is_negative() { "-" } else { "" };
        // unsigned_abs avoids overflow for the most negative value.
        let size = self.centavos().unsigned_abs();
        let pesos = group_thousands(size / 100);
        let centavos = size % 100;
        write!(formatter, "{sign}₱{pesos}.{centavos:02}")
    }
}

/// Writes a whole number with commas between groups of three digits.
fn group_thousands(value: u64) -> String {
    let digits = value.to_string();
    let mut grouped = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    grouped
}

#[cfg(test)]
mod tests {
    use super::Money;

    fn shown(centavos: i64) -> String {
        Money::from_centavos(centavos).to_string()
    }

    #[test]
    fn formats_with_peso_sign_commas_and_two_decimals() {
        assert_eq!(shown(123_456), "₱1,234.56");
        assert_eq!(shown(100_000_000), "₱1,000,000.00");
        assert_eq!(shown(99_999), "₱999.99");
        assert_eq!(shown(100_000), "₱1,000.00");
        assert_eq!(shown(12_345_678_901), "₱123,456,789.01");
    }

    #[test]
    fn formats_zero_and_small_amounts() {
        assert_eq!(shown(0), "₱0.00");
        assert_eq!(shown(1), "₱0.01");
        assert_eq!(shown(10), "₱0.10");
        assert_eq!(shown(100), "₱1.00");
    }

    #[test]
    fn formats_negative_amounts() {
        assert_eq!(shown(-123_456), "-₱1,234.56");
        assert_eq!(shown(-1), "-₱0.01");
    }

    #[test]
    fn formats_the_limits() {
        assert_eq!(shown(i64::MAX), "₱92,233,720,368,547,758.07");
        assert_eq!(shown(i64::MIN), "-₱92,233,720,368,547,758.08");
    }

    #[test]
    fn formatted_text_parses_back_to_the_same_amount() {
        for centavos in [0, 1, -1, 99, 100, 123_456, -123_456, 100_000_000, i64::MAX] {
            let amount = Money::from_centavos(centavos);
            assert_eq!(Money::parse(&amount.to_string()), Ok(amount));
        }
    }
}
