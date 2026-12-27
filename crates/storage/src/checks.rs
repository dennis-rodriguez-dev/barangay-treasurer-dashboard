//! The check register (M6-07, decision 0021): every check number used in the
//! app, cancelled ones included, and replacing a spoiled check.
//!
//! Nothing here computes a balance. The issued checks of a bank account and
//! month are the same ones its cashbook pays out.

use chrono::{DateTime, Utc};
use rusqlite::{Connection, OptionalExtension};
use treasurer_core::disbursements::check_number;
use treasurer_core::receipts::status_reason;
use treasurer_core::{Money, Permission};

use crate::audit::NewAuditEntry;
use crate::database::Database;
use crate::error::{StorageError, StorageResult};
use crate::json::JsonObject;
use crate::users::{Actor, utc_text};
use crate::vouchers::check_number_used;

/// Checks on one page of the register.
pub const CHECK_PAGE_SIZE: u32 = 50;

/// One check number used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Check {
    /// The row id.
    pub id: i64,
    /// The voucher's date, `YYYY-MM-DD`.
    pub date: String,
    /// The number as printed on the check.
    pub number: String,
    /// The bank and account number.
    pub account: String,
    /// The number of its voucher.
    pub voucher: String,
    /// Who it pays.
    pub payee: String,
    /// The amount written on it.
    pub amount: Money,
    /// Why it was cancelled, or `None` while it is issued.
    pub reason: Option<String>,
}

/// Which checks to list. `None` lists all.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CheckFilter {
    /// Only this bank account.
    pub bank_account_id: Option<i64>,
    /// Only this accounting period.
    pub period_id: Option<i64>,
}

/// One page of the register, newest first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckRegister {
    /// The checks.
    pub checks: Vec<Check>,
    /// The page shown, from 1.
    pub page: u32,
    /// Pages in the list (at least 1).
    pub pages: u32,
    /// Issued checks on all pages.
    pub issued: u32,
    /// Cancelled checks on all pages.
    pub cancelled: u32,
    /// What the issued checks on all pages add up to.
    pub issued_total: Money,
}

const ROWS: &str = "FROM checks k JOIN vouchers v ON v.id = k.voucher_id \
     JOIN bank_accounts b ON b.id = k.bank_account_id \
     WHERE (?1 IS NULL OR k.bank_account_id = ?1) AND (?2 IS NULL OR v.period_id = ?2)";

fn check_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Check> {
    Ok(Check {
        id: row.get(0)?,
        date: row.get(1)?,
        number: row.get(2)?,
        account: row.get(3)?,
        voucher: row.get(4)?,
        payee: row.get(5)?,
        amount: Money::from_centavos(row.get(6)?),
        reason: row.get(7)?,
    })
}

const COLUMNS: &str = "SELECT k.id, v.voucher_date, k.check_number, \
     b.bank_name || ' ' || b.account_number, v.number, v.payee_name, v.total_centavos, \
     k.status_reason";

/// One page of the check register, newest date first. A page past the end
/// shows the last page.
pub fn list_checks(
    connection: &Connection,
    filter: CheckFilter,
    page: u32,
) -> StorageResult<CheckRegister> {
    let filter = (filter.bank_account_id, filter.period_id);
    let (issued, cancelled, issued_total) = connection.query_row(
        &format!(
            "SELECT count(*) FILTER (WHERE k.status = 'issued'), \
             count(*) FILTER (WHERE k.status <> 'issued'), \
             coalesce(sum(v.total_centavos) FILTER (WHERE k.status = 'issued'), 0) {ROWS}"
        ),
        filter,
        |row| {
            Ok((
                row.get::<_, u32>(0)?,
                row.get::<_, u32>(1)?,
                row.get::<_, i64>(2)?,
            ))
        },
    )?;
    let pages = (issued + cancelled).div_ceil(CHECK_PAGE_SIZE).max(1);
    let page = page.clamp(1, pages);
    let offset = i64::from(page - 1) * i64::from(CHECK_PAGE_SIZE);
    let mut statement = connection.prepare(&format!(
        "{COLUMNS} {ROWS} ORDER BY v.voucher_date DESC, k.id DESC LIMIT ?3 OFFSET ?4"
    ))?;
    Ok(CheckRegister {
        checks: statement
            .query_map((filter.0, filter.1, CHECK_PAGE_SIZE, offset), check_row)?
            .collect::<Result<_, _>>()?,
        page,
        pages,
        issued,
        cancelled,
        issued_total: Money::from_centavos(issued_total),
    })
}

/// Every check of voucher `id`, the first one first.
pub fn checks_of(connection: &Connection, voucher_id: i64) -> StorageResult<Vec<Check>> {
    let mut statement = connection.prepare(&format!(
        "{COLUMNS} FROM checks k JOIN vouchers v ON v.id = k.voucher_id \
         JOIN bank_accounts b ON b.id = k.bank_account_id WHERE v.id = ?1 ORDER BY k.id"
    ))?;
    Ok(statement
        .query_map([voucher_id], check_row)?
        .collect::<Result<_, _>>()?)
}

/// Replaces the spoiled check of voucher `voucher_id` with number `number`.
/// The date, payee and amount stay, and the old number stays in the register
/// as cancelled.
///
/// # Errors
/// [`StorageError::PermissionDenied`] without `checks.post`; a rule error for
/// the number or without a reason; [`StorageError::RecordNotFound`];
/// [`StorageError::CheckNotReplaced`]; [`StorageError::AuditChainBroken`].
pub fn replace_check(
    database: &mut Database,
    actor: &Actor,
    voucher_id: i64,
    number: &str,
    reason: &str,
    now: DateTime<Utc>,
) -> StorageResult<()> {
    actor.require(Permission::ChecksPost)?;
    let number = check_number(number)?;
    let reason = status_reason(reason)?;
    database.write(|tx| {
        let c = tx.connection();
        let refuse = |reason: String| Err(StorageError::CheckNotReplaced { reason });
        let (voucher, bank_account_id, is_posted, is_open) = c
            .query_row(
                "SELECT v.number, v.bank_account_id, v.status = 'posted', \
                 p.status = 'open' AND y.status = 'open' \
                 FROM vouchers v JOIN accounting_periods p ON p.id = v.period_id \
                 JOIN fiscal_years y ON y.id = v.fiscal_year_id WHERE v.id = ?1",
                [voucher_id],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, i64>(1)?,
                        row.get::<_, bool>(2)?,
                        row.get::<_, bool>(3)?,
                    ))
                },
            )
            .optional()?
            .ok_or(StorageError::RecordNotFound { what: "voucher" })?;
        if !is_posted {
            return refuse("its voucher is cancelled".into());
        }
        if !is_open {
            return refuse("its month is closed".into());
        }
        if let Some(reason) = check_number_used(c, bank_account_id, &number)? {
            return refuse(reason);
        }
        let (old_id, old_number): (i64, String) = c.query_row(
            "SELECT id, check_number FROM checks WHERE voucher_id = ?1 AND status = 'issued'",
            [voucher_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;
        let at = utc_text(now);
        c.execute(
            "UPDATE checks SET status = 'cancelled', status_reason = ?1, status_at = ?2, \
             status_by_user_id = ?3 WHERE id = ?4",
            (&reason, &at, actor.user_id, old_id),
        )?;
        c.execute(
            "INSERT INTO checks (voucher_id, bank_account_id, check_number, status, \
             created_by_user_id, created_at) VALUES (?1, ?2, ?3, 'issued', ?4, ?5)",
            (voucher_id, bank_account_id, &number, actor.user_id, &at),
        )?;
        let state = |check: &str| {
            JsonObject::new()
                .string("voucher", &voucher)
                .string("check_number", check)
        };
        tx.record(
            &NewAuditEntry::new("checks.replace", "voucher")
                .by_user(actor.user_id)
                .entity_id(&voucher_id.to_string())
                .before(&state(&old_number).finish())
                .after(&state(&number).string("reason", &reason).finish()),
        )?;
        Ok(())
    })
}
