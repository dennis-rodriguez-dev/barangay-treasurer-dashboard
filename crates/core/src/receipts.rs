//! Official receipts and the booklets they come from (M2-01, decision 0015).
//!
//! The barangay writes receipts by hand in booklets of pre-numbered forms;
//! the app records them. These rules check what was typed. What depends on
//! stored records (which numbers are used, open months, active accounts) is
//! checked by the storage services, using [`BookletNumbers`].

use std::collections::BTreeSet;

use chrono::NaiveDate;

use crate::dates::{format_iso_date, parse_iso_date};
use crate::error::{CoreError, CoreResult};
use crate::funds::name_field;
use crate::money::Money;

/// Most digits in a receipt number.
pub const MAX_NUMBER_DIGITS: usize = 9;

/// Most receipts in one booklet. Booklets usually hold 50; a longer range
/// is almost always a typing mistake.
pub const MAX_BOOKLET_RECEIPTS: i64 = 1000;

/// Most letters and digits in a booklet's series.
pub const MAX_SERIES_CHARS: usize = 5;

/// Most lines on one receipt.
pub const MAX_RECEIPT_LINES: usize = 10;

/// Most characters in a payor's or bank's name.
pub const MAX_PAYOR_CHARS: usize = 100;

/// Most characters in a check number.
pub const MAX_CHECK_NUMBER_CHARS: usize = 20;

/// Most characters in the reason for cancelling or correcting a receipt.
pub const MAX_REASON_CHARS: usize = 200;

fn invalid<T>(field: &'static str, reason: &'static str) -> CoreResult<T> {
    Err(CoreError::InvalidField { field, reason })
}

/// Reads a receipt number typed as digits, for example `0001051`.
///
/// # Errors
/// [`CoreError::InvalidField`] naming `field`.
pub fn parse_receipt_number(field: &'static str, text: &str) -> CoreResult<i64> {
    let text = text.trim();
    if text.is_empty() {
        return invalid(field, "it is required");
    }
    if !text.bytes().all(|b| b.is_ascii_digit()) {
        return invalid(field, "use digits only");
    }
    if text.len() > MAX_NUMBER_DIGITS {
        return invalid(field, "use at most 9 digits");
    }
    match text.parse::<i64>() {
        Ok(number) if number > 0 => Ok(number),
        _ => invalid(field, "it must be 1 or more"),
    }
}

/// A receipt number as printed on the form: zero-padded to the booklet's
/// width, then the series letters, for example `0001051 A`.
pub fn format_receipt_number(number: i64, width: u32, series: &str) -> String {
    let width = usize::try_from(width).unwrap_or(0);
    if series.is_empty() {
        format!("{number:0width$}")
    } else {
        format!("{number:0width$} {series}")
    }
}

// ----- Booklets ----------------------------------------------------------------

/// A booklet as typed in the form.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BookletDetails {
    /// The series letters printed with the number, or empty.
    pub series: String,
    /// The first number in the booklet, as printed.
    pub first: String,
    /// The last number in the booklet, as printed.
    pub last: String,
    /// The next unused number, or empty for a new booklet.
    pub next: String,
    /// The date the booklet was received, `YYYY-MM-DD`.
    pub received_on: String,
}

/// A checked booklet, ready to save.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidBooklet {
    /// The series in capitals, or empty.
    pub series: String,
    /// Digits in the printed number.
    pub width: u32,
    /// The first number.
    pub first: i64,
    /// The first number the app records. Earlier ones were used before.
    pub start: i64,
    /// The last number.
    pub last: i64,
    /// The date received.
    pub received_on: NaiveDate,
}

impl BookletDetails {
    /// Checks every field. `today` is the Philippine date.
    ///
    /// # Errors
    /// [`CoreError::InvalidField`] for the first field that fails, or
    /// [`CoreError::InvalidDate`].
    pub fn validated(&self, today: NaiveDate) -> CoreResult<ValidBooklet> {
        let series = self.series.trim().to_ascii_uppercase();
        if series.chars().count() > MAX_SERIES_CHARS {
            return invalid("series", "use at most 5 characters");
        }
        if !series.bytes().all(|b| b.is_ascii_alphanumeric()) {
            return invalid("series", "use only letters and digits");
        }
        let first = parse_receipt_number("first number", &self.first)?;
        let last = parse_receipt_number("last number", &self.last)?;
        let width = u32::try_from(self.first.trim().len()).unwrap_or(0);
        // `0000051` to `100` would print differently from what was typed.
        if format_receipt_number(last, width, "") != self.last.trim() {
            return invalid(
                "last number",
                "type it with the same number of digits as the first number",
            );
        }
        if last < first {
            return invalid("last number", "it is before the first number");
        }
        if last - first >= MAX_BOOKLET_RECEIPTS {
            return invalid("last number", "a booklet can hold at most 1,000 receipts");
        }
        let start = if self.next.trim().is_empty() {
            first
        } else {
            parse_receipt_number("next unused number", &self.next)?
        };
        if !(first..=last).contains(&start) {
            return invalid("next unused number", "it is not in the booklet");
        }
        let received_on = parse_iso_date(self.received_on.trim())?;
        if received_on > today {
            return invalid("date received", "it is in the future");
        }
        Ok(ValidBooklet {
            series,
            width,
            first,
            start,
            last,
            received_on,
        })
    }
}

/// Which numbers of a booklet are used, missing and still to come.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BookletNumbers {
    /// The next number in sequence, or `None` once the last is used.
    pub next: Option<i64>,
    /// Numbers that were skipped: lower than a used one, with no record.
    pub missing: Vec<i64>,
    /// How many numbers have no record yet, skipped ones included.
    pub remaining: i64,
}

impl BookletNumbers {
    /// Works it out for a booklet recorded from `start` to `last`.
    pub fn new(start: i64, last: i64, used: &BTreeSet<i64>) -> Self {
        let next = used.last().map_or(start, |highest| highest + 1);
        let missing: Vec<i64> = (start..next)
            .filter(|number| !used.contains(number))
            .collect();
        let recorded = i64::try_from(used.len()).unwrap_or(i64::MAX);
        Self {
            next: (next <= last).then_some(next),
            missing,
            remaining: last.saturating_sub(start) + 1 - recorded,
        }
    }

    /// The numbers that recording `number` would newly skip.
    pub fn skipped_by(&self, number: i64) -> Vec<i64> {
        self.next
            .map_or_else(Vec::new, |next| (next..number).collect())
    }
}

/// A list of receipt numbers for people to read, with runs shortened:
/// `0051, 0053 to 0055`.
pub fn describe_numbers(numbers: &[i64], width: u32, series: &str) -> String {
    let mut runs: Vec<(i64, i64)> = Vec::new();
    for &number in numbers {
        match runs.last_mut() {
            Some((_, end)) if *end + 1 == number => *end = number,
            _ => runs.push((number, number)),
        }
    }
    let show = |number| format_receipt_number(number, width, series);
    runs.into_iter()
        .map(|(from, to)| {
            if from == to {
                show(from)
            } else {
                format!("{} to {}", show(from), show(to))
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}

// ----- Receipts ----------------------------------------------------------------

/// How a collection was paid.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Payment {
    /// In cash.
    Cash,
    /// By check.
    Check {
        /// The bank it is drawn on.
        bank: String,
        /// The check number.
        number: String,
        /// The date on the check.
        date: NaiveDate,
    },
}

impl Payment {
    /// The stored value.
    pub const fn key(&self) -> &'static str {
        match self {
            Payment::Cash => "cash",
            Payment::Check { .. } => "check",
        }
    }

    /// For people to read, for example
    /// `Check 000123, Sample Bank, 2027-03-01`.
    pub fn label(&self) -> String {
        match self {
            Payment::Cash => "Cash".to_owned(),
            Payment::Check { bank, number, date } => {
                format!("Check {number}, {bank}, {}", format_iso_date(*date))
            }
        }
    }
}

/// One line of a receipt as typed.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ReceiptLineDetails {
    /// The income account's id.
    pub account_id: i64,
    /// The fund's id.
    pub fund_id: i64,
    /// The amount as typed.
    pub amount: String,
}

/// A receipt as typed in the form.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ReceiptDetails {
    /// The booklet's id.
    pub booklet_id: i64,
    /// The number, digits only.
    pub number: String,
    /// The date on the receipt, `YYYY-MM-DD`.
    pub date: String,
    /// Who paid.
    pub payor: String,
    /// `cash` or `check`.
    pub payment_mode: String,
    /// The check's bank; ignored for cash.
    pub check_bank: String,
    /// The check's number; ignored for cash.
    pub check_number: String,
    /// The check's date; ignored for cash.
    pub check_date: String,
    /// What was collected.
    pub lines: Vec<ReceiptLineDetails>,
}

/// One checked line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReceiptLine {
    /// The income account's id.
    pub account_id: i64,
    /// The fund's id.
    pub fund_id: i64,
    /// The amount, above zero.
    pub amount: Money,
}

/// A checked receipt. Its total is always the sum of its lines.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidReceipt {
    /// The booklet's id.
    pub booklet_id: i64,
    /// The number.
    pub number: i64,
    /// The date on the receipt.
    pub date: NaiveDate,
    /// Who paid, trimmed.
    pub payor: String,
    /// How it was paid.
    pub payment: Payment,
    /// 1 to 10 lines.
    pub lines: Vec<ReceiptLine>,
    /// The sum of the lines.
    pub total: Money,
}

impl ReceiptDetails {
    /// Checks every field and adds up the lines. `today` is the Philippine
    /// date.
    ///
    /// # Errors
    /// [`CoreError::InvalidField`], [`CoreError::InvalidDate`],
    /// [`CoreError::InvalidAmount`] or [`CoreError::AmountOverflow`] for
    /// the first thing that fails.
    pub fn validated(&self, today: NaiveDate) -> CoreResult<ValidReceipt> {
        let number = parse_receipt_number("receipt number", &self.number)?;
        let date = receipt_date(&self.date, today)?;
        let payor = name_field("payor", &self.payor, MAX_PAYOR_CHARS)?;
        let payment = match self.payment_mode.trim() {
            "cash" => Payment::Cash,
            "check" => self.check(date)?,
            _ => return invalid("payment", "choose cash or check"),
        };
        let (lines, total) = collection_lines(&self.lines)?;
        Ok(ValidReceipt {
            booklet_id: self.booklet_id,
            number,
            date,
            payor,
            payment,
            lines,
            total,
        })
    }

    fn check(&self, receipt_date: NaiveDate) -> CoreResult<Payment> {
        let bank = name_field("check's bank", &self.check_bank, MAX_PAYOR_CHARS)?;
        let number = self.check_number.trim();
        if number.is_empty() {
            return invalid("check number", "it is required");
        }
        if number.chars().count() > MAX_CHECK_NUMBER_CHARS {
            return invalid("check number", "use at most 20 characters");
        }
        if !number
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        {
            return invalid("check number", "use only letters, digits and -");
        }
        let Ok(date) = parse_iso_date(self.check_date.trim()) else {
            return invalid("check date", "enter the date on the check");
        };
        if date > receipt_date {
            return invalid(
                "check date",
                "a post-dated check cannot be accepted; it is after the receipt's date",
            );
        }
        Ok(Payment::Check {
            bank,
            number: number.to_owned(),
            date,
        })
    }
}

/// Checks the lines of a receipt or a bank credit, 1 to
/// [`MAX_RECEIPT_LINES`], each above zero, and adds them up.
///
/// # Errors
/// [`CoreError::InvalidField`], [`CoreError::InvalidAmount`] or
/// [`CoreError::AmountOverflow`].
pub(crate) fn collection_lines(
    lines: &[ReceiptLineDetails],
) -> CoreResult<(Vec<ReceiptLine>, Money)> {
    if lines.is_empty() {
        return invalid("collection", "add at least one line");
    }
    if lines.len() > MAX_RECEIPT_LINES {
        return invalid("collection", "use at most 10 lines");
    }
    let mut checked = Vec::with_capacity(lines.len());
    for line in lines {
        let amount = Money::parse(&line.amount)?;
        if !amount.is_positive() {
            return Err(CoreError::InvalidAmount {
                reason: "it must be more than zero",
            });
        }
        checked.push(ReceiptLine {
            account_id: line.account_id,
            fund_id: line.fund_id,
            amount,
        });
    }
    let total = Money::checked_sum(checked.iter().map(|line| line.amount))?;
    Ok((checked, total))
}

/// Reads a receipt's date, which cannot be in the future.
///
/// # Errors
/// [`CoreError::InvalidDate`] or [`CoreError::InvalidField`].
pub fn receipt_date(text: &str, today: NaiveDate) -> CoreResult<NaiveDate> {
    let date = parse_iso_date(text.trim())?;
    if date > today {
        return invalid("receipt date", "it is in the future");
    }
    Ok(date)
}

/// Checks the reason for cancelling or correcting a receipt.
///
/// # Errors
/// [`CoreError::InvalidField`].
pub fn status_reason(text: &str) -> CoreResult<String> {
    let text = text.trim();
    if text.is_empty() {
        return invalid("reason", "it is required");
    }
    if text.chars().count() > MAX_REASON_CHARS {
        return invalid("reason", "use at most 200 characters");
    }
    if text.chars().any(char::is_control) {
        return invalid("reason", "it contains a control character");
    }
    Ok(text.to_owned())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    fn date(text: &str) -> NaiveDate {
        parse_iso_date(text).unwrap()
    }

    fn today() -> NaiveDate {
        date("2027-03-15")
    }

    fn booklet(series: &str, first: &str, last: &str, next: &str) -> CoreResult<ValidBooklet> {
        BookletDetails {
            series: series.into(),
            first: first.into(),
            last: last.into(),
            next: next.into(),
            received_on: "2027-03-01".into(),
        }
        .validated(today())
    }

    /// The field and reason of a refusal.
    fn refusal<T: std::fmt::Debug>(result: CoreResult<T>) -> (&'static str, &'static str) {
        match result.unwrap_err() {
            CoreError::InvalidField { field, reason } => (field, reason),
            CoreError::InvalidAmount { reason } => ("amount", reason),
            CoreError::InvalidDate => ("date", ""),
            CoreError::AmountOverflow => ("amount", "overflow"),
            _ => ("other", ""),
        }
    }

    #[test]
    fn numbers_keep_their_leading_zeros_and_series() {
        assert_eq!(parse_receipt_number("n", " 0001051 "), Ok(1051));
        assert_eq!(format_receipt_number(1051, 7, ""), "0001051");
        assert_eq!(format_receipt_number(1051, 7, "A"), "0001051 A");
        for bad in ["", "0", "000", "12a", "-5", "1 2", "1234567890", "₱5"] {
            assert!(parse_receipt_number("n", bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn a_booklet_is_checked() {
        let valid = booklet(" a ", "0000051", "0000100", "").unwrap();
        assert_eq!(
            (
                valid.series.as_str(),
                valid.width,
                valid.first,
                valid.start,
                valid.last
            ),
            ("A", 7, 51, 51, 100)
        );
        assert_eq!(booklet("", "51", "100", "73").unwrap().start, 73);
        // 951 to 1000 has no leading zeros, so the width may grow.
        assert!(booklet("", "951", "1000", "").is_ok());

        assert_eq!(
            refusal(booklet("", "0000051", "100", "")).0,
            "last number",
            "different digits"
        );
        assert_eq!(refusal(booklet("", "100", "051", "")).0, "last number");
        assert_eq!(refusal(booklet("", "1", "1001", "")).0, "last number");
        assert!(booklet("", "1", "1000", "").is_ok());
        for next in ["50", "101"] {
            assert_eq!(
                refusal(booklet("", "051", "100", next)).0,
                "next unused number"
            );
        }
        assert_eq!(refusal(booklet("A-1", "1", "50", "")).0, "series");
        assert_eq!(refusal(booklet("ABCDEF", "1", "50", "")).0, "series");
        let future = BookletDetails {
            first: "1".into(),
            last: "50".into(),
            received_on: "2027-03-16".into(),
            ..BookletDetails::default()
        };
        assert_eq!(refusal(future.validated(today())).0, "date received");
    }

    #[test]
    fn the_next_missing_and_remaining_numbers() {
        let numbers = |used: &[i64]| BookletNumbers::new(51, 60, &used.iter().copied().collect());
        let new = numbers(&[]);
        assert_eq!((new.next, new.remaining), (Some(51), 10));
        assert!(new.missing.is_empty());
        assert!(new.skipped_by(51).is_empty());
        assert_eq!(new.skipped_by(53), [51, 52]);

        let gap = numbers(&[51, 53, 56]);
        assert_eq!((gap.next, gap.remaining), (Some(57), 7));
        assert_eq!(gap.missing, [52, 54, 55]);
        // Filling a gap skips nothing new.
        assert!(gap.skipped_by(52).is_empty());
        assert_eq!(gap.skipped_by(59), [57, 58]);

        let full: Vec<i64> = (51..=60).collect();
        let full = numbers(&full);
        assert_eq!((full.next, full.remaining), (None, 0));
        let last_only = numbers(&[60]);
        assert_eq!((last_only.next, last_only.missing.len()), (None, 9));
    }

    #[test]
    fn number_lists_shorten_runs() {
        assert_eq!(describe_numbers(&[], 4, ""), "");
        assert_eq!(
            describe_numbers(&[51, 53, 54, 55, 60], 4, "A"),
            "0051 A, 0053 A to 0055 A, 0060 A"
        );
    }

    fn cash(amounts: &[&str]) -> ReceiptDetails {
        ReceiptDetails {
            booklet_id: 1,
            number: "0051".into(),
            date: "2027-03-10".into(),
            payor: " Synthetic Payor ".into(),
            payment_mode: "cash".into(),
            lines: amounts
                .iter()
                .map(|amount| ReceiptLineDetails {
                    account_id: 1,
                    fund_id: 1,
                    amount: (*amount).into(),
                })
                .collect(),
            ..ReceiptDetails::default()
        }
    }

    #[test]
    fn the_total_is_the_exact_sum_of_the_lines() {
        let receipt = cash(&["0.10", "0.20", "1,234.56"])
            .validated(today())
            .unwrap();
        assert_eq!(receipt.total, Money::from_centavos(123_486));
        assert_eq!(receipt.payor, "Synthetic Payor");
        assert_eq!(receipt.payment, Payment::Cash);
        assert_eq!(receipt.number, 51);
    }

    #[test]
    fn a_receipt_needs_one_to_ten_positive_lines() {
        assert_eq!(refusal(cash(&[]).validated(today())).0, "collection");
        assert_eq!(refusal(cash(&["1"; 11]).validated(today())).0, "collection");
        assert!(cash(&["1"; 10]).validated(today()).is_ok());
        for bad in ["0", "0.00", "-5", "", "1.005"] {
            assert_eq!(refusal(cash(&[bad]).validated(today())).0, "amount");
        }
        let huge = "92233720368547758.07";
        assert_eq!(
            refusal(cash(&[huge, "0.01"]).validated(today())),
            ("amount", "overflow")
        );
    }

    #[test]
    fn the_date_and_payor_are_checked() {
        let mut receipt = cash(&["1"]);
        receipt.date = "2027-03-16".into();
        assert_eq!(refusal(receipt.validated(today())).0, "receipt date");
        receipt.date = "2027-02-30".into();
        assert_eq!(refusal(receipt.validated(today())).0, "date");
        receipt.date = "2027-03-15".into();
        assert!(receipt.validated(today()).is_ok());
        receipt.payor = "  ".into();
        assert_eq!(refusal(receipt.validated(today())).0, "payor");
        receipt.payor = "x".into();
        receipt.payment_mode = "gcash".into();
        assert_eq!(refusal(receipt.validated(today())).0, "payment");
    }

    #[test]
    fn a_check_needs_its_bank_number_and_a_date_that_is_not_later() {
        let check = |bank: &str, number: &str, on: &str| {
            let mut receipt = cash(&["500"]);
            receipt.payment_mode = "check".into();
            receipt.check_bank = bank.into();
            receipt.check_number = number.into();
            receipt.check_date = on.into();
            receipt.validated(today())
        };
        let valid = check("Sample Bank", "000123", "2027-03-10").unwrap();
        assert_eq!(
            valid.payment.label(),
            "Check 000123, Sample Bank, 2027-03-10"
        );
        assert_eq!(valid.payment.key(), "check");
        assert_eq!(refusal(check("", "1", "2027-03-10")).0, "check's bank");
        assert_eq!(refusal(check("B", "", "2027-03-10")).0, "check number");
        assert_eq!(refusal(check("B", "1 2", "2027-03-10")).0, "check number");
        assert_eq!(refusal(check("B", "1", "")).0, "check date");
        assert_eq!(refusal(check("B", "1", "2027-03-11")).0, "check date");
    }

    #[test]
    fn a_reason_is_required() {
        assert_eq!(status_reason("  Torn form "), Ok("Torn form".to_owned()));
        assert!(status_reason(" ").is_err());
        assert!(status_reason(&"x".repeat(201)).is_err());
        assert!(status_reason("a\nb").is_err());
    }
}
