//! Budgets (M5, decision 0020): appropriations by fund and expense account.
//!
//! An annual budget starts as a draft, which is saved item by item, can be
//! edited and removed, and counts nowhere. Posting makes it final: it can
//! then only be cancelled with a reason. A cancelled budget can be copied
//! into a new draft, so nothing is typed again.
//!
//! A supplemental budget changes a posted annual one from its ordinance date.
//! Its lines add to budget items or take from them, and an item's amount is
//! always the sum of its posted lines.
//!
//! Every change needs [`Permission::BudgetManage`], checked here as well as
//! by the command guard, and is audited in the same transaction.

use chrono::{DateTime, Utc};
use rusqlite::{Connection, OptionalExtension, Row};
use treasurer_core::budget::{
    BudgetItemDetails, ExpenseClass, FundingSource, MAX_BUDGET_LINES, Ordinance,
    first_date_below_zero,
};
use treasurer_core::receipts::status_reason;
use treasurer_core::{Money, Permission, ph_date_of};

use crate::audit::NewAuditEntry;
use crate::database::Database;
use crate::error::{StorageError, StorageResult};
use crate::json::{JsonObject, array};
use crate::users::{Actor, utc_text};
use crate::vouchers::obligated;

/// Where a budget is in its life.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BudgetStatus {
    /// Being typed. Counts nowhere.
    Draft,
    /// Final and in effect.
    Posted,
    /// No longer counts.
    Cancelled,
}

impl BudgetStatus {
    fn from_key(key: &str) -> Self {
        match key {
            "draft" => BudgetStatus::Draft,
            "posted" => BudgetStatus::Posted,
            _ => BudgetStatus::Cancelled,
        }
    }
}

/// Which kind of budget it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BudgetKind {
    /// The year's budget, from 1 January.
    Annual,
    /// A later ordinance that changes it, from its date.
    Supplemental,
}

impl BudgetKind {
    /// The stored key.
    pub const fn key(self) -> &'static str {
        match self {
            BudgetKind::Annual => "annual",
            BudgetKind::Supplemental => "supplemental",
        }
    }
}

/// One annual or supplemental budget: a draft, posted or cancelled.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BudgetEntry {
    /// The row id.
    pub id: i64,
    /// Its fiscal year's id.
    pub fiscal_year_id: i64,
    /// Its fiscal year.
    pub year: i32,
    /// Annual or supplemental.
    pub kind: BudgetKind,
    /// Where a supplemental budget's money comes from. A draft may still lack
    /// it.
    pub source: Option<FundingSource>,
    /// The ordinance. A draft may still lack it.
    pub ordinance: Ordinance,
    /// Its status.
    pub status: BudgetStatus,
    /// Why it was cancelled.
    pub reason: Option<String>,
    /// How many items it has.
    pub item_count: u32,
    /// The sum of its items.
    pub total: Money,
}

/// One item of a budget, or of a year's posted budget.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BudgetLine {
    /// The line's id, or the budget item's in [`posted_items`].
    pub id: i64,
    /// The fund's id.
    pub fund_id: i64,
    /// The fund's code.
    pub fund_code: String,
    /// The fund's name.
    pub fund_name: String,
    /// The account's id.
    pub account_id: i64,
    /// The account's code and title.
    pub account: String,
    /// Its class.
    pub class: ExpenseClass,
    /// The amount. Below zero where a supplemental budget takes from the item.
    pub amount: Money,
    /// Whether what is left at year end continues into the next year. Always
    /// `false` for a line of one budget.
    pub is_continuing: bool,
}

/// What is left of an earlier year's continuing item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContinuingItem {
    /// The fiscal year it was appropriated in.
    pub year: i32,
    /// The item, with its unobligated balance.
    pub item: BudgetLine,
}

/// Totals of some budget items.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BudgetTotals {
    /// Each class that has items, in the order of the statement.
    pub classes: Vec<(ExpenseClass, Money)>,
    /// Each fund that has items, by code and name, in the order of the
    /// Funds page.
    pub funds: Vec<(String, Money)>,
    /// What is added.
    pub added: Money,
    /// What is taken out, without a sign. Zero for an annual budget.
    pub reduced: Money,
    /// Everything: what is added less what is taken out.
    pub total: Money,
}

fn refuse<T>(reason: impl Into<String>) -> StorageResult<T> {
    Err(StorageError::BudgetRefused {
        reason: reason.into(),
    })
}

// ----- Drafts --------------------------------------------------------------------

/// Starts an empty draft of the annual budget of a fiscal year and returns
/// its id.
///
/// # Errors
/// [`StorageError::PermissionDenied`] without `budget.manage`;
/// [`StorageError::RecordNotFound`] for an unknown year;
/// [`StorageError::BudgetRefused`] while the year has a draft or a posted
/// annual budget; [`StorageError::AuditChainBroken`].
pub fn start_annual_budget(
    database: &mut Database,
    actor: &Actor,
    fiscal_year_id: i64,
    now: DateTime<Utc>,
) -> StorageResult<i64> {
    start(database, actor, fiscal_year_id, BudgetKind::Annual, now)
}

/// Starts an empty draft of a supplemental budget of a fiscal year and
/// returns its id.
///
/// # Errors
/// As [`start_annual_budget`], but [`StorageError::BudgetRefused`] while the
/// year has a supplemental draft or no posted annual budget.
pub fn start_supplemental_budget(
    database: &mut Database,
    actor: &Actor,
    fiscal_year_id: i64,
    now: DateTime<Utc>,
) -> StorageResult<i64> {
    start(
        database,
        actor,
        fiscal_year_id,
        BudgetKind::Supplemental,
        now,
    )
}

fn start(
    database: &mut Database,
    actor: &Actor,
    fiscal_year_id: i64,
    kind: BudgetKind,
    now: DateTime<Utc>,
) -> StorageResult<i64> {
    actor.require(Permission::BudgetManage)?;
    database.write(|tx| {
        let c = tx.connection();
        let year = fiscal_year(c, fiscal_year_id)?;
        let id = insert_draft(
            c,
            fiscal_year_id,
            kind,
            &Ordinance::default(),
            None,
            actor,
            now,
        )?;
        tx.record(
            &NewAuditEntry::new("budget.draft_start", "budget_entry")
                .by_user(actor.user_id)
                .entity_id(&id.to_string())
                .after(
                    &JsonObject::new()
                        .string("kind", kind.key())
                        .number("fiscal_year", i64::from(year))
                        .finish(),
                ),
        )?;
        Ok(id)
    })
}

/// Starts a draft with the ordinance and items of cancelled budget `id`, and
/// returns the draft's id.
///
/// # Errors
/// As [`start_annual_budget`], and [`StorageError::BudgetRefused`] unless
/// budget `id` is cancelled.
pub fn copy_cancelled_budget(
    database: &mut Database,
    actor: &Actor,
    id: i64,
    now: DateTime<Utc>,
) -> StorageResult<i64> {
    actor.require(Permission::BudgetManage)?;
    database.write(|tx| {
        let c = tx.connection();
        let entry = get_entry(c, id)?;
        if entry.status != BudgetStatus::Cancelled {
            return refuse("only a cancelled budget can be copied into a new draft");
        }
        let draft = insert_draft(
            c,
            entry.fiscal_year_id,
            entry.kind,
            &entry.ordinance,
            entry.source,
            actor,
            now,
        )?;
        c.execute(
            "INSERT INTO budget_entry_lines (entry_id, fund_id, account_id, expense_class, \
             amount_centavos) SELECT ?1, fund_id, account_id, expense_class, amount_centavos \
             FROM budget_entry_lines WHERE entry_id = ?2 ORDER BY id",
            (draft, id),
        )?;
        tx.record(
            &NewAuditEntry::new("budget.draft_start", "budget_entry")
                .by_user(actor.user_id)
                .entity_id(&draft.to_string())
                .after(
                    &JsonObject::new()
                        .string("kind", entry.kind.key())
                        .number("fiscal_year", i64::from(entry.year))
                        .number("copied_from", id)
                        .number("total_centavos", entry.total.centavos())
                        .finish(),
                ),
        )?;
        Ok(draft)
    })
}

/// Saves the ordinance of draft `id`, and where the money of a supplemental
/// one comes from. Saving them unchanged writes nothing.
///
/// # Errors
/// [`StorageError::PermissionDenied`]; a rule error for what was typed;
/// [`StorageError::RecordNotFound`]; [`StorageError::BudgetRefused`] if it is
/// not a draft, or an annual budget is given a source;
/// [`StorageError::AuditChainBroken`].
pub fn save_ordinance(
    database: &mut Database,
    actor: &Actor,
    id: i64,
    ordinance: &Ordinance,
    source: Option<FundingSource>,
) -> StorageResult<()> {
    actor.require(Permission::BudgetManage)?;
    let ordinance = ordinance.for_draft()?;
    let draft = get_draft(database.connection(), id)?;
    if draft.kind == BudgetKind::Annual && source.is_some() {
        return refuse("only a supplemental budget has a source of funds");
    }
    if draft.ordinance == ordinance && draft.source == source {
        return Ok(());
    }
    database.write(|tx| {
        let c = tx.connection();
        let before = get_draft(c, id)?;
        c.execute(
            "UPDATE budget_entries SET ordinance_number = ?1, ordinance_date = nullif(?2, ''), \
             funding_source = ?3 WHERE id = ?4",
            (
                &ordinance.number,
                &ordinance.date,
                source.map(FundingSource::key),
                id,
            ),
        )?;
        let after = get_draft(c, id)?;
        tx.record(
            &NewAuditEntry::new("budget.draft_update", "budget_entry")
                .by_user(actor.user_id)
                .entity_id(&id.to_string())
                .before(&heading_json(&before).finish())
                .after(&heading_json(&after).finish()),
        )?;
        Ok(())
    })
}

/// Adds an item to draft `id`, or replaces its item `line_id`.
///
/// # Errors
/// As [`save_ordinance`]; [`StorageError::BudgetRefused`] for an account or
/// fund that cannot be used, one already in the draft, or too many items.
pub fn save_budget_item(
    database: &mut Database,
    actor: &Actor,
    id: i64,
    line_id: Option<i64>,
    details: &BudgetItemDetails,
) -> StorageResult<()> {
    actor.require(Permission::BudgetManage)?;
    let item = details.validated()?;
    database.write(|tx| {
        let c = tx.connection();
        let draft = get_draft(c, id)?;
        if draft.kind == BudgetKind::Annual && item.amount.is_negative() {
            return refuse("an annual budget only adds");
        }
        check_active(c, item.account_id, item.fund_id)?;
        let taken: bool = c.query_row(
            "SELECT EXISTS (SELECT 1 FROM budget_entry_lines WHERE entry_id = ?1 \
             AND account_id = ?2 AND fund_id = ?3 AND id IS NOT ?4)",
            (id, item.account_id, item.fund_id, line_id),
            |row| row.get(0),
        )?;
        if taken {
            return refuse(
                "this account and fund are already in the budget. Edit that item instead",
            );
        }
        let before = match line_id {
            Some(line_id) => Some(get_line(c, id, line_id)?),
            None if usize::try_from(draft.item_count).unwrap_or(usize::MAX) >= MAX_BUDGET_LINES => {
                return refuse(format!("a budget has at most {MAX_BUDGET_LINES} items"));
            }
            None => None,
        };
        let saved_id = match line_id {
            Some(line_id) => {
                c.execute(
                    "UPDATE budget_entry_lines SET fund_id = ?1, account_id = ?2, \
                     expense_class = ?3, amount_centavos = ?4 WHERE id = ?5",
                    (
                        item.fund_id,
                        item.account_id,
                        item.class.key(),
                        item.amount.centavos(),
                        line_id,
                    ),
                )?;
                line_id
            }
            None => {
                c.execute(
                    "INSERT INTO budget_entry_lines (entry_id, fund_id, account_id, \
                     expense_class, amount_centavos) VALUES (?1, ?2, ?3, ?4, ?5)",
                    (
                        id,
                        item.fund_id,
                        item.account_id,
                        item.class.key(),
                        item.amount.centavos(),
                    ),
                )?;
                c.last_insert_rowid()
            }
        };
        let after = get_line(c, id, saved_id)?;
        check_class(c, &draft, &after)?;
        if before.as_ref() == Some(&after) {
            return Ok(());
        }
        // The total must stay an amount the app can hold.
        totals(&get_budget_lines(c, id)?)?;
        let entity_id = id.to_string();
        let after = line_json(&after);
        let before = before.as_ref().map(line_json);
        let action = if before.is_some() {
            "budget.item_update"
        } else {
            "budget.item_add"
        };
        let mut entry = NewAuditEntry::new(action, "budget_entry")
            .by_user(actor.user_id)
            .entity_id(&entity_id)
            .after(&after);
        if let Some(before) = &before {
            entry = entry.before(before);
        }
        tx.record(&entry)?;
        Ok(())
    })
}

/// Removes item `line_id` from draft `id`.
///
/// # Errors
/// As [`save_ordinance`].
pub fn remove_budget_item(
    database: &mut Database,
    actor: &Actor,
    id: i64,
    line_id: i64,
) -> StorageResult<()> {
    actor.require(Permission::BudgetManage)?;
    database.write(|tx| {
        let c = tx.connection();
        get_draft(c, id)?;
        let line = get_line(c, id, line_id)?;
        c.execute("DELETE FROM budget_entry_lines WHERE id = ?1", [line_id])?;
        tx.record(
            &NewAuditEntry::new("budget.item_remove", "budget_entry")
                .by_user(actor.user_id)
                .entity_id(&id.to_string())
                .before(&line_json(&line)),
        )?;
        Ok(())
    })
}

/// Removes draft `id` with its items. Only a draft can be removed.
///
/// # Errors
/// As [`save_ordinance`].
pub fn discard_draft(database: &mut Database, actor: &Actor, id: i64) -> StorageResult<()> {
    actor.require(Permission::BudgetManage)?;
    database.write(|tx| {
        let c = tx.connection();
        let draft = get_draft(c, id)?;
        let before = content_json(&draft, &get_budget_lines(c, id)?);
        c.execute("DELETE FROM budget_entry_lines WHERE entry_id = ?1", [id])?;
        c.execute("DELETE FROM budget_entries WHERE id = ?1", [id])?;
        tx.record(
            &NewAuditEntry::new("budget.draft_discard", "budget_entry")
                .by_user(actor.user_id)
                .entity_id(&id.to_string())
                .before(&before),
        )?;
        Ok(())
    })
}

// ----- Posting and cancelling --------------------------------------------------------

/// Checks that draft `id` can be posted, and adds it up. Saves nothing.
///
/// # Errors
/// A rule error for its ordinance; [`StorageError::RecordNotFound`];
/// [`StorageError::BudgetRefused`] for everything else that stops it.
pub fn preview_budget(
    connection: &Connection,
    id: i64,
    now: DateTime<Utc>,
) -> StorageResult<(BudgetEntry, BudgetTotals)> {
    let draft = get_draft(connection, id)?;
    let lines = get_budget_lines(connection, id)?;
    if lines.is_empty() {
        return refuse("add at least one item");
    }
    let today = ph_date_of(now);
    match draft.kind {
        BudgetKind::Annual => draft.ordinance.for_annual(draft.year, today)?,
        BudgetKind::Supplemental => {
            require_posted_annual(connection, draft.fiscal_year_id)?;
            draft.ordinance.for_supplemental(draft.year, today)?;
        }
    }
    for line in &lines {
        check_active(connection, line.account_id, line.fund_id).map_err(|error| match error {
            StorageError::BudgetRefused { reason } => StorageError::BudgetRefused {
                reason: format!("{} ({}): {reason}", line.account, line.fund_code),
            },
            other => other,
        })?;
        check_class(connection, &draft, line)?;
    }
    let sums = totals(&lines)?;
    if draft.kind == BudgetKind::Supplemental {
        check_money(&draft, &sums)?;
        check_never_below_zero(connection, &draft, &lines, true)?;
        // The year's total must stay an amount the app can hold.
        totals(&posted_items(connection, draft.fiscal_year_id)?)?
            .total
            .checked_add(sums.total)?;
    }
    Ok((draft, sums))
}

/// New money only adds, and moved money adds up to zero, so moving it never
/// changes the total budget.
fn check_money(draft: &BudgetEntry, sums: &BudgetTotals) -> StorageResult<()> {
    let Some(source) = draft.source else {
        return refuse("choose where the money comes from");
    };
    if !source.moves_money() && !sums.reduced.is_zero() {
        return refuse(format!(
            "\"{}\" only adds. To take money out of an item, choose savings or realignment",
            source.label()
        ));
    }
    if source.moves_money() && !sums.total.is_zero() {
        return refuse(format!(
            "money that is moved must add up to zero, but {} is added and {} is taken out",
            sums.added, sums.reduced
        ));
    }
    Ok(())
}

/// Refuses if an item of `lines` would be below zero, or below what vouchers
/// obligate, on any date once the supplemental budget `entry` is posted, or
/// once it is cancelled.
fn check_never_below_zero(
    connection: &Connection,
    entry: &BudgetEntry,
    lines: &[BudgetLine],
    is_posting: bool,
) -> StorageResult<()> {
    let mut statement = connection.prepare(
        "SELECT e.kind = 'annual', e.ordinance_date, l.amount_centavos \
         FROM budget_entries e JOIN budget_entry_lines l ON l.entry_id = e.id \
         WHERE e.fiscal_year_id = ?1 AND e.status = 'posted' AND e.id <> ?2 \
             AND l.fund_id = ?3 AND l.account_id = ?4",
    )?;
    let mut obligations = connection.prepare(
        "SELECT v.voucher_date, -l.amount_centavos \
         FROM appropriations x JOIN voucher_lines l ON l.appropriation_id = x.id \
         JOIN vouchers v ON v.id = l.voucher_id \
         WHERE x.fiscal_year_id = ?1 AND x.fund_id = ?2 AND x.account_id = ?3 \
             AND v.status = 'posted'",
    )?;
    for line in lines {
        let mut annual = Money::from_centavos(0);
        let mut changes = Vec::new();
        let posted = statement
            .query_map(
                (
                    entry.fiscal_year_id,
                    entry.id,
                    line.fund_id,
                    line.account_id,
                ),
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )?
            .collect::<Result<Vec<(bool, String, i64)>, _>>()?;
        for (is_annual, date, centavos) in posted {
            if is_annual {
                annual = Money::from_centavos(centavos);
            } else {
                changes.push((date, Money::from_centavos(centavos)));
            }
        }
        if is_posting {
            changes.push((entry.ordinance.date.clone(), line.amount));
        }
        if let Some(date) = first_date_below_zero(annual, changes.clone())? {
            return refuse(format!(
                "{} ({}) would be below zero on {date}",
                line.account, line.fund_code
            ));
        }
        let obligated = obligations
            .query_map(
                (entry.fiscal_year_id, line.fund_id, line.account_id),
                |row| Ok((row.get(0)?, Money::from_centavos(row.get(1)?))),
            )?
            .collect::<Result<Vec<(String, Money)>, _>>()?;
        changes.extend(obligated);
        if let Some(date) = first_date_below_zero(annual, changes)? {
            return refuse(format!(
                "{} ({}) would have less on {date} than disbursement vouchers already obligate",
                line.account, line.fund_code
            ));
        }
    }
    Ok(())
}

/// Posts draft `id`.
///
/// # Errors
/// [`StorageError::PermissionDenied`] without `budget.manage`; everything
/// [`preview_budget`] refuses; [`StorageError::AuditChainBroken`].
pub fn post_budget(
    database: &mut Database,
    actor: &Actor,
    id: i64,
    now: DateTime<Utc>,
) -> StorageResult<()> {
    actor.require(Permission::BudgetManage)?;
    database.write(|tx| {
        let c = tx.connection();
        let (draft, _) = preview_budget(c, id, now)?;
        // The budget items the lines add to. A new class is taken over only
        // while nothing posted uses the item; a trigger refuses it otherwise.
        c.execute(
            "UPDATE appropriations SET expense_class = l.expense_class \
             FROM budget_entry_lines l WHERE l.entry_id = ?1 \
             AND appropriations.fiscal_year_id = ?2 AND appropriations.fund_id = l.fund_id \
             AND appropriations.account_id = l.account_id \
             AND appropriations.expense_class <> l.expense_class",
            (id, draft.fiscal_year_id),
        )?;
        c.execute(
            "INSERT INTO appropriations (fiscal_year_id, fund_id, account_id, expense_class, \
             created_at) SELECT ?1, l.fund_id, l.account_id, l.expense_class, ?2 \
             FROM budget_entry_lines l WHERE l.entry_id = ?3 AND NOT EXISTS ( \
             SELECT 1 FROM appropriations a WHERE a.fiscal_year_id = ?1 \
             AND a.fund_id = l.fund_id AND a.account_id = l.account_id) ORDER BY l.id",
            (draft.fiscal_year_id, utc_text(now), id),
        )?;
        c.execute(
            "UPDATE budget_entries SET status = 'posted', posted_by_user_id = ?1, \
             posted_at = ?2 WHERE id = ?3",
            (actor.user_id, utc_text(now), id),
        )?;
        tx.record(
            &NewAuditEntry::new("budget.post", "budget_entry")
                .by_user(actor.user_id)
                .entity_id(&id.to_string())
                .after(&content_json(&draft, &get_budget_lines(c, id)?)),
        )?;
        Ok(())
    })
}

/// Cancels posted budget `id`. It no longer counts.
///
/// # Errors
/// [`StorageError::PermissionDenied`] without `budget.manage`; a rule error
/// without a reason; [`StorageError::RecordNotFound`];
/// [`StorageError::BudgetRefused`]; [`StorageError::AuditChainBroken`].
pub fn cancel_budget(
    database: &mut Database,
    actor: &Actor,
    id: i64,
    reason: &str,
    now: DateTime<Utc>,
) -> StorageResult<()> {
    actor.require(Permission::BudgetManage)?;
    let reason = status_reason(reason)?;
    database.write(|tx| {
        let c = tx.connection();
        let entry = get_entry(c, id)?;
        if entry.status != BudgetStatus::Posted {
            return refuse("only a posted budget can be cancelled");
        }
        match entry.kind {
            BudgetKind::Annual => {
                let is_changed: bool = c.query_row(
                    "SELECT EXISTS (SELECT 1 FROM budget_entries WHERE fiscal_year_id = ?1 \
                     AND kind = 'supplemental' AND status = 'posted')",
                    [entry.fiscal_year_id],
                    |row| row.get(0),
                )?;
                if is_changed {
                    return refuse(
                        "a supplemental budget of this year is posted. Cancel that one first",
                    );
                }
                let is_obligated: bool = c.query_row(
                    "SELECT EXISTS (SELECT 1 FROM appropriations x \
                     JOIN voucher_lines l ON l.appropriation_id = x.id \
                     JOIN vouchers v ON v.id = l.voucher_id \
                     WHERE x.fiscal_year_id = ?1 AND v.status = 'posted')",
                    [entry.fiscal_year_id],
                    |row| row.get(0),
                )?;
                if is_obligated {
                    return refuse(
                        "disbursement vouchers are charged to it. Change it with a supplemental \
                         budget instead",
                    );
                }
            }
            BudgetKind::Supplemental => {
                check_never_below_zero(c, &entry, &get_budget_lines(c, id)?, false)?;
            }
        }
        c.execute(
            "UPDATE budget_entries SET status = 'cancelled', status_reason = ?1, \
             status_at = ?2, status_by_user_id = ?3 WHERE id = ?4",
            (&reason, utc_text(now), actor.user_id, id),
        )?;
        tx.record(
            &NewAuditEntry::new("budget.cancel", "budget_entry")
                .by_user(actor.user_id)
                .entity_id(&id.to_string())
                .before(
                    &heading_json(&entry)
                        .string("status", "posted")
                        .number("total_centavos", entry.total.centavos())
                        .finish(),
                )
                .after(
                    &JsonObject::new()
                        .string("status", "cancelled")
                        .string("reason", &reason)
                        .finish(),
                ),
        )?;
        Ok(())
    })
}

// ----- The continuing mark -----------------------------------------------------------

/// Marks budget item `item_id` as continuing, or takes the mark away. Setting
/// it to what it already is writes nothing.
///
/// # Errors
/// [`StorageError::PermissionDenied`] without `budget.manage`;
/// [`StorageError::RecordNotFound`] unless the item is in a posted budget;
/// [`StorageError::BudgetRefused`] while a voucher of a later year uses it;
/// [`StorageError::AuditChainBroken`].
pub fn set_continuing(
    database: &mut Database,
    actor: &Actor,
    item_id: i64,
    is_continuing: bool,
) -> StorageResult<()> {
    actor.require(Permission::BudgetManage)?;
    database.write(|tx| {
        let c = tx.connection();
        let not_found = StorageError::RecordNotFound {
            what: "budget item",
        };
        let year: Option<(i64, i32)> = c
            .query_row(
                "SELECT y.id, y.year FROM appropriations x \
                 JOIN fiscal_years y ON y.id = x.fiscal_year_id WHERE x.id = ?1",
                [item_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;
        let Some((year_id, year)) = year else {
            return Err(not_found);
        };
        let Some(item) = posted_items(c, year_id)?
            .into_iter()
            .find(|item| item.id == item_id)
        else {
            return Err(not_found);
        };
        if item.is_continuing == is_continuing {
            return Ok(());
        }
        let is_used_later: bool = c.query_row(
            "SELECT EXISTS (SELECT 1 FROM voucher_lines l JOIN vouchers v ON v.id = l.voucher_id \
             WHERE l.appropriation_id = ?1 AND v.status = 'posted' AND v.fiscal_year_id <> ?2)",
            [item_id, year_id],
            |row| row.get(0),
        )?;
        if !is_continuing && is_used_later {
            return refuse("a disbursement voucher of a later year is charged to this item");
        }
        c.execute(
            "UPDATE appropriations SET is_continuing = ?1 WHERE id = ?2",
            (is_continuing, item_id),
        )?;
        let mark = |value: bool| {
            JsonObject::new()
                .string("item", &format!("{} ({})", item.account, item.fund_code))
                .number("fiscal_year", i64::from(year))
                .string("continuing", if value { "yes" } else { "no" })
                .finish()
        };
        tx.record(
            &NewAuditEntry::new("budget.continuing", "appropriation")
                .by_user(actor.user_id)
                .entity_id(&item_id.to_string())
                .before(&mark(!is_continuing))
                .after(&mark(is_continuing)),
        )?;
        Ok(())
    })
}

/// What continues into a fiscal year: the marked items of every earlier year
/// that still have a balance, oldest year first. Nothing is entered at year
/// end, and nothing here is part of the year's own budget.
///
/// The balance is what was not obligated when the year began. What is charged
/// to it during the year is in the statement ([`crate::saob`]).
pub fn continuing_items(
    connection: &Connection,
    fiscal_year_id: i64,
) -> StorageResult<Vec<ContinuingItem>> {
    let last_day = format!("{:04}-12-31", fiscal_year(connection, fiscal_year_id)? - 1);
    let obligated = obligated(connection, "", &last_day)?;
    let mut statement = connection.prepare(
        "SELECT id, year FROM fiscal_years \
         WHERE year < (SELECT year FROM fiscal_years WHERE id = ?1) ORDER BY year",
    )?;
    let years = statement
        .query_map([fiscal_year_id], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<Result<Vec<(i64, i32)>, _>>()?;
    let mut items = Vec::new();
    for (id, year) in years {
        for mut item in posted_items(connection, id)? {
            if let Some(used) = obligated.get(&item.id) {
                item.amount = item.amount.checked_sub(*used)?;
            }
            if item.is_continuing && item.amount.is_positive() {
                items.push(ContinuingItem { year, item });
            }
        }
    }
    Ok(items)
}

// ----- Reading ---------------------------------------------------------------------

const ENTRY: &str = "SELECT e.id, e.fiscal_year_id, y.year, e.ordinance_number, \
     coalesce(e.ordinance_date, ''), e.status, e.status_reason, \
     (SELECT count(*) FROM budget_entry_lines WHERE entry_id = e.id), \
     (SELECT coalesce(sum(amount_centavos), 0) FROM budget_entry_lines WHERE entry_id = e.id), \
     e.kind = 'supplemental', e.funding_source \
     FROM budget_entries e JOIN fiscal_years y ON y.id = e.fiscal_year_id";

/// A stored key the app does not know. The table's checks rule it out.
pub(crate) fn unknown_key(column: usize, error: treasurer_core::CoreError) -> rusqlite::Error {
    rusqlite::Error::FromSqlConversionFailure(column, rusqlite::types::Type::Text, Box::new(error))
}

fn entry_row(row: &Row<'_>) -> rusqlite::Result<BudgetEntry> {
    let source: Option<String> = row.get(10)?;
    Ok(BudgetEntry {
        id: row.get(0)?,
        fiscal_year_id: row.get(1)?,
        year: row.get(2)?,
        kind: if row.get(9)? {
            BudgetKind::Supplemental
        } else {
            BudgetKind::Annual
        },
        source: source
            .map(|key| FundingSource::from_key(&key))
            .transpose()
            .map_err(|error| unknown_key(10, error))?,
        ordinance: Ordinance {
            number: row.get(3)?,
            date: row.get(4)?,
        },
        status: BudgetStatus::from_key(&row.get::<_, String>(5)?),
        reason: row.get(6)?,
        item_count: row.get(7)?,
        total: Money::from_centavos(row.get(8)?),
    })
}

/// Every annual or supplemental budget of a fiscal year, newest first.
pub fn list_entries(
    connection: &Connection,
    fiscal_year_id: i64,
    kind: BudgetKind,
) -> StorageResult<Vec<BudgetEntry>> {
    let mut statement = connection.prepare(&format!(
        "{ENTRY} WHERE e.fiscal_year_id = ?1 AND e.kind = ?2 ORDER BY e.id DESC"
    ))?;
    Ok(statement
        .query_map((fiscal_year_id, kind.key()), entry_row)?
        .collect::<Result<_, _>>()?)
}

/// Budget `id`.
///
/// # Errors
/// [`StorageError::RecordNotFound`].
pub fn get_entry(connection: &Connection, id: i64) -> StorageResult<BudgetEntry> {
    connection
        .query_row(&format!("{ENTRY} WHERE e.id = ?1"), [id], entry_row)
        .optional()?
        .ok_or(StorageError::RecordNotFound { what: "budget" })
}

fn get_draft(connection: &Connection, id: i64) -> StorageResult<BudgetEntry> {
    let entry = get_entry(connection, id)?;
    if entry.status != BudgetStatus::Draft {
        return refuse("it is already posted, and a posted budget is only cancelled");
    }
    Ok(entry)
}

pub(crate) const LINE_COLUMNS: &str = "f.id, f.code, f.name, a.id, a.code || ' ' || a.title";

/// In the order of the statement: class, fund, account.
pub(crate) const LINE_ORDER: &str = "CASE x.expense_class WHEN 'ps' THEN 1 WHEN 'mooe' THEN 2 \
     WHEN 'fe' THEN 3 ELSE 4 END, f.sort_order, f.code, a.code";

fn line_row(row: &Row<'_>) -> rusqlite::Result<BudgetLine> {
    let class: String = row.get(6)?;
    Ok(BudgetLine {
        id: row.get(0)?,
        fund_id: row.get(1)?,
        fund_code: row.get(2)?,
        fund_name: row.get(3)?,
        account_id: row.get(4)?,
        account: row.get(5)?,
        class: ExpenseClass::from_key(&class).map_err(|error| unknown_key(6, error))?,
        amount: Money::from_centavos(row.get(7)?),
        is_continuing: row.get(8)?,
    })
}

/// The items of budget `id`, by class, fund and account.
pub fn get_budget_lines(connection: &Connection, id: i64) -> StorageResult<Vec<BudgetLine>> {
    let mut statement = connection.prepare(&format!(
        "SELECT x.id, {LINE_COLUMNS}, x.expense_class, x.amount_centavos, 0 \
         FROM budget_entry_lines x JOIN funds f ON f.id = x.fund_id \
         JOIN accounts a ON a.id = x.account_id WHERE x.entry_id = ?1 ORDER BY {LINE_ORDER}"
    ))?;
    Ok(statement
        .query_map([id], line_row)?
        .collect::<Result<_, _>>()?)
}

fn get_line(connection: &Connection, id: i64, line_id: i64) -> StorageResult<BudgetLine> {
    get_budget_lines(connection, id)?
        .into_iter()
        .find(|line| line.id == line_id)
        .ok_or(StorageError::RecordNotFound {
            what: "budget item",
        })
}

/// What is appropriated in a fiscal year: each budget item with the sum of
/// its posted lines, by class, fund and account.
pub fn posted_items(
    connection: &Connection,
    fiscal_year_id: i64,
) -> StorageResult<Vec<BudgetLine>> {
    let mut statement = connection.prepare(&format!(
        "SELECT x.id, {LINE_COLUMNS}, x.expense_class, sum(l.amount_centavos), x.is_continuing \
         FROM budget_entries e JOIN budget_entry_lines l ON l.entry_id = e.id \
         JOIN appropriations x ON x.fiscal_year_id = e.fiscal_year_id \
             AND x.fund_id = l.fund_id AND x.account_id = l.account_id \
         JOIN funds f ON f.id = x.fund_id JOIN accounts a ON a.id = x.account_id \
         WHERE e.fiscal_year_id = ?1 AND e.status = 'posted' \
         GROUP BY x.id ORDER BY {LINE_ORDER}"
    ))?;
    Ok(statement
        .query_map([fiscal_year_id], line_row)?
        .collect::<Result<_, _>>()?)
}

/// Adds up `lines` by class and by fund.
///
/// # Errors
/// A rule error if a total is too large.
pub fn totals(lines: &[BudgetLine]) -> StorageResult<BudgetTotals> {
    let mut classes = Vec::new();
    for class in ExpenseClass::ALL {
        let amounts: Vec<Money> = lines
            .iter()
            .filter(|line| line.class == class)
            .map(|line| line.amount)
            .collect();
        if !amounts.is_empty() {
            classes.push((class, Money::checked_sum(amounts)?));
        }
    }
    let mut funds: Vec<(String, Money)> = Vec::new();
    for line in lines {
        let name = format!("{} {}", line.fund_code, line.fund_name);
        match funds.iter_mut().find(|(fund, _)| *fund == name) {
            Some((_, sum)) => *sum = sum.checked_add(line.amount)?,
            None => funds.push((name, line.amount)),
        }
    }
    let some = |is_reduction: bool| {
        let amounts = lines.iter().map(|line| line.amount);
        Money::checked_sum(amounts.filter(|amount| amount.is_negative() == is_reduction))
    };
    Ok(BudgetTotals {
        classes,
        funds,
        added: some(false)?,
        reduced: some(true)?.checked_neg()?,
        total: Money::checked_sum(lines.iter().map(|line| line.amount))?,
    })
}

// ----- Shared checks -----------------------------------------------------------------

pub(crate) fn fiscal_year(connection: &Connection, id: i64) -> StorageResult<i32> {
    connection
        .query_row("SELECT year FROM fiscal_years WHERE id = ?1", [id], |row| {
            row.get(0)
        })
        .optional()?
        .ok_or(StorageError::RecordNotFound {
            what: "fiscal year",
        })
}

fn insert_draft(
    connection: &Connection,
    fiscal_year_id: i64,
    kind: BudgetKind,
    ordinance: &Ordinance,
    source: Option<FundingSource>,
    actor: &Actor,
    now: DateTime<Utc>,
) -> StorageResult<i64> {
    let existing = list_entries(connection, fiscal_year_id, kind)?;
    let has = |status| existing.iter().any(|entry| entry.status == status);
    if has(BudgetStatus::Draft) {
        return refuse(match kind {
            BudgetKind::Annual => "this year already has a draft. Finish or discard it first",
            BudgetKind::Supplemental => {
                "this year already has a supplemental draft. Finish or discard it first"
            }
        });
    }
    if kind == BudgetKind::Annual && has(BudgetStatus::Posted) {
        return refuse("this year already has a posted annual budget. Cancel it first");
    }
    if kind == BudgetKind::Supplemental {
        require_posted_annual(connection, fiscal_year_id)?;
    }
    connection.execute(
        "INSERT INTO budget_entries (fiscal_year_id, kind, ordinance_number, ordinance_date, \
         funding_source, status, created_by_user_id, created_at) \
         VALUES (?1, ?2, ?3, nullif(?4, ''), ?5, 'draft', ?6, ?7)",
        (
            fiscal_year_id,
            kind.key(),
            &ordinance.number,
            &ordinance.date,
            source.map(FundingSource::key),
            actor.user_id,
            utc_text(now),
        ),
    )?;
    Ok(connection.last_insert_rowid())
}

fn require_posted_annual(connection: &Connection, fiscal_year_id: i64) -> StorageResult<()> {
    let is_posted: bool = connection.query_row(
        "SELECT EXISTS (SELECT 1 FROM budget_entries WHERE fiscal_year_id = ?1 \
         AND kind = 'annual' AND status = 'posted')",
        [fiscal_year_id],
        |row| row.get(0),
    )?;
    if !is_posted {
        return refuse("post the annual budget of this year first");
    }
    Ok(())
}

/// An item keeps its class while a posted budget uses it.
fn check_class(
    connection: &Connection,
    draft: &BudgetEntry,
    line: &BudgetLine,
) -> StorageResult<()> {
    let posted = posted_items(connection, draft.fiscal_year_id)?
        .into_iter()
        .find(|item| item.account_id == line.account_id && item.fund_id == line.fund_id);
    match posted {
        Some(item) if item.class != line.class => refuse(format!(
            "{} ({}) is {} in the posted budget. Choose that class",
            item.account,
            item.fund_code,
            item.class.label()
        )),
        _ => Ok(()),
    }
}

fn check_active(connection: &Connection, account_id: i64, fund_id: i64) -> StorageResult<()> {
    let account: bool = connection.query_row(
        "SELECT EXISTS (SELECT 1 FROM accounts WHERE id = ?1 AND is_active = 1 \
         AND account_class = 'expense')",
        [account_id],
        |row| row.get(0),
    )?;
    if !account {
        return refuse("choose an active expense account");
    }
    let fund: bool = connection.query_row(
        "SELECT EXISTS (SELECT 1 FROM funds WHERE id = ?1 AND is_active = 1)",
        [fund_id],
        |row| row.get(0),
    )?;
    if !fund {
        return refuse("choose an active fund");
    }
    Ok(())
}

// ----- Audit values ------------------------------------------------------------------

fn heading_json(entry: &BudgetEntry) -> JsonObject {
    let json = JsonObject::new()
        .string("ordinance_number", &entry.ordinance.number)
        .string("ordinance_date", &entry.ordinance.date);
    match entry.kind {
        BudgetKind::Annual => json,
        BudgetKind::Supplemental => json.string(
            "source_of_funds",
            entry.source.map_or("", FundingSource::label),
        ),
    }
}

fn line_json(line: &BudgetLine) -> String {
    JsonObject::new()
        .string("item", &format!("{} ({})", line.account, line.fund_code))
        .string("class", line.class.label())
        .number("amount_centavos", line.amount.centavos())
        .finish()
}

fn content_json(entry: &BudgetEntry, lines: &[BudgetLine]) -> String {
    let lines: Vec<String> = lines.iter().map(line_json).collect();
    heading_json(entry)
        .string("kind", entry.kind.key())
        .number("fiscal_year", i64::from(entry.year))
        .number("total_centavos", entry.total.centavos())
        .raw("items", &array(&lines))
        .finish()
}
