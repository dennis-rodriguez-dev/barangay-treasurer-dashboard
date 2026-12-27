//! Bank accounts, opening balances and deposits (M3-01 to M3-03, decision
//! 0017).
//!
//! These rules check what was typed. What depends on stored records (what is
//! still undeposited, the start month, closed months) is checked by the
//! storage services.

use std::collections::BTreeSet;

use chrono::NaiveDate;

use crate::dates::parse_iso_date;
use crate::error::{CoreError, CoreResult};
use crate::money::Money;

/// The most lines of undeposited money the opening balances can hold.
pub const MAX_OPENING_LINES: usize = 50;

/// The longest name, branch or description.
pub(crate) const MAX_TEXT_CHARS: usize = 100;

/// The longest account number or slip reference.
pub(crate) const MAX_NUMBER_CHARS: usize = 40;

fn invalid<T>(field: &'static str, reason: &'static str) -> CoreResult<T> {
    Err(CoreError::InvalidField { field, reason })
}

/// Trims `text` and refuses control characters and more than `max`
/// characters. Empty is allowed.
pub(crate) fn clean(field: &'static str, text: &str, max: usize) -> CoreResult<String> {
    let text = text.trim();
    if text.chars().any(char::is_control) {
        return invalid(field, "it contains a control character");
    }
    if text.chars().count() > max {
        return invalid(
            field,
            if max == MAX_NUMBER_CHARS {
                "use at most 40 characters"
            } else {
                "use at most 100 characters"
            },
        );
    }
    Ok(text.to_owned())
}

/// As [`clean`], but refuses empty text.
pub(crate) fn required(field: &'static str, text: &str, max: usize) -> CoreResult<String> {
    let text = clean(field, text, max)?;
    if text.is_empty() {
        return invalid(field, "it is required");
    }
    Ok(text)
}

/// Whether money is cash or checks. A bank gives a slip for each.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum MoneyForm {
    /// Notes and coins.
    Cash,
    /// Checks.
    Check,
}

impl MoneyForm {
    /// The stored key.
    pub const fn key(self) -> &'static str {
        match self {
            MoneyForm::Cash => "cash",
            MoneyForm::Check => "check",
        }
    }

    /// The word shown to people.
    pub const fn label(self) -> &'static str {
        match self {
            MoneyForm::Cash => "Cash",
            MoneyForm::Check => "Checks",
        }
    }

    /// Reads the stored key.
    ///
    /// # Errors
    /// [`CoreError::InvalidField`] for anything else.
    pub fn from_key(key: &str) -> CoreResult<Self> {
        match key {
            "cash" => Ok(MoneyForm::Cash),
            "check" => Ok(MoneyForm::Check),
            _ => invalid("kind of money", "choose cash or checks"),
        }
    }
}

// ----- Bank accounts -----------------------------------------------------------

/// A bank account as typed, and once [`validated`](Self::validated), as
/// stored.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BankAccountDetails {
    /// The bank.
    pub bank_name: String,
    /// The branch, or empty.
    pub branch: String,
    /// The name on the account.
    pub account_name: String,
    /// The account number, in capitals.
    pub account_number: String,
}

impl BankAccountDetails {
    /// The details trimmed and checked.
    ///
    /// # Errors
    /// [`CoreError::InvalidField`] naming the field.
    pub fn validated(&self) -> CoreResult<Self> {
        let account_number =
            required("account number", &self.account_number, MAX_NUMBER_CHARS)?.to_uppercase();
        if !account_number
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-')
        {
            return invalid("account number", "use only letters, digits and -");
        }
        if account_key(&account_number).is_empty() {
            return invalid("account number", "it has no digits");
        }
        Ok(Self {
            bank_name: required("bank", &self.bank_name, MAX_TEXT_CHARS)?,
            branch: clean("branch", &self.branch, MAX_TEXT_CHARS)?,
            account_name: required("account name", &self.account_name, MAX_TEXT_CHARS)?,
            account_number,
        })
    }
}

/// An account number without its dashes, to find the same number typed in
/// two ways.
pub fn account_key(account_number: &str) -> String {
    account_number.replace('-', "")
}

// ----- Opening balances --------------------------------------------------------

/// One line of undeposited money on hand at the start, as typed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OpeningLineDetails {
    /// What it is, for example `RCD 2026-12-0014`.
    pub description: String,
    /// `cash` or `check`.
    pub form: String,
    /// The amount.
    pub amount: String,
}

/// A checked opening line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpeningLine {
    /// What it is.
    pub description: String,
    /// Cash or checks.
    pub form: MoneyForm,
    /// The amount, above zero.
    pub amount: Money,
}

/// Checks the lines of undeposited money. No line at all means nothing was
/// on hand.
///
/// # Errors
/// [`CoreError::InvalidField`] or [`CoreError::InvalidAmount`].
pub fn opening_lines(lines: &[OpeningLineDetails]) -> CoreResult<Vec<OpeningLine>> {
    if lines.len() > MAX_OPENING_LINES {
        return invalid("money on hand", "use at most 50 lines");
    }
    lines
        .iter()
        .map(|line| {
            let amount = Money::parse(&line.amount)?;
            if !amount.is_positive() {
                return invalid("money on hand", "each amount must be more than zero");
            }
            Ok(OpeningLine {
                description: required("description", &line.description, MAX_TEXT_CHARS)?,
                form: MoneyForm::from_key(&line.form)?,
                amount,
            })
        })
        .collect()
}

/// Reads a bank account's opening balance. Zero is allowed.
///
/// # Errors
/// [`CoreError::InvalidAmount`], or [`CoreError::InvalidField`] below zero.
pub fn opening_balance(text: &str) -> CoreResult<Money> {
    let amount = Money::parse(text)?;
    if amount.is_negative() {
        return invalid("bank balance", "it cannot be below zero");
    }
    Ok(amount)
}

// ----- Deposits ----------------------------------------------------------------

/// Money that can be deposited. It is always deposited whole.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum DepositSource {
    /// The cash or the checks of one RCD.
    Rcd {
        /// The RCD's id.
        id: i64,
        /// Which part.
        form: MoneyForm,
    },
    /// One line of the money on hand at the start.
    Opening {
        /// The line's id.
        id: i64,
    },
}

impl DepositSource {
    /// The key the screen sends back when it is ticked, for example
    /// `rcd-12-cash` or `opening-3`.
    pub fn key(self) -> String {
        match self {
            DepositSource::Rcd { id, form } => format!("rcd-{id}-{}", form.key()),
            DepositSource::Opening { id } => format!("opening-{id}"),
        }
    }

    /// Reads a [`key`](Self::key).
    ///
    /// # Errors
    /// [`CoreError::InvalidField`] for anything else.
    pub fn from_key(key: &str) -> CoreResult<Self> {
        let mut parts = key.split('-');
        let kind = parts.next();
        let id = parts.next().and_then(|id| id.parse().ok());
        match (kind, id, parts.next(), parts.next()) {
            (Some("rcd"), Some(id), Some(form), None) => Ok(DepositSource::Rcd {
                id,
                form: MoneyForm::from_key(form)?,
            }),
            (Some("opening"), Some(id), None, None) => Ok(DepositSource::Opening { id }),
            _ => invalid("deposit", "something ticked is not a collection"),
        }
    }
}

/// A deposit as typed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DepositDetails {
    /// The date on the slip, `YYYY-MM-DD`.
    pub date: String,
    /// The bank account.
    pub bank_account_id: i64,
    /// The slip's reference.
    pub reference: String,
    /// What was ticked.
    pub sources: Vec<DepositSource>,
}

/// A deposit whose own fields are valid.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidDeposit {
    /// The date.
    pub date: NaiveDate,
    /// The bank account.
    pub bank_account_id: i64,
    /// The slip's reference.
    pub reference: String,
    /// What it covers, each once.
    pub sources: BTreeSet<DepositSource>,
}

impl DepositDetails {
    /// Checks everything that needs no stored record.
    ///
    /// # Errors
    /// [`CoreError::InvalidDate`] or [`CoreError::InvalidField`].
    pub fn validated(&self, today: NaiveDate) -> CoreResult<ValidDeposit> {
        let date = parse_iso_date(self.date.trim())?;
        if date > today {
            return invalid("deposit date", "it is in the future");
        }
        let reference = required("deposit slip reference", &self.reference, MAX_NUMBER_CHARS)?;
        let sources: BTreeSet<_> = self.sources.iter().copied().collect();
        if sources.is_empty() {
            return invalid("deposit", "tick at least one collection");
        }
        if sources.len() != self.sources.len() {
            return invalid("deposit", "the same collection is ticked twice");
        }
        Ok(ValidDeposit {
            date,
            bank_account_id: self.bank_account_id,
            reference,
            sources,
        })
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    fn reason<T: std::fmt::Debug>(result: CoreResult<T>) -> String {
        result.unwrap_err().to_string()
    }

    fn account() -> BankAccountDetails {
        BankAccountDetails {
            bank_name: "  Synthetic Bank ".into(),
            branch: String::new(),
            account_name: "Barangay Synthetic".into(),
            account_number: "00-12ab-3".into(),
        }
    }

    #[test]
    fn a_bank_account_is_trimmed_and_its_number_is_in_capitals() {
        let valid = account().validated().unwrap();
        assert_eq!(valid.bank_name, "Synthetic Bank");
        assert_eq!(valid.account_number, "00-12AB-3");
        assert_eq!(account_key(&valid.account_number), "0012AB3");
        // Checking twice changes nothing.
        assert_eq!(valid.validated().unwrap(), valid);
    }

    #[test]
    fn a_bank_account_needs_a_bank_a_name_and_a_number() {
        type Change = fn(&mut BankAccountDetails);
        let cases: [(Change, &str); 7] = [
            (|a| a.bank_name = " ".into(), "The bank is not valid"),
            (|a| a.account_name.clear(), "The account name is not valid"),
            (|a| a.account_number.clear(), "it is required"),
            (|a| a.account_number = "12 34".into(), "only letters"),
            (|a| a.account_number = "--".into(), "no digits"),
            (|a| a.branch = "x".repeat(101), "at most 100"),
            (|a| a.bank_name = "A\u{7}B".into(), "control character"),
        ];
        for (change, expected) in cases {
            let mut details = account();
            change(&mut details);
            let message = reason(details.validated());
            assert!(message.contains(expected), "{message}");
        }
    }

    #[test]
    fn opening_amounts_are_exact_and_only_a_bank_balance_can_be_zero() {
        let line = |amount: &str| OpeningLineDetails {
            description: "RCD 12".into(),
            form: "cash".into(),
            amount: amount.into(),
        };
        let lines = opening_lines(&[line("1,000.05")]).unwrap();
        assert_eq!(lines[0].amount, Money::from_centavos(100_005));
        assert!(opening_lines(&[]).unwrap().is_empty());
        for bad in ["0", "-1", "", "1.005"] {
            assert!(opening_lines(&[line(bad)]).is_err(), "{bad}");
        }
        assert!(opening_lines(&vec![line("1"); MAX_OPENING_LINES]).is_ok());
        assert!(opening_lines(&vec![line("1"); MAX_OPENING_LINES + 1]).is_err());

        assert_eq!(opening_balance("0").unwrap(), Money::from_centavos(0));
        assert!(opening_balance("-0.01").is_err());
        assert!(opening_balance("").is_err());
    }

    #[test]
    fn a_deposit_needs_a_past_date_a_reference_and_each_source_once() {
        let today = NaiveDate::from_ymd_opt(2027, 3, 10).unwrap();
        let cash = DepositSource::Rcd {
            id: 1,
            form: MoneyForm::Cash,
        };
        let details = DepositDetails {
            date: "2027-03-10".into(),
            bank_account_id: 1,
            reference: " DS-1 ".into(),
            sources: vec![
                cash,
                DepositSource::Rcd {
                    id: 1,
                    form: MoneyForm::Check,
                },
                DepositSource::Opening { id: 1 },
            ],
        };
        let valid = details.validated(today).unwrap();
        assert_eq!((valid.reference.as_str(), valid.sources.len()), ("DS-1", 3));

        type Change = fn(&mut DepositDetails);
        let cases: [(Change, &str); 5] = [
            (|d| d.date = "2027-03-11".into(), "in the future"),
            (|d| d.date = "10 March".into(), "not a valid date"),
            (|d| d.reference = " ".into(), "it is required"),
            (|d| d.sources.clear(), "at least one"),
            (|d| d.sources.push(d.sources[0]), "twice"),
        ];
        for (change, expected) in cases {
            let mut bad = details.clone();
            change(&mut bad);
            let message = reason(bad.validated(today));
            assert!(message.contains(expected), "{message}");
        }
    }

    #[test]
    fn money_forms_round_trip() {
        for form in [MoneyForm::Cash, MoneyForm::Check] {
            assert_eq!(MoneyForm::from_key(form.key()).unwrap(), form);
        }
        assert!(MoneyForm::from_key("gcash").is_err());
    }

    #[test]
    fn source_keys_round_trip_and_anything_else_is_refused() {
        for (source, key) in [
            (
                DepositSource::Rcd {
                    id: 12,
                    form: MoneyForm::Cash,
                },
                "rcd-12-cash",
            ),
            (DepositSource::Opening { id: 3 }, "opening-3"),
        ] {
            assert_eq!(source.key(), key);
            assert_eq!(DepositSource::from_key(key).unwrap(), source);
        }
        for bad in [
            "",
            "rcd-1",
            "rcd-x-cash",
            "rcd-1-cash-2",
            "opening-1-cash",
            "or-1",
        ] {
            assert!(DepositSource::from_key(bad).is_err(), "{bad}");
        }
    }
}
