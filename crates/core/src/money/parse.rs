//! Reading peso amounts from text.
//!
//! Accepted: `1234.56`, `1,234.56`, `₱1,234.56`, `-₱1,234.56`, `₱ 5`,
//! `0.5` and `.50`, with spaces around the whole text. Typed amounts are
//! never rounded: more than 2 decimal places is an error, not a guess.

use std::str::FromStr;

use super::Money;
use crate::error::{CoreError, CoreResult};

const PESO_SIGN: char = '₱';

impl Money {
    /// Reads a peso amount typed by a person or found in a file.
    ///
    /// Rules:
    /// - An optional `-` comes first, then an optional `₱` (spaces after the
    ///   `₱` are allowed).
    /// - Commas, if used, must separate groups of exactly three digits.
    /// - At most 2 decimal places. Nothing is ever rounded.
    ///
    /// # Errors
    /// [`CoreError::InvalidAmount`] with the reason the text was refused, or
    /// [`CoreError::AmountOverflow`] if the amount is too large.
    pub fn parse(text: &str) -> CoreResult<Self> {
        let text = text.trim();
        let (negative, rest) = match text.strip_prefix('-') {
            Some(rest) => (true, rest),
            None => (false, text),
        };
        let rest = rest.strip_prefix(PESO_SIGN).map_or(rest, str::trim_start);
        if rest.is_empty() {
            return Err(invalid("enter an amount"));
        }

        let (whole, fraction) = match rest.split_once('.') {
            Some((whole, fraction)) => (whole, Some(fraction)),
            None => (rest, None),
        };

        let whole_digits = whole_digits(whole)?;
        let fraction_centavos = match fraction {
            None => 0,
            Some(fraction) => fraction_centavos(fraction)?,
        };
        if whole_digits.is_empty() && fraction.is_none() {
            return Err(invalid("enter an amount"));
        }

        let mut centavos: i64 = 0;
        for digit in whole_digits.bytes() {
            centavos = centavos
                .checked_mul(10)
                .and_then(|value| value.checked_add(i64::from(digit - b'0')))
                .ok_or(CoreError::AmountOverflow)?;
        }
        let centavos = centavos
            .checked_mul(100)
            .and_then(|value| value.checked_add(fraction_centavos))
            .ok_or(CoreError::AmountOverflow)?;

        Ok(Self::from_centavos(if negative {
            -centavos
        } else {
            centavos
        }))
    }
}

impl FromStr for Money {
    type Err = CoreError;

    fn from_str(text: &str) -> CoreResult<Self> {
        Self::parse(text)
    }
}

fn invalid(reason: &'static str) -> CoreError {
    CoreError::InvalidAmount { reason }
}

/// Checks the peso part (before the decimal point) and returns its digits
/// with the commas removed. An empty peso part is allowed (`.50`).
fn whole_digits(whole: &str) -> CoreResult<String> {
    if !whole
        .bytes()
        .all(|byte| byte.is_ascii_digit() || byte == b',')
    {
        return Err(invalid("use only digits, commas and one decimal point"));
    }
    if whole.contains(',') {
        let mut groups = whole.split(',');
        let first = groups.next().unwrap_or_default();
        let first_ok = (1..=3).contains(&first.len());
        if !first_ok || !groups.all(|group| group.len() == 3) {
            return Err(invalid("commas must separate groups of three digits"));
        }
    }
    Ok(whole.replace(',', ""))
}

/// Reads the centavo part (after the decimal point): one or two digits.
fn fraction_centavos(fraction: &str) -> CoreResult<i64> {
    if fraction.is_empty() {
        return Err(invalid("add digits after the decimal point"));
    }
    if !fraction.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(invalid("use only digits, commas and one decimal point"));
    }
    if fraction.len() > 2 {
        return Err(invalid("use at most 2 decimal places"));
    }
    let mut centavos: i64 = 0;
    for digit in fraction.bytes() {
        centavos = centavos * 10 + i64::from(digit - b'0');
    }
    // A single digit is tenths: ".5" is 50 centavos.
    Ok(if fraction.len() == 1 {
        centavos * 10
    } else {
        centavos
    })
}

#[cfg(test)]
mod tests {
    use super::Money;
    use crate::error::CoreError;

    fn ok(text: &str) -> i64 {
        Money::parse(text).unwrap().centavos()
    }

    /// The reason a text is refused. Fails the test if the text is accepted
    /// or refused for another kind of error.
    fn reason(text: &str) -> &'static str {
        let error = Money::parse(text).unwrap_err();
        assert!(
            matches!(error, CoreError::InvalidAmount { .. }),
            "{text:?}: {error:?}"
        );
        match error {
            CoreError::InvalidAmount { reason } => reason,
            _ => "",
        }
    }

    #[test]
    fn parses_plain_amounts() {
        assert_eq!(ok("0"), 0);
        assert_eq!(ok("5"), 500);
        assert_eq!(ok("1234.56"), 123_456);
        assert_eq!(ok("1234.5"), 123_450);
        assert_eq!(ok("1234.05"), 123_405);
        assert_eq!(ok("0.01"), 1);
        assert_eq!(ok("007.10"), 710);
    }

    #[test]
    fn parses_peso_sign_commas_and_spaces() {
        assert_eq!(ok("₱1,234.56"), 123_456);
        assert_eq!(ok("₱ 1,234.56"), 123_456);
        assert_eq!(ok("  1,234,567.00  "), 123_456_700);
        assert_eq!(ok("999"), 99_900);
        assert_eq!(ok("1,000"), 100_000);
    }

    #[test]
    fn parses_zero_in_any_form() {
        assert_eq!(ok("0.00"), 0);
        assert_eq!(ok("₱0"), 0);
        assert_eq!(ok("-0"), 0);
        assert_eq!(ok("-₱0.00"), 0);
    }

    #[test]
    fn parses_decimal_without_leading_zero() {
        assert_eq!(ok(".5"), 50);
        assert_eq!(ok(".05"), 5);
        assert_eq!(ok("₱.50"), 50);
    }

    #[test]
    fn parses_negative_amounts() {
        assert_eq!(ok("-1234.56"), -123_456);
        assert_eq!(ok("-₱1,234.56"), -123_456);
        assert_eq!(ok("-0.01"), -1);
    }

    #[test]
    fn never_rounds_typed_amounts() {
        assert_eq!(reason("1.005"), "use at most 2 decimal places");
        assert_eq!(reason("0.001"), "use at most 2 decimal places");
        assert_eq!(reason("₱1,234.567"), "use at most 2 decimal places");
    }

    #[test]
    fn refuses_empty_input() {
        assert_eq!(reason(""), "enter an amount");
        assert_eq!(reason("   "), "enter an amount");
        assert_eq!(reason("₱"), "enter an amount");
        assert_eq!(reason("-"), "enter an amount");
        assert_eq!(reason("-₱ "), "enter an amount");
    }

    #[test]
    fn refuses_bad_characters() {
        for text in [
            "abc", "12a", "1 234", "+5", "--5", "₱-5", "5-", "1.2.3", "1.-5", "1e3", "PHP 5",
            "١٢٣", "1_000",
        ] {
            assert_eq!(
                reason(text),
                "use only digits, commas and one decimal point",
                "{text:?}"
            );
        }
    }

    #[test]
    fn refuses_trailing_decimal_point() {
        assert_eq!(reason("5."), "add digits after the decimal point");
        assert_eq!(reason("."), "add digits after the decimal point");
    }

    #[test]
    fn refuses_misplaced_commas() {
        for text in [
            "1,23.45", "12,34", ",123", "1,", "1,0000", "1234,567", "1,,000", ".5,0",
        ] {
            let refused = Money::parse(text);
            assert!(
                matches!(refused, Err(CoreError::InvalidAmount { .. })),
                "{text:?} gave {refused:?}"
            );
        }
        assert_eq!(
            reason("1,23.45"),
            "commas must separate groups of three digits"
        );
    }

    #[test]
    fn refuses_amounts_too_large() {
        // The largest amount is ₱92,233,720,368,547,758.07.
        assert_eq!(ok("92233720368547758.07"), i64::MAX);
        assert_eq!(ok("-92233720368547758.07"), -i64::MAX);
        assert_eq!(
            Money::parse("92233720368547758.08"),
            Err(CoreError::AmountOverflow)
        );
        assert_eq!(
            Money::parse("100000000000000000"),
            Err(CoreError::AmountOverflow)
        );
        assert_eq!(
            Money::parse("99999999999999999999999"),
            Err(CoreError::AmountOverflow)
        );
    }

    #[test]
    fn from_str_matches_parse() {
        assert_eq!(
            "₱1,234.56".parse::<Money>(),
            Ok(Money::from_centavos(123_456))
        );
        assert!("1.234".parse::<Money>().is_err());
    }
}
