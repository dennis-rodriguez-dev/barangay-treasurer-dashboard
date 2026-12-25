//! Money the bank credits directly to the barangay's account, such as the
//! National Tax Allotment (M3-05, decision 0017, rule 12).
//!
//! These rules check what was typed. What depends on stored records (the
//! bank account, the accounts and funds, open months) is checked by the
//! storage service.

use chrono::NaiveDate;

use crate::dates::parse_iso_date;
use crate::deposits::{MAX_NUMBER_CHARS, MAX_TEXT_CHARS, required};
use crate::error::{CoreError, CoreResult};
use crate::money::Money;
use crate::receipts::{ReceiptLine, ReceiptLineDetails, collection_lines};

/// A bank credit as typed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BankCreditDetails {
    /// The date the bank credited it, `YYYY-MM-DD`.
    pub date: String,
    /// The bank account.
    pub bank_account_id: i64,
    /// The bank's reference, for example the credit memo number.
    pub reference: String,
    /// Who or what it is from, for example `National Tax Allotment, March`.
    pub source: String,
    /// What it is for: 1 to 10 lines, like a receipt.
    pub lines: Vec<ReceiptLineDetails>,
}

/// A bank credit whose own fields are valid.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidBankCredit {
    /// The date.
    pub date: NaiveDate,
    /// The bank account.
    pub bank_account_id: i64,
    /// The bank's reference.
    pub reference: String,
    /// Who or what it is from.
    pub source: String,
    /// What it is for.
    pub lines: Vec<ReceiptLine>,
    /// The sum of the lines.
    pub total: Money,
}

impl BankCreditDetails {
    /// Checks everything that needs no stored record, and adds it up.
    ///
    /// # Errors
    /// [`CoreError::InvalidDate`], [`CoreError::InvalidField`] or
    /// [`CoreError::InvalidAmount`].
    pub fn validated(&self, today: NaiveDate) -> CoreResult<ValidBankCredit> {
        let date = parse_iso_date(self.date.trim())?;
        if date > today {
            return Err(CoreError::InvalidField {
                field: "credit date",
                reason: "it is in the future",
            });
        }
        let reference = required("bank reference", &self.reference, MAX_NUMBER_CHARS)?;
        let source = required("source", &self.source, MAX_TEXT_CHARS)?;
        let (lines, total) = collection_lines(&self.lines)?;
        Ok(ValidBankCredit {
            date,
            bank_account_id: self.bank_account_id,
            reference,
            source,
            lines,
            total,
        })
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    fn line(amount: &str) -> ReceiptLineDetails {
        ReceiptLineDetails {
            account_id: 1,
            fund_id: 1,
            amount: amount.into(),
        }
    }

    #[test]
    fn a_credit_is_trimmed_and_added_up_and_bad_fields_are_refused() {
        let today = NaiveDate::from_ymd_opt(2027, 3, 10).unwrap();
        let details = BankCreditDetails {
            date: "2027-03-10".into(),
            bank_account_id: 7,
            reference: " CM-1 ".into(),
            source: " National Tax Allotment ".into(),
            lines: vec![line("100,000.10"), line("0.05")],
        };
        let valid = details.validated(today).unwrap();
        assert_eq!(valid.total, Money::from_centavos(10_000_015));
        assert_eq!(
            (valid.reference.as_str(), valid.source.as_str()),
            ("CM-1", "National Tax Allotment")
        );

        type Change = fn(&mut BankCreditDetails);
        let cases: [(Change, &str); 9] = [
            (|d| d.date = "2027-03-11".into(), "in the future"),
            (|d| d.date = "10 March".into(), "not a valid date"),
            (|d| d.reference = " ".into(), "it is required"),
            (|d| d.reference = "x".repeat(41), "at most 40"),
            (|d| d.source.clear(), "it is required"),
            (|d| d.source = "x".repeat(101), "at most 100"),
            (|d| d.lines.clear(), "at least one line"),
            (|d| d.lines = vec![line("1"); 11], "at most 10 lines"),
            (|d| d.lines[0].amount = "0".into(), "more than zero"),
        ];
        for (change, expected) in cases {
            let mut bad = details.clone();
            change(&mut bad);
            let message = bad.validated(today).unwrap_err().to_string();
            assert!(message.contains(expected), "{message}");
        }
    }
}
