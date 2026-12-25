//! Closing and reopening months (M3-07, decision 0018).
//!
//! The Treasurer closes ended months in order from the start month. A
//! closing keeps the balance of every cashbook, which the next month opens
//! with, and the names its printout shows. Nothing can then be posted,
//! cancelled or changed in that month, until the Administrator reopens it
//! with a reason. Only the newest closed month can be reopened. Every
//! closing stays on record.
//!
//! Closing needs [`Permission::PeriodsClose`] and reopening
//! [`Permission::PeriodsReopen`], checked here as well as by the command
//! guard. Every change is audited in the same transaction.

use chrono::{DateTime, Days, NaiveDate, Utc};
use rusqlite::{Connection, OptionalExtension};
use treasurer_core::receipts::status_reason;
use treasurer_core::{
    Money, Permission, format_iso_date, format_long_date, parse_iso_date, ph_date_of,
};

use crate::audit::NewAuditEntry;
use crate::bank_accounts::{BankAccount, list_bank_accounts};
use crate::cashbook::{Book, cashbook_months, get_cashbook};
use crate::database::Database;
use crate::error::{StorageError, StorageResult};
use crate::json::{JsonObject, array};
use crate::opening_balances::start_date;
use crate::profile::{PrintedNames, printed_names};
use crate::users::{Actor, utc_text};

/// Who did something to a month, and when.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MonthEvent {
    /// The person's full name.
    pub by: String,
    /// When, in UTC.
    pub at: String,
}

/// The newest closing of a month.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MonthClosing {
    /// Who closed it.
    pub closed: MonthEvent,
    /// Who reopened it and why, if it was reopened.
    pub reopened: Option<(MonthEvent, String)>,
}

/// One month of the cashbooks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Month {
    /// The accounting period's id.
    pub period_id: i64,
    /// Its first day.
    pub start: NaiveDate,
    /// Its newest closing, or `None` if it was never closed.
    pub closing: Option<MonthClosing>,
    /// `true` for the only month that can be closed next.
    pub is_next_to_close: bool,
    /// `true` for the only month that can be reopened.
    pub is_newest_closed: bool,
}

impl Month {
    /// `true` while its closing is in effect.
    pub fn is_closed(&self) -> bool {
        self.closing.as_ref().is_some_and(|c| c.reopened.is_none())
    }
}

/// The closing balance of one cashbook.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClosingBalance {
    /// The bank account, or `None` for cash in treasury.
    pub account: Option<BankAccount>,
    /// The balance on the last day of the month.
    pub amount: Money,
}

/// What closing a month would save, and what must be put right first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClosePreview {
    /// The first day of the month.
    pub start: NaiveDate,
    /// The names its printout will show.
    pub names: PrintedNames,
    /// Cash in treasury, then every bank account.
    pub balances: Vec<ClosingBalance>,
    /// Why it cannot be closed yet, in plain language. Empty when it can.
    pub blocked: Vec<String>,
    /// What to check first. It does not stop the closing.
    pub warnings: Vec<String>,
}

/// The months from the start month to the current one, newest first. Empty
/// until the opening balances are saved.
pub fn list_months(connection: &Connection, now: DateTime<Utc>) -> StorageResult<Vec<Month>> {
    let next = next_to_close(connection)?;
    let newest = newest_closed(connection)?;
    let mut statement = connection.prepare(
        "SELECT u.full_name, c.closed_at, r.full_name, c.reopened_at, c.reopen_reason \
         FROM month_closings c JOIN users u ON u.id = c.closed_by_user_id \
         LEFT JOIN users r ON r.id = c.reopened_by_user_id \
         WHERE c.period_id = ?1 ORDER BY c.id DESC LIMIT 1",
    )?;
    cashbook_months(connection, now)?
        .into_iter()
        .map(|(period_id, start)| {
            let closing = statement
                .query_row([period_id], |row| {
                    let by: Option<String> = row.get(2)?;
                    Ok(MonthClosing {
                        closed: MonthEvent {
                            by: row.get(0)?,
                            at: row.get(1)?,
                        },
                        reopened: match by {
                            Some(by) => Some((
                                MonthEvent {
                                    by,
                                    at: row.get(3)?,
                                },
                                row.get(4)?,
                            )),
                            None => None,
                        },
                    })
                })
                .optional()?;
            Ok(Month {
                period_id,
                start,
                closing,
                is_next_to_close: next == Some(start),
                is_newest_closed: newest.is_some_and(|(id, _)| id == period_id),
            })
        })
        .collect()
}

/// Works out what closing the month would save, without saving anything.
///
/// # Errors
/// [`StorageError::RecordNotFound`] for a month without a cashbook;
/// [`StorageError::MonthNotClosable`] if it is not the next one to close.
pub fn preview_close_month(
    connection: &Connection,
    period_id: i64,
    now: DateTime<Utc>,
) -> StorageResult<ClosePreview> {
    let months = list_months(connection, now)?;
    let Some(month) = months.iter().find(|month| month.period_id == period_id) else {
        return Err(StorageError::RecordNotFound { what: "month" });
    };
    if month.is_closed() {
        return refuse_close("it is already closed");
    }
    if !month.is_next_to_close {
        return refuse_close("close the months before it first");
    }
    let last_day: String = connection.query_row(
        "SELECT end_date FROM accounting_periods WHERE id = ?1",
        [period_id],
        |row| row.get(0),
    )?;
    let last_day = parse_iso_date(&last_day)?;

    let mut blocked = Vec::new();
    if ph_date_of(now) <= last_day {
        blocked.push(format!(
            "The month has not ended yet. Its last day is {}",
            format_long_date(last_day)
        ));
    }
    // Cancelled receipts and spoiled forms belong in an RCD too.
    let unreported: i64 = connection.query_row(
        "SELECT count(*) FROM official_receipts r \
         WHERE r.status <> 'replaced' AND r.receipt_date <= ?1 AND NOT EXISTS ( \
             SELECT 1 FROM rcd_receipts x JOIN rcds d ON d.id = x.rcd_id \
             WHERE x.receipt_id = r.id AND d.status = 'posted')",
        [format_iso_date(last_day)],
        |row| row.get(0),
    )?;
    if unreported > 0 {
        blocked.push(format!(
            "Receipts of this month that are not in an RCD, cancelled ones included: \
             {unreported}. Post their RCD first, on the Collections page"
        ));
    }
    let (names, missing_name) = printed_names(connection)?;
    blocked.extend(missing_name);

    let mut balances = vec![ClosingBalance {
        account: None,
        amount: get_cashbook(connection, Book::Treasury, period_id, now)?
            .page
            .closing,
    }];
    let undeposited = balances[0].amount;
    for account in list_bank_accounts(connection)? {
        balances.push(ClosingBalance {
            amount: get_cashbook(connection, Book::Bank(account.id), period_id, now)?
                .page
                .closing,
            account: Some(account),
        });
    }
    let mut warnings = Vec::new();
    if undeposited != Money::ZERO {
        warnings.push(format!(
            "{undeposited} was still not deposited on the last day of the month. Check that it \
             was deposited after it. A deposit dated in the next month can still be posted"
        ));
    }
    Ok(ClosePreview {
        start: month.start,
        names,
        balances,
        blocked,
        warnings,
    })
}

/// Closes the month and keeps its closing balances.
///
/// # Errors
/// [`StorageError::PermissionDenied`] without `periods.close`; everything
/// [`preview_close_month`] refuses; [`StorageError::MonthNotClosable`] with
/// the first thing to put right; [`StorageError::AuditChainBroken`] while
/// the audit log failed its check.
pub fn close_month(
    database: &mut Database,
    actor: &Actor,
    period_id: i64,
    now: DateTime<Utc>,
) -> StorageResult<()> {
    actor.require(Permission::PeriodsClose)?;
    database.write(|tx| {
        let c = tx.connection();
        let preview = preview_close_month(c, period_id, now)?;
        if let Some(reason) = preview.blocked.first() {
            return refuse_close(reason);
        }
        let at = utc_text(now);
        c.execute(
            "INSERT INTO month_closings (period_id, barangay_name, municipality, province, \
             treasurer_name, closed_by_user_id, closed_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            (
                period_id,
                &preview.names.barangay_name,
                &preview.names.municipality,
                &preview.names.province,
                &preview.names.treasurer_name,
                actor.user_id,
                &at,
            ),
        )?;
        let closing_id = c.last_insert_rowid();
        for balance in &preview.balances {
            let details = balance
                .account
                .as_ref()
                .map(|account| account.details.clone())
                .unwrap_or_default();
            c.execute(
                "INSERT INTO month_closing_balances (closing_id, bank_account_id, bank_name, \
                 branch, account_name, account_number, balance_centavos) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                (
                    closing_id,
                    balance.account.as_ref().map(|account| account.id),
                    &details.bank_name,
                    &details.branch,
                    &details.account_name,
                    &details.account_number,
                    balance.amount.centavos(),
                ),
            )?;
        }
        c.execute(
            "UPDATE accounting_periods SET status = 'closed', closed_at = ?1 WHERE id = ?2",
            (&at, period_id),
        )?;
        let entity_id = period_id.to_string();
        tx.record(
            &NewAuditEntry::new("periods.close", "accounting_period")
                .by_user(actor.user_id)
                .entity_id(&entity_id)
                .before(&status_json(preview.start, "open").finish())
                .after(&closed_json(&preview)),
        )?;
        Ok(())
    })
}

/// Reopens the newest closed month. The closing stays on record.
///
/// # Errors
/// [`StorageError::PermissionDenied`] without `periods.reopen`; a rule
/// error without a reason; [`StorageError::RecordNotFound`];
/// [`StorageError::MonthNotReopenable`]; [`StorageError::AuditChainBroken`].
pub fn reopen_month(
    database: &mut Database,
    actor: &Actor,
    period_id: i64,
    reason: &str,
    now: DateTime<Utc>,
) -> StorageResult<()> {
    actor.require(Permission::PeriodsReopen)?;
    let reason = status_reason(reason)?;
    database.write(|tx| {
        let c = tx.connection();
        let (start, is_closed): (String, bool) = c
            .query_row(
                "SELECT start_date, status = 'closed' FROM accounting_periods WHERE id = ?1",
                [period_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?
            .ok_or(StorageError::RecordNotFound { what: "month" })?;
        let refuse = |reason| Err(StorageError::MonthNotReopenable { reason });
        if !is_closed {
            return refuse("it is not closed");
        }
        if newest_closed(c)?.is_none_or(|(id, _)| id != period_id) {
            return refuse("only the newest closed month can be reopened. Reopen that one first");
        }
        c.execute(
            "UPDATE month_closings SET reopened_by_user_id = ?1, reopened_at = ?2, \
             reopen_reason = ?3 WHERE period_id = ?4 AND reopened_at IS NULL",
            (actor.user_id, utc_text(now), &reason, period_id),
        )?;
        c.execute(
            "UPDATE accounting_periods SET status = 'open', closed_at = NULL WHERE id = ?1",
            [period_id],
        )?;
        let start = parse_iso_date(&start)?;
        let entity_id = period_id.to_string();
        tx.record(
            &NewAuditEntry::new("periods.reopen", "accounting_period")
                .by_user(actor.user_id)
                .entity_id(&entity_id)
                .before(&status_json(start, "closed").finish())
                .after(
                    &status_json(start, "open")
                        .string("reason", &reason)
                        .finish(),
                ),
        )?;
        Ok(())
    })
}

fn refuse_close<T>(reason: &str) -> StorageResult<T> {
    Err(StorageError::MonthNotClosable {
        reason: reason.to_owned(),
    })
}

/// The newest closed month: its period and its last day.
fn newest_closed(connection: &Connection) -> StorageResult<Option<(i64, NaiveDate)>> {
    let newest: Option<(i64, String)> = connection
        .query_row(
            "SELECT p.id, p.end_date FROM month_closings c \
             JOIN accounting_periods p ON p.id = c.period_id \
             WHERE c.reopened_at IS NULL ORDER BY p.end_date DESC LIMIT 1",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    newest
        .map(|(id, end)| Ok((id, parse_iso_date(&end)?)))
        .transpose()
}

/// The first day of the month to close next: the start month, or the one
/// after the newest closed month.
fn next_to_close(connection: &Connection) -> StorageResult<Option<NaiveDate>> {
    if let Some((_, end)) = newest_closed(connection)? {
        return Ok(end.checked_add_days(Days::new(1)));
    }
    Ok(match start_date(connection)? {
        Some(start) => Some(parse_iso_date(&start)?),
        None => None,
    })
}

fn status_json(start: NaiveDate, status: &str) -> JsonObject {
    JsonObject::new()
        .string("start_date", &format_iso_date(start))
        .string("status", status)
}

fn closed_json(preview: &ClosePreview) -> String {
    let balances: Vec<String> = preview
        .balances
        .iter()
        .map(|balance| {
            let book = balance
                .account
                .as_ref()
                .map_or_else(|| "Cash in treasury".to_owned(), BankAccount::label);
            JsonObject::new()
                .string("book", &book)
                .number("balance_centavos", balance.amount.centavos())
                .finish()
        })
        .collect();
    status_json(preview.start, "closed")
        .raw("balances", &array(&balances))
        .finish()
}
