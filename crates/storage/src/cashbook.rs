//! The cashbooks (M3-06, decision 0017, rule 13): cash in treasury, and cash
//! in bank for each bank account.
//!
//! Both are computed from posted records each time they are opened. There is
//! no table, and nothing here writes. Each posted record is one entry:
//!
//! | Book | In | Out |
//! | --- | --- | --- |
//! | Cash in treasury | Each posted RCD, on its last day | Each posted deposit |
//! | Cash in bank | Each posted deposit and bank credit | Each check issued (M6-06). Bank charges come in M7 |
//!
//! Receipts are not entries, because their RCD is. The ones not in an RCD
//! yet are returned apart, so nothing is counted twice.
//!
//! A month after a closed one opens with the balance that closing kept, and
//! a closed month shows the names it was closed with (M3-07, decision 0018).

use chrono::{DateTime, NaiveDate, Utc};
use rusqlite::{Connection, OptionalExtension};
use treasurer_core::cashbook::{BookEntry, CashbookPage, Movement};
use treasurer_core::deposits::BankAccountDetails;
use treasurer_core::{Money, format_iso_date, parse_iso_date, ph_date_of};

use crate::bank_accounts::{BankAccount, get_bank_account};
use crate::error::{StorageError, StorageResult};
use crate::profile::{PrintedNames, printed_names};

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
    /// The names it prints: those kept by the closing, or today's while the
    /// month is open.
    pub names: PrintedNames,
    /// The bank account as printed. `None` for cash in treasury.
    pub account: Option<BankAccountDetails>,
    /// When the month was closed, in UTC, or `None` while it is open.
    pub closed_at: Option<String>,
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
     FROM bank_credits WHERE status = 'posted' AND bank_account_id = ?1 \
     UNION ALL \
     SELECT v.voucher_date, 2, v.id, v.payee_name || ', ' || v.number, 'Check ' || k.check_number, \
         -v.total_centavos \
     FROM vouchers v JOIN checks k ON k.voucher_id = v.id AND k.status = 'issued' \
     WHERE v.status = 'posted' AND v.bank_account_id = ?1";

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
    let (entries, account, start, mut printed_account) = match book {
        Book::Treasury => (TREASURY, None, on_hand_at_start(connection)?, None),
        Book::Bank(id) => {
            let account = get_bank_account(connection, id)?;
            (BANK, Some(id), account.opening, Some(account.details))
        }
    };
    // The newest closing before this month holds everything up to its end.
    let kept: Option<(String, i64)> = connection
        .query_row(
            "SELECT p.end_date, coalesce((SELECT balance_centavos FROM month_closing_balances b \
                 WHERE b.closing_id = c.id AND b.bank_account_id IS ?1), 0) \
             FROM month_closings c JOIN accounting_periods p ON p.id = c.period_id \
             WHERE c.reopened_at IS NULL AND p.end_date < ?2 ORDER BY p.end_date DESC LIMIT 1",
            (account, &first_day),
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    let (after, start) = match kept {
        Some((end, balance)) => (end, Money::from_centavos(balance)),
        None => (String::new(), start),
    };
    let before: i64 = connection.query_row(
        &format!("SELECT coalesce(sum(amount), 0) FROM ({entries}) WHERE date < ?2 AND date > ?3"),
        (account, &first_day, &after),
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
    let mut names = printed_names(connection)?.0;
    let closing = closing_of(connection, period_id, account)?;
    let closed_at = closing.map(|closing| {
        names = closing.names;
        // An account added after the closing has none.
        if closing.account.is_some() {
            printed_account = closing.account;
        }
        closing.closed_at
    });
    Ok(Cashbook {
        month,
        names,
        account: printed_account,
        closed_at,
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

/// What the closing in effect keeps for the printout.
struct Closing {
    names: PrintedNames,
    account: Option<BankAccountDetails>,
    closed_at: String,
}

fn closing_of(
    connection: &Connection,
    period_id: i64,
    account: Option<i64>,
) -> StorageResult<Option<Closing>> {
    Ok(connection
        .query_row(
            "SELECT c.barangay_name, c.municipality, c.province, c.treasurer_name, c.closed_at, \
             b.bank_name, b.branch, b.account_name, b.account_number \
             FROM month_closings c LEFT JOIN month_closing_balances b \
                 ON b.closing_id = c.id AND b.bank_account_id = ?2 \
             WHERE c.period_id = ?1 AND c.reopened_at IS NULL",
            (period_id, account),
            |row| {
                let bank_name: Option<String> = row.get(5)?;
                Ok(Closing {
                    names: PrintedNames {
                        barangay_name: row.get(0)?,
                        municipality: row.get(1)?,
                        province: row.get(2)?,
                        treasurer_name: row.get(3)?,
                    },
                    closed_at: row.get(4)?,
                    account: match bank_name {
                        Some(bank_name) => Some(BankAccountDetails {
                            bank_name,
                            branch: row.get(6)?,
                            account_name: row.get(7)?,
                            account_number: row.get(8)?,
                        }),
                        None => None,
                    },
                })
            },
        )
        .optional()?)
}

/// The lowest balance of bank account `id` on `date` or any later day: the
/// largest check of that date that overdraws the book on no day.
pub(crate) fn bank_balance_from(
    connection: &Connection,
    account: &BankAccount,
    date: &str,
) -> StorageResult<Money> {
    let mut statement = connection.prepare(&format!(
        "SELECT max(date, ?2) AS day, sum(amount) FROM ({BANK}) GROUP BY day ORDER BY day"
    ))?;
    let days = statement
        .query_map((account.id, date), |row| {
            Ok((row.get::<_, String>(0)?, Money::from_centavos(row.get(1)?)))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    let mut balance = account.opening;
    let mut lowest = None;
    if days.first().is_none_or(|(day, _)| day != date) {
        lowest = Some(balance);
    }
    for (_, change) in days {
        balance = balance.checked_add(change)?;
        lowest = Some(lowest.map_or(balance, |low: Money| low.min(balance)));
    }
    Ok(lowest.unwrap_or(balance))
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
