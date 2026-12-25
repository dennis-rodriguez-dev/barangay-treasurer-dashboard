//! Official receipts (M2-03 and M2-04, decision 0015).
//!
//! A saved receipt is final: nothing edits or deletes it, and the database
//! refuses it too (migration 0003). There are two ways to put a mistake
//! right, and both keep the original entry and need a reason:
//!
//! - **Cancel** a receipt whose paper form is spoiled, void or lost, whether
//!   or not it was recorded. It counts as zero and its number stays used.
//! - **Correct** an entry that was typed wrongly while the paper receipt is
//!   good. The wrong entry is marked as replaced and a new one is saved.
//!
//! A receipt's date must be in an open month, not before its booklet was
//! received, and in order with the neighbouring numbers of the booklet,
//! because paper receipts are issued in sequence. Once an RCD is posted, no
//! receipt can be dated before its last day, and its receipts can't be
//! cancelled or corrected (decision 0016).
//!
//! Recording needs [`Permission::CollectionsPost`]; cancelling and
//! correcting need [`Permission::TransactionsCancel`]. Both are checked
//! here as well as by the command guard. Every change is audited in the
//! same transaction.

use chrono::{DateTime, NaiveDate, Utc};
use rusqlite::{Connection, OptionalExtension, Row};
use treasurer_core::receipts::{
    Payment, ReceiptDetails, ReceiptLine, ValidReceipt, format_receipt_number,
    parse_receipt_number, receipt_date, status_reason,
};
use treasurer_core::{Money, Permission, format_iso_date, parse_iso_date, ph_date_of};

use crate::audit::NewAuditEntry;
use crate::booklets::{Booklet, get_booklet, received_date};
use crate::database::Database;
use crate::error::{StorageError, StorageResult};
use crate::json::{JsonObject, array};
use crate::opening_balances::start_date;
use crate::rcds::{RcdReceipt, newest_posted};
use crate::users::{Actor, utc_text};

/// Receipts on one page of the list.
pub const RECEIPT_PAGE_SIZE: u32 = 50;

/// Where a receipt entry stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReceiptStatus {
    /// In effect.
    Posted,
    /// The paper receipt is spoiled, void or lost. Counts as zero.
    Cancelled,
    /// Typed wrongly and replaced by another entry. Does not count.
    Replaced,
}

impl ReceiptStatus {
    /// For people to read.
    pub const fn label(self) -> &'static str {
        match self {
            ReceiptStatus::Posted => "Posted",
            ReceiptStatus::Cancelled => "Cancelled",
            ReceiptStatus::Replaced => "Replaced",
        }
    }

    const fn key(self) -> &'static str {
        match self {
            ReceiptStatus::Posted => "posted",
            ReceiptStatus::Cancelled => "cancelled",
            ReceiptStatus::Replaced => "replaced",
        }
    }
}

/// One line of a stored receipt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredLine {
    /// The income account's id.
    pub account_id: i64,
    /// Its code.
    pub account_code: String,
    /// Its title.
    pub account_title: String,
    /// The fund's id.
    pub fund_id: i64,
    /// Its code.
    pub fund_code: String,
    /// The amount.
    pub amount: Money,
}

/// A stored receipt entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Receipt {
    /// The row id.
    pub id: i64,
    /// The booklet's id.
    pub booklet_id: i64,
    /// The number.
    pub number_value: i64,
    /// The number, digits only, with its leading zeros.
    pub digits: String,
    /// The number as printed, with the series.
    pub number: String,
    /// The date, `YYYY-MM-DD`.
    pub date: String,
    /// Who paid; `None` for a form spoiled before anything was collected.
    pub payor: Option<String>,
    /// How it was paid.
    pub payment: Option<Payment>,
    /// The sum of the lines as recorded. A cancelled or replaced entry
    /// keeps it for the record, but it counts as zero.
    pub total: Money,
    /// Where it stands.
    pub status: ReceiptStatus,
    /// Why it was cancelled or replaced.
    pub reason: Option<String>,
    /// The posted RCD that reports it, if any.
    pub rcd: Option<String>,
    /// What was collected.
    pub lines: Vec<StoredLine>,
}

/// One page of the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReceiptPage {
    /// The entries, newest first.
    pub receipts: Vec<Receipt>,
    /// The page shown, from 1.
    pub page: u32,
    /// Pages in the filtered list (at least 1).
    pub pages: u32,
    /// Entries in the filtered list.
    pub total: u32,
}

/// Which receipts to list.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReceiptFilter {
    /// Part of a number or payor, or empty.
    pub query: String,
    /// The first date.
    pub from: Option<NaiveDate>,
    /// The last date.
    pub to: Option<NaiveDate>,
}

/// What a receipt would save, shown before it is posted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReceiptPreview {
    /// The checked receipt with its total.
    pub receipt: ValidReceipt,
    /// The number as printed.
    pub number: String,
    /// Account and fund of each line, for example
    /// `4-02-010 Barangay Clearance Fees (GF)`.
    pub line_labels: Vec<String>,
    /// The numbers it would skip, as printed, or empty.
    pub skipped: String,
}

const COLUMNS: &str = "SELECT r.id, r.booklet_id, r.receipt_number, b.number_width, b.series, \
     r.receipt_date, r.payor, r.payment_mode, r.check_bank, r.check_number, r.check_date, \
     r.total_centavos, r.status, r.status_reason, \
     (SELECT d.number FROM rcd_receipts x JOIN rcds d ON d.id = x.rcd_id \
      WHERE x.receipt_id = r.id AND d.status = 'posted') \
     FROM official_receipts r JOIN or_booklets b ON b.id = r.booklet_id";

/// One page of receipts, newest date first, cancelled and replaced entries
/// included. A page past the end shows the last page.
///
/// # Errors
/// [`StorageError::InvalidAuditDateRange`] if the first date is after the last.
pub fn list_receipts(
    connection: &Connection,
    filter: &ReceiptFilter,
    page: u32,
) -> StorageResult<ReceiptPage> {
    if let (Some(from), Some(to)) = (filter.from, filter.to)
        && from > to
    {
        return Err(StorageError::InvalidAuditDateRange);
    }
    const WHERE: &str = "WHERE (?1 IS NULL OR r.receipt_date >= ?1) \
         AND (?2 IS NULL OR r.receipt_date <= ?2) \
         AND (r.payor LIKE ?3 ESCAPE '\\' OR ?3 = '%%' \
              OR printf('%0*d %s', b.number_width, r.receipt_number, b.series) \
                 LIKE ?3 ESCAPE '\\')";
    let from = filter.from.map(format_iso_date);
    let to = filter.to.map(format_iso_date);
    let pattern = format!("%{}%", crate::accounts::escape_like(filter.query.trim()));
    let total: u32 = connection.query_row(
        &format!(
            "SELECT count(*) FROM official_receipts r \
             JOIN or_booklets b ON b.id = r.booklet_id {WHERE}"
        ),
        (&from, &to, &pattern),
        |row| row.get(0),
    )?;
    let pages = total.div_ceil(RECEIPT_PAGE_SIZE).max(1);
    let page = page.clamp(1, pages);
    let offset = i64::from(page - 1) * i64::from(RECEIPT_PAGE_SIZE);
    let mut statement = connection.prepare(&format!(
        "{COLUMNS} {WHERE} ORDER BY r.receipt_date DESC, b.series DESC, r.receipt_number DESC, \
         r.id DESC LIMIT ?4 OFFSET ?5"
    ))?;
    let mut receipts: Vec<Receipt> = statement
        .query_map(
            (&from, &to, &pattern, RECEIPT_PAGE_SIZE, offset),
            receipt_row,
        )?
        .collect::<Result<_, _>>()?;
    for receipt in &mut receipts {
        receipt.lines = lines_of(connection, receipt.id)?;
    }
    Ok(ReceiptPage {
        receipts,
        page,
        pages,
        total,
    })
}

/// Checks a receipt without saving it, and returns its total and any
/// numbers it would skip. `replaces` is the entry it would correct.
///
/// # Errors
/// Everything [`post_receipt`] refuses, except the permission and skipped
/// numbers.
pub fn preview_receipt(
    connection: &Connection,
    details: &ReceiptDetails,
    replaces: Option<i64>,
    now: DateTime<Utc>,
) -> StorageResult<ReceiptPreview> {
    if let Some(id) = replaces {
        changeable(connection, id)?;
    }
    let checked = check(connection, details, replaces, now)?;
    Ok(ReceiptPreview {
        number: checked.booklet.number(checked.receipt.number),
        skipped: checked.booklet.describe(&checked.skipped),
        line_labels: checked.line_labels,
        receipt: checked.receipt,
    })
}

/// Records a receipt and returns its id. `allow_skipped` confirms that the
/// numbers it skips are to be recorded later.
///
/// # Errors
/// [`StorageError::PermissionDenied`] without `collections.post`; a rule
/// error for an invalid field; [`StorageError::ReceiptNumberTaken`],
/// [`StorageError::ReceiptNumberNotInBooklet`],
/// [`StorageError::ReceiptNumbersSkipped`],
/// [`StorageError::ReceiptDateRefused`],
/// [`StorageError::ReceiptLineRefused`];
/// [`StorageError::AuditChainBroken`] while the audit log failed its check.
pub fn post_receipt(
    database: &mut Database,
    actor: &Actor,
    details: &ReceiptDetails,
    allow_skipped: bool,
    now: DateTime<Utc>,
) -> StorageResult<i64> {
    actor.require(Permission::CollectionsPost)?;
    database.write(|tx| {
        let c = tx.connection();
        let checked = check(c, details, None, now)?;
        checked.refuse_skipped(allow_skipped)?;
        let id = insert(c, actor, &checked, None, now)?;
        let entity_id = id.to_string();
        let after = content(&get_receipt(c, id)?).finish();
        tx.record(
            &NewAuditEntry::new("receipts.post", "receipt")
                .by_user(actor.user_id)
                .entity_id(&entity_id)
                .after(&after),
        )?;
        Ok(id)
    })
}

/// Cancels recorded receipt `id`. Its number stays used.
///
/// # Errors
/// [`StorageError::PermissionDenied`] without `transactions.cancel`; a rule
/// error without a reason; [`StorageError::RecordNotFound`];
/// [`StorageError::ReceiptNotPosted`]; [`StorageError::ReceiptDateRefused`]
/// if its month is closed; [`StorageError::AuditChainBroken`].
pub fn cancel_receipt(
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
        let old = changeable(c, id)?;
        set_status(c, actor, id, ReceiptStatus::Cancelled, &reason, now)?;
        let entity_id = id.to_string();
        tx.record(
            &NewAuditEntry::new("receipts.cancel", "receipt")
                .by_user(actor.user_id)
                .entity_id(&entity_id)
                .before(&content(&old).string("status", old.status.key()).finish())
                .after(
                    &JsonObject::new()
                        .string("number", &old.number)
                        .string("status", ReceiptStatus::Cancelled.key())
                        .string("reason", &reason)
                        .finish(),
                ),
        )?;
        Ok(())
    })
}

/// A receipt form spoiled, void or lost before it was recorded.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct UnusedReceipt {
    /// The booklet's id.
    pub booklet_id: i64,
    /// The number, digits only.
    pub number: String,
    /// The date it was spoiled, `YYYY-MM-DD`.
    pub date: String,
    /// Why.
    pub reason: String,
    /// Confirms that the numbers it skips are to be recorded later.
    pub allow_skipped: bool,
}

/// Records a number as cancelled, with nothing collected. Returns the
/// entry's id.
///
/// # Errors
/// As [`post_receipt`], needing `transactions.cancel` and a reason.
pub fn cancel_unused_receipt(
    database: &mut Database,
    actor: &Actor,
    unused: &UnusedReceipt,
    now: DateTime<Utc>,
) -> StorageResult<i64> {
    actor.require(Permission::TransactionsCancel)?;
    let reason = status_reason(&unused.reason)?;
    let number = parse_receipt_number("receipt number", &unused.number)?;
    let date = receipt_date(&unused.date, ph_date_of(now))?;
    database.write(|tx| {
        let c = tx.connection();
        let (booklet, period_id) = check_place(c, unused.booklet_id, number, date, None)?;
        let skipped = booklet.numbers.skipped_by(number);
        if !skipped.is_empty() && !unused.allow_skipped {
            return Err(StorageError::ReceiptNumbersSkipped {
                numbers: booklet.describe(&skipped),
            });
        }
        let at = utc_text(now);
        c.execute(
            "INSERT INTO official_receipts (booklet_id, receipt_number, receipt_date, period_id, \
             total_centavos, status, status_reason, status_at, status_by_user_id, \
             created_by_user_id, created_at) \
             VALUES (?1, ?2, ?3, ?4, 0, 'cancelled', ?5, ?6, ?7, ?7, ?6)",
            (
                booklet.id,
                number,
                format_iso_date(date),
                period_id,
                &reason,
                &at,
                actor.user_id,
            ),
        )?;
        let id = c.last_insert_rowid();
        let entity_id = id.to_string();
        tx.record(
            &NewAuditEntry::new("receipts.cancel_unused", "receipt")
                .by_user(actor.user_id)
                .entity_id(&entity_id)
                .after(
                    &JsonObject::new()
                        .string("number", &booklet.number(number))
                        .string("date", &format_iso_date(date))
                        .string("status", ReceiptStatus::Cancelled.key())
                        .string("reason", &reason)
                        .finish(),
                ),
        )?;
        Ok(id)
    })
}

/// Replaces wrongly typed entry `id` with `details`, and returns the new
/// entry's id. The old entry stays on record as replaced.
///
/// # Errors
/// As [`post_receipt`] and [`cancel_receipt`], plus
/// [`StorageError::NothingToCorrect`].
pub fn correct_receipt(
    database: &mut Database,
    actor: &Actor,
    id: i64,
    details: &ReceiptDetails,
    reason: &str,
    allow_skipped: bool,
    now: DateTime<Utc>,
) -> StorageResult<i64> {
    actor.require(Permission::TransactionsCancel)?;
    let reason = status_reason(reason)?;
    database.write(|tx| {
        let c = tx.connection();
        let old = changeable(c, id)?;
        let checked = check(c, details, Some(id), now)?;
        checked.refuse_skipped(allow_skipped)?;
        set_status(c, actor, id, ReceiptStatus::Replaced, &reason, now)?;
        let new_id = insert(c, actor, &checked, Some(id), now)?;
        let new = get_receipt(c, new_id)?;
        if content(&old).finish() == content(&new).finish() {
            return Err(StorageError::NothingToCorrect);
        }
        let entity_id = new_id.to_string();
        tx.record(
            &NewAuditEntry::new("receipts.correct", "receipt")
                .by_user(actor.user_id)
                .entity_id(&entity_id)
                .before(&content(&old).finish())
                .after(
                    &content(&new)
                        .number("replaces_entry", id)
                        .string("reason", &reason)
                        .finish(),
                ),
        )?;
        Ok(new_id)
    })
}

// ----- Checks ------------------------------------------------------------------

/// A receipt that passed every check against the stored records.
struct Checked {
    receipt: ValidReceipt,
    booklet: Booklet,
    period_id: i64,
    line_labels: Vec<String>,
    skipped: Vec<i64>,
}

impl Checked {
    fn refuse_skipped(&self, allowed: bool) -> StorageResult<()> {
        if self.skipped.is_empty() || allowed {
            return Ok(());
        }
        Err(StorageError::ReceiptNumbersSkipped {
            numbers: self.booklet.describe(&self.skipped),
        })
    }
}

fn check(
    connection: &Connection,
    details: &ReceiptDetails,
    except: Option<i64>,
    now: DateTime<Utc>,
) -> StorageResult<Checked> {
    let receipt = details.validated(ph_date_of(now))?;
    let (booklet, period_id) = check_place(
        connection,
        receipt.booklet_id,
        receipt.number,
        receipt.date,
        except,
    )?;
    let line_labels = line_labels(connection, &receipt.lines)?;
    Ok(Checked {
        skipped: booklet.numbers.skipped_by(receipt.number),
        receipt,
        booklet,
        period_id,
        line_labels,
    })
}

/// Account and fund of each line, for example
/// `4-02-010 Barangay Clearance Fees (GF)`, after checking that both can be
/// used. Bank credits have the same lines.
pub(crate) fn line_labels(
    connection: &Connection,
    lines: &[ReceiptLine],
) -> StorageResult<Vec<String>> {
    let mut labels = Vec::with_capacity(lines.len());
    for line in lines {
        let account: Option<String> = connection
            .query_row(
                "SELECT code || ' ' || title FROM accounts \
                 WHERE id = ?1 AND is_active = 1 AND account_class = 'income'",
                [line.account_id],
                |row| row.get(0),
            )
            .optional()?;
        let account = account.ok_or(StorageError::ReceiptLineRefused {
            reason: "choose an active income account for every line",
        })?;
        let fund: Option<String> = connection
            .query_row(
                "SELECT code FROM funds WHERE id = ?1 AND is_active = 1",
                [line.fund_id],
                |row| row.get(0),
            )
            .optional()?;
        let fund = fund.ok_or(StorageError::ReceiptLineRefused {
            reason: "choose an active fund for every line",
        })?;
        labels.push(format!("{account} ({fund})"));
    }
    Ok(labels)
}

/// Checks that `number` is free in the booklet and that `date` is allowed
/// for it. Returns the booklet and the accounting period.
fn check_place(
    connection: &Connection,
    booklet_id: i64,
    number: i64,
    date: NaiveDate,
    except: Option<i64>,
) -> StorageResult<(Booklet, i64)> {
    let booklet = get_booklet(connection, booklet_id, except)?;
    if !(booklet.start..=booklet.last).contains(&number) {
        return Err(StorageError::ReceiptNumberNotInBooklet {
            number: booklet.number(number),
            range: format!(
                "{} to {}",
                booklet.number(booklet.start),
                booklet.number(booklet.last)
            ),
        });
    }
    let taken: bool = connection.query_row(
        "SELECT EXISTS (SELECT 1 FROM official_receipts WHERE booklet_id = ?1 \
         AND receipt_number = ?2 AND status <> 'replaced' AND id IS NOT ?3)",
        (booklet_id, number, except),
        |row| row.get(0),
    )?;
    if taken {
        return Err(StorageError::ReceiptNumberTaken {
            number: booklet.number(number),
        });
    }
    if date < received_date(&booklet)? {
        return Err(StorageError::ReceiptDateRefused {
            reason: format!("the booklet was received on {}", booklet.received_on),
        });
    }
    let text = format_iso_date(date);
    if let Some(start) = start_date(connection)?
        && text < start
    {
        return Err(StorageError::ReceiptDateRefused {
            reason: format!("the records in this app start on {start}"),
        });
    }
    if let Some(rcd) = newest_posted(connection)?
        && text < rcd.to
    {
        return Err(StorageError::ReceiptDateRefused {
            reason: format!(
                "RCD {} already covers up to {}. To add an older receipt, cancel that RCD first",
                rcd.number, rcd.to
            ),
        });
    }
    let neighbour = |sql: &str| {
        connection
            .query_row(sql, (booklet_id, number, except), |row| {
                Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
            })
            .optional()
    };
    if let Some((other, other_date)) = neighbour(
        "SELECT receipt_number, receipt_date FROM official_receipts WHERE booklet_id = ?1 \
         AND receipt_number < ?2 AND status <> 'replaced' AND id IS NOT ?3 \
         ORDER BY receipt_number DESC LIMIT 1",
    )? && text < other_date
    {
        return Err(StorageError::ReceiptDateRefused {
            reason: format!(
                "receipt {}, which comes before it, is dated {other_date}",
                booklet.number(other)
            ),
        });
    }
    if let Some((other, other_date)) = neighbour(
        "SELECT receipt_number, receipt_date FROM official_receipts WHERE booklet_id = ?1 \
         AND receipt_number > ?2 AND status <> 'replaced' AND id IS NOT ?3 \
         ORDER BY receipt_number LIMIT 1",
    )? && text > other_date
    {
        return Err(StorageError::ReceiptDateRefused {
            reason: format!(
                "receipt {}, which comes after it, is dated {other_date}",
                booklet.number(other)
            ),
        });
    }
    let period_id = open_period(connection, &text)?;
    Ok((booklet, period_id))
}

/// The open accounting period that holds `date`.
fn open_period(connection: &Connection, date: &str) -> StorageResult<i64> {
    let period: Option<(i64, bool)> = connection
        .query_row(
            "SELECT p.id, p.status = 'open' AND y.status = 'open' \
             FROM accounting_periods p JOIN fiscal_years y ON y.id = p.fiscal_year_id \
             WHERE ?1 BETWEEN p.start_date AND p.end_date",
            [date],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    match period {
        Some((id, true)) => Ok(id),
        Some((_, false)) => Err(StorageError::ReceiptDateRefused {
            reason: "its month is closed".to_owned(),
        }),
        None => Err(StorageError::ReceiptDateRefused {
            reason: "its fiscal year has not been created. Add it on the Fiscal years page"
                .to_owned(),
        }),
    }
}

/// Receipt `id`, if it can still be cancelled or corrected.
fn changeable(connection: &Connection, id: i64) -> StorageResult<Receipt> {
    let receipt = get_receipt(connection, id)?;
    if receipt.status != ReceiptStatus::Posted {
        return Err(StorageError::ReceiptNotPosted);
    }
    if let Some(rcd) = &receipt.rcd {
        return Err(StorageError::ReceiptReported { rcd: rcd.clone() });
    }
    open_period(connection, &receipt.date)?;
    Ok(receipt)
}

// ----- Rows --------------------------------------------------------------------

fn insert(
    connection: &Connection,
    actor: &Actor,
    checked: &Checked,
    replaces: Option<i64>,
    now: DateTime<Utc>,
) -> StorageResult<i64> {
    let receipt = &checked.receipt;
    let (bank, number, date) = match &receipt.payment {
        Payment::Cash => (None, None, None),
        Payment::Check { bank, number, date } => {
            (Some(bank), Some(number), Some(format_iso_date(*date)))
        }
    };
    connection.execute(
        "INSERT INTO official_receipts (booklet_id, receipt_number, receipt_date, period_id, \
         payor, payment_mode, check_bank, check_number, check_date, total_centavos, status, \
         replaces_id, created_by_user_id, created_at) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, 'posted', ?11, ?12, ?13)",
        (
            checked.booklet.id,
            receipt.number,
            format_iso_date(receipt.date),
            checked.period_id,
            &receipt.payor,
            receipt.payment.key(),
            bank,
            number,
            date,
            receipt.total.centavos(),
            replaces,
            actor.user_id,
            utc_text(now),
        ),
    )?;
    let id = connection.last_insert_rowid();
    for (line_number, line) in (1_i64..).zip(&receipt.lines) {
        connection.execute(
            "INSERT INTO official_receipt_lines (receipt_id, line_number, account_id, fund_id, \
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
    Ok(id)
}

fn set_status(
    connection: &Connection,
    actor: &Actor,
    id: i64,
    status: ReceiptStatus,
    reason: &str,
    now: DateTime<Utc>,
) -> StorageResult<()> {
    connection.execute(
        "UPDATE official_receipts SET status = ?1, status_reason = ?2, status_at = ?3, \
         status_by_user_id = ?4 WHERE id = ?5",
        (status.key(), reason, utc_text(now), actor.user_id, id),
    )?;
    Ok(())
}

fn get_receipt(connection: &Connection, id: i64) -> StorageResult<Receipt> {
    let mut receipt = connection
        .query_row(&format!("{COLUMNS} WHERE r.id = ?1"), [id], receipt_row)
        .optional()?
        .ok_or(StorageError::RecordNotFound { what: "receipt" })?;
    receipt.lines = lines_of(connection, id)?;
    Ok(receipt)
}

/// Every entry up to date `to` that no posted RCD reports, by date and
/// number. Entries replaced by a correction are left out.
pub(crate) fn unreported_receipts(
    connection: &Connection,
    to: &str,
) -> StorageResult<Vec<Receipt>> {
    let mut statement = connection.prepare(&format!(
        "{COLUMNS} WHERE r.status <> 'replaced' AND r.receipt_date <= ?1 \
         AND NOT EXISTS (SELECT 1 FROM rcd_receipts x JOIN rcds d ON d.id = x.rcd_id \
             WHERE x.receipt_id = r.id AND d.status = 'posted') \
         ORDER BY r.receipt_date, b.series, r.receipt_number"
    ))?;
    let mut receipts: Vec<Receipt> = statement
        .query_map([to], receipt_row)?
        .collect::<Result<_, _>>()?;
    for receipt in &mut receipts {
        receipt.lines = lines_of(connection, receipt.id)?;
    }
    Ok(receipts)
}

/// The receipts of RCD `rcd_id`, with what it recorded about each.
pub(crate) fn reported_receipts(
    connection: &Connection,
    rcd_id: i64,
) -> StorageResult<Vec<RcdReceipt>> {
    let mut statement = connection.prepare(&format!(
        "SELECT q.*, x.nature, x.is_cancelled, x.amount_centavos FROM rcd_receipts x \
         JOIN ({COLUMNS}) q ON q.id = x.receipt_id WHERE x.rcd_id = ?1 \
         ORDER BY q.receipt_date, q.series, q.receipt_number"
    ))?;
    Ok(statement
        .query_map([rcd_id], |row| {
            let receipt = receipt_row(row)?;
            Ok(RcdReceipt {
                receipt_id: receipt.id,
                date: receipt.date,
                number: receipt.number,
                payor: receipt.payor.unwrap_or_default(),
                payment: receipt
                    .payment
                    .as_ref()
                    .map(Payment::label)
                    .unwrap_or_default(),
                nature: row.get(15)?,
                is_cancelled: row.get(16)?,
                amount: Money::from_centavos(row.get(17)?),
            })
        })?
        .collect::<Result<_, _>>()?)
}

fn receipt_row(row: &Row<'_>) -> rusqlite::Result<Receipt> {
    let (number, width, series): (i64, u32, String) = (row.get(2)?, row.get(3)?, row.get(4)?);
    let mode: Option<String> = row.get(7)?;
    let payment = match mode.as_deref() {
        None => None,
        Some("check") => {
            let date: String = row.get(10)?;
            Some(Payment::Check {
                bank: row.get(8)?,
                number: row.get(9)?,
                date: parse_iso_date(&date).map_err(|error| {
                    rusqlite::Error::FromSqlConversionFailure(
                        10,
                        rusqlite::types::Type::Text,
                        Box::new(error),
                    )
                })?,
            })
        }
        Some(_) => Some(Payment::Cash),
    };
    let status: String = row.get(12)?;
    Ok(Receipt {
        id: row.get(0)?,
        booklet_id: row.get(1)?,
        number_value: number,
        digits: format_receipt_number(number, width, ""),
        number: format_receipt_number(number, width, &series),
        date: row.get(5)?,
        payor: row.get(6)?,
        payment,
        total: Money::from_centavos(row.get(11)?),
        // The table allows only these three values.
        status: match status.as_str() {
            "posted" => ReceiptStatus::Posted,
            "cancelled" => ReceiptStatus::Cancelled,
            _ => ReceiptStatus::Replaced,
        },
        reason: row.get(13)?,
        rcd: row.get(14)?,
        lines: Vec::new(),
    })
}

fn lines_of(connection: &Connection, receipt_id: i64) -> StorageResult<Vec<StoredLine>> {
    let mut statement = connection.prepare_cached(
        "SELECT a.id, a.code, a.title, f.id, f.code, l.amount_centavos \
         FROM official_receipt_lines l JOIN accounts a ON a.id = l.account_id \
         JOIN funds f ON f.id = l.fund_id WHERE l.receipt_id = ?1 ORDER BY l.line_number",
    )?;
    Ok(statement
        .query_map([receipt_id], |row| {
            Ok(StoredLine {
                account_id: row.get(0)?,
                account_code: row.get(1)?,
                account_title: row.get(2)?,
                fund_id: row.get(3)?,
                fund_code: row.get(4)?,
                amount: Money::from_centavos(row.get(5)?),
            })
        })?
        .collect::<Result<_, _>>()?)
}

/// A receipt's content for the audit log, without its status.
fn content(receipt: &Receipt) -> JsonObject {
    let lines: Vec<String> = receipt
        .lines
        .iter()
        .map(|line| {
            JsonObject::new()
                .string("account", &line.account_code)
                .string("fund", &line.fund_code)
                .number("amount_centavos", line.amount.centavos())
                .finish()
        })
        .collect();
    JsonObject::new()
        .string("number", &receipt.number)
        .string("date", &receipt.date)
        .optional_string("payor", receipt.payor.as_deref())
        .optional_string(
            "payment",
            receipt.payment.as_ref().map(Payment::label).as_deref(),
        )
        .number("total_centavos", receipt.total.centavos())
        .raw("lines", &array(&lines))
}
