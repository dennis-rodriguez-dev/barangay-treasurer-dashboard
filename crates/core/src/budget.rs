//! Budgets: appropriations by fund and expense account (M5, decision 0020).
//!
//! These rules check what was typed. What depends on stored records (the
//! fiscal year, active accounts and funds, what is already posted) is
//! checked by the storage service.

use chrono::{Datelike, NaiveDate};

use crate::dates::parse_iso_date;
use crate::deposits::{MAX_NUMBER_CHARS, clean};
use crate::error::{CoreError, CoreResult};
use crate::money::Money;

/// Most items in one annual or supplemental budget.
pub const MAX_BUDGET_LINES: usize = 200;

fn invalid<T>(field: &'static str, reason: &'static str) -> CoreResult<T> {
    Err(CoreError::InvalidField { field, reason })
}

/// The expense classes a budget and its statement are grouped by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ExpenseClass {
    /// Personal Services.
    PersonalServices,
    /// Maintenance and Other Operating Expenses.
    Operating,
    /// Financial Expenses.
    Financial,
    /// Capital Outlay.
    CapitalOutlay,
}

impl ExpenseClass {
    /// Every class, in the order of the statement.
    pub const ALL: [ExpenseClass; 4] = [
        ExpenseClass::PersonalServices,
        ExpenseClass::Operating,
        ExpenseClass::Financial,
        ExpenseClass::CapitalOutlay,
    ];

    /// The stored key.
    pub const fn key(self) -> &'static str {
        match self {
            ExpenseClass::PersonalServices => "ps",
            ExpenseClass::Operating => "mooe",
            ExpenseClass::Financial => "fe",
            ExpenseClass::CapitalOutlay => "co",
        }
    }

    /// The name shown to people.
    pub const fn label(self) -> &'static str {
        match self {
            ExpenseClass::PersonalServices => "Personal Services",
            ExpenseClass::Operating => "Maintenance and Other Operating Expenses",
            ExpenseClass::Financial => "Financial Expenses",
            ExpenseClass::CapitalOutlay => "Capital Outlay",
        }
    }

    /// Reads the stored key.
    ///
    /// # Errors
    /// [`CoreError::InvalidField`] for anything else.
    pub fn from_key(key: &str) -> CoreResult<Self> {
        ExpenseClass::ALL
            .into_iter()
            .find(|class| class.key() == key)
            .map_or_else(|| invalid("expense class", "choose one from the list"), Ok)
    }
}

/// Where the money of a supplemental budget comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FundingSource {
    /// A source of revenue the annual budget did not have.
    NewRevenue,
    /// Collections above the estimate.
    ExcessCollections,
    /// Money another item no longer needs.
    Savings,
    /// Money taken from other items, as in a calamity.
    Realignment,
}

impl FundingSource {
    /// Every source, in the order of the list.
    pub const ALL: [FundingSource; 4] = [
        FundingSource::NewRevenue,
        FundingSource::ExcessCollections,
        FundingSource::Savings,
        FundingSource::Realignment,
    ];

    /// The stored key.
    pub const fn key(self) -> &'static str {
        match self {
            FundingSource::NewRevenue => "new_revenue",
            FundingSource::ExcessCollections => "excess_collections",
            FundingSource::Savings => "savings",
            FundingSource::Realignment => "realignment",
        }
    }

    /// The name shown to people.
    pub const fn label(self) -> &'static str {
        match self {
            FundingSource::NewRevenue => "New revenue",
            FundingSource::ExcessCollections => "Collections above the estimate",
            FundingSource::Savings => "Savings",
            FundingSource::Realignment => "Realignment",
        }
    }

    /// Whether it only moves money between items, so that the total budget
    /// stays the same. The others only add.
    pub const fn moves_money(self) -> bool {
        matches!(self, FundingSource::Savings | FundingSource::Realignment)
    }

    /// Reads the stored key.
    ///
    /// # Errors
    /// [`CoreError::InvalidField`] for anything else.
    pub fn from_key(key: &str) -> CoreResult<Self> {
        FundingSource::ALL
            .into_iter()
            .find(|source| source.key() == key)
            .map_or_else(
                || invalid("source of funds", "choose one from the list"),
                Ok,
            )
    }
}

/// The first date on which a budget item would be below zero, if any.
///
/// `annual` is what the annual budget gives it, and `changes` are the
/// ordinance date (`YYYY-MM-DD`) and amount of each supplemental change.
/// Changes of the same date count together.
///
/// # Errors
/// [`CoreError::AmountOverflow`] if a sum is too large.
pub fn first_date_below_zero(
    annual: Money,
    mut changes: Vec<(String, Money)>,
) -> CoreResult<Option<String>> {
    changes.sort_by(|a, b| a.0.cmp(&b.0));
    let mut amount = annual;
    for (index, (date, change)) in changes.iter().enumerate() {
        amount = amount.checked_add(*change)?;
        let is_last_of_date = changes.get(index + 1).is_none_or(|(next, _)| next != date);
        if is_last_of_date && amount.is_negative() {
            return Ok(Some(date.clone()));
        }
    }
    Ok(None)
}

/// One budget item as typed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BudgetItemDetails {
    /// The fund's id.
    pub fund_id: i64,
    /// The expense account's id.
    pub account_id: i64,
    /// The key of its [`ExpenseClass`].
    pub expense_class: String,
    /// The amount as typed, without a sign.
    pub amount: String,
    /// Whether a supplemental budget takes the amount out of the item.
    pub reduces: bool,
}

/// A checked budget item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BudgetItem {
    /// The fund's id.
    pub fund_id: i64,
    /// The expense account's id.
    pub account_id: i64,
    /// Its class.
    pub class: ExpenseClass,
    /// The amount: below zero if it is taken out of the item, never zero.
    pub amount: Money,
}

impl BudgetItemDetails {
    /// Checks everything that needs no stored record.
    ///
    /// # Errors
    /// [`CoreError::InvalidField`] or [`CoreError::InvalidAmount`].
    pub fn validated(&self) -> CoreResult<BudgetItem> {
        if self.account_id == 0 {
            return invalid("account", "choose an expense account");
        }
        if self.fund_id == 0 {
            return invalid("fund", "choose a fund");
        }
        let class = ExpenseClass::from_key(&self.expense_class)?;
        let amount = Money::parse(&self.amount)?;
        if !amount.is_positive() {
            return Err(CoreError::InvalidAmount {
                reason: "it must be more than zero",
            });
        }
        Ok(BudgetItem {
            fund_id: self.fund_id,
            account_id: self.account_id,
            class,
            amount: if self.reduces {
                amount.checked_neg()?
            } else {
                amount
            },
        })
    }
}

/// The ordinance that authorizes a budget.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Ordinance {
    /// Its number.
    pub number: String,
    /// The date it was passed, `YYYY-MM-DD`.
    pub date: String,
}

const DATE: &str = "ordinance date";

impl Ordinance {
    /// Checks a draft's ordinance: each part may still be empty.
    ///
    /// # Errors
    /// [`CoreError::InvalidField`] or [`CoreError::InvalidDate`].
    pub fn for_draft(&self) -> CoreResult<Ordinance> {
        let date = self.date.trim();
        if !date.is_empty() {
            parse_iso_date(date)?;
        }
        Ok(Ordinance {
            number: clean("ordinance number", &self.number, MAX_NUMBER_CHARS)?,
            date: date.to_owned(),
        })
    }

    /// Checks the ordinance of an annual budget for `year` before it is
    /// posted. It may have been passed in the year before.
    ///
    /// # Errors
    /// [`CoreError::InvalidField`] or [`CoreError::InvalidDate`].
    pub fn for_annual(&self, year: i32, today: NaiveDate) -> CoreResult<()> {
        let date = self.posted_date(today)?;
        if date.year() > year || date.year() < year - 1 {
            return invalid(DATE, "use a date in the budget's year or the year before");
        }
        Ok(())
    }

    /// Checks the ordinance of a supplemental budget for `year` before it is
    /// posted. It counts from its date, so that is in the same year.
    ///
    /// # Errors
    /// [`CoreError::InvalidField`] or [`CoreError::InvalidDate`].
    pub fn for_supplemental(&self, year: i32, today: NaiveDate) -> CoreResult<()> {
        if self.posted_date(today)?.year() != year {
            return invalid(DATE, "use a date in the budget's year");
        }
        Ok(())
    }

    /// What every posted budget needs: a number, and a date not in the future.
    fn posted_date(&self, today: NaiveDate) -> CoreResult<NaiveDate> {
        if self.number.is_empty() {
            return invalid("ordinance number", "it is required");
        }
        if self.date.is_empty() {
            return invalid(DATE, "it is required");
        }
        let date = parse_iso_date(&self.date)?;
        if date > today {
            return invalid(DATE, "it is in the future");
        }
        Ok(date)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::panic)]

    use super::*;

    #[test]
    fn classes_round_trip_and_others_are_refused() {
        for class in ExpenseClass::ALL {
            assert_eq!(ExpenseClass::from_key(class.key()).unwrap(), class);
            assert!(!class.label().is_empty());
        }
        for other in ["", "PS", "income"] {
            assert!(ExpenseClass::from_key(other).is_err(), "{other}");
        }
    }

    #[test]
    fn an_item_needs_an_account_a_fund_a_class_and_an_amount() {
        let details = BudgetItemDetails {
            fund_id: 1,
            account_id: 2,
            expense_class: "co".into(),
            amount: "200,000.05".into(),
            reduces: false,
        };
        let item = details.validated().unwrap();
        assert_eq!(item.amount, Money::from_centavos(20_000_005));
        assert_eq!(item.class, ExpenseClass::CapitalOutlay);
        let taken = BudgetItemDetails {
            reduces: true,
            ..details.clone()
        };
        assert_eq!(
            taken.validated().unwrap().amount,
            Money::from_centavos(-20_000_005)
        );

        type Change = fn(&mut BudgetItemDetails);
        let cases: [(Change, &str); 6] = [
            (|d| d.account_id = 0, "choose an expense account"),
            (|d| d.fund_id = 0, "choose a fund"),
            (|d| d.expense_class.clear(), "choose one"),
            (|d| d.amount = "0".into(), "more than zero"),
            (|d| d.amount = "-5".into(), "more than zero"),
            (|d| d.amount = "1.005".into(), "decimal"),
        ];
        for (change, expected) in cases {
            let mut bad = details.clone();
            change(&mut bad);
            let message = bad.validated().unwrap_err().to_string();
            assert!(message.contains(expected), "{message}");
        }
    }

    #[test]
    fn sources_round_trip_and_only_two_move_money() {
        for source in FundingSource::ALL {
            assert_eq!(FundingSource::from_key(source.key()).unwrap(), source);
        }
        assert!(FundingSource::from_key("").is_err());
        let moving = FundingSource::ALL.map(FundingSource::moves_money);
        assert_eq!(moving, [false, false, true, true]);
    }

    #[test]
    fn an_item_is_checked_on_every_date_in_order() {
        let check = |annual: i64, changes: &[(&str, i64)]| {
            let changes = changes
                .iter()
                .map(|(date, change)| ((*date).to_owned(), Money::from_centavos(*change)))
                .collect();
            first_date_below_zero(Money::from_centavos(annual), changes).unwrap()
        };
        assert_eq!(check(0, &[]), None);
        assert_eq!(check(100, &[("2027-05-01", -100)]), None);
        // It is enough in the end, but not in May.
        let late = [("2027-06-01", 50), ("2027-05-01", -101)];
        assert_eq!(check(100, &late), Some("2027-05-01".into()));
        // The same day counts together, whatever the order.
        let same_day = [("2027-05-01", -101), ("2027-05-01", 1)];
        assert_eq!(check(100, &same_day), None);
    }

    #[test]
    fn a_supplemental_ordinance_is_dated_inside_its_year() {
        let today = NaiveDate::from_ymd_opt(2027, 3, 10).unwrap();
        for (date, expected) in [
            ("2027-01-01", None),
            ("2027-03-10", None),
            ("2026-12-31", Some("in the budget's year")),
            ("2027-03-11", Some("in the future")),
            ("", Some("it is required")),
        ] {
            let ordinance = Ordinance {
                number: "1".into(),
                date: date.into(),
            };
            match (ordinance.for_supplemental(2027, today), expected) {
                (Ok(()), None) => {}
                (Err(error), Some(text)) => {
                    assert!(error.to_string().contains(text), "{error}");
                }
                other => panic!("{date}: {other:?}"),
            }
        }
    }

    #[test]
    fn a_draft_may_lack_its_ordinance_but_a_posted_budget_may_not() {
        let today = NaiveDate::from_ymd_opt(2027, 3, 10).unwrap();
        let ordinance = |number: &str, date: &str| Ordinance {
            number: number.into(),
            date: date.into(),
        };
        assert_eq!(
            ordinance(" ", " ").for_draft().unwrap(),
            Ordinance::default()
        );
        assert!(ordinance("1", "10 March").for_draft().is_err());
        assert!(ordinance(&"x".repeat(41), "").for_draft().is_err());

        for date in ["2026-01-01", "2026-10-15", "2027-03-10"] {
            ordinance("2026-05", date).for_annual(2027, today).unwrap();
        }
        for (number, date, expected) in [
            ("", "2026-10-15", "it is required"),
            ("1", "", "it is required"),
            ("1", "2027-03-11", "in the future"),
            ("1", "2025-12-31", "the year before"),
        ] {
            let error = ordinance(number, date).for_annual(2027, today).unwrap_err();
            assert!(error.to_string().contains(expected), "{error}");
        }
        // A budget of a past year.
        assert!(
            ordinance("1", "2027-01-01")
                .for_annual(2026, today)
                .is_err()
        );
    }
}
