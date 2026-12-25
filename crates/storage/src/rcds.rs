//! The Report of Collections and Deposits (M2-05, decision 0016).
//!
//! An RCD takes every unreported receipt from the oldest one up to a
//! chosen date, cancelled ones at zero; nothing is hand-picked. Posting
//! keeps a copy of what it shows, so a reprint never changes, and its
//! receipts can no longer be cancelled or corrected. Only the newest
//! posted RCD can be cancelled, and not while a posted deposit covers it; its receipts become unreported again and
//! its number stays used.
//!
//! Posting needs [`Permission::CollectionsPost`] and cancelling
//! [`Permission::TransactionsCancel`], checked here as well as by the
//! command guard. Every change is audited in the same transaction.

use std::collections::BTreeMap;

use chrono::{DateTime, Datelike, NaiveDate, Utc};
use rusqlite::{Connection, OptionalExtension, Row};
use treasurer_core::rcd::{
    BookletBalance, CodeTotal, CollectedLine, Collection, NumberRange, RcdTotals, latest_rcd_date,
    rcd_up_to,
};
use treasurer_core::receipts::{format_receipt_number, status_reason};
use treasurer_core::{
    Money, NumberPattern, Permission, SettingKey, format_iso_date, parse_iso_date, ph_date_of,
};

use crate::audit::NewAuditEntry;
use crate::booklets::list_booklets;
use crate::database::Database;
use crate::error::{StorageError, StorageResult};
use crate::json::{JsonObject, array};
use crate::profile::get_profile;
use crate::receipts::{Receipt, ReceiptStatus, unreported_receipts};
use crate::settings::setting_value;
use crate::users::{Actor, utc_text};

/// RCDs on one page of the list.
pub const RCD_PAGE_SIZE: u32 = 50;

/// One receipt as the RCD shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RcdReceipt {
    /// The receipt entry's id.
    pub receipt_id: i64,
    /// The date, `YYYY-MM-DD`.
    pub date: String,
    /// The number as printed.
    pub number: String,
    /// Who paid; empty for an unused form.
    pub payor: String,
    /// How it was paid; empty for an unused form.
    pub payment: String,
    /// What was collected, or `Cancelled`.
    pub nature: String,
    /// `true` for a cancelled receipt, which counts as zero.
    pub is_cancelled: bool,
    /// What it counts for.
    pub amount: Money,
}

/// One booklet's accountability, with its numbers as printed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RcdBooklet {
    /// The booklet's id.
    pub booklet_id: i64,
    /// The series letters, or empty.
    pub series: String,
    /// Digits in the printed number.
    pub width: u32,
    /// Its balances.
    pub balance: BookletBalance,
}

impl RcdBooklet {
    /// A run of this booklet's numbers as printed, or empty for none.
    pub fn show(&self, range: Option<NumberRange>) -> String {
        let number = |n| format_receipt_number(n, self.width, &self.series);
        match range {
            None => String::new(),
            Some((from, to)) if from == to => number(from),
            Some((from, to)) => format!("{} to {}", number(from), number(to)),
        }
    }
}

/// Everything an RCD shows. The preview, the stored record and every
/// reprint are the same value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RcdReport {
    /// The first date, `YYYY-MM-DD`.
    pub from: String,
    /// The last date, `YYYY-MM-DD`.
    pub to: String,
    /// The barangay's name.
    pub barangay_name: String,
    /// City or municipality.
    pub municipality: String,
    /// Province.
    pub province: String,
    /// The Treasurer who certifies it.
    pub treasurer_name: String,
    /// The receipts, by date and number.
    pub receipts: Vec<RcdReceipt>,
    /// The totals.
    pub totals: RcdTotals,
    /// Accountability for official receipts.
    pub booklets: Vec<RcdBooklet>,
}

/// A preview: the report, and what must be put right before posting.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RcdPreview {
    /// What would be posted.
    pub report: RcdReport,
    /// Why it cannot be posted yet, in plain language. Empty when it can.
    pub blocked: Vec<String>,
}

/// One RCD in the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RcdSummary {
    /// The row id.
    pub id: i64,
    /// The number.
    pub number: String,
    /// The first date, `YYYY-MM-DD`.
    pub from: String,
    /// The last date, `YYYY-MM-DD`.
    pub to: String,
    /// How many receipts it holds.
    pub receipt_count: i64,
    /// Everything collected.
    pub total: Money,
    /// `true` once cancelled.
    pub is_cancelled: bool,
    /// Why it was cancelled.
    pub reason: Option<String>,
    /// `true` while a posted deposit covers its cash or checks (M3-04).
    pub is_deposited: bool,
    /// `true` for the newest posted RCD if it is not deposited, the only
    /// one that can be cancelled.
    pub can_cancel: bool,
}

/// One page of the list, newest first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RcdPage {
    /// The RCDs.
    pub rcds: Vec<RcdSummary>,
    /// The page shown, from 1.
    pub page: u32,
    /// Pages in the list (at least 1).
    pub pages: u32,
    /// RCDs in the list.
    pub total: u32,
}

/// What the next RCD would start from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Unreported {
    /// How many receipts are not in a posted RCD.
    pub count: i64,
    /// The date of the oldest.
    pub oldest: NaiveDate,
    /// The latest "up to" date allowed.
    pub latest: NaiveDate,
}

/// The unreported receipts, or `None` when every receipt is reported.
pub fn unreported(
    connection: &Connection,
    now: DateTime<Utc>,
) -> StorageResult<Option<Unreported>> {
    let (count, oldest): (i64, Option<String>) = connection.query_row(
        "SELECT count(*), min(receipt_date) FROM official_receipts r \
         WHERE r.status <> 'replaced' AND NOT EXISTS ( \
             SELECT 1 FROM rcd_receipts x JOIN rcds d ON d.id = x.rcd_id \
             WHERE x.receipt_id = r.id AND d.status = 'posted')",
        [],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    let Some(oldest) = oldest else {
        return Ok(None);
    };
    let oldest = parse_iso_date(&oldest)?;
    Ok(Some(Unreported {
        count,
        oldest,
        latest: latest_rcd_date(oldest, ph_date_of(now)),
    }))
}

/// Works out the RCD up to date `to` without saving anything.
///
/// # Errors
/// [`StorageError::NothingToReport`]; a rule error for the date.
pub fn preview_rcd(
    connection: &Connection,
    to: &str,
    now: DateTime<Utc>,
) -> StorageResult<RcdPreview> {
    Ok(build(connection, to, now)?.preview)
}

/// Posts the RCD up to date `to` and returns its id. Its number is
/// assigned here: the next serial of the fiscal year.
///
/// # Errors
/// [`StorageError::PermissionDenied`] without `collections.post`;
/// everything [`preview_rcd`] refuses; [`StorageError::RcdNotReady`] with
/// the first thing to put right; [`StorageError::RcdNumberTaken`];
/// [`StorageError::AuditChainBroken`] while the audit log failed its check.
pub fn post_rcd(
    database: &mut Database,
    actor: &Actor,
    to: &str,
    now: DateTime<Utc>,
) -> StorageResult<i64> {
    actor.require(Permission::CollectionsPost)?;
    database.write(|tx| {
        let c = tx.connection();
        let draft = build(c, to, now)?;
        if let Some(reason) = draft.preview.blocked.into_iter().next() {
            return Err(StorageError::RcdNotReady { reason });
        }
        let (Some(period_id), Some(fiscal_year_id)) = (draft.period_id, draft.fiscal_year_id)
        else {
            return Err(StorageError::RecordNotFound {
                what: "accounting period",
            });
        };
        let serial: u32 = c.query_row(
            "SELECT coalesce(max(serial), 0) + 1 FROM rcds WHERE fiscal_year_id = ?1",
            [fiscal_year_id],
            |row| row.get(0),
        )?;
        let number = rcd_number(c, draft.to, serial)?;
        let taken: bool = c.query_row(
            "SELECT EXISTS (SELECT 1 FROM rcds WHERE number = ?1)",
            [&number],
            |row| row.get(0),
        )?;
        if taken {
            return Err(StorageError::RcdNumberTaken { number });
        }
        let report = draft.preview.report;
        let count = i64::try_from(report.receipts.len()).unwrap_or(i64::MAX);
        c.execute(
            "INSERT INTO rcds (number, serial, fiscal_year_id, period_id, from_date, to_date, \
             receipt_count, cash_centavos, check_centavos, total_centavos, barangay_name, \
             municipality, province, treasurer_name, status, created_by_user_id, created_at) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, 'posted', \
             ?15, ?16)",
            rusqlite::params![
                number,
                serial,
                fiscal_year_id,
                period_id,
                report.from,
                report.to,
                count,
                report.totals.cash.centavos(),
                report.totals.check.centavos(),
                report.totals.total.centavos(),
                report.barangay_name,
                report.municipality,
                report.province,
                report.treasurer_name,
                actor.user_id,
                utc_text(now),
            ],
        )?;
        let id = c.last_insert_rowid();
        insert_parts(c, id, &report)?;
        let entity_id = id.to_string();
        tx.record(
            &NewAuditEntry::new("rcds.post", "rcd")
                .by_user(actor.user_id)
                .entity_id(&entity_id)
                .after(&posted_json(&number, &report)),
        )?;
        Ok(id)
    })
}

/// Cancels RCD `id`, which must be the newest posted one. Its receipts
/// become unreported again and its number stays used.
///
/// # Errors
/// [`StorageError::PermissionDenied`] without `transactions.cancel`; a rule
/// error without a reason; [`StorageError::RecordNotFound`];
/// [`StorageError::RcdNotCancellable`]; [`StorageError::AuditChainBroken`].
pub fn cancel_rcd(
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
        let rcd = get_summary(c, id)?;
        let refuse = |reason| Err(StorageError::RcdNotCancellable { reason });
        if rcd.is_cancelled {
            return refuse("it is already cancelled");
        }
        if rcd.is_deposited {
            return refuse("it was deposited. Cancel its deposit first");
        }
        if !rcd.can_cancel {
            return refuse("only the newest posted RCD can be cancelled");
        }
        if !period_of(c, &rcd.to)?.is_some_and(|period| period.is_open) {
            return refuse("its month is closed");
        }
        c.execute(
            "UPDATE rcds SET status = 'cancelled', status_reason = ?1, status_at = ?2, \
             status_by_user_id = ?3 WHERE id = ?4",
            (&reason, utc_text(now), actor.user_id, id),
        )?;
        let entity_id = id.to_string();
        let state = |status: &str| {
            JsonObject::new()
                .string("number", &rcd.number)
                .string("status", status)
        };
        tx.record(
            &NewAuditEntry::new("rcds.cancel", "rcd")
                .by_user(actor.user_id)
                .entity_id(&entity_id)
                .before(
                    &state("posted")
                        .number("total_centavos", rcd.total.centavos())
                        .number("receipt_count", rcd.receipt_count)
                        .finish(),
                )
                .after(&state("cancelled").string("reason", &reason).finish()),
        )?;
        Ok(())
    })
}

// ----- Building ----------------------------------------------------------------

struct Draft {
    preview: RcdPreview,
    to: NaiveDate,
    period_id: Option<i64>,
    fiscal_year_id: Option<i64>,
}

fn build(connection: &Connection, to: &str, now: DateTime<Utc>) -> StorageResult<Draft> {
    let start = unreported(connection, now)?.ok_or(StorageError::NothingToReport)?;
    let to = rcd_up_to(to, start.oldest, ph_date_of(now))?;
    let to_text = format_iso_date(to);
    let mut blocked = Vec::new();

    // Collections, and the last number issued from each booklet.
    let fund_names = names(connection, "SELECT code, name FROM funds")?;
    let mut receipts = Vec::new();
    let mut collections = Vec::new();
    let mut issued: BTreeMap<i64, i64> = BTreeMap::new();
    for receipt in unreported_receipts(connection, &to_text)? {
        let last = issued.entry(receipt.booklet_id).or_insert(0);
        *last = (*last).max(receipt.number_value);
        let collection = collection_of(&receipt, &fund_names);
        receipts.push(rcd_receipt(&receipt, &collection)?);
        collections.push(collection);
    }

    let booklets = balances(connection, start.oldest, &to_text, &issued)?;
    for booklet in list_booklets(connection)? {
        let Some(&last) = issued.get(&booklet.id) else {
            continue;
        };
        let missing: Vec<i64> = booklet
            .numbers
            .missing
            .iter()
            .copied()
            .filter(|&number| number < last)
            .collect();
        if !missing.is_empty() {
            blocked.push(format!(
                "These receipt numbers have no record: {}. Record or cancel them first",
                booklet.describe(&missing)
            ));
        }
    }

    let profile = get_profile(connection)?;
    let (details, signatories) = match profile {
        Some(profile) => (profile.details, profile.signatories),
        None => Default::default(),
    };
    if details.barangay_name.trim().is_empty() {
        blocked.push(
            "The barangay profile is not set up. Ask the Administrator to fill it in under Settings"
                .to_owned(),
        );
    } else if signatories.treasurer_name.trim().is_empty() {
        blocked.push(
            "The Treasurer's name is blank. Ask the Administrator to add it under Settings, Signatories"
                .to_owned(),
        );
    }
    let period = period_of(connection, &to_text)?;
    if !period.as_ref().is_some_and(|period| period.is_open) {
        blocked.push("The month is closed".to_owned());
    }

    Ok(Draft {
        to,
        period_id: period.as_ref().map(|period| period.id),
        fiscal_year_id: period.as_ref().map(|period| period.fiscal_year_id),
        preview: RcdPreview {
            report: RcdReport {
                from: format_iso_date(start.oldest),
                to: to_text,
                barangay_name: details.barangay_name,
                municipality: details.municipality,
                province: details.province,
                treasurer_name: signatories.treasurer_name,
                receipts,
                totals: RcdTotals::of(&collections)?,
                booklets,
            },
            blocked,
        },
    })
}

fn names(connection: &Connection, sql: &str) -> StorageResult<BTreeMap<String, String>> {
    let mut statement = connection.prepare(sql)?;
    Ok(statement
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<Result<_, _>>()?)
}

fn collection_of(receipt: &Receipt, fund_names: &BTreeMap<String, String>) -> Collection {
    let lines = if receipt.status == ReceiptStatus::Posted {
        receipt
            .lines
            .iter()
            .map(|line| CollectedLine {
                account_code: line.account_code.clone(),
                account_title: line.account_title.clone(),
                fund_code: line.fund_code.clone(),
                fund_name: fund_names.get(&line.fund_code).cloned().unwrap_or_default(),
                amount: line.amount,
            })
            .collect()
    } else {
        Vec::new()
    };
    Collection {
        by_check: matches!(
            receipt.payment,
            Some(treasurer_core::receipts::Payment::Check { .. })
        ),
        lines,
    }
}

fn rcd_receipt(receipt: &Receipt, collection: &Collection) -> StorageResult<RcdReceipt> {
    Ok(RcdReceipt {
        receipt_id: receipt.id,
        date: receipt.date.clone(),
        number: receipt.number.clone(),
        payor: receipt.payor.clone().unwrap_or_default(),
        payment: receipt
            .payment
            .as_ref()
            .map(treasurer_core::receipts::Payment::label)
            .unwrap_or_default(),
        nature: collection.nature(),
        is_cancelled: receipt.status != ReceiptStatus::Posted,
        amount: collection.amount()?,
    })
}

/// Accountability for every booklet that was on hand or received. A
/// booklet's beginning balance is what the newest posted RCD left; one
/// that RCD did not list was received since. In the first RCD, a booklet
/// received before its first date was already on hand.
fn balances(
    connection: &Connection,
    from: NaiveDate,
    to: &str,
    issued: &BTreeMap<i64, i64>,
) -> StorageResult<Vec<RcdBooklet>> {
    let newest = newest_posted(connection)?;
    let from = format_iso_date(from);
    let mut list = Vec::new();
    for booklet in list_booklets(connection)? {
        let issued_last = issued.get(&booklet.id).copied();
        if booklet.received_on.as_str() > to {
            continue;
        }
        let start: i64 = connection.query_row(
            "SELECT coalesce(max(r.receipt_number) + 1, ?2) FROM official_receipts r \
             JOIN rcd_receipts x ON x.receipt_id = r.id JOIN rcds d ON d.id = x.rcd_id \
             WHERE r.booklet_id = ?1 AND d.status = 'posted'",
            (booklet.id, booklet.start),
            |row| row.get(0),
        )?;
        if start > booklet.last {
            // Finished in an earlier RCD.
            continue;
        }
        let is_received = match &newest {
            None => booklet.received_on >= from,
            Some(newest) => !connection.query_row::<bool, _, _>(
                "SELECT EXISTS (SELECT 1 FROM rcd_booklets WHERE rcd_id = ?1 AND booklet_id = ?2)",
                (newest.id, booklet.id),
                |row| row.get(0),
            )?,
        };
        list.push(RcdBooklet {
            booklet_id: booklet.id,
            series: booklet.series,
            width: booklet.width,
            balance: BookletBalance {
                start,
                last: booklet.last,
                is_received,
                issued_last,
            },
        });
    }
    Ok(list)
}

/// The accounting period that holds a date.
pub(crate) struct Period {
    pub(crate) id: i64,
    pub(crate) fiscal_year_id: i64,
    pub(crate) is_open: bool,
}

pub(crate) fn period_of(connection: &Connection, date: &str) -> StorageResult<Option<Period>> {
    Ok(connection
        .query_row(
            "SELECT p.id, y.id, p.status = 'open' AND y.status = 'open' \
             FROM accounting_periods p JOIN fiscal_years y ON y.id = p.fiscal_year_id \
             WHERE ?1 BETWEEN p.start_date AND p.end_date",
            [date],
            |row| {
                Ok(Period {
                    id: row.get(0)?,
                    fiscal_year_id: row.get(1)?,
                    is_open: row.get(2)?,
                })
            },
        )
        .optional()?)
}

/// The number for `serial`, in the format saved in Settings.
fn rcd_number(connection: &Connection, to: NaiveDate, serial: u32) -> StorageResult<String> {
    let pattern = setting_value(connection, SettingKey::RcdNumberPattern)?;
    let digits = setting_value(connection, SettingKey::RcdSerialDigits)?;
    // The value in effect is always a valid one.
    let invalid = |reason| treasurer_core::CoreError::InvalidField {
        field: "RCD number format",
        reason,
    };
    let pattern = NumberPattern::parse(&pattern).map_err(invalid)?;
    let digits = digits
        .parse()
        .map_err(|_| invalid("use 3 to 6 serial digits"))?;
    Ok(pattern.format(to.year(), to.month(), serial, digits))
}

// ----- Rows --------------------------------------------------------------------

/// The newest posted RCD.
pub(crate) struct NewestRcd {
    pub(crate) id: i64,
    pub(crate) number: String,
    pub(crate) to: String,
}

/// The newest posted RCD, if any.
pub(crate) fn newest_posted(connection: &Connection) -> StorageResult<Option<NewestRcd>> {
    Ok(connection
        .query_row(
            "SELECT id, number, to_date FROM rcds WHERE status = 'posted' \
             ORDER BY id DESC LIMIT 1",
            [],
            |row| {
                Ok(NewestRcd {
                    id: row.get(0)?,
                    number: row.get(1)?,
                    to: row.get(2)?,
                })
            },
        )
        .optional()?)
}

fn insert_parts(connection: &Connection, id: i64, report: &RcdReport) -> StorageResult<()> {
    for receipt in &report.receipts {
        connection.execute(
            "INSERT INTO rcd_receipts (rcd_id, receipt_id, nature, is_cancelled, \
             amount_centavos) VALUES (?1, ?2, ?3, ?4, ?5)",
            (
                id,
                receipt.receipt_id,
                &receipt.nature,
                receipt.is_cancelled,
                receipt.amount.centavos(),
            ),
        )?;
    }
    for (kind, totals) in [
        ("fund", &report.totals.funds),
        ("account", &report.totals.accounts),
    ] {
        for total in totals {
            connection.execute(
                "INSERT INTO rcd_totals (rcd_id, kind, code, name, amount_centavos) \
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                (id, kind, &total.code, &total.name, total.amount.centavos()),
            )?;
        }
    }
    for booklet in &report.booklets {
        connection.execute(
            "INSERT INTO rcd_booklets (rcd_id, booklet_id, series, number_width, start_number, \
             last_number, is_received, issued_last) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            (
                id,
                booklet.booklet_id,
                &booklet.series,
                booklet.width,
                booklet.balance.start,
                booklet.balance.last,
                booklet.balance.is_received,
                booklet.balance.issued_last,
            ),
        )?;
    }
    Ok(())
}

const SUMMARY: &str = "SELECT id, number, from_date, to_date, receipt_count, total_centavos, \
     status = 'cancelled', status_reason, \
     id = (SELECT max(id) FROM rcds WHERE status = 'posted'), \
     EXISTS (SELECT 1 FROM deposit_items i JOIN deposits d ON d.id = i.deposit_id \
         WHERE i.rcd_id = rcds.id AND d.status = 'posted') FROM rcds";

fn summary_row(row: &Row<'_>) -> rusqlite::Result<RcdSummary> {
    let is_deposited: bool = row.get(9)?;
    Ok(RcdSummary {
        id: row.get(0)?,
        number: row.get(1)?,
        from: row.get(2)?,
        to: row.get(3)?,
        receipt_count: row.get(4)?,
        total: Money::from_centavos(row.get(5)?),
        is_cancelled: row.get(6)?,
        reason: row.get(7)?,
        // NULL when no RCD is posted.
        can_cancel: row.get::<_, Option<bool>>(8)?.unwrap_or(false) && !is_deposited,
        is_deposited,
    })
}

fn get_summary(connection: &Connection, id: i64) -> StorageResult<RcdSummary> {
    connection
        .query_row(&format!("{SUMMARY} WHERE id = ?1"), [id], summary_row)
        .optional()?
        .ok_or(StorageError::RecordNotFound { what: "RCD" })
}

/// One page of RCDs, newest first, cancelled ones included. A page past
/// the end shows the last page.
pub fn list_rcds(connection: &Connection, page: u32) -> StorageResult<RcdPage> {
    let total: u32 = connection.query_row("SELECT count(*) FROM rcds", [], |row| row.get(0))?;
    let pages = total.div_ceil(RCD_PAGE_SIZE).max(1);
    let page = page.clamp(1, pages);
    let offset = i64::from(page - 1) * i64::from(RCD_PAGE_SIZE);
    let mut statement =
        connection.prepare(&format!("{SUMMARY} ORDER BY id DESC LIMIT ?1 OFFSET ?2"))?;
    let rcds = statement
        .query_map((RCD_PAGE_SIZE, offset), summary_row)?
        .collect::<Result<_, _>>()?;
    Ok(RcdPage {
        rcds,
        page,
        pages,
        total,
    })
}

/// RCD `id` exactly as it was posted.
///
/// # Errors
/// [`StorageError::RecordNotFound`].
pub fn get_rcd(connection: &Connection, id: i64) -> StorageResult<(RcdSummary, RcdReport)> {
    let summary = get_summary(connection, id)?;
    let mut report = connection.query_row(
        "SELECT cash_centavos, check_centavos, barangay_name, municipality, province, \
         treasurer_name FROM rcds WHERE id = ?1",
        [id],
        |row| {
            Ok(RcdReport {
                from: summary.from.clone(),
                to: summary.to.clone(),
                barangay_name: row.get(2)?,
                municipality: row.get(3)?,
                province: row.get(4)?,
                treasurer_name: row.get(5)?,
                receipts: Vec::new(),
                totals: RcdTotals {
                    cash: Money::from_centavos(row.get(0)?),
                    check: Money::from_centavos(row.get(1)?),
                    total: summary.total,
                    funds: Vec::new(),
                    accounts: Vec::new(),
                },
                booklets: Vec::new(),
            })
        },
    )?;
    report.receipts = crate::receipts::reported_receipts(connection, id)?;
    let totals = |kind: &str| -> StorageResult<Vec<CodeTotal>> {
        let mut statement = connection.prepare(
            "SELECT code, name, amount_centavos FROM rcd_totals \
             WHERE rcd_id = ?1 AND kind = ?2 ORDER BY code",
        )?;
        Ok(statement
            .query_map((id, kind), |row| {
                Ok(CodeTotal {
                    code: row.get(0)?,
                    name: row.get(1)?,
                    amount: Money::from_centavos(row.get(2)?),
                })
            })?
            .collect::<Result<_, _>>()?)
    };
    report.totals.funds = totals("fund")?;
    report.totals.accounts = totals("account")?;
    let mut statement = connection.prepare(
        "SELECT booklet_id, series, number_width, start_number, last_number, is_received, \
         issued_last FROM rcd_booklets WHERE rcd_id = ?1 ORDER BY rowid",
    )?;
    report.booklets = statement
        .query_map([id], |row| {
            Ok(RcdBooklet {
                booklet_id: row.get(0)?,
                series: row.get(1)?,
                width: row.get(2)?,
                balance: BookletBalance {
                    start: row.get(3)?,
                    last: row.get(4)?,
                    is_received: row.get(5)?,
                    issued_last: row.get(6)?,
                },
            })
        })?
        .collect::<Result<_, _>>()?;
    Ok((summary, report))
}

fn posted_json(number: &str, report: &RcdReport) -> String {
    let funds: Vec<String> = report
        .totals
        .funds
        .iter()
        .map(|fund| {
            JsonObject::new()
                .string("fund", &fund.code)
                .number("amount_centavos", fund.amount.centavos())
                .finish()
        })
        .collect();
    let receipts: Vec<String> = report
        .receipts
        .iter()
        .map(|receipt| crate::json::quote(&receipt.number))
        .collect();
    JsonObject::new()
        .string("number", number)
        .string("from", &report.from)
        .string("to", &report.to)
        .number("cash_centavos", report.totals.cash.centavos())
        .number("check_centavos", report.totals.check.centavos())
        .number("total_centavos", report.totals.total.centavos())
        .raw("funds", &array(&funds))
        .raw("receipts", &array(&receipts))
        .finish()
}
