//! Suppliers and disbursement vouchers (M6, decision 0021).
//!
//! These rules check what was typed, and work out how much of a budget item
//! can still be obligated. What depends on stored records (the budget, open
//! months, used check numbers) is checked by the storage services.

use std::collections::BTreeSet;

use chrono::NaiveDate;

use crate::dates::parse_iso_date;
use crate::error::{CoreError, CoreResult};
use crate::money::Money;

/// Most budget items one voucher is charged to.
pub const MAX_VOUCHER_LINES: usize = 10;

/// Most characters in a payee's or supplier's name.
pub const MAX_PAYEE_CHARS: usize = 100;

/// Most characters in an address or in a voucher's particulars.
pub const MAX_LONG_TEXT_CHARS: usize = 200;

/// Most characters in a TIN or contact number.
pub const MAX_SHORT_TEXT_CHARS: usize = 40;

/// Most digits in a check number.
pub const MAX_CHECK_DIGITS: usize = 20;

fn invalid<T>(field: &'static str, reason: &'static str) -> CoreResult<T> {
    Err(CoreError::InvalidField { field, reason })
}

/// Trims `text` and refuses control characters and text that is too long.
fn text_field(field: &'static str, text: &str, max: usize) -> CoreResult<String> {
    let text = text.trim();
    if text.chars().any(char::is_control) {
        return invalid(field, "it contains a control character");
    }
    if text.chars().count() > max {
        return invalid(
            field,
            match max {
                MAX_SHORT_TEXT_CHARS => "use at most 40 characters",
                MAX_PAYEE_CHARS => "use at most 100 characters",
                _ => "use at most 200 characters",
            },
        );
    }
    Ok(text.to_owned())
}

fn required(field: &'static str, text: &str, max: usize) -> CoreResult<String> {
    let text = text_field(field, text, max)?;
    if text.is_empty() {
        return invalid(field, "it is required");
    }
    Ok(text)
}

/// A TIN as typed: digits, spaces and `-` only, or empty.
fn tin_field(text: &str) -> CoreResult<String> {
    let text = text_field("TIN", text, MAX_SHORT_TEXT_CHARS)?;
    if !text
        .bytes()
        .all(|b| b.is_ascii_digit() || b == b'-' || b == b' ')
    {
        return invalid("TIN", "use only digits, spaces and -");
    }
    Ok(text)
}

// ----- Suppliers ---------------------------------------------------------------

/// A supplier as typed, and once [`validated`](Self::validated), as stored.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SupplierDetails {
    /// The supplier's name. The only field that is required.
    pub name: String,
    /// The address, or empty.
    pub address: String,
    /// The Taxpayer Identification Number, or empty.
    pub tin: String,
    /// The contact number, or empty.
    pub contact_number: String,
}

impl SupplierDetails {
    /// Checks every field and trims it.
    ///
    /// # Errors
    /// [`CoreError::InvalidField`] for the first field that fails.
    pub fn validated(&self) -> CoreResult<Self> {
        Ok(Self {
            name: required("supplier name", &self.name, MAX_PAYEE_CHARS)?,
            address: text_field("address", &self.address, MAX_LONG_TEXT_CHARS)?,
            tin: tin_field(&self.tin)?,
            contact_number: text_field(
                "contact number",
                &self.contact_number,
                MAX_SHORT_TEXT_CHARS,
            )?,
        })
    }
}

// ----- Vouchers ----------------------------------------------------------------

/// Who a voucher pays, as typed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PayeeDetails {
    /// A supplier in the directory. Its name, address and TIN are copied.
    Supplier(i64),
    /// Someone who is not in the directory, such as a barangay official.
    Typed {
        /// The name.
        name: String,
        /// The address, or empty.
        address: String,
        /// The TIN, or empty.
        tin: String,
    },
}

impl PayeeDetails {
    /// Checks and trims a typed payee.
    ///
    /// # Errors
    /// [`CoreError::InvalidField`].
    pub fn validated(&self) -> CoreResult<Self> {
        Ok(match self {
            PayeeDetails::Supplier(id) => PayeeDetails::Supplier(*id),
            PayeeDetails::Typed { name, address, tin } => PayeeDetails::Typed {
                name: required("payee", name, MAX_PAYEE_CHARS)?,
                address: text_field("address", address, MAX_LONG_TEXT_CHARS)?,
                tin: tin_field(tin)?,
            },
        })
    }
}

/// One budget item a voucher is charged to, as typed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VoucherLineDetails {
    /// The budget item.
    pub appropriation_id: i64,
    /// The amount.
    pub amount: String,
}

/// A voucher and its check as typed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoucherDetails {
    /// The date of the voucher and its check, `YYYY-MM-DD`.
    pub date: String,
    /// Who is paid.
    pub payee: PayeeDetails,
    /// What it is for.
    pub particulars: String,
    /// The bank account the check is drawn on.
    pub bank_account_id: i64,
    /// The number printed on the check.
    pub check_number: String,
    /// What it is charged to: 1 to 10 budget items, each once.
    pub lines: Vec<VoucherLineDetails>,
}

/// One checked line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VoucherLine {
    /// The budget item.
    pub appropriation_id: i64,
    /// The amount, more than zero.
    pub amount: Money,
}

/// A voucher whose own fields are valid.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidVoucher {
    /// The date.
    pub date: NaiveDate,
    /// Who is paid.
    pub payee: PayeeDetails,
    /// What it is for.
    pub particulars: String,
    /// The bank account.
    pub bank_account_id: i64,
    /// The check number, digits as printed.
    pub check_number: String,
    /// What it is charged to.
    pub lines: Vec<VoucherLine>,
    /// The sum of the lines, which is the amount of the check.
    pub total: Money,
}

impl VoucherDetails {
    /// Checks everything that needs no stored record, and adds it up.
    ///
    /// # Errors
    /// [`CoreError::InvalidDate`], [`CoreError::InvalidField`],
    /// [`CoreError::InvalidAmount`] or an amount that is too large.
    pub fn validated(&self, today: NaiveDate) -> CoreResult<ValidVoucher> {
        let date = parse_iso_date(self.date.trim())?;
        if date > today {
            return invalid("voucher date", "it is in the future");
        }
        let payee = self.payee.validated()?;
        let particulars = required("particulars", &self.particulars, MAX_LONG_TEXT_CHARS)?;
        let check_number = check_number(&self.check_number)?;
        if self.lines.is_empty() {
            return invalid("voucher", "add at least one budget item");
        }
        if self.lines.len() > MAX_VOUCHER_LINES {
            return invalid("voucher", "use at most 10 budget items");
        }
        let mut items = BTreeSet::new();
        let mut lines = Vec::with_capacity(self.lines.len());
        for line in &self.lines {
            if !items.insert(line.appropriation_id) {
                return invalid("voucher", "use each budget item only once");
            }
            let amount = Money::parse(&line.amount)?;
            if !amount.is_positive() {
                return Err(CoreError::InvalidAmount {
                    reason: "it must be more than zero",
                });
            }
            lines.push(VoucherLine {
                appropriation_id: line.appropriation_id,
                amount,
            });
        }
        let total = Money::checked_sum(lines.iter().map(|line| line.amount))?;
        Ok(ValidVoucher {
            date,
            payee,
            particulars,
            bank_account_id: self.bank_account_id,
            check_number,
            lines,
            total,
        })
    }
}

/// Reads a check number: digits only, kept as printed, zeros included.
///
/// # Errors
/// [`CoreError::InvalidField`].
pub fn check_number(text: &str) -> CoreResult<String> {
    let text = text.trim();
    if text.is_empty() {
        return invalid("check number", "it is required");
    }
    if !text.bytes().all(|b| b.is_ascii_digit()) {
        return invalid("check number", "use digits only");
    }
    if text.len() > MAX_CHECK_DIGITS {
        return invalid("check number", "use at most 20 digits");
    }
    if text.bytes().all(|b| b == b'0') {
        return invalid("check number", "it must be 1 or more");
    }
    Ok(text.to_owned())
}

/// How much of a budget item can still be obligated on `date`: its lowest
/// balance on that day or any later one, never below zero.
///
/// `annual` counts from the start. Each change counts from its date
/// (`YYYY-MM-DD`): what supplemental budgets add or take out, and what
/// vouchers obligate, as an amount below zero.
///
/// # Errors
/// [`CoreError::AmountOverflow`] if a balance is too large.
pub fn available_from(
    annual: Money,
    mut changes: Vec<(String, Money)>,
    date: &str,
) -> CoreResult<Money> {
    changes.sort_by(|a, b| a.0.cmp(&b.0));
    let mut balance = annual;
    let mut later = changes.iter().peekable();
    while let Some((_, change)) = later.next_if(|(day, _)| day.as_str() <= date) {
        balance = balance.checked_add(*change)?;
    }
    let mut lowest = balance;
    while let Some((day, change)) = later.next() {
        balance = balance.checked_add(*change)?;
        // A day counts once all its changes are in.
        if later.peek().is_none_or(|(next, _)| next != day) {
            lowest = lowest.min(balance);
        }
    }
    Ok(lowest.max(Money::ZERO))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    fn line(item: i64, amount: &str) -> VoucherLineDetails {
        VoucherLineDetails {
            appropriation_id: item,
            amount: amount.into(),
        }
    }

    fn voucher() -> VoucherDetails {
        VoucherDetails {
            date: "2027-03-10".into(),
            payee: PayeeDetails::Typed {
                name: " Juan Synthetic ".into(),
                address: String::new(),
                tin: "123-456-789-000".into(),
            },
            particulars: " Honoraria for March ".into(),
            bank_account_id: 7,
            check_number: " 0001001 ".into(),
            lines: vec![line(1, "25,000.45"), line(2, "0.05")],
        }
    }

    #[test]
    fn a_voucher_is_trimmed_and_added_up_and_bad_fields_are_refused() {
        let today = NaiveDate::from_ymd_opt(2027, 3, 10).unwrap();
        let valid = voucher().validated(today).unwrap();
        assert_eq!(valid.total, Money::from_centavos(2_500_050));
        assert_eq!(valid.check_number, "0001001", "zeros are kept as printed");
        assert_eq!(valid.particulars, "Honoraria for March");
        assert!(
            matches!(&valid.payee, PayeeDetails::Typed { name, .. } if name == "Juan Synthetic")
        );

        fn payee(d: &mut VoucherDetails, name: &str, tin: &str) {
            d.payee = PayeeDetails::Typed {
                name: name.into(),
                address: String::new(),
                tin: tin.into(),
            };
        }
        type Change = fn(&mut VoucherDetails);
        let cases: [(Change, &str); 16] = [
            (|d| d.date = "2027-03-11".into(), "in the future"),
            (|d| d.date = "10 March".into(), "not a valid date"),
            (|d| payee(d, " ", ""), "it is required"),
            (|d| payee(d, &"x".repeat(101), ""), "at most 100"),
            (|d| payee(d, "Juan", "12A"), "only digits"),
            (|d| d.particulars.clear(), "it is required"),
            (|d| d.particulars = "x".repeat(201), "at most 200"),
            (|d| d.particulars = "a\nb".into(), "control character"),
            (|d| d.check_number.clear(), "it is required"),
            (|d| d.check_number = "10-01".into(), "digits only"),
            (|d| d.check_number = "000".into(), "1 or more"),
            (|d| d.check_number = "1".repeat(21), "at most 20"),
            (|d| d.lines.clear(), "at least one"),
            (
                |d| d.lines = (0..11).map(|i| line(i, "1")).collect(),
                "at most 10",
            ),
            (|d| d.lines[1].appropriation_id = 1, "only once"),
            (|d| d.lines[0].amount = "0".into(), "more than zero"),
        ];
        for (change, expected) in cases {
            let mut bad = voucher();
            change(&mut bad);
            let message = bad.validated(today).unwrap_err().to_string();
            assert!(message.contains(expected), "{expected}: {message}");
        }
    }

    #[test]
    fn a_supplier_needs_only_a_name() {
        let details = SupplierDetails {
            name: " Synthetic Store ".into(),
            ..SupplierDetails::default()
        };
        assert_eq!(details.validated().unwrap().name, "Synthetic Store");
        type Change = fn(&mut SupplierDetails);
        let cases: [(Change, &str); 4] = [
            (|d| d.name.clear(), "it is required"),
            (|d| d.tin = "TIN 1".into(), "only digits"),
            (|d| d.address = "x".repeat(201), "at most 200"),
            (|d| d.contact_number = "1".repeat(41), "at most 40"),
        ];
        for (change, expected) in cases {
            let mut bad = details.clone();
            change(&mut bad);
            let message = bad.validated().unwrap_err().to_string();
            assert!(message.contains(expected), "{expected}: {message}");
        }
    }

    #[test]
    fn what_is_available_counts_every_later_day() {
        let pesos = |n: i64| Money::from_centavos(n * 100);
        let changes = || {
            vec![
                ("2027-06-01".to_owned(), pesos(50)),
                ("2027-03-10".to_owned(), pesos(-30)),
                ("2027-05-01".to_owned(), pesos(-60)),
                // Added and spent on one day.
                ("2027-07-01".to_owned(), pesos(-55)),
                ("2027-07-01".to_owned(), pesos(20)),
            ]
        };
        let on = |date| available_from(pesos(100), changes(), date).unwrap();
        // 100, then 70 from March, 10 from May, 60 from June, 25 from July.
        assert_eq!(on("2027-01-31"), pesos(10));
        assert_eq!(on("2027-04-01"), pesos(10));
        assert_eq!(on("2027-06-01"), pesos(25));
        assert_eq!(on("2027-12-31"), pesos(25));
        assert_eq!(
            available_from(pesos(1), changes(), "2027-12-31").unwrap(),
            Money::ZERO,
            "never below zero"
        );
    }
}
