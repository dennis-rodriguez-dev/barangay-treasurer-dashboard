//! The chart of accounts (M1-12, decisions 0011 and 0013).
//!
//! Version 1.0 has a **flat list of income and expense codes**: no ledger
//! posting and no hierarchy. Each account has a code, a title and a class;
//! the normal balance follows from the class (income: credit, expense:
//! debit). The standard list ([`ACCOUNT_SEED`]) is bundled with the app. It
//! is **synthetic and provisional** until a pilot accountant reviews it.

use crate::error::{CoreError, CoreResult};
use crate::funds::name_field;

/// The bundled standard account list: `code|class|title` lines.
pub const ACCOUNT_SEED: &str = include_str!("../seeds/accounts.txt");

/// Most characters in an account code.
pub const MAX_ACCOUNT_CODE_CHARS: usize = 20;

/// Most characters in an account title.
pub const MAX_ACCOUNT_TITLE_CHARS: usize = 150;

/// The classes of accounts version 1.0 offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AccountClass {
    /// Income (normal balance: credit).
    Income,
    /// Expense (normal balance: debit).
    Expense,
}

impl AccountClass {
    /// Every class offered, in display order.
    pub const ALL: [AccountClass; 2] = [AccountClass::Income, AccountClass::Expense];

    /// The value stored in `accounts.account_class`.
    pub const fn key(self) -> &'static str {
        match self {
            AccountClass::Income => "income",
            AccountClass::Expense => "expense",
        }
    }

    /// The name shown to the user.
    pub const fn label(self) -> &'static str {
        match self {
            AccountClass::Income => "Income",
            AccountClass::Expense => "Expense",
        }
    }

    /// The normal balance stored in `accounts.normal_balance`.
    pub const fn normal_balance(self) -> &'static str {
        match self {
            AccountClass::Income => "credit",
            AccountClass::Expense => "debit",
        }
    }

    /// The class with this key. `None` for any other class, including the
    /// asset, liability and equity classes the schema allows but version
    /// 1.0 does not offer.
    pub fn from_key(key: &str) -> Option<AccountClass> {
        AccountClass::ALL
            .into_iter()
            .find(|class| class.key() == key.trim())
    }
}

/// An account as typed in the form.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AccountDetails {
    /// The code, for example `5-02-030`.
    pub code: String,
    /// The title.
    pub title: String,
    /// `income` or `expense`.
    pub account_class: String,
}

/// A checked account, ready to save.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidAccount {
    /// The code, in capitals.
    pub code: String,
    /// The title, trimmed.
    pub title: String,
    /// The class.
    pub class: AccountClass,
}

impl AccountDetails {
    /// Checks every field.
    ///
    /// # Errors
    /// [`CoreError::InvalidField`] for the first field that fails.
    pub fn validated(&self) -> CoreResult<ValidAccount> {
        Ok(ValidAccount {
            code: account_code(&self.code)?,
            title: name_field("account title", &self.title, MAX_ACCOUNT_TITLE_CHARS)?,
            class: AccountClass::from_key(&self.account_class).ok_or(CoreError::InvalidField {
                field: "account class",
                reason: "choose income or expense",
            })?,
        })
    }
}

/// Checks an account code: 1 to 20 letters, digits, `-` or `.`, starting
/// with a letter or digit, stored in capitals.
fn account_code(code: &str) -> CoreResult<String> {
    let invalid = |reason| {
        Err(CoreError::InvalidField {
            field: "account code",
            reason,
        })
    };
    let code = code.trim().to_ascii_uppercase();
    if code.is_empty() {
        return invalid("it is required");
    }
    if code.chars().count() > MAX_ACCOUNT_CODE_CHARS {
        return invalid("use at most 20 characters");
    }
    if !code
        .bytes()
        .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'-' || b == b'.')
    {
        return invalid("use only letters, digits, - and .");
    }
    if !code.as_bytes()[0].is_ascii_alphanumeric() {
        return invalid("start with a letter or digit");
    }
    Ok(code)
}

/// The bundled standard list, checked.
///
/// # Errors
/// [`CoreError::InvalidField`] if a line is not valid (a test keeps the
/// bundled file valid).
pub fn seed_accounts() -> CoreResult<Vec<ValidAccount>> {
    parse_seed(ACCOUNT_SEED)
}

/// Reads `code|class|title` lines; blank lines and `#` comments are
/// ignored.
fn parse_seed(text: &str) -> CoreResult<Vec<ValidAccount>> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(|line| {
            let mut parts = line.splitn(3, '|');
            let (Some(code), Some(class), Some(title)) = (parts.next(), parts.next(), parts.next())
            else {
                return Err(CoreError::InvalidField {
                    field: "standard account list",
                    reason: "each line needs a code, a class and a title",
                });
            };
            AccountDetails {
                code: code.to_owned(),
                title: title.to_owned(),
                account_class: class.to_owned(),
            }
            .validated()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::panic)]

    use std::collections::HashSet;

    use super::*;

    fn details(code: &str, title: &str, class: &str) -> AccountDetails {
        AccountDetails {
            code: code.into(),
            title: title.into(),
            account_class: class.into(),
        }
    }

    #[test]
    fn the_bundled_list_is_valid_with_unique_codes_of_both_classes() {
        let accounts = seed_accounts().unwrap();
        assert!(accounts.len() >= 30);
        let codes: HashSet<&str> = accounts.iter().map(|a| a.code.as_str()).collect();
        assert_eq!(codes.len(), accounts.len(), "duplicate codes in the seed");
        for class in AccountClass::ALL {
            assert!(accounts.iter().any(|a| a.class == class));
        }
        assert!(ACCOUNT_SEED.contains("PROVISIONAL AND SYNTHETIC"));
    }

    #[test]
    fn the_class_decides_the_normal_balance() {
        assert_eq!(AccountClass::Income.normal_balance(), "credit");
        assert_eq!(AccountClass::Expense.normal_balance(), "debit");
        assert_eq!(
            AccountClass::from_key(" expense"),
            Some(AccountClass::Expense)
        );
        for other in ["asset", "liability", "equity", "Income", ""] {
            assert_eq!(AccountClass::from_key(other), None, "{other}");
        }
    }

    #[test]
    fn an_account_is_checked_and_trimmed() {
        let valid = details(" 5-02-030a ", "  Office Supplies ", "expense")
            .validated()
            .unwrap();
        assert_eq!(valid.code, "5-02-030A");
        assert_eq!(valid.title, "Office Supplies");
        assert_eq!(valid.class, AccountClass::Expense);
    }

    #[test]
    fn invalid_accounts_are_refused_with_the_field_name() {
        let field_of = |d: AccountDetails| match d.validated() {
            Err(CoreError::InvalidField { field, .. }) => field,
            other => panic!("{other:?}"),
        };
        assert_eq!(field_of(details("", "Title", "income")), "account code");
        assert_eq!(field_of(details("4 01", "Title", "income")), "account code");
        assert_eq!(field_of(details("-401", "Title", "income")), "account code");
        assert_eq!(
            field_of(details(&"4".repeat(21), "Title", "income")),
            "account code"
        );
        assert_eq!(field_of(details("401", "", "income")), "account title");
        assert_eq!(
            field_of(details("401", &"t".repeat(151), "income")),
            "account title"
        );
        assert_eq!(field_of(details("401", "Title", "asset")), "account class");
    }

    #[test]
    fn a_bad_seed_line_is_refused() {
        assert!(parse_seed("# only a comment\n\n").unwrap().is_empty());
        assert_eq!(
            parse_seed("401|income|Fees | and charges").unwrap()[0].title,
            "Fees | and charges"
        );
        assert!(parse_seed("401|income").is_err());
        assert!(parse_seed("401|asset|Cash").is_err());
    }
}
