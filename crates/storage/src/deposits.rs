//! Deposits (M3-03, M3-04, decision 0017).
//!
//! A deposit covers the whole cash or the whole checks of posted RCDs, and
//! lines of the money on hand at the start. Its amount is worked out from
//! what it covers, never typed. A posted deposit is final: it can only be
//! cancelled, which makes its collections undeposited again.
//!
//! Posting needs [`Permission::DepositsPost`] and cancelling
//! [`Permission::TransactionsCancel`], checked here as well as by the
//! command guard. Every change is audited in the same transaction.

use chrono::{DateTime, Utc};
use rusqlite::{Connection, OptionalExtension, Row};
use treasurer_core::deposits::{DepositDetails, DepositSource, MoneyForm, ValidDeposit};
use treasurer_core::receipts::status_reason;
use treasurer_core::{Money, Permission, format_iso_date, ph_date_of};

use crate::audit::NewAuditEntry;
use crate::bank_accounts::{BankAccount, get_bank_account};
use crate::database::Database;
use crate::error::{StorageError, StorageResult};
use crate::json::{JsonObject, array};
use crate::opening_balances::start_date;
use crate::rcds::period_of;
use crate::users::{Actor, utc_text};

/// Deposits on one page of the list.
pub const DEPOSIT_PAGE_SIZE: u32 = 50;

/// Money that is or can be deposited.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DepositItem {
    /// Which money.
    pub source: DepositSource,
    /// The RCD's number, or the opening line's description.
    pub description: String,
    /// The last day the RCD covers, `YYYY-MM-DD`, or the start date.
    pub date: String,
    /// Cash or checks.
    pub form: MoneyForm,
    /// The amount.
    pub amount: Money,
}

/// A checked deposit, before it is posted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DepositPreview {
    /// The date, `YYYY-MM-DD`.
    pub date: String,
    /// The bank account.
    pub account: BankAccount,
    /// The slip's reference.
    pub reference: String,
    /// What it covers.
    pub items: Vec<DepositItem>,
    /// The sum of what it covers.
    pub total: Money,
}

/// One posted or cancelled deposit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Deposit {
    /// The row id.
    pub id: i64,
    /// The date, `YYYY-MM-DD`.
    pub date: String,
    /// The bank and account number.
    pub account: String,
    /// The slip's reference.
    pub reference: String,
    /// The amount.
    pub total: Money,
    /// Why it was cancelled, or `None` while posted.
    pub reason: Option<String>,
    /// `true` while it is posted and its month is open.
    pub can_cancel: bool,
}

/// One page of deposits, newest first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DepositPage {
    /// The deposits.
    pub deposits: Vec<Deposit>,
    /// The page shown, from 1.
    pub page: u32,
    /// Pages in the list (at least 1).
    pub pages: u32,
    /// Deposits in the list.
    pub total: u32,
}

/// Everything not in a posted deposit, oldest first: the money on hand at
/// the start, then the cash and the checks of each posted RCD.
pub fn undeposited(connection: &Connection) -> StorageResult<Vec<DepositItem>> {
    let mut statement = connection.prepare(
        "WITH money AS ( \
             SELECT NULL AS rcd_id, o.id AS opening_id, o.description AS description, \
                 (SELECT start_date FROM opening_balances) AS date, o.form AS form, \
                 o.amount_centavos AS amount \
             FROM opening_cash_items o WHERE o.replaced_at IS NULL \
             UNION ALL \
             SELECT id, NULL, number, to_date, 'cash', cash_centavos \
             FROM rcds WHERE status = 'posted' AND cash_centavos > 0 \
             UNION ALL \
             SELECT id, NULL, number, to_date, 'check', check_centavos \
             FROM rcds WHERE status = 'posted' AND check_centavos > 0 \
         ) \
         SELECT rcd_id, opening_id, description, date, form, amount FROM money m \
         WHERE NOT EXISTS ( \
             SELECT 1 FROM deposit_items i JOIN deposits d ON d.id = i.deposit_id \
             WHERE d.status = 'posted' AND i.form = m.form AND i.rcd_id IS m.rcd_id \
                 AND i.opening_cash_item_id IS m.opening_id) \
         ORDER BY rcd_id IS NOT NULL, rcd_id, opening_id, form",
    )?;
    collect_items(statement.query_map([], item_row)?)
}

/// Checks a deposit and works out its amount. Saves nothing.
///
/// # Errors
/// A rule error for what was typed; [`StorageError::RecordNotFound`] for an
/// unknown bank account; [`StorageError::DepositRefused`] for everything
/// else that stops it.
pub fn preview_deposit(
    connection: &Connection,
    details: &DepositDetails,
    now: DateTime<Utc>,
) -> StorageResult<DepositPreview> {
    Ok(check(connection, &details.validated(ph_date_of(now))?)?.0)
}

/// Posts a deposit and returns its id.
///
/// # Errors
/// [`StorageError::PermissionDenied`] without `deposits.post`; everything
/// [`preview_deposit`] refuses; [`StorageError::AuditChainBroken`] while the
/// audit log failed its check.
pub fn post_deposit(
    database: &mut Database,
    actor: &Actor,
    details: &DepositDetails,
    now: DateTime<Utc>,
) -> StorageResult<i64> {
    actor.require(Permission::DepositsPost)?;
    let valid = details.validated(ph_date_of(now))?;
    database.write(|tx| {
        let c = tx.connection();
        let (deposit, period_id) = check(c, &valid)?;
        c.execute(
            "INSERT INTO deposits (deposit_date, period_id, bank_account_id, reference, \
             item_count, total_centavos, status, created_by_user_id, created_at) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'posted', ?7, ?8)",
            (
                &deposit.date,
                period_id,
                deposit.account.id,
                &deposit.reference,
                i64::try_from(deposit.items.len()).unwrap_or(i64::MAX),
                deposit.total.centavos(),
                actor.user_id,
                utc_text(now),
            ),
        )?;
        let id = c.last_insert_rowid();
        for item in &deposit.items {
            let (rcd, opening) = match item.source {
                DepositSource::Rcd { id, .. } => (Some(id), None),
                DepositSource::Opening { id } => (None, Some(id)),
            };
            c.execute(
                "INSERT INTO deposit_items (deposit_id, rcd_id, opening_cash_item_id, form, \
                 amount_centavos) VALUES (?1, ?2, ?3, ?4, ?5)",
                (id, rcd, opening, item.form.key(), item.amount.centavos()),
            )?;
        }
        let entity_id = id.to_string();
        tx.record(
            &NewAuditEntry::new("deposits.post", "deposit")
                .by_user(actor.user_id)
                .entity_id(&entity_id)
                .after(&posted_json(&deposit)),
        )?;
        Ok(id)
    })
}

/// Cancels posted deposit `id`. What it covered is undeposited again.
///
/// # Errors
/// [`StorageError::PermissionDenied`] without `transactions.cancel`; a rule
/// error without a reason; [`StorageError::RecordNotFound`];
/// [`StorageError::DepositNotCancellable`];
/// [`StorageError::AuditChainBroken`].
pub fn cancel_deposit(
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
        let deposit = summary(c, id)?;
        let refuse = |reason| Err(StorageError::DepositNotCancellable { reason });
        if deposit.reason.is_some() {
            return refuse("it is already cancelled");
        }
        if !deposit.can_cancel {
            return refuse("its month is closed");
        }
        c.execute(
            "UPDATE deposits SET status = 'cancelled', status_reason = ?1, status_at = ?2, \
             status_by_user_id = ?3 WHERE id = ?4",
            (&reason, utc_text(now), actor.user_id, id),
        )?;
        let entity_id = id.to_string();
        let state = |status: &str| {
            JsonObject::new()
                .string("reference", &deposit.reference)
                .string("status", status)
        };
        tx.record(
            &NewAuditEntry::new("deposits.cancel", "deposit")
                .by_user(actor.user_id)
                .entity_id(&entity_id)
                .before(
                    &state("posted")
                        .number("total_centavos", deposit.total.centavos())
                        .finish(),
                )
                .after(&state("cancelled").string("reason", &reason).finish()),
        )?;
        Ok(())
    })
}

/// Checks `valid` against the stored records. Returns the deposit and its
/// accounting period.
fn check(connection: &Connection, valid: &ValidDeposit) -> StorageResult<(DepositPreview, i64)> {
    fn refuse<T>(reason: impl Into<String>) -> StorageResult<T> {
        Err(StorageError::DepositRefused {
            reason: reason.into(),
        })
    }
    let date = format_iso_date(valid.date);
    let Some(start) = start_date(connection)? else {
        return refuse("save the opening balances first, on the Opening balances tab");
    };
    if date < start {
        return refuse(format!("the records in this app start on {start}"));
    }
    let account = get_bank_account(connection, valid.bank_account_id)?;
    if !account.is_active {
        return refuse("the bank account is not active");
    }
    let items: Vec<DepositItem> = undeposited(connection)?
        .into_iter()
        .filter(|item| valid.sources.contains(&item.source))
        .collect();
    if items.len() != valid.sources.len() {
        return refuse("something ticked was already deposited or is no longer posted");
    }
    if let Some(item) = items.iter().find(|item| item.date > date) {
        return refuse(format!(
            "RCD {} has collections up to {}, after the deposit date",
            item.description, item.date
        ));
    }
    let period = match period_of(connection, &date)? {
        Some(period) if period.is_open => period,
        Some(_) => return refuse("its month is closed"),
        None => {
            return refuse("its fiscal year has not been created. Add it on the Fiscal years page");
        }
    };
    let total = Money::checked_sum(items.iter().map(|item| item.amount))?;
    Ok((
        DepositPreview {
            date,
            account,
            reference: valid.reference.clone(),
            items,
            total,
        },
        period.id,
    ))
}

// ----- Rows --------------------------------------------------------------------

const SUMMARY: &str = "SELECT d.id, d.deposit_date, b.bank_name || ' ' || b.account_number, \
     d.reference, d.total_centavos, d.status_reason, \
     d.status = 'posted' AND p.status = 'open' AND y.status = 'open' \
     FROM deposits d JOIN bank_accounts b ON b.id = d.bank_account_id \
     JOIN accounting_periods p ON p.id = d.period_id \
     JOIN fiscal_years y ON y.id = p.fiscal_year_id";

fn summary_row(row: &Row<'_>) -> rusqlite::Result<Deposit> {
    Ok(Deposit {
        id: row.get(0)?,
        date: row.get(1)?,
        account: row.get(2)?,
        reference: row.get(3)?,
        total: Money::from_centavos(row.get(4)?),
        reason: row.get(5)?,
        can_cancel: row.get(6)?,
    })
}

fn summary(connection: &Connection, id: i64) -> StorageResult<Deposit> {
    connection
        .query_row(&format!("{SUMMARY} WHERE d.id = ?1"), [id], summary_row)
        .optional()?
        .ok_or(StorageError::RecordNotFound { what: "deposit" })
}

/// One page of deposits, newest date first, cancelled ones included. A page
/// past the end shows the last page.
pub fn list_deposits(connection: &Connection, page: u32) -> StorageResult<DepositPage> {
    let total: u32 = connection.query_row("SELECT count(*) FROM deposits", [], |row| row.get(0))?;
    let pages = total.div_ceil(DEPOSIT_PAGE_SIZE).max(1);
    let page = page.clamp(1, pages);
    let offset = i64::from(page - 1) * i64::from(DEPOSIT_PAGE_SIZE);
    let mut statement = connection.prepare(&format!(
        "{SUMMARY} ORDER BY d.deposit_date DESC, d.id DESC LIMIT ?1 OFFSET ?2"
    ))?;
    Ok(DepositPage {
        deposits: statement
            .query_map((DEPOSIT_PAGE_SIZE, offset), summary_row)?
            .collect::<Result<_, _>>()?,
        page,
        pages,
        total,
    })
}

/// Deposit `id` and what it covers.
///
/// # Errors
/// [`StorageError::RecordNotFound`].
pub fn get_deposit(connection: &Connection, id: i64) -> StorageResult<(Deposit, Vec<DepositItem>)> {
    let deposit = summary(connection, id)?;
    let mut statement = connection.prepare(
        "SELECT i.rcd_id, i.opening_cash_item_id, coalesce(r.number, o.description), \
         coalesce(r.to_date, (SELECT start_date FROM opening_balances)), i.form, \
         i.amount_centavos FROM deposit_items i LEFT JOIN rcds r ON r.id = i.rcd_id \
         LEFT JOIN opening_cash_items o ON o.id = i.opening_cash_item_id \
         WHERE i.deposit_id = ?1 ORDER BY i.id",
    )?;
    let items = collect_items(statement.query_map([id], item_row)?)?;
    Ok((deposit, items))
}

/// The posted deposits that cover RCD `rcd_id`, oldest first, each with how
/// much of that RCD it covers.
pub fn deposits_of_rcd(
    connection: &Connection,
    rcd_id: i64,
) -> StorageResult<Vec<(Deposit, Money)>> {
    let mut statement = connection.prepare(&format!(
        "SELECT s.*, (SELECT sum(amount_centavos) FROM deposit_items \
             WHERE deposit_id = s.id AND rcd_id = ?1) \
         FROM ({SUMMARY} WHERE d.status = 'posted' AND d.id IN ( \
             SELECT deposit_id FROM deposit_items WHERE rcd_id = ?1)) s \
         ORDER BY s.deposit_date, s.id"
    ))?;
    Ok(statement
        .query_map([rcd_id], |row| {
            Ok((summary_row(row)?, Money::from_centavos(row.get(7)?)))
        })?
        .collect::<Result<_, _>>()?)
}

type ItemRow = (Option<i64>, Option<i64>, String, String, String, i64);

fn item_row(row: &Row<'_>) -> rusqlite::Result<ItemRow> {
    Ok((
        row.get(0)?,
        row.get(1)?,
        row.get(2)?,
        row.get(3)?,
        row.get(4)?,
        row.get(5)?,
    ))
}

fn collect_items(
    rows: impl Iterator<Item = rusqlite::Result<ItemRow>>,
) -> StorageResult<Vec<DepositItem>> {
    rows.map(|row| {
        let (rcd, opening, description, date, form, amount) = row?;
        let form = MoneyForm::from_key(&form)?;
        // The table allows exactly one of the two.
        let source = match (rcd, opening) {
            (Some(id), _) => DepositSource::Rcd { id, form },
            (None, Some(id)) => DepositSource::Opening { id },
            (None, None) => return Err(StorageError::RecordNotFound { what: "deposit" }),
        };
        Ok(DepositItem {
            source,
            description,
            date,
            form,
            amount: Money::from_centavos(amount),
        })
    })
    .collect()
}

fn posted_json(deposit: &DepositPreview) -> String {
    let items: Vec<String> = deposit
        .items
        .iter()
        .map(|item| {
            JsonObject::new()
                .string("item", &item.description)
                .string("form", item.form.key())
                .number("amount_centavos", item.amount.centavos())
                .finish()
        })
        .collect();
    JsonObject::new()
        .string("date", &deposit.date)
        .string("account", &deposit.account.label())
        .string("reference", &deposit.reference)
        .number("total_centavos", deposit.total.centavos())
        .raw("items", &array(&items))
        .finish()
}
