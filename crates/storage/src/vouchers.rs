//! Disbursement vouchers and their checks (M6, decision 0021).
//!
//! A voucher is posted together with its check, on one date. Each line is an
//! obligation of one budget item, and no item ever has more obligated than
//! appropriated, on any date. A posted voucher is final: it can only be
//! cancelled with a reason while its month is open, which cancels its check
//! too. Voucher and check numbers are never reused.
//!
//! Posting needs [`Permission::DisbursementsPost`] and cancelling
//! [`Permission::TransactionsCancel`]. Every change is audited in the same
//! transaction. The register of the checks, and replacing a spoiled one, are
//! in [`crate::checks`].

use std::collections::BTreeMap;

use chrono::{DateTime, Datelike, NaiveDate, Utc};
use rusqlite::{Connection, OptionalExtension, Row};
use treasurer_core::disbursements::{PayeeDetails, ValidVoucher, VoucherDetails, available_from};
use treasurer_core::receipts::status_reason;
use treasurer_core::{
    Money, NumberPattern, Permission, SettingKey, format_iso_date, format_long_date,
    parse_iso_date, ph_date_of,
};

use crate::accounts::escape_like;
use crate::audit::NewAuditEntry;
use crate::bank_accounts::{BankAccount, get_bank_account};
use crate::budget::{BudgetLine, continuing_items, posted_items};
use crate::cashbook::bank_balance_from;
use crate::database::Database;
use crate::error::{StorageError, StorageResult};
use crate::json::{JsonObject, array};
use crate::opening_balances::start_date;
use crate::profile::{get_profile, printed_names};
use crate::rcds::{Period, period_of};
use crate::settings::setting_value;
use crate::suppliers::get_supplier;
use crate::users::{Actor, utc_text};

/// Who a voucher pays, as printed on it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Payee {
    /// The supplier it was picked from, if any.
    pub supplier_id: Option<i64>,
    /// The name.
    pub name: String,
    /// The address, or empty.
    pub address: String,
    /// The TIN, or empty.
    pub tin: String,
}

/// One budget item a voucher is charged to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoucherItem {
    /// The account and fund, and the year of a continuing item.
    pub label: String,
    /// What this voucher obligates.
    pub amount: Money,
    /// What can be obligated on the voucher's date, before this voucher.
    pub available: Money,
}

/// A checked voucher, before it is posted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoucherPreview {
    /// The checked voucher with its total.
    pub voucher: ValidVoucher,
    /// Who is paid.
    pub payee: Payee,
    /// The bank account the check is drawn on.
    pub account: BankAccount,
    /// What it is charged to.
    pub items: Vec<VoucherItem>,
    /// The lowest balance of the bank book on the voucher's date or later,
    /// before this check. A larger check is allowed, because a bank credit
    /// may be entered late (rule 10).
    pub bank_balance: Money,
}

/// Vouchers on one page of the list.
pub const VOUCHER_PAGE_SIZE: u32 = 50;

/// One posted or cancelled voucher.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Voucher {
    /// The row id.
    pub id: i64,
    /// The voucher number.
    pub number: String,
    /// The date, `YYYY-MM-DD`.
    pub date: String,
    /// Who is paid, as printed.
    pub payee: Payee,
    /// What it is for.
    pub particulars: String,
    /// The bank and account number.
    pub account: String,
    /// Its check: the issued one, or the last one if it is cancelled.
    pub check_number: String,
    /// The amount.
    pub total: Money,
    /// Why it was cancelled, or `None` while posted.
    pub reason: Option<String>,
    /// `true` while it is posted and its month is open, so it can be
    /// cancelled and its check replaced.
    pub is_open: bool,
}

/// One page of vouchers, newest first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoucherPage {
    /// The vouchers.
    pub vouchers: Vec<Voucher>,
    /// The page shown, from 1.
    pub page: u32,
    /// Pages in the list (at least 1).
    pub pages: u32,
    /// Vouchers that match the search.
    pub total: u32,
}

/// A budget item a voucher can be charged to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChargeableItem {
    /// The budget item's id.
    pub id: i64,
    /// The account and fund, and the year of a continuing item.
    pub label: String,
    /// What can still be obligated on the date.
    pub available: Money,
}

/// Checks a voucher against the records and adds it up. Saves nothing.
///
/// # Errors
/// A rule error for what was typed; [`StorageError::RecordNotFound`] for an
/// unknown supplier, bank account or budget item;
/// [`StorageError::VoucherRefused`] for everything else that stops it.
pub fn preview_voucher(
    connection: &Connection,
    details: &VoucherDetails,
    now: DateTime<Utc>,
) -> StorageResult<VoucherPreview> {
    Ok(check(connection, details, now)?.0)
}

/// Posts a voucher with its check and returns its id.
///
/// # Errors
/// [`StorageError::PermissionDenied`] without `disbursements.post`;
/// everything [`preview_voucher`] refuses; [`StorageError::AuditChainBroken`]
/// while the audit log failed its check.
pub fn post_voucher(
    database: &mut Database,
    actor: &Actor,
    details: &VoucherDetails,
    now: DateTime<Utc>,
) -> StorageResult<i64> {
    actor.require(Permission::DisbursementsPost)?;
    database.write(|tx| {
        let c = tx.connection();
        let (checked, period) = check(c, details, now)?;
        let (names, missing) = printed_names(c)?;
        if let Some(reason) = missing {
            return refuse(reason);
        }
        let punong_barangay = get_profile(c)?
            .map(|profile| profile.signatories.punong_barangay_name)
            .unwrap_or_default();
        let voucher = &checked.voucher;
        let serial: u32 = c.query_row(
            "SELECT coalesce(max(serial), 0) + 1 FROM vouchers WHERE fiscal_year_id = ?1",
            [period.fiscal_year_id],
            |row| row.get(0),
        )?;
        let number = voucher_number(c, voucher.date, serial)?;
        let at = utc_text(now);
        c.prepare(
            "INSERT INTO vouchers (number, serial, fiscal_year_id, period_id, voucher_date, \
             supplier_id, payee_name, payee_address, payee_tin, particulars, bank_account_id, \
             line_count, total_centavos, barangay_name, municipality, province, treasurer_name, \
             punong_barangay_name, status, created_by_user_id, created_at) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, \
             ?17, ?18, 'posted', ?19, ?20)",
        )?
        .execute(rusqlite::params![
            &number,
            serial,
            period.fiscal_year_id,
            period.id,
            format_iso_date(voucher.date),
            checked.payee.supplier_id,
            &checked.payee.name,
            &checked.payee.address,
            &checked.payee.tin,
            &voucher.particulars,
            voucher.bank_account_id,
            i64::try_from(voucher.lines.len()).unwrap_or(i64::MAX),
            voucher.total.centavos(),
            &names.barangay_name,
            &names.municipality,
            &names.province,
            &names.treasurer_name,
            &punong_barangay,
            actor.user_id,
            &at,
        ])?;
        let id = c.last_insert_rowid();
        for (line_number, line) in (1_i64..).zip(&voucher.lines) {
            c.execute(
                "INSERT INTO voucher_lines (voucher_id, line_number, appropriation_id, \
                 amount_centavos) VALUES (?1, ?2, ?3, ?4)",
                (
                    id,
                    line_number,
                    line.appropriation_id,
                    line.amount.centavos(),
                ),
            )?;
        }
        c.execute(
            "INSERT INTO checks (voucher_id, bank_account_id, check_number, status, \
             created_by_user_id, created_at) VALUES (?1, ?2, ?3, 'issued', ?4, ?5)",
            (
                id,
                voucher.bank_account_id,
                &voucher.check_number,
                actor.user_id,
                &at,
            ),
        )?;
        tx.record(
            &NewAuditEntry::new("vouchers.post", "voucher")
                .by_user(actor.user_id)
                .entity_id(&id.to_string())
                .after(&posted_json(&number, &checked)),
        )?;
        Ok(id)
    })
}

/// Cancels posted voucher `id` and its check. Its budget items are free
/// again. Both numbers stay used.
///
/// # Errors
/// [`StorageError::PermissionDenied`] without `transactions.cancel`; a rule
/// error without a reason; [`StorageError::RecordNotFound`];
/// [`StorageError::VoucherNotCancellable`];
/// [`StorageError::AuditChainBroken`].
pub fn cancel_voucher(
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
        let (number, total, is_posted, is_open, check_number) = c
            .query_row(
                "SELECT v.number, v.total_centavos, v.status = 'posted', \
                 p.status = 'open' AND y.status = 'open', \
                 coalesce((SELECT check_number FROM checks \
                     WHERE voucher_id = v.id AND status = 'issued'), '') \
                 FROM vouchers v JOIN accounting_periods p ON p.id = v.period_id \
                 JOIN fiscal_years y ON y.id = v.fiscal_year_id WHERE v.id = ?1",
                [id],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, i64>(1)?,
                        row.get::<_, bool>(2)?,
                        row.get::<_, bool>(3)?,
                        row.get::<_, String>(4)?,
                    ))
                },
            )
            .optional()?
            .ok_or(StorageError::RecordNotFound { what: "voucher" })?;
        let refuse = |reason| Err(StorageError::VoucherNotCancellable { reason });
        if !is_posted {
            return refuse("it is already cancelled");
        }
        if !is_open {
            return refuse("its month is closed");
        }
        let at = utc_text(now);
        for sql in [
            // The check first: a voucher with an issued check stays posted.
            "UPDATE checks SET status = 'cancelled', status_reason = ?1, status_at = ?2, \
             status_by_user_id = ?3 WHERE voucher_id = ?4 AND status = 'issued'",
            "UPDATE vouchers SET status = 'cancelled', status_reason = ?1, status_at = ?2, \
             status_by_user_id = ?3 WHERE id = ?4",
        ] {
            c.execute(sql, (&reason, &at, actor.user_id, id))?;
        }
        let state = |status: &str| {
            JsonObject::new()
                .string("number", &number)
                .string("check_number", &check_number)
                .string("status", status)
        };
        tx.record(
            &NewAuditEntry::new("vouchers.cancel", "voucher")
                .by_user(actor.user_id)
                .entity_id(&id.to_string())
                .before(&state("posted").number("total_centavos", total).finish())
                .after(&state("cancelled").string("reason", &reason).finish()),
        )?;
        Ok(())
    })
}

fn refuse<T>(reason: impl Into<String>) -> StorageResult<T> {
    Err(StorageError::VoucherRefused {
        reason: reason.into(),
    })
}

/// Checks `details` against the stored records. Returns the voucher and its
/// accounting period.
fn check(
    connection: &Connection,
    details: &VoucherDetails,
    now: DateTime<Utc>,
) -> StorageResult<(VoucherPreview, Period)> {
    let voucher = details.validated(ph_date_of(now))?;
    let date = format_iso_date(voucher.date);
    let Some(start) = start_date(connection)? else {
        return refuse("save the opening balances first, on the Deposits page");
    };
    if date < start {
        return refuse(format!("the records in this app start on {start}"));
    }
    let period = match period_of(connection, &date)? {
        Some(period) if period.is_open => period,
        Some(_) => return refuse("its month is closed"),
        None => {
            return refuse("its fiscal year has not been created. Add it on the Fiscal years page");
        }
    };
    let payee = payee(connection, &voucher.payee)?;
    let account = get_bank_account(connection, voucher.bank_account_id)?;
    if !account.is_active {
        return refuse("the bank account is not active");
    }
    if let Some(reason) = check_number_used(connection, account.id, &voucher.check_number)? {
        return refuse(reason);
    }
    let mut items = Vec::with_capacity(voucher.lines.len());
    for line in &voucher.lines {
        let item = budget_item(connection, line.appropriation_id)?;
        let label = item.label(voucher.date.year());
        if item.year > voucher.date.year() {
            return refuse(format!("{label} is in a later year's budget"));
        }
        if item.year < voucher.date.year() && !item.is_continuing {
            return refuse(format!(
                "{label} lapsed at the end of its year, because it is not marked continuing"
            ));
        }
        let available = available(connection, line.appropriation_id, &date)?;
        if line.amount > available {
            return refuse(format!(
                "{label} has only {available} left to obligate on {}, counting later \
                 vouchers and budget changes",
                format_long_date(voucher.date)
            ));
        }
        items.push(VoucherItem {
            label,
            amount: line.amount,
            available,
        });
    }
    let bank_balance = bank_balance_from(connection, &account, &date)?;
    Ok((
        VoucherPreview {
            voucher,
            payee,
            account,
            items,
            bank_balance,
        },
        period,
    ))
}

/// Why a check number of a bank account cannot be used, if it is used
/// already, by a cancelled check too.
pub(crate) fn check_number_used(
    connection: &Connection,
    bank_account_id: i64,
    check_number: &str,
) -> StorageResult<Option<String>> {
    let used_by: Option<String> = connection
        .query_row(
            "SELECT v.number FROM checks c JOIN vouchers v ON v.id = c.voucher_id \
             WHERE c.bank_account_id = ?1 AND ltrim(c.check_number, '0') = ltrim(?2, '0')",
            (bank_account_id, check_number),
            |row| row.get(0),
        )
        .optional()?;
    Ok(used_by.map(|number| {
        format!("check {check_number} of this bank account is already used by voucher {number}")
    }))
}

fn payee(connection: &Connection, details: &PayeeDetails) -> StorageResult<Payee> {
    Ok(match details {
        PayeeDetails::Supplier(id) => {
            let supplier = get_supplier(connection, *id)?;
            if !supplier.is_active {
                return refuse("the supplier is not active");
            }
            Payee {
                supplier_id: Some(supplier.id),
                name: supplier.details.name,
                address: supplier.details.address,
                tin: supplier.details.tin,
            }
        }
        PayeeDetails::Typed { name, address, tin } => Payee {
            supplier_id: None,
            name: name.clone(),
            address: address.clone(),
            tin: tin.clone(),
        },
    })
}

struct BudgetItem {
    name: String,
    year: i32,
    is_continuing: bool,
}

impl BudgetItem {
    /// The account and fund, with the year if it is not `year`.
    fn label(&self, year: i32) -> String {
        if self.year == year {
            self.name.clone()
        } else {
            format!("{}, {}", self.name, self.year)
        }
    }
}

fn budget_item(connection: &Connection, id: i64) -> StorageResult<BudgetItem> {
    connection
        .query_row(
            "SELECT a.code || ' ' || a.title || ' (' || f.code || ')', y.year, x.is_continuing \
             FROM appropriations x JOIN fiscal_years y ON y.id = x.fiscal_year_id \
             JOIN funds f ON f.id = x.fund_id JOIN accounts a ON a.id = x.account_id \
             WHERE x.id = ?1",
            [id],
            |row| {
                Ok(BudgetItem {
                    name: row.get(0)?,
                    year: row.get(1)?,
                    is_continuing: row.get(2)?,
                })
            },
        )
        .optional()?
        .ok_or(StorageError::RecordNotFound {
            what: "budget item",
        })
}

/// What can still be obligated of budget item `id` on `date` without passing
/// its appropriation then or on any later day.
///
/// # Errors
/// A rule error if a balance is too large; [`StorageError::Sqlite`].
pub fn available(connection: &Connection, id: i64, date: &str) -> StorageResult<Money> {
    let mut annual = Money::ZERO;
    let mut changes = Vec::new();
    let mut statement = connection.prepare(
        "SELECT CASE e.kind WHEN 'annual' THEN NULL ELSE e.ordinance_date END, l.amount_centavos \
         FROM appropriations x \
         JOIN budget_entry_lines l ON l.fund_id = x.fund_id AND l.account_id = x.account_id \
         JOIN budget_entries e ON e.id = l.entry_id AND e.fiscal_year_id = x.fiscal_year_id \
         WHERE x.id = ?1 AND e.status = 'posted' \
         UNION ALL \
         SELECT v.voucher_date, -l.amount_centavos \
         FROM voucher_lines l JOIN vouchers v ON v.id = l.voucher_id \
         WHERE l.appropriation_id = ?1 AND v.status = 'posted'",
    )?;
    let rows = statement.query_map([id], |row| {
        Ok((
            row.get::<_, Option<String>>(0)?,
            Money::from_centavos(row.get(1)?),
        ))
    })?;
    for row in rows {
        match row? {
            (Some(day), change) => changes.push((day, change)),
            (None, amount) => annual = annual.checked_add(amount)?,
        }
    }
    Ok(available_from(annual, changes, date)?)
}

/// What is obligated of each budget item by vouchers dated `from` to `to`.
/// An item without obligations is left out.
pub(crate) fn obligated(
    connection: &Connection,
    from: &str,
    to: &str,
) -> StorageResult<BTreeMap<i64, Money>> {
    let mut statement = connection.prepare(
        "SELECT l.appropriation_id, sum(l.amount_centavos) \
         FROM vouchers v JOIN voucher_lines l ON l.voucher_id = v.id \
         WHERE v.status = 'posted' AND v.voucher_date BETWEEN ?1 AND ?2 \
         GROUP BY l.appropriation_id",
    )?;
    Ok(statement
        .query_map([from, to], |row| {
            Ok((row.get(0)?, Money::from_centavos(row.get(1)?)))
        })?
        .collect::<Result<_, _>>()?)
}

/// The number for `serial`, in the format saved in Settings.
fn voucher_number(connection: &Connection, date: NaiveDate, serial: u32) -> StorageResult<String> {
    // The value in effect is always a valid one.
    let invalid = |reason| treasurer_core::CoreError::InvalidField {
        field: "DV number format",
        reason,
    };
    let pattern = setting_value(connection, SettingKey::DvNumberPattern)?;
    let pattern = NumberPattern::parse(&pattern).map_err(invalid)?;
    let digits = setting_value(connection, SettingKey::DvSerialDigits)?
        .parse()
        .map_err(|_| invalid("use 3 to 6 serial digits"))?;
    let number = pattern.format(date.year(), date.month(), serial, digits);
    let taken: bool = connection.query_row(
        "SELECT EXISTS (SELECT 1 FROM vouchers WHERE number = ?1)",
        [&number],
        |row| row.get(0),
    )?;
    if taken {
        return refuse(format!(
            "the number {number} is already used. Ask the Administrator to check the DV number \
             format in Settings"
        ));
    }
    Ok(number)
}

// ----- Reading -----------------------------------------------------------------

/// What a voucher dated `date` can be charged to: the items of its year's
/// posted budget, then the continuing items of earlier years that have
/// something left.
///
/// # Errors
/// A rule error for a date that is not valid or a balance that is too large.
pub fn chargeable_items(connection: &Connection, date: &str) -> StorageResult<Vec<ChargeableItem>> {
    let day = parse_iso_date(date)?;
    let year: Option<i64> = connection
        .query_row(
            "SELECT id FROM fiscal_years WHERE year = ?1",
            [day.year()],
            |row| row.get(0),
        )
        .optional()?;
    let Some(year) = year else {
        return Ok(Vec::new());
    };
    let item = |line: BudgetLine, year: Option<i32>| -> StorageResult<ChargeableItem> {
        let label = format!("{} ({})", line.account, line.fund_code);
        Ok(ChargeableItem {
            id: line.id,
            label: match year {
                Some(year) => format!("{label}, {year}"),
                None => label,
            },
            available: available(connection, line.id, date)?,
        })
    };
    let mut items = Vec::new();
    for line in posted_items(connection, year)? {
        items.push(item(line, None)?);
    }
    for continuing in continuing_items(connection, year)? {
        let item = item(continuing.item, Some(continuing.year))?;
        if item.available.is_positive() {
            items.push(item);
        }
    }
    Ok(items)
}

const SUMMARY: &str = "SELECT v.id, v.number, v.voucher_date, v.supplier_id, v.payee_name, \
     v.payee_address, v.payee_tin, v.particulars, b.bank_name || ' ' || b.account_number, \
     (SELECT check_number FROM checks k WHERE k.voucher_id = v.id ORDER BY k.id DESC LIMIT 1), \
     v.total_centavos, v.status_reason, \
     v.status = 'posted' AND p.status = 'open' AND y.status = 'open' \
     FROM vouchers v JOIN bank_accounts b ON b.id = v.bank_account_id \
     JOIN accounting_periods p ON p.id = v.period_id \
     JOIN fiscal_years y ON y.id = v.fiscal_year_id";

fn summary_row(row: &Row<'_>) -> rusqlite::Result<Voucher> {
    Ok(Voucher {
        id: row.get(0)?,
        number: row.get(1)?,
        date: row.get(2)?,
        payee: Payee {
            supplier_id: row.get(3)?,
            name: row.get(4)?,
            address: row.get(5)?,
            tin: row.get(6)?,
        },
        particulars: row.get(7)?,
        account: row.get(8)?,
        check_number: row.get(9)?,
        total: Money::from_centavos(row.get(10)?),
        reason: row.get(11)?,
        is_open: row.get(12)?,
    })
}

/// One page of the vouchers whose number, payee, particulars or check number
/// contains `query`, newest date first, cancelled ones included. A page past
/// the end shows the last page.
pub fn list_vouchers(
    connection: &Connection,
    query: &str,
    page: u32,
) -> StorageResult<VoucherPage> {
    const MATCHES: &str = "(v.number LIKE ?1 ESCAPE '\\' OR v.payee_name LIKE ?1 ESCAPE '\\' \
         OR v.particulars LIKE ?1 ESCAPE '\\' \
         OR EXISTS (SELECT 1 FROM checks k WHERE k.voucher_id = v.id \
             AND k.check_number LIKE ?1 ESCAPE '\\'))";
    let query = format!("%{}%", escape_like(query.trim()));
    let total: u32 = connection.query_row(
        &format!("SELECT count(*) FROM vouchers v WHERE {MATCHES}"),
        [&query],
        |row| row.get(0),
    )?;
    let pages = total.div_ceil(VOUCHER_PAGE_SIZE).max(1);
    let page = page.clamp(1, pages);
    let offset = i64::from(page - 1) * i64::from(VOUCHER_PAGE_SIZE);
    let mut statement = connection.prepare(&format!(
        "{SUMMARY} WHERE {MATCHES} ORDER BY v.voucher_date DESC, v.id DESC LIMIT ?2 OFFSET ?3"
    ))?;
    Ok(VoucherPage {
        vouchers: statement
            .query_map((&query, VOUCHER_PAGE_SIZE, offset), summary_row)?
            .collect::<Result<_, _>>()?,
        page,
        pages,
        total,
    })
}

/// Voucher `id` and what it is charged to, each with its label and amount.
///
/// # Errors
/// [`StorageError::RecordNotFound`].
pub fn get_voucher(
    connection: &Connection,
    id: i64,
) -> StorageResult<(Voucher, Vec<(String, Money)>)> {
    let voucher = connection
        .query_row(&format!("{SUMMARY} WHERE v.id = ?1"), [id], summary_row)
        .optional()?
        .ok_or(StorageError::RecordNotFound { what: "voucher" })?;
    let mut statement = connection.prepare(
        "SELECT l.appropriation_id, l.amount_centavos, vy.year FROM voucher_lines l \
         JOIN vouchers v ON v.id = l.voucher_id \
         JOIN fiscal_years vy ON vy.id = v.fiscal_year_id \
         WHERE l.voucher_id = ?1 ORDER BY l.line_number",
    )?;
    let lines = statement
        .query_map([id], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?
        .collect::<Result<Vec<(i64, i64, i32)>, _>>()?;
    let lines = lines
        .into_iter()
        .map(|(item, centavos, year)| {
            let label = budget_item(connection, item)?.label(year);
            Ok((label, Money::from_centavos(centavos)))
        })
        .collect::<StorageResult<_>>()?;
    Ok((voucher, lines))
}

fn posted_json(number: &str, checked: &VoucherPreview) -> String {
    let lines: Vec<String> = checked
        .items
        .iter()
        .map(|item| {
            JsonObject::new()
                .string("item", &item.label)
                .number("amount_centavos", item.amount.centavos())
                .finish()
        })
        .collect();
    JsonObject::new()
        .string("number", number)
        .string("date", &format_iso_date(checked.voucher.date))
        .string("payee", &checked.payee.name)
        .string("particulars", &checked.voucher.particulars)
        .string("account", &checked.account.label())
        .string("check_number", &checked.voucher.check_number)
        .number("total_centavos", checked.voucher.total.centavos())
        .raw("lines", &array(&lines))
        .finish()
}
