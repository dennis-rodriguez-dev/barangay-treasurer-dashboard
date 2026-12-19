//! Dates and Philippine time.
//!
//! Timestamps are stored in UTC and shown in Philippine time. Business dates
//! (receipt dates, period dates) are stored as ISO 8601 text, `YYYY-MM-DD`.
//!
//! Philippine Standard Time is a fixed UTC+08:00 with no daylight saving, so
//! a fixed offset is exact and no time zone database is needed.

use chrono::{DateTime, FixedOffset, NaiveDate, Utc};

use crate::error::{CoreError, CoreResult};

/// Seconds east of UTC for Philippine Standard Time (UTC+08:00).
const PH_OFFSET_SECONDS: i32 = 8 * 60 * 60;

/// Philippine Standard Time, UTC+08:00.
// Checked at compile time: the offset is valid, so the panic can never run.
#[allow(clippy::panic)]
pub const PH_OFFSET: FixedOffset = match FixedOffset::east_opt(PH_OFFSET_SECONDS) {
    Some(offset) => offset,
    None => panic!("UTC+08:00 is a valid offset"),
};

/// The date format used for storage and exchange: `YYYY-MM-DD`.
const ISO_DATE_FORMAT: &str = "%Y-%m-%d";

/// The date format shown to people, such as `Friday, 18 December 2026`.
const LONG_DATE_FORMAT: &str = "%A, %-d %B %Y";

/// The current moment in Philippine time.
#[must_use]
pub fn now_ph() -> DateTime<FixedOffset> {
    to_ph_time(Utc::now())
}

/// Today's date in the Philippines, whatever the computer's own time zone
/// setting is.
#[must_use]
pub fn today_ph() -> NaiveDate {
    now_ph().date_naive()
}

/// Converts a stored UTC timestamp to Philippine time for display.
#[must_use]
pub fn to_ph_time(utc: DateTime<Utc>) -> DateTime<FixedOffset> {
    utc.with_timezone(&PH_OFFSET)
}

/// The Philippine calendar date of a UTC timestamp. 4:30 PM UTC on
/// 31 December is already 1 January in Manila.
#[must_use]
pub fn ph_date_of(utc: DateTime<Utc>) -> NaiveDate {
    to_ph_time(utc).date_naive()
}

/// Reads a date in the strict `YYYY-MM-DD` form, such as `2026-01-05`.
///
/// # Errors
/// [`CoreError::InvalidDate`] if the text is not exactly `YYYY-MM-DD` or
/// the date does not exist (such as `2026-02-30`).
pub fn parse_iso_date(text: &str) -> CoreResult<NaiveDate> {
    let bytes = text.as_bytes();
    let shape_ok = bytes.len() == 10
        && bytes.iter().enumerate().all(|(index, byte)| match index {
            4 | 7 => *byte == b'-',
            _ => byte.is_ascii_digit(),
        });
    if !shape_ok {
        return Err(CoreError::InvalidDate);
    }
    NaiveDate::parse_from_str(text, ISO_DATE_FORMAT).map_err(|_| CoreError::InvalidDate)
}

/// Writes a date as `YYYY-MM-DD` for storage.
#[must_use]
pub fn format_iso_date(date: NaiveDate) -> String {
    date.format(ISO_DATE_FORMAT).to_string()
}

/// Writes a date in words for people to read, such as
/// `Friday, 18 December 2026`. Always English and always this format,
/// whatever the computer's language or region settings are.
#[must_use]
pub fn format_long_date(date: NaiveDate) -> String {
    date.format(LONG_DATE_FORMAT).to_string()
}

#[cfg(test)]
mod tests {
    use super::{
        format_iso_date, format_long_date, parse_iso_date, ph_date_of, to_ph_time, today_ph,
    };
    use crate::error::CoreError;
    use chrono::{DateTime, NaiveDate, Utc};

    fn utc(text: &str) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339(text)
            .unwrap()
            .with_timezone(&Utc)
    }

    fn date(year: i32, month: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(year, month, day).unwrap()
    }

    #[test]
    fn philippine_time_is_utc_plus_eight() {
        let manila = to_ph_time(utc("2026-12-12T00:12:31Z"));
        assert_eq!(manila.to_rfc3339(), "2026-12-12T08:12:31+08:00");
        // The same moment, so converting back gives the stored value.
        assert_eq!(manila.with_timezone(&Utc), utc("2026-12-12T00:12:31Z"));
    }

    #[test]
    fn philippine_date_changes_at_4pm_utc() {
        assert_eq!(ph_date_of(utc("2026-12-31T15:59:59Z")), date(2026, 12, 31));
        assert_eq!(ph_date_of(utc("2026-12-31T16:00:00Z")), date(2027, 1, 1));
    }

    #[test]
    fn no_daylight_saving_shift() {
        // Same offset in January and July.
        assert_eq!(
            to_ph_time(utc("2026-01-15T00:00:00Z"))
                .offset()
                .local_minus_utc(),
            28_800
        );
        assert_eq!(
            to_ph_time(utc("2026-07-15T00:00:00Z"))
                .offset()
                .local_minus_utc(),
            28_800
        );
    }

    #[test]
    fn today_is_the_philippine_date_of_now() {
        let before = ph_date_of(Utc::now());
        let today = today_ph();
        let after = ph_date_of(Utc::now());
        assert!(before <= today && today <= after);
    }

    #[test]
    fn parses_and_formats_iso_dates() {
        assert_eq!(parse_iso_date("2026-01-05"), Ok(date(2026, 1, 5)));
        assert_eq!(parse_iso_date("2028-02-29"), Ok(date(2028, 2, 29)));
        assert_eq!(format_iso_date(date(2026, 1, 5)), "2026-01-05");
        assert_eq!(format_iso_date(date(2026, 12, 31)), "2026-12-31");
    }

    #[test]
    fn refuses_dates_that_are_not_strict_iso() {
        for text in [
            "",
            "2026-1-5",
            "2026/01/05",
            "05-01-2026",
            "01/05/2026",
            "2026-01-05 ",
            " 2026-01-05",
            "2026-01-05T00:00",
            "20260105",
            "2026-0a-05",
            "+026-01-05",
        ] {
            assert_eq!(
                parse_iso_date(text),
                Err(CoreError::InvalidDate),
                "{text:?}"
            );
        }
    }

    #[test]
    fn refuses_dates_that_do_not_exist() {
        for text in [
            "2026-02-29",
            "2026-02-30",
            "2026-13-01",
            "2026-00-10",
            "2026-04-31",
        ] {
            assert_eq!(
                parse_iso_date(text),
                Err(CoreError::InvalidDate),
                "{text:?}"
            );
        }
    }

    #[test]
    fn writes_dates_in_words() {
        assert_eq!(
            format_long_date(date(2026, 12, 18)),
            "Friday, 18 December 2026"
        );
        assert_eq!(
            format_long_date(date(2028, 2, 29)),
            "Tuesday, 29 February 2028"
        );
        assert_eq!(format_long_date(date(2027, 1, 1)), "Friday, 1 January 2027");
        assert_eq!(
            format_long_date(date(2026, 12, 31)),
            "Thursday, 31 December 2026"
        );
    }
}
