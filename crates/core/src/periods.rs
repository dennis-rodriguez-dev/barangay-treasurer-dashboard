//! Fiscal years and their accounting periods (M1-10, decision 0010).
//!
//! The period model, frozen at the Milestone 1 exit gate:
//!
//! - A fiscal year is a calendar year, 1 January to 31 December (the local
//!   government fiscal year).
//! - Each fiscal year has exactly 12 accounting periods, one per calendar
//!   month, created with the year and all **open**. Closing and reopening
//!   months come in later milestones.
//! - Dates are computed here from the year, never typed.
//! - New fiscal years run from [`FIRST_FISCAL_YEAR`] to next year in
//!   Philippine time (owner's decision D6).

use chrono::{Datelike, NaiveDate};

use crate::error::{CoreError, CoreResult};

/// The earliest fiscal year the app accepts.
pub const FIRST_FISCAL_YEAR: i32 = 2000;

/// The number of accounting periods in a fiscal year.
pub const PERIODS_PER_YEAR: u32 = 12;

/// One accounting period: a calendar month.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PeriodDates {
    /// The month, 1 to 12.
    pub month: u32,
    /// The first day of the month.
    pub start: NaiveDate,
    /// The last day of the month.
    pub end: NaiveDate,
}

/// The latest fiscal year that can be created on `today` (Philippine
/// date): next year.
pub fn last_creatable_year(today: NaiveDate) -> i32 {
    today.year() + 1
}

/// Checks that `year` can be created on `today` (Philippine date): from
/// [`FIRST_FISCAL_YEAR`] to next year.
///
/// # Errors
/// [`CoreError::InvalidFiscalYear`] with the accepted range.
pub fn check_new_fiscal_year(year: i32, today: NaiveDate) -> CoreResult<()> {
    let last = last_creatable_year(today);
    if (FIRST_FISCAL_YEAR..=last).contains(&year) {
        Ok(())
    } else {
        Err(CoreError::InvalidFiscalYear {
            first: FIRST_FISCAL_YEAR,
            last,
        })
    }
}

/// The first and last day of fiscal year `year`: 1 January and
/// 31 December.
///
/// # Errors
/// [`CoreError::InvalidDate`] if the year cannot be represented.
pub fn fiscal_year_dates(year: i32) -> CoreResult<(NaiveDate, NaiveDate)> {
    let start = NaiveDate::from_ymd_opt(year, 1, 1).ok_or(CoreError::InvalidDate)?;
    let end = NaiveDate::from_ymd_opt(year, 12, 31).ok_or(CoreError::InvalidDate)?;
    Ok((start, end))
}

/// The 12 monthly periods of fiscal year `year`, in order, each from the
/// first to the last day of its month.
///
/// # Errors
/// [`CoreError::InvalidDate`] if the year cannot be represented.
pub fn monthly_periods(year: i32) -> CoreResult<Vec<PeriodDates>> {
    (1..=PERIODS_PER_YEAR)
        .map(|month| {
            let start = NaiveDate::from_ymd_opt(year, month, 1).ok_or(CoreError::InvalidDate)?;
            let next = if month == 12 {
                NaiveDate::from_ymd_opt(year + 1, 1, 1)
            } else {
                NaiveDate::from_ymd_opt(year, month + 1, 1)
            }
            .ok_or(CoreError::InvalidDate)?;
            let end = next.pred_opt().ok_or(CoreError::InvalidDate)?;
            Ok(PeriodDates { month, start, end })
        })
        .collect()
}

/// The month's name, for example `March`.
pub fn month_name(month: u32) -> &'static str {
    match month {
        1 => "January",
        2 => "February",
        3 => "March",
        4 => "April",
        5 => "May",
        6 => "June",
        7 => "July",
        8 => "August",
        9 => "September",
        10 => "October",
        11 => "November",
        12 => "December",
        _ => "",
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    fn date(text: &str) -> NaiveDate {
        crate::dates::parse_iso_date(text).unwrap()
    }

    #[test]
    fn a_fiscal_year_is_the_calendar_year() {
        assert_eq!(
            fiscal_year_dates(2027).unwrap(),
            (date("2027-01-01"), date("2027-12-31"))
        );
    }

    #[test]
    fn twelve_contiguous_months_cover_the_year() {
        for year in [2000, 2026, 2027, 2028, 2100] {
            let periods = monthly_periods(year).unwrap();
            assert_eq!(periods.len(), 12);
            let (start, end) = fiscal_year_dates(year).unwrap();
            assert_eq!(periods[0].start, start);
            assert_eq!(periods[11].end, end);
            for (index, period) in periods.iter().enumerate() {
                assert_eq!(period.month as usize, index + 1);
                assert_eq!(period.start.day(), 1);
                assert!(period.start <= period.end);
                if let Some(next) = periods.get(index + 1) {
                    assert_eq!(period.end.succ_opt().unwrap(), next.start);
                }
            }
        }
    }

    #[test]
    fn february_follows_leap_years() {
        assert_eq!(monthly_periods(2028).unwrap()[1].end, date("2028-02-29"));
        assert_eq!(monthly_periods(2027).unwrap()[1].end, date("2027-02-28"));
        // 2000 is a leap year; 2100 is not.
        assert_eq!(monthly_periods(2000).unwrap()[1].end, date("2000-02-29"));
        assert_eq!(monthly_periods(2100).unwrap()[1].end, date("2100-02-28"));
        assert_eq!(monthly_periods(2027).unwrap()[3].end, date("2027-04-30"));
    }

    #[test]
    fn new_years_run_from_2000_to_next_year() {
        let today = date("2026-12-19");
        assert!(check_new_fiscal_year(2000, today).is_ok());
        assert!(check_new_fiscal_year(2026, today).is_ok());
        assert!(check_new_fiscal_year(2027, today).is_ok());
        for bad in [1999, 2028, 0, -1] {
            assert_eq!(
                check_new_fiscal_year(bad, today),
                Err(CoreError::InvalidFiscalYear {
                    first: 2000,
                    last: 2027
                }),
                "{bad}"
            );
        }
        assert_eq!(
            CoreError::InvalidFiscalYear {
                first: 2000,
                last: 2027
            }
            .to_string(),
            "The fiscal year must be between 2000 and 2027."
        );
        // On 1 January the range moves on.
        assert!(check_new_fiscal_year(2028, date("2027-01-01")).is_ok());
    }

    #[test]
    fn month_names() {
        assert_eq!(month_name(1), "January");
        assert_eq!(month_name(12), "December");
        assert_eq!(month_name(13), "");
    }
}
