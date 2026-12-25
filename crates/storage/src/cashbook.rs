//! The cashbooks (M3-06, decision 0017, rule 13): cash in treasury, and cash
//! in bank for each bank account.
//!
//! Both are computed from posted records each time they are opened. There is
//! no table, and nothing here writes. Each posted record is one entry:
//!
//! | Book | In | Out |
//! | --- | --- | --- |
//! | Cash in treasury | Each posted RCD, on its last day | Each posted deposit |
//! | Cash in bank | Each posted deposit and bank credit | Nothing until checks (M6) and bank charges (M7) |
//!
//! Receipts are not entries, because their RCD is. The ones not in an RCD
//! yet are returned apart, so nothing is counted twice.

use chrono::{DateTime, NaiveDate, Utc};
use rusqlite::Connection;
use treasurer_core::cashbook::{BookEntry, CashbookPage, Movement};
use treasurer_core::{Money, format_iso_date, parse_iso_date, ph_date_of};

use crate::bank_accounts::get_bank_account;
use crate::error::{StorageError, StorageResult};

/// Which cashbook.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Book {
    /// Cash and checks collected and not yet deposited.
    Treasury,
    /// The bank account with this id.
    Bank(i64),
}

/// Receipts not in an RCD yet, so not in the book.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Unreported {
    /// How many.
    pub count: u32,
    /// What they add up to.
    pub total: Money,
}

/// One month of one cashbook.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cashbook {
    /// The first day of the month.
    pub month: NaiveDate,
    /// The balances and entries.
    pub page: CashbookPage,
    /// Posted receipts dated up to the end of the month that no RCD reports
    /// yet. Always none for a bank account.
    pub unreported: Unreported,
}

/// The months that have a cashbook, newest first, as the accounting
/// period's id and first day: from the start month to the current one.
/// Empty until the opening balances are saved.
pub fn cashbook_months(
    connection: &Connection,
    now: DateTime<Utc>,
) -> StorageResult<Vec<(i64, NaiveDate)>> {
    let mut statement = connection.prepare(
        "SELECT id, start_date FROM accounting_periods \
         WHERE start_date >= (SELECT start_date FROM opening_balances) AND start_date <= ?1 \
         ORDER BY start_date DESC",
    )?;
    let months: Vec<(i64, String)> = statement
        .query_map([format_iso_date(ph_date_of(now))], |row| {
            Ok((row.get(0)?, row.get(1)?))
        })?
        .collect::<Result<_, _>>()?;
    months
        .into_iter()
        .map(|(id, date)| Ok((id, parse_iso_date(&date)?)))
        .collect()
}

/// Every posted entry of cash in treasury. A day's collections come before
/// its deposits, because only collected money can be deposited.
const TREASURY: &str = "SELECT to_date AS date, 0 AS part, id, \
         CASE WHEN from_date = to_date THEN 'Collections of ' || to_date \
              ELSE 'Collections of ' || from_date || ' to ' || to_date END AS particulars, \
         number AS reference, total_centavos AS amount \
     FROM rcds WHERE status = 'posted' \
     UNION ALL \
     SELECT d.deposit_date, 1, d.id, 'Deposit to ' || b.bank_name || ' ' || b.account_number, \
         d.reference, -d.total_centavos \
     FROM deposits d JOIN bank_accounts b ON b.id = d.bank_account_id \
     WHERE d.status = 'posted'";

/// Every posted entry of bank account `?1`.
const BANK: &str = "SELECT deposit_date AS date, 0 AS part, id, \
         'Deposit of collections' AS particulars, reference, total_centavos AS amount \
     FROM deposits WHERE status = 'posted' AND bank_account_id = ?1 \
     UNION ALL \
     SELECT credit_date, 1, id, source, reference, total_centavos \
     FROM bank_credits WHERE status = 'posted' AND bank_account_id = ?1";

/// The cashbook `book` for the month of accounting period `period_id`.
///
/// # Errors
/// [`StorageError::RecordNotFound`] for a month without a cashbook or an
/// unknown bank account.
pub fn get_cashbook(
    connection: &Connection,
    book: Book,
    period_id: i64,
    now: DateTime<Utc>,
) -> StorageResult<Cashbook> {
    let months = cashbook_months(connection, now)?;
    let Some(&(_, month)) = months.iter().find(|(id, _)| *id == period_id) else {
        return Err(StorageError::RecordNotFound { what: "month" });
    };
    let last_day: String = connection.query_row(
        "SELECT end_date FROM accounting_periods WHERE id = ?1",
        [period_id],
        |row| row.get(0),
    )?;
    let first_day = format_iso_date(month);
    let (entries, account, start) = match book {
        Book::Treasury => (TREASURY, None, on_hand_at_start(connection)?),
        Book::Bank(id) => (BANK, Some(id), get_bank_account(connection, id)?.opening),
    };
    let before: i64 = connection.query_row(
        &format!("SELECT coalesce(sum(amount), 0) FROM ({entries}) WHERE date < ?2"),
        (account, &first_day),
        |row| row.get(0),
    )?;
    let opening = start.checked_add(Money::from_centavos(before))?;
    let mut statement = connection.prepare(&format!(
        "SELECT date, particulars, reference, amount FROM ({entries}) \
         WHERE date BETWEEN ?2 AND ?3 ORDER BY date, part, id"
    ))?;
    let entries = statement
        .query_map((account, &first_day, &last_day), |row| {
            let amount: i64 = row.get(3)?;
            Ok(BookEntry {
                date: row.get(0)?,
                particulars: row.get(1)?,
                reference: row.get(2)?,
                movement: if amount < 0 {
                    Movement::Out
                } else {
                    Movement::In
                },
                amount: Money::from_centavos(amount.saturating_abs()),
            })
        })?
        .collect::<Result<_, _>>()?;
    Ok(Cashbook {
        month,
        page: CashbookPage::new(opening, entries)?,
        unreported: match book {
            Book::Treasury => unreported(connection, &last_day)?,
            Book::Bank(_) => Unreported {
                count: 0,
                total: Money::ZERO,
            },
        },
    })
}

/// The undeposited money on hand on the first day of the start month.
fn on_hand_at_start(connection: &Connection) -> StorageResult<Money> {
    let total = connection.query_row(
        "SELECT coalesce(sum(amount_centavos), 0) FROM opening_cash_items \
         WHERE replaced_at IS NULL",
        [],
        |row| row.get(0),
    )?;
    Ok(Money::from_centavos(total))
}

fn unreported(connection: &Connection, to: &str) -> StorageResult<Unreported> {
    let (count, total) = connection.query_row(
        "SELECT count(*), coalesce(sum(total_centavos), 0) FROM official_receipts r \
         WHERE status = 'posted' AND receipt_date <= ?1 AND NOT EXISTS ( \
             SELECT 1 FROM rcd_receipts x JOIN rcds d ON d.id = x.rcd_id \
             WHERE x.receipt_id = r.id AND d.status = 'posted')",
        [to],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    Ok(Unreported {
        count,
        total: Money::from_centavos(total),
    })
}
