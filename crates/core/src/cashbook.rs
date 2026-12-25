//! A cashbook page (M3-06, decision 0017, rule 13): an opening balance, the
//! month's entries in order, and the balance after each one.
//!
//! The storage service reads the entries from posted records. Every balance
//! is worked out here and never typed or stored.

use crate::error::CoreResult;
use crate::money::Money;

/// Which way an entry moves the money.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Movement {
    /// Into this book.
    In,
    /// Out of this book.
    Out,
}

/// One posted record, before the balance is worked out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BookEntry {
    /// The date, `YYYY-MM-DD`.
    pub date: String,
    /// What it is.
    pub particulars: String,
    /// The number of the RCD, slip or credit memo.
    pub reference: String,
    /// In or out.
    pub movement: Movement,
    /// The amount, never below zero.
    pub amount: Money,
}

/// An entry with the balance after it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BookLine {
    /// The entry.
    pub entry: BookEntry,
    /// The balance after it.
    pub balance: Money,
}

/// One month of one cashbook.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CashbookPage {
    /// The balance before the first entry.
    pub opening: Money,
    /// The entries in order.
    pub lines: Vec<BookLine>,
    /// Everything that came in.
    pub total_in: Money,
    /// Everything that went out.
    pub total_out: Money,
    /// Opening, plus in, minus out.
    pub closing: Money,
}

impl CashbookPage {
    /// Works out the balance after every entry, and the totals.
    ///
    /// # Errors
    /// [`CoreError::AmountTooLarge`](crate::CoreError::AmountTooLarge) if a
    /// balance or total does not fit.
    pub fn new(opening: Money, entries: Vec<BookEntry>) -> CoreResult<Self> {
        let (mut total_in, mut total_out) = (Money::ZERO, Money::ZERO);
        let mut balance = opening;
        let mut lines = Vec::with_capacity(entries.len());
        for entry in entries {
            match entry.movement {
                Movement::In => {
                    balance = balance.checked_add(entry.amount)?;
                    total_in = total_in.checked_add(entry.amount)?;
                }
                Movement::Out => {
                    balance = balance.checked_sub(entry.amount)?;
                    total_out = total_out.checked_add(entry.amount)?;
                }
            }
            lines.push(BookLine { entry, balance });
        }
        Ok(Self {
            opening,
            lines,
            total_in,
            total_out,
            closing: balance,
        })
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    fn entry(movement: Movement, centavos: i64) -> BookEntry {
        BookEntry {
            date: "2027-03-02".into(),
            particulars: "Synthetic".into(),
            reference: "1".into(),
            movement,
            amount: Money::from_centavos(centavos),
        }
    }

    #[test]
    fn each_balance_follows_from_the_one_before() {
        let page = CashbookPage::new(
            Money::from_centavos(1_000),
            vec![
                entry(Movement::In, 505),
                entry(Movement::Out, 1_000),
                entry(Movement::In, 1),
            ],
        )
        .unwrap();
        let balances: Vec<i64> = page.lines.iter().map(|l| l.balance.centavos()).collect();
        assert_eq!(balances, [1_505, 505, 506]);
        assert_eq!(
            [page.total_in, page.total_out, page.closing].map(Money::centavos),
            [506, 1_000, 506]
        );
    }

    #[test]
    fn a_month_without_entries_closes_as_it_opened() {
        let page = CashbookPage::new(Money::from_centavos(7), vec![]).unwrap();
        assert_eq!((page.closing, page.lines.len()), (page.opening, 0));
    }

    #[test]
    fn a_balance_that_does_not_fit_is_an_error() {
        let opening = Money::from_centavos(i64::MAX);
        assert!(CashbookPage::new(opening, vec![entry(Movement::In, 1)]).is_err());
    }
}
