//! The Report of Collections and Deposits (M2-05, decision 0016).
//!
//! An RCD reports every unreported official receipt from the oldest one up
//! to a chosen date, within one month. These rules work out its dates,
//! totals and booklet balances. What depends on stored records (which
//! receipts are unreported, missing numbers) is checked by the storage
//! service.

use std::collections::BTreeMap;

use chrono::{Datelike, NaiveDate};

use crate::dates::parse_iso_date;
use crate::error::{CoreError, CoreResult};
use crate::money::Money;

/// The last date an RCD starting on `oldest` can reach: the end of that
/// month, or `today` if that is earlier.
pub fn latest_rcd_date(oldest: NaiveDate, today: NaiveDate) -> NaiveDate {
    let next_month = if oldest.month() == 12 {
        NaiveDate::from_ymd_opt(oldest.year() + 1, 1, 1)
    } else {
        NaiveDate::from_ymd_opt(oldest.year(), oldest.month() + 1, 1)
    };
    next_month
        .and_then(|day| day.pred_opt())
        .map_or(today, |end| end.min(today))
}

/// Reads the "up to" date of an RCD that starts on `oldest`, the date of
/// the oldest unreported receipt.
///
/// # Errors
/// [`CoreError::InvalidDate`], or [`CoreError::InvalidField`] for a date in
/// the future, before `oldest` or in a later month.
pub fn rcd_up_to(text: &str, oldest: NaiveDate, today: NaiveDate) -> CoreResult<NaiveDate> {
    let refuse = |reason| {
        Err(CoreError::InvalidField {
            field: "\"up to\" date",
            reason,
        })
    };
    let to = parse_iso_date(text.trim())?;
    if to > today {
        return refuse("it is in the future");
    }
    if to < oldest {
        return refuse("no unreported receipt is dated on or before it");
    }
    if (to.year(), to.month()) != (oldest.year(), oldest.month()) {
        return refuse(
            "an RCD covers one month only. Report the month of the oldest unreported receipt first",
        );
    }
    Ok(to)
}

/// One line of a receipt, with the names in use when it is reported.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CollectedLine {
    /// The income account's code.
    pub account_code: String,
    /// Its title.
    pub account_title: String,
    /// The fund's code.
    pub fund_code: String,
    /// Its name.
    pub fund_name: String,
    /// The amount.
    pub amount: Money,
}

/// A receipt as an RCD counts it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Collection {
    /// Paid by check, otherwise in cash.
    pub by_check: bool,
    /// What was collected. Empty for a cancelled receipt, which counts as
    /// zero.
    pub lines: Vec<CollectedLine>,
}

impl Collection {
    /// What it counts for.
    ///
    /// # Errors
    /// [`CoreError::AmountOverflow`].
    pub fn amount(&self) -> CoreResult<Money> {
        Money::checked_sum(self.lines.iter().map(|line| line.amount))
    }

    /// What was collected, for example
    /// `Barangay Clearance Fees (GF); Business Clearance Fees (SK)`.
    pub fn nature(&self) -> String {
        if self.lines.is_empty() {
            return "Cancelled".to_owned();
        }
        let mut parts: Vec<String> = Vec::new();
        for line in &self.lines {
            let part = format!("{} ({})", line.account_title, line.fund_code);
            if !parts.contains(&part) {
                parts.push(part);
            }
        }
        parts.join("; ")
    }
}

/// A total for one fund or account.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodeTotal {
    /// The code.
    pub code: String,
    /// The name or title.
    pub name: String,
    /// The amount.
    pub amount: Money,
}

/// An RCD's totals. Each breakdown adds up to `total`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RcdTotals {
    /// Collected in cash.
    pub cash: Money,
    /// Collected by check.
    pub check: Money,
    /// Everything collected.
    pub total: Money,
    /// By fund, in code order.
    pub funds: Vec<CodeTotal>,
    /// By income account, in code order.
    pub accounts: Vec<CodeTotal>,
}

impl RcdTotals {
    /// Adds up the receipts.
    ///
    /// # Errors
    /// [`CoreError::AmountOverflow`].
    pub fn of<'a>(collections: impl IntoIterator<Item = &'a Collection>) -> CoreResult<Self> {
        let zero = Money::from_centavos(0);
        let (mut cash, mut check) = (zero, zero);
        let mut funds: BTreeMap<&str, (&str, Money)> = BTreeMap::new();
        let mut accounts: BTreeMap<&str, (&str, Money)> = BTreeMap::new();
        for collection in collections {
            let side = if collection.by_check {
                &mut check
            } else {
                &mut cash
            };
            *side = side.checked_add(collection.amount()?)?;
            for line in &collection.lines {
                let fund = funds
                    .entry(&line.fund_code)
                    .or_insert((&line.fund_name, zero));
                fund.1 = fund.1.checked_add(line.amount)?;
                let account = accounts
                    .entry(&line.account_code)
                    .or_insert((&line.account_title, zero));
                account.1 = account.1.checked_add(line.amount)?;
            }
        }
        let list = |totals: BTreeMap<&str, (&str, Money)>| {
            totals
                .into_iter()
                .map(|(code, (name, amount))| CodeTotal {
                    code: code.to_owned(),
                    name: name.to_owned(),
                    amount,
                })
                .collect()
        };
        Ok(Self {
            cash,
            check,
            total: cash.checked_add(check)?,
            funds: list(funds),
            accounts: list(accounts),
        })
    }
}

/// First and last receipt number of a run.
pub type NumberRange = (i64, i64);

/// Accountability for one booklet in an RCD. Receipts are issued in
/// sequence with none missing, so each part is one run of numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BookletBalance {
    /// The first number not reported before.
    pub start: i64,
    /// The booklet's last number.
    pub last: i64,
    /// Received in this RCD, rather than on hand before it.
    pub is_received: bool,
    /// The last number issued in this RCD, if any.
    pub issued_last: Option<i64>,
}

impl BookletBalance {
    /// On hand before this RCD.
    pub fn beginning(&self) -> Option<NumberRange> {
        (!self.is_received).then_some((self.start, self.last))
    }

    /// Received in this RCD.
    pub fn received(&self) -> Option<NumberRange> {
        self.is_received.then_some((self.start, self.last))
    }

    /// Issued in this RCD, cancelled receipts included.
    pub fn issued(&self) -> Option<NumberRange> {
        self.issued_last.map(|last| (self.start, last))
    }

    /// Left at the end.
    pub fn ending(&self) -> Option<NumberRange> {
        let from = self.issued_last.map_or(self.start, |last| last + 1);
        (from <= self.last).then_some((from, self.last))
    }
}

/// How many numbers a run holds.
pub fn range_count(range: Option<NumberRange>) -> i64 {
    range.map_or(0, |(from, to)| to - from + 1)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    fn day(text: &str) -> NaiveDate {
        parse_iso_date(text).unwrap()
    }

    fn line(account: &str, fund: &str, centavos: i64) -> CollectedLine {
        CollectedLine {
            account_code: account.into(),
            account_title: format!("Title {account}"),
            fund_code: fund.into(),
            fund_name: format!("Name {fund}"),
            amount: Money::from_centavos(centavos),
        }
    }

    #[test]
    fn dates_stay_in_the_month_of_the_oldest_receipt() {
        let (oldest, today) = (day("2027-02-10"), day("2027-03-05"));
        assert_eq!(latest_rcd_date(oldest, today), day("2027-02-28"));
        assert_eq!(latest_rcd_date(today, today), today);
        assert_eq!(
            latest_rcd_date(day("2027-12-05"), day("2028-01-09")),
            day("2027-12-31")
        );
        assert_eq!(rcd_up_to(" 2027-02-10 ", oldest, today).unwrap(), oldest);
        assert!(rcd_up_to("2027-02-28", oldest, today).is_ok());
        for (text, reason) in [
            ("2027-02-09", "no unreported receipt"),
            ("2027-03-01", "one month only"),
            ("2027-03-06", "future"),
        ] {
            let error = rcd_up_to(text, oldest, today).unwrap_err().to_string();
            assert!(error.contains(reason), "{text}: {error}");
        }
        assert!(rcd_up_to("", oldest, today).is_err());
        // The same month of another year is another month.
        assert!(rcd_up_to("2027-02-10", day("2026-02-10"), today).is_err());
    }

    #[test]
    fn totals_split_by_payment_fund_and_account() {
        let receipts = [
            Collection {
                by_check: false,
                lines: vec![line("4-02", "GF", 10_010), line("4-01", "SK", 20)],
            },
            Collection {
                by_check: true,
                lines: vec![line("4-02", "GF", 5)],
            },
            Collection {
                by_check: false,
                lines: vec![],
            },
        ];
        let totals = RcdTotals::of(&receipts).unwrap();
        assert_eq!(totals.cash.centavos(), 10_030);
        assert_eq!(totals.check.centavos(), 5);
        assert_eq!(totals.total.centavos(), 10_035);
        let pairs = |list: &[CodeTotal]| -> Vec<(String, i64)> {
            list.iter()
                .map(|t| (t.code.clone(), t.amount.centavos()))
                .collect()
        };
        assert_eq!(
            pairs(&totals.funds),
            [("GF".into(), 10_015), ("SK".into(), 20)]
        );
        assert_eq!(
            pairs(&totals.accounts),
            [("4-01".into(), 20), ("4-02".into(), 10_015)]
        );
        assert_eq!(totals.funds[0].name, "Name GF");
        assert_eq!(receipts[0].nature(), "Title 4-02 (GF); Title 4-01 (SK)");
        assert_eq!(receipts[2].nature(), "Cancelled");
        assert_eq!(receipts[2].amount().unwrap().centavos(), 0);
    }

    #[test]
    fn a_total_too_large_is_refused_not_wrapped() {
        let big = Collection {
            by_check: false,
            lines: vec![line("4", "GF", i64::MAX)],
        };
        assert!(matches!(
            RcdTotals::of([&big, &big]),
            Err(CoreError::AmountOverflow)
        ));
    }

    #[test]
    fn booklet_balances_always_add_up() {
        for (is_received, issued_last, ending) in [
            (false, None, Some((51, 60))),
            (false, Some(55), Some((56, 60))),
            (true, Some(51), Some((52, 60))),
            (true, Some(60), None),
        ] {
            let balance = BookletBalance {
                start: 51,
                last: 60,
                is_received,
                issued_last,
            };
            assert_eq!(balance.ending(), ending);
            assert_eq!(balance.beginning().is_some(), !is_received);
            assert_eq!(balance.received().is_some(), is_received);
            assert_eq!(
                range_count(balance.beginning()) + range_count(balance.received()),
                range_count(balance.issued()) + range_count(balance.ending())
            );
        }
    }
}
