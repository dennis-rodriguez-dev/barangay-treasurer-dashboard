//! Budgets (M5, decision 0020): appropriations by fund and expense account.
//!
//! An annual budget starts as a draft, which is saved item by item, can be
//! edited and removed, and counts nowhere. Posting makes it final: it can
//! then only be cancelled with a reason. A cancelled budget can be copied
//! into a new draft, so nothing is typed again.
//!
//! Every change needs [`Permission::BudgetManage`], checked here as well as
//! by the command guard, and is audited in the same transaction.

use chrono::{DateTime, Utc};
use rusqlite::{Connection, OptionalExtension, Row};
use treasurer_core::budget::{BudgetItemDetails, ExpenseClass, MAX_BUDGET_LINES, Ordinance};
use treasurer_core::receipts::status_reason;
use treasurer_core::{Money, Permission, ph_date_of};

use crate::audit::NewAuditEntry;
use crate::database::Database;
use crate::error::{StorageError, StorageResult};
use crate::json::{JsonObject, array};
use crate::users::{Actor, utc_text};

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

/// One annual budget: a draft, posted or cancelled.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BudgetEntry {
    /// The row id.
    pub id: i64,
    /// Its fiscal year's id.
    pub fiscal_year_id: i64,
    /// Its fiscal year.
    pub year: i32,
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
    /// The amount.
    pub amount: Money,
}

/// Totals of some budget items.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BudgetTotals {
    /// Each class that has items, in the order of the statement.
    pub classes: Vec<(ExpenseClass, Money)>,
    /// Each fund that has items, by code and name, in the order of the
    /// Funds page.
    pub funds: Vec<(String, Money)>,
    /// Everything.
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
    actor.require(Permission::BudgetManage)?;
    database.write(|tx| {
        let c = tx.connection();
        let year = fiscal_year(c, fiscal_year_id)?;
        let id = insert_draft(c, fiscal_year_id, &Ordinance::default(), actor, now)?;
        tx.record(
            &NewAuditEntry::new("budget.draft_start", "budget_entry")
                .by_user(actor.user_id)
                .entity_id(&id.to_string())
                .after(
                    &JsonObject::new()
                        .string("kind", "annual")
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
        let draft = insert_draft(c, entry.fiscal_year_id, &entry.ordinance, actor, now)?;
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
                        .string("kind", "annual")
                        .number("fiscal_year", i64::from(entry.year))
                        .number("copied_from", id)
                        .number("total_centavos", entry.total.centavos())
                        .finish(),
                ),
        )?;
        Ok(draft)
    })
}

/// Saves the ordinance of draft `id`. Saving it unchanged writes nothing.
///
/// # Errors
/// [`StorageError::PermissionDenied`]; a rule error for what was typed;
/// [`StorageError::RecordNotFound`]; [`StorageError::BudgetRefused`] if it is
/// not a draft; [`StorageError::AuditChainBroken`].
pub fn save_ordinance(
    database: &mut Database,
    actor: &Actor,
    id: i64,
    ordinance: &Ordinance,
) -> StorageResult<()> {
    actor.require(Permission::BudgetManage)?;
    let ordinance = ordinance.for_draft()?;
    if get_draft(database.connection(), id)?.ordinance == ordinance {
        return Ok(());
    }
    database.write(|tx| {
        let c = tx.connection();
        let before = get_draft(c, id)?.ordinance;
        c.execute(
            "UPDATE budget_entries SET ordinance_number = ?1, ordinance_date = nullif(?2, '') \
             WHERE id = ?3",
            (&ordinance.number, &ordinance.date, id),
        )?;
        tx.record(
            &NewAuditEntry::new("budget.draft_update", "budget_entry")
                .by_user(actor.user_id)
                .entity_id(&id.to_string())
                .before(&ordinance_json(&before).finish())
                .after(&ordinance_json(&ordinance).finish()),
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
    draft
        .ordinance
        .for_annual(draft.year, ph_date_of(now))
        .map_err(StorageError::from)?;
    for line in &lines {
        check_active(connection, line.account_id, line.fund_id).map_err(|error| match error {
            StorageError::BudgetRefused { reason } => StorageError::BudgetRefused {
                reason: format!("{} ({}): {reason}", line.account, line.fund_code),
            },
            other => other,
        })?;
    }
    Ok((draft, totals(&lines)?))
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
            "INSERT INTO appropriations (fiscal_year_id, fund_id, account_id, expense_class, \
             created_at) SELECT ?1, fund_id, account_id, expense_class, ?2 \
             FROM budget_entry_lines WHERE entry_id = ?3 ORDER BY id \
             ON CONFLICT (fiscal_year_id, fund_id, account_id) \
             DO UPDATE SET expense_class = excluded.expense_class \
             WHERE expense_class <> excluded.expense_class",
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
                    &ordinance_json(&entry.ordinance)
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

// ----- Reading ---------------------------------------------------------------------

const ENTRY: &str = "SELECT e.id, e.fiscal_year_id, y.year, e.ordinance_number, \
     coalesce(e.ordinance_date, ''), e.status, e.status_reason, \
     (SELECT count(*) FROM budget_entry_lines WHERE entry_id = e.id), \
     (SELECT coalesce(sum(amount_centavos), 0) FROM budget_entry_lines WHERE entry_id = e.id) \
     FROM budget_entries e JOIN fiscal_years y ON y.id = e.fiscal_year_id";

fn entry_row(row: &Row<'_>) -> rusqlite::Result<BudgetEntry> {
    Ok(BudgetEntry {
        id: row.get(0)?,
        fiscal_year_id: row.get(1)?,
        year: row.get(2)?,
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

/// Every annual budget of a fiscal year, newest first.
pub fn list_entries(
    connection: &Connection,
    fiscal_year_id: i64,
) -> StorageResult<Vec<BudgetEntry>> {
    let mut statement = connection.prepare(&format!(
        "{ENTRY} WHERE e.fiscal_year_id = ?1 AND e.kind = 'annual' ORDER BY e.id DESC"
    ))?;
    Ok(statement
        .query_map([fiscal_year_id], entry_row)?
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

const LINE_COLUMNS: &str = "f.id, f.code, f.name, a.id, a.code || ' ' || a.title";

/// In the order of the statement: class, fund, account.
const LINE_ORDER: &str = "CASE x.expense_class WHEN 'ps' THEN 1 WHEN 'mooe' THEN 2 \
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
        class: ExpenseClass::from_key(&class).map_err(|error| {
            rusqlite::Error::FromSqlConversionFailure(
                6,
                rusqlite::types::Type::Text,
                Box::new(error),
            )
        })?,
        amount: Money::from_centavos(row.get(7)?),
    })
}

/// The items of budget `id`, by class, fund and account.
pub fn get_budget_lines(connection: &Connection, id: i64) -> StorageResult<Vec<BudgetLine>> {
    let mut statement = connection.prepare(&format!(
        "SELECT x.id, {LINE_COLUMNS}, x.expense_class, x.amount_centavos \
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
        "SELECT x.id, {LINE_COLUMNS}, x.expense_class, sum(l.amount_centavos) \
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
    Ok(BudgetTotals {
        classes,
        funds,
        total: Money::checked_sum(lines.iter().map(|line| line.amount))?,
    })
}

// ----- Shared checks -----------------------------------------------------------------

fn fiscal_year(connection: &Connection, id: i64) -> StorageResult<i32> {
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
    ordinance: &Ordinance,
    actor: &Actor,
    now: DateTime<Utc>,
) -> StorageResult<i64> {
    let existing: Option<String> = connection
        .query_row(
            "SELECT status FROM budget_entries WHERE fiscal_year_id = ?1 AND kind = 'annual' \
             AND status IN ('draft', 'posted') LIMIT 1",
            [fiscal_year_id],
            |row| row.get(0),
        )
        .optional()?;
    match existing.as_deref() {
        Some("draft") => {
            return refuse("this year already has a draft. Finish or discard it first");
        }
        Some(_) => return refuse("this year already has a posted annual budget. Cancel it first"),
        None => {}
    }
    connection.execute(
        "INSERT INTO budget_entries (fiscal_year_id, kind, ordinance_number, ordinance_date, \
         status, created_by_user_id, created_at) \
         VALUES (?1, 'annual', ?2, nullif(?3, ''), 'draft', ?4, ?5)",
        (
            fiscal_year_id,
            &ordinance.number,
            &ordinance.date,
            actor.user_id,
            utc_text(now),
        ),
    )?;
    Ok(connection.last_insert_rowid())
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

fn ordinance_json(ordinance: &Ordinance) -> JsonObject {
    JsonObject::new()
        .string("ordinance_number", &ordinance.number)
        .string("ordinance_date", &ordinance.date)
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
    ordinance_json(&entry.ordinance)
        .string("kind", "annual")
        .number("fiscal_year", i64::from(entry.year))
        .number("total_centavos", entry.total.centavos())
        .raw("items", &array(&lines))
        .finish()
}
