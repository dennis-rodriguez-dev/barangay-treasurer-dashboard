//! Direct bank credits (M3-05, decision 0017, rule 12): money the bank
//! credits to the barangay's account, such as the National Tax Allotment.
//!
//! A credit goes straight into cash in bank. It never passes through cash
//! in treasury, a receipt, an RCD or a deposit. A posted credit is final: it
//! can only be cancelled with a reason while its month is open.
//!
//! Posting needs [`Permission::DepositsPost`] and cancelling
//! [`Permission::TransactionsCancel`], checked here as well as by the
//! command guard. Every change is audited in the same transaction.

use chrono::{DateTime, Utc};
use rusqlite::{Connection, OptionalExtension, Row};
use treasurer_core::bank_credits::{BankCreditDetails, ValidBankCredit};
use treasurer_core::receipts::status_reason;
use treasurer_core::{Money, Permission, format_iso_date, ph_date_of};

use crate::audit::NewAuditEntry;
use crate::bank_accounts::{BankAccount, get_bank_account};
use crate::database::Database;
use crate::error::{StorageError, StorageResult};
use crate::json::{JsonObject, array};
use crate::opening_balances::start_date;
use crate::rcds::period_of;
use crate::receipts::line_labels;
use crate::users::{Actor, utc_text};

/// Bank credits on one page of the list.
pub const BANK_CREDIT_PAGE_SIZE: u32 = 50;

/// One line of a bank credit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BankCreditLine {
    /// Account and fund, for example `4-02-010 Barangay Clearance Fees (GF)`.
    pub label: String,
    /// The amount.
    pub amount: Money,
}

/// A checked bank credit, before it is posted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BankCreditPreview {
    /// The checked credit with its total.
    pub credit: ValidBankCredit,
    /// The bank account.
    pub account: BankAccount,
    /// What it is for.
    pub lines: Vec<BankCreditLine>,
}

/// One posted or cancelled bank credit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BankCredit {
    /// The row id.
    pub id: i64,
    /// The date, `YYYY-MM-DD`.
    pub date: String,
    /// The bank and account number.
    pub account: String,
    /// The bank's reference.
    pub reference: String,
    /// Who or what it is from.
    pub source: String,
    /// The amount.
    pub total: Money,
    /// Why it was cancelled, or `None` while posted.
    pub reason: Option<String>,
    /// `true` while it is posted and its month is open.
    pub can_cancel: bool,
}

/// One page of bank credits, newest first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BankCreditPage {
    /// The credits.
    pub credits: Vec<BankCredit>,
    /// The page shown, from 1.
    pub page: u32,
    /// Pages in the list (at least 1).
    pub pages: u32,
    /// Credits in the list.
    pub total: u32,
}

/// Checks a bank credit and adds it up. Saves nothing.
///
/// # Errors
/// A rule error for what was typed; [`StorageError::RecordNotFound`] for an
/// unknown bank account; [`StorageError::BankCreditRefused`] for everything
/// else that stops it.
pub fn preview_bank_credit(
    connection: &Connection,
    details: &BankCreditDetails,
    now: DateTime<Utc>,
) -> StorageResult<BankCreditPreview> {
    Ok(check(connection, details, now)?.0)
}

/// Posts a bank credit and returns its id.
///
/// # Errors
/// [`StorageError::PermissionDenied`] without `deposits.post`; everything
/// [`preview_bank_credit`] refuses; [`StorageError::AuditChainBroken`] while
/// the audit log failed its check.
pub fn post_bank_credit(
    database: &mut Database,
    actor: &Actor,
    details: &BankCreditDetails,
    now: DateTime<Utc>,
) -> StorageResult<i64> {
    actor.require(Permission::DepositsPost)?;
    database.write(|tx| {
        let c = tx.connection();
        let (checked, period_id) = check(c, details, now)?;
        let credit = &checked.credit;
        c.execute(
            "INSERT INTO bank_credits (credit_date, period_id, bank_account_id, reference, \
             source, total_centavos, status, created_by_user_id, created_at) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'posted', ?7, ?8)",
            (
                format_iso_date(credit.date),
                period_id,
                credit.bank_account_id,
                &credit.reference,
                &credit.source,
                credit.total.centavos(),
                actor.user_id,
                utc_text(now),
            ),
        )?;
        let id = c.last_insert_rowid();
        for (line_number, line) in (1_i64..).zip(&credit.lines) {
            c.execute(
                "INSERT INTO bank_credit_lines (credit_id, line_number, account_id, fund_id, \
                 amount_centavos) VALUES (?1, ?2, ?3, ?4, ?5)",
                (
                    id,
                    line_number,
                    line.account_id,
                    line.fund_id,
                    line.amount.centavos(),
                ),
            )?;
        }
        let entity_id = id.to_string();
        tx.record(
            &NewAuditEntry::new("bank_credits.post", "bank_credit")
                .by_user(actor.user_id)
                .entity_id(&entity_id)
                .after(&posted_json(&checked)),
        )?;
        Ok(id)
    })
}

/// Cancels posted bank credit `id`. It no longer counts in any balance.
///
/// # Errors
/// [`StorageError::PermissionDenied`] without `transactions.cancel`; a rule
/// error without a reason; [`StorageError::RecordNotFound`];
/// [`StorageError::BankCreditNotCancellable`];
/// [`StorageError::AuditChainBroken`].
pub fn cancel_bank_credit(
    database: &mut Database,
    actor: &Actor,
    id: i64,
    reason: &str,
    now: DateTime<Utc>,
) -> StorageResult<()> {
    actor.require(Permission::TransactionsCancel)?;
    let reason = status_reason(reason)?;
    database.write(|tx| {
        let c = tx.connection();
        let credit = summary(c, id)?;
        let refuse = |reason| Err(StorageError::BankCreditNotCancellable { reason });
        if credit.reason.is_some() {
            return refuse("it is already cancelled");
        }
        if !credit.can_cancel {
            return refuse("its month is closed");
        }
        c.execute(
            "UPDATE bank_credits SET status = 'cancelled', status_reason = ?1, status_at = ?2, \
             status_by_user_id = ?3 WHERE id = ?4",
            (&reason, utc_text(now), actor.user_id, id),
        )?;
        let entity_id = id.to_string();
        let state = |status: &str| {
            JsonObject::new()
                .string("reference", &credit.reference)
                .string("status", status)
        };
        tx.record(
            &NewAuditEntry::new("bank_credits.cancel", "bank_credit")
                .by_user(actor.user_id)
                .entity_id(&entity_id)
                .before(
                    &state("posted")
                        .number("total_centavos", credit.total.centavos())
                        .finish(),
                )
                .after(&state("cancelled").string("reason", &reason).finish()),
        )?;
        Ok(())
    })
}

/// Checks `details` against the stored records. Returns the credit and its
/// accounting period.
fn check(
    connection: &Connection,
    details: &BankCreditDetails,
    now: DateTime<Utc>,
) -> StorageResult<(BankCreditPreview, i64)> {
    fn refuse<T>(reason: impl Into<String>) -> StorageResult<T> {
        Err(StorageError::BankCreditRefused {
            reason: reason.into(),
        })
    }
    let credit = details.validated(ph_date_of(now))?;
    let date = format_iso_date(credit.date);
    let Some(start) = start_date(connection)? else {
        return refuse("save the opening balances first, on the Opening balances tab");
    };
    if date < start {
        return refuse(format!("the records in this app start on {start}"));
    }
    let account = get_bank_account(connection, credit.bank_account_id)?;
    if !account.is_active {
        return refuse("the bank account is not active");
    }
    let recorded: bool = connection.query_row(
        "SELECT EXISTS (SELECT 1 FROM bank_credits WHERE status = 'posted' \
         AND bank_account_id = ?1 AND credit_date = ?2 AND reference = ?3 COLLATE NOCASE)",
        (account.id, &date, &credit.reference),
        |row| row.get(0),
    )?;
    if recorded {
        return refuse(
            "a credit with this bank account, date and reference is already recorded. If the \
             bank gave one reference for several items, cancel that credit and record them \
             together, one line each",
        );
    }
    let labels = match line_labels(connection, &credit.lines) {
        Err(StorageError::ReceiptLineRefused { reason }) => return refuse(reason),
        other => other?,
    };
    let period_id = match period_of(connection, &date)? {
        Some(period) if period.is_open => period.id,
        Some(_) => return refuse("its month is closed"),
        None => {
            return refuse("its fiscal year has not been created. Add it on the Fiscal years page");
        }
    };
    let lines = labels
        .into_iter()
        .zip(&credit.lines)
        .map(|(label, line)| BankCreditLine {
            label,
            amount: line.amount,
        })
        .collect();
    Ok((
        BankCreditPreview {
            credit,
            account,
            lines,
        },
        period_id,
    ))
}

// ----- Rows --------------------------------------------------------------------

const SUMMARY: &str = "SELECT r.id, r.credit_date, b.bank_name || ' ' || b.account_number, \
     r.reference, r.source, r.total_centavos, r.status_reason, \
     r.status = 'posted' AND p.status = 'open' AND y.status = 'open' \
     FROM bank_credits r JOIN bank_accounts b ON b.id = r.bank_account_id \
     JOIN accounting_periods p ON p.id = r.period_id \
     JOIN fiscal_years y ON y.id = p.fiscal_year_id";

fn summary_row(row: &Row<'_>) -> rusqlite::Result<BankCredit> {
    Ok(BankCredit {
        id: row.get(0)?,
        date: row.get(1)?,
        account: row.get(2)?,
        reference: row.get(3)?,
        source: row.get(4)?,
        total: Money::from_centavos(row.get(5)?),
        reason: row.get(6)?,
        can_cancel: row.get(7)?,
    })
}

fn summary(connection: &Connection, id: i64) -> StorageResult<BankCredit> {
    connection
        .query_row(&format!("{SUMMARY} WHERE r.id = ?1"), [id], summary_row)
        .optional()?
        .ok_or(StorageError::RecordNotFound {
            what: "bank credit",
        })
}

/// One page of bank credits, newest date first, cancelled ones included. A
/// page past the end shows the last page.
pub fn list_bank_credits(connection: &Connection, page: u32) -> StorageResult<BankCreditPage> {
    let total: u32 =
        connection.query_row("SELECT count(*) FROM bank_credits", [], |row| row.get(0))?;
    let pages = total.div_ceil(BANK_CREDIT_PAGE_SIZE).max(1);
    let page = page.clamp(1, pages);
    let offset = i64::from(page - 1) * i64::from(BANK_CREDIT_PAGE_SIZE);
    let mut statement = connection.prepare(&format!(
        "{SUMMARY} ORDER BY r.credit_date DESC, r.id DESC LIMIT ?1 OFFSET ?2"
    ))?;
    Ok(BankCreditPage {
        credits: statement
            .query_map((BANK_CREDIT_PAGE_SIZE, offset), summary_row)?
            .collect::<Result<_, _>>()?,
        page,
        pages,
        total,
    })
}

/// Bank credit `id` and what it is for.
///
/// # Errors
/// [`StorageError::RecordNotFound`].
pub fn get_bank_credit(
    connection: &Connection,
    id: i64,
) -> StorageResult<(BankCredit, Vec<BankCreditLine>)> {
    let credit = summary(connection, id)?;
    let mut statement = connection.prepare(
        "SELECT a.code || ' ' || a.title || ' (' || f.code || ')', l.amount_centavos \
         FROM bank_credit_lines l JOIN accounts a ON a.id = l.account_id \
         JOIN funds f ON f.id = l.fund_id WHERE l.credit_id = ?1 ORDER BY l.line_number",
    )?;
    let lines = statement
        .query_map([id], |row| {
            Ok(BankCreditLine {
                label: row.get(0)?,
                amount: Money::from_centavos(row.get(1)?),
            })
        })?
        .collect::<Result<_, _>>()?;
    Ok((credit, lines))
}

fn posted_json(checked: &BankCreditPreview) -> String {
    let lines: Vec<String> = checked
        .lines
        .iter()
        .map(|line| {
            JsonObject::new()
                .string("line", &line.label)
                .number("amount_centavos", line.amount.centavos())
                .finish()
        })
        .collect();
    JsonObject::new()
        .string("date", &format_iso_date(checked.credit.date))
        .string("account", &checked.account.label())
        .string("reference", &checked.credit.reference)
        .string("source", &checked.credit.source)
        .number("total_centavos", checked.credit.total.centavos())
        .raw("lines", &array(&lines))
        .finish()
}
