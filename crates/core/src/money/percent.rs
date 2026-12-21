//! Percentages typed by the user (M1-11, decision 0013).
//!
//! A percentage is held as whole basis points (`u32`), never as a floating
//! point number: 20% is `2_000`, 12.5% is `1_250`. Text such as `20`,
//! `12.5` or `20.00%` is read with [`parse_percent`] and shown with
//! [`format_percent`], which always gives two decimals (`20.00%`).

use super::FULL_PERCENT_BASIS_POINTS;
use crate::error::{CoreError, CoreResult};

/// Reads a percentage from 0% to 100% with at most two decimals. A `%`
/// sign and spaces around the number are accepted.
///
/// # Errors
/// [`CoreError::InvalidPercentage`] for anything else, including negative
/// numbers, more than two decimals and values above 100%.
pub fn parse_percent(text: &str) -> CoreResult<u32> {
    let text = text.trim();
    let text = text.strip_suffix('%').unwrap_or(text).trim_end();
    let (whole, fraction) = text.split_once('.').unwrap_or((text, ""));
    let digits = |part: &str| part.bytes().all(|b| b.is_ascii_digit());
    if (whole.is_empty() && fraction.is_empty())
        || !digits(whole)
        || !digits(fraction)
        || fraction.len() > 2
        || whole.len() > 3
    {
        return Err(CoreError::InvalidPercentage);
    }
    let whole: u32 = if whole.is_empty() {
        0
    } else {
        whole.parse().map_err(|_| CoreError::InvalidPercentage)?
    };
    let fraction: u32 = match fraction.len() {
        0 => 0,
        1 => {
            fraction
                .parse::<u32>()
                .map_err(|_| CoreError::InvalidPercentage)?
                * 10
        }
        _ => fraction.parse().map_err(|_| CoreError::InvalidPercentage)?,
    };
    let basis_points = whole * 100 + fraction;
    if basis_points > FULL_PERCENT_BASIS_POINTS {
        return Err(CoreError::InvalidPercentage);
    }
    Ok(basis_points)
}

/// Basis points as a percentage with two decimals, for example `20.00%`.
pub fn format_percent(basis_points: u32) -> String {
    format!("{}%", percent_number(basis_points))
}

/// Basis points as the number the user types, without the sign, for
/// example `20.00`.
pub fn percent_number(basis_points: u32) -> String {
    format!("{}.{:02}", basis_points / 100, basis_points % 100)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[test]
    fn reads_whole_and_decimal_percentages() {
        for (text, expected) in [
            ("20", 2_000),
            ("12.5", 1_250),
            ("0.25", 25),
            ("100", 10_000),
            ("0", 0),
            (" 5 ", 500),
            ("20.00%", 2_000),
            ("7.5 %", 750),
            (".5", 50),
            ("10.", 1_000),
        ] {
            assert_eq!(parse_percent(text).unwrap(), expected, "{text}");
        }
    }

    #[test]
    fn refuses_anything_else() {
        for text in [
            "100.01", "-1", "1.234", "abc", "", "%", ".", "1,5", "1e2", "1000", "+5", "5 5",
        ] {
            assert_eq!(
                parse_percent(text),
                Err(CoreError::InvalidPercentage),
                "{text}"
            );
        }
    }

    #[test]
    fn shows_two_decimals_and_reads_back() {
        assert_eq!(format_percent(2_000), "20.00%");
        assert_eq!(format_percent(1_250), "12.50%");
        assert_eq!(format_percent(5), "0.05%");
        assert_eq!(percent_number(10_000), "100.00");
        for basis_points in [0, 1, 99, 100, 1_234, 9_999, 10_000] {
            assert_eq!(
                parse_percent(&format_percent(basis_points)).unwrap(),
                basis_points
            );
            assert_eq!(
                parse_percent(&percent_number(basis_points)).unwrap(),
                basis_points
            );
        }
    }
}
