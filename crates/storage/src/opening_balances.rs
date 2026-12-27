//! Opening balances (M3-02, decision 0017): the first month in the
//! cashbooks, the undeposited money on hand on its first day, and each bank
//! account's balance.
//!
//! They can be corrected until a posted deposit uses the money on hand or
//! the start month is closed. Nothing can be dated before the start month.
//! A correction keeps the replaced lines, so a cancelled deposit that used
//! them stays readable.
//!
//! Every change needs [`Permission::FiscalYearsManage`] (the Treasurer),
//! checked here as well as by the command guard, and is audited in the same
//! transaction.

use std::collections::BTreeMap;

use chrono::{DateTime, NaiveDate, Utc};
use rusqlite::{Connection, OptionalExtension};
use treasurer_core::deposits::{
    MoneyForm, OpeningLine, OpeningLineDetails, opening_balance, opening_lines,
};
use treasurer_core::{Money, Permission, format_iso_date, parse_iso_date, ph_date_of};

use crate::audit::NewAuditEntry;
use crate::bank_accounts::{BankAccount, list_bank_accounts};
use crate::database::Database;
use crate::error::{StorageError, StorageResult};
use crate::json::{JsonObject, array};
use crate::rcds::period_of;
use crate::users::{Actor, utc_text};

/// The opening balances as typed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OpeningDetails {
    /// The accounting period that is the start month.
    pub start_period_id: i64,
    /// The undeposited money on hand. Empty for none.
    pub lines: Vec<OpeningLineDetails>,
    /// Each bank account's id and balance. Every account must be here.
    pub accounts: Vec<(i64, String)>,
}

/// Checked opening balances, ready to save.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpeningSummary {
    /// The first day of the start month.
    pub start: NaiveDate,
    /// The undeposited money on hand.
    pub lines: Vec<OpeningLine>,
    /// Its cash.
    pub cash: Money,
    /// Its checks.
    pub check: Money,
    /// Each bank account and its balance.
    pub accounts: Vec<(BankAccount, Money)>,
}

/// The saved opening balances. The bank balances are on the accounts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpeningBalances {
    /// The first day of the start month, `YYYY-MM-01`.
    pub start_date: String,
    /// The undeposited money on hand, in the order typed.
    pub lines: Vec<OpeningLine>,
    /// Why they can no longer be corrected, or `None` while they can.
    pub locked: Option<&'static str>,
}

/// The first day of the start month, once it was set.
pub(crate) fn start_date(connection: &Connection) -> StorageResult<Option<String>> {
    Ok(connection
        .query_row("SELECT start_date FROM opening_balances", [], |row| {
            row.get(0)
        })
        .optional()?)
}

/// The saved opening balances, or `None` before the first save.
pub fn get_opening_balances(connection: &Connection) -> StorageResult<Option<OpeningBalances>> {
    let Some(start_date) = start_date(connection)? else {
        return Ok(None);
    };
    Ok(Some(OpeningBalances {
        lines: saved_lines(connection)?,
        locked: lock_reason(connection, &start_date)?,
        start_date,
    }))
}

/// The months that can be the start month, oldest first, as the accounting
/// period's id and first day: open, begun, and not after the oldest record in
/// effect.
pub fn start_months(
    connection: &Connection,
    now: DateTime<Utc>,
) -> StorageResult<Vec<(i64, NaiveDate)>> {
    let limit = match oldest_record(connection)? {
        Some((_, oldest)) => oldest,
        None => format_iso_date(ph_date_of(now)),
    };
    let mut statement = connection.prepare(
        "SELECT p.id, p.start_date FROM accounting_periods p \
         JOIN fiscal_years y ON y.id = p.fiscal_year_id \
         WHERE p.status = 'open' AND y.status = 'open' AND p.start_date <= ?1 \
         ORDER BY p.start_date",
    )?;
    let months: Vec<(i64, String)> = statement
        .query_map([limit], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<Result<_, _>>()?;
    months
        .into_iter()
        .map(|(id, date)| Ok((id, parse_iso_date(&date)?)))
        .collect()
}

/// Checks opening balances without saving anything.
///
/// # Errors
/// A rule error for what was typed; [`StorageError::StartMonthRefused`];
/// [`StorageError::OpeningBalancesLocked`];
/// [`StorageError::RecordNotFound`] when a bank account is missing or
/// unknown.
pub fn preview_opening_balances(
    connection: &Connection,
    details: &OpeningDetails,
    now: DateTime<Utc>,
) -> StorageResult<OpeningSummary> {
    if let Some(saved) = start_date(connection)?
        && let Some(reason) = lock_reason(connection, &saved)?
    {
        return Err(StorageError::OpeningBalancesLocked { reason });
    }
    let months = start_months(connection, now)?;
    let Some(&(_, start)) = months.iter().find(|(id, _)| *id == details.start_period_id) else {
        return Err(StorageError::StartMonthRefused {
            reason: match oldest_record(connection)? {
                Some((what, oldest)) => format!(
                    "choose an open month on or before the oldest {what} in the app, dated {oldest}"
                ),
                None => "choose an open month that has begun".to_owned(),
            },
        });
    };
    let lines = opening_lines(&details.lines)?;
    let sum = |form: MoneyForm| {
        Money::checked_sum(
            lines
                .iter()
                .filter(|line| line.form == form)
                .map(|line| line.amount),
        )
    };
    let (cash, check) = (sum(MoneyForm::Cash)?, sum(MoneyForm::Check)?);

    let mut typed: BTreeMap<i64, &str> = details
        .accounts
        .iter()
        .map(|(id, amount)| (*id, amount.as_str()))
        .collect();
    let missing = StorageError::RecordNotFound {
        what: "bank account",
    };
    if typed.len() != details.accounts.len() {
        return Err(missing);
    }
    let mut accounts = Vec::new();
    for account in list_bank_accounts(connection)? {
        // An account left out would silently keep another balance.
        let Some(amount) = typed.remove(&account.id) else {
            return Err(missing);
        };
        accounts.push((account, opening_balance(amount)?));
    }
    if !typed.is_empty() {
        return Err(missing);
    }
    Ok(OpeningSummary {
        start,
        lines,
        cash,
        check,
        accounts,
    })
}

/// Saves the opening balances, or corrects them. Returns `true` if anything
/// changed.
///
/// # Errors
/// [`StorageError::PermissionDenied`] without `fiscal_years.manage`;
/// everything [`preview_opening_balances`] refuses;
/// [`StorageError::AuditChainBroken`] while the audit log failed its check.
pub fn save_opening_balances(
    database: &mut Database,
    actor: &Actor,
    details: &OpeningDetails,
    now: DateTime<Utc>,
) -> StorageResult<bool> {
    actor.require(Permission::FiscalYearsManage)?;
    database.write(|tx| {
        let c = tx.connection();
        let new = preview_opening_balances(c, details, now)?;
        let start = format_iso_date(new.start);
        let old = get_opening_balances(c)?;
        let before = old.as_ref().map(|old| {
            let accounts: Vec<_> = new.accounts.iter().map(|(a, _)| (a, a.opening)).collect();
            balances_json(&old.start_date, &old.lines, &accounts)
        });
        let accounts: Vec<_> = new.accounts.iter().map(|(a, m)| (a, *m)).collect();
        let after = balances_json(&start, &new.lines, &accounts);
        if before.as_ref() == Some(&after) {
            return Ok(false);
        }
        let at = utc_text(now);
        c.execute(
            "UPDATE opening_balances SET start_date = ?1, updated_at = ?2 WHERE id = 1",
            (&start, &at),
        )?;
        c.execute(
            "INSERT INTO opening_balances (id, start_date, created_by_user_id, created_at, \
             updated_at) SELECT 1, ?1, ?2, ?3, ?3 \
             WHERE NOT EXISTS (SELECT 1 FROM opening_balances)",
            (&start, actor.user_id, &at),
        )?;
        if old.is_none_or(|old| old.lines != new.lines || old.start_date != start) {
            c.execute(
                "UPDATE opening_cash_items SET replaced_at = ?1 WHERE replaced_at IS NULL",
                [&at],
            )?;
            for line in &new.lines {
                c.execute(
                    "INSERT INTO opening_cash_items (description, form, amount_centavos, \
                     start_date, created_by_user_id, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                    (
                        &line.description,
                        line.form.key(),
                        line.amount.centavos(),
                        &start,
                        actor.user_id,
                        &at,
                    ),
                )?;
            }
        }
        for (account, opening) in &new.accounts {
            if account.opening != *opening {
                c.execute(
                    "UPDATE bank_accounts SET opening_centavos = ?1, updated_at = ?2 \
                     WHERE id = ?3",
                    (opening.centavos(), &at, account.id),
                )?;
            }
        }
        let mut entry = NewAuditEntry::new("opening_balances.save", "opening_balances")
            .by_user(actor.user_id)
            .entity_id("1")
            .after(&after);
        if let Some(before) = &before {
            entry = entry.before(before);
        }
        tx.record(&entry)?;
        Ok(true)
    })
}

/// Why saved opening balances are final, or `None` while they are not.
fn lock_reason(connection: &Connection, start: &str) -> StorageResult<Option<&'static str>> {
    let used: bool = connection.query_row(
        "SELECT EXISTS (SELECT 1 FROM deposit_items i JOIN deposits d ON d.id = i.deposit_id \
         WHERE i.opening_cash_item_id IS NOT NULL AND d.status = 'posted')",
        [],
        |row| row.get(0),
    )?;
    if used {
        return Ok(Some(
            "a deposit uses the money on hand. Cancel that deposit first",
        ));
    }
    if !period_of(connection, start)?.is_some_and(|period| period.is_open) {
        return Ok(Some("the start month is closed"));
    }
    Ok(None)
}

/// What the oldest record is, and its date: a receipt in effect or
/// cancelled, or a posted bank credit or voucher.
fn oldest_record(connection: &Connection) -> StorageResult<Option<(String, String)>> {
    Ok(connection
        .query_row(
            "SELECT what, date FROM ( \
                 SELECT 'receipt' AS what, min(receipt_date) AS date FROM official_receipts \
                 WHERE status <> 'replaced' \
                 UNION ALL \
                 SELECT 'bank credit', min(credit_date) FROM bank_credits \
                 WHERE status = 'posted' \
                 UNION ALL \
                 SELECT 'voucher', min(voucher_date) FROM vouchers \
                 WHERE status = 'posted') \
             WHERE date IS NOT NULL ORDER BY date LIMIT 1",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?)
}

fn saved_lines(connection: &Connection) -> StorageResult<Vec<OpeningLine>> {
    let mut statement = connection.prepare(
        "SELECT description, form, amount_centavos FROM opening_cash_items \
         WHERE replaced_at IS NULL ORDER BY id",
    )?;
    let rows: Vec<(String, String, i64)> = statement
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?
        .collect::<Result<_, _>>()?;
    rows.into_iter()
        .map(|(description, form, amount)| {
            Ok(OpeningLine {
                description,
                form: MoneyForm::from_key(&form)?,
                amount: Money::from_centavos(amount),
            })
        })
        .collect()
}

fn balances_json(start: &str, lines: &[OpeningLine], accounts: &[(&BankAccount, Money)]) -> String {
    let lines: Vec<String> = lines
        .iter()
        .map(|line| {
            JsonObject::new()
                .string("description", &line.description)
                .string("form", line.form.key())
                .number("amount_centavos", line.amount.centavos())
                .finish()
        })
        .collect();
    let accounts: Vec<String> = accounts
        .iter()
        .map(|(account, opening)| {
            JsonObject::new()
                .string("account", &account.label())
                .number("amount_centavos", opening.centavos())
                .finish()
        })
        .collect();
    JsonObject::new()
        .string("start_date", start)
        .raw("on_hand", &array(&lines))
        .raw("bank_accounts", &array(&accounts))
        .finish()
}
