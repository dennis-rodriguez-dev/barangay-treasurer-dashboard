//! The budget commands (M5-02, M5-03, decision 0020). Each runs through the
//! guard like every other command. Whoever sees reports reads budgets; only
//! `budget.manage` changes them.

use chrono::Datelike;
use rusqlite::Connection;
use treasurer_core::auth::Moment;
use treasurer_core::budget::{BudgetItemDetails, ExpenseClass, FundingSource, Ordinance};
use treasurer_core::{Money, Permission, Role, format_iso_date, ph_date_of};

use super::collections::fund_options;
use super::guard::CommandContext;
use super::table;
use super::types::{
    AccountClassOption, BudgetDetailInfo, BudgetEntryInfo, BudgetFormInfo, BudgetIdRequest,
    BudgetInfo, BudgetItemInfo, BudgetRequest, BudgetTotalsInfo, CancelBudgetRequest, CommandError,
    ContinuingItemInfo, LabelledAmount, ReceiptOption, RemoveBudgetItemRequest,
    SaveBudgetItemRequest, SaveBudgetOrdinanceRequest, SetContinuingRequest,
};
use crate::accounts::search_accounts;
use crate::budget::{self, BudgetEntry, BudgetKind, BudgetLine, BudgetStatus, BudgetTotals};
use crate::error::{StorageError, StorageResult};
use crate::fiscal_years::list_fiscal_years;

/// `get_budget_form`: the fiscal years, and what a budget item can use.
pub fn get_budget_form(
    context: &mut CommandContext,
    now: Moment,
) -> Result<BudgetFormInfo, CommandError> {
    context.run(&table::GET_BUDGET_FORM, now, |guarded| {
        let c = guarded.database.connection();
        let today = ph_date_of(now.utc);
        let years = list_fiscal_years(c)?;
        let year_id = years
            .iter()
            .find(|year| year.year == today.year())
            .or(years.first())
            .map_or(0, |year| year.id);
        let may_change = guarded.actor.role.allows(Permission::BudgetManage);
        let (mut accounts, mut funds, mut default_fund_id) = (Vec::new(), Vec::new(), None);
        if may_change {
            accounts = search_accounts(c, "")?
                .into_iter()
                .filter(|account| account.is_active && account.class.key() == "expense")
                .map(|account| ReceiptOption {
                    id: account.id,
                    label: format!("{} {}", account.code, account.title),
                })
                .collect();
            (funds, default_fund_id) = fund_options(c)?;
        }
        let not_ready = if years.is_empty() && may_change {
            "Add a fiscal year first, on the Fiscal years page."
        } else if years.is_empty() {
            "There is no budget yet. The Treasurer adds a fiscal year first."
        } else if may_change && funds.is_empty() {
            "Load or add a fund first, on the Funds page."
        } else if may_change && accounts.is_empty() {
            "Load or add an expense account first, on the Chart of accounts page."
        } else {
            ""
        };
        Ok(BudgetFormInfo {
            not_ready: not_ready.to_owned(),
            years: years
                .into_iter()
                .map(|year| ReceiptOption {
                    id: year.id,
                    label: year.year.to_string(),
                })
                .collect(),
            year_id,
            today: format_iso_date(today),
            accounts,
            funds,
            default_fund_id,
            classes: ExpenseClass::ALL
                .into_iter()
                .map(|class| AccountClassOption {
                    key: class.key().to_owned(),
                    label: class.label().to_owned(),
                })
                .collect(),
            sources: FundingSource::ALL
                .into_iter()
                .map(|source| AccountClassOption {
                    key: source.key().to_owned(),
                    label: source.label().to_owned(),
                })
                .collect(),
        })
    })
}

/// `get_budget`: what is appropriated in a fiscal year.
pub fn get_budget(
    context: &mut CommandContext,
    request: BudgetRequest,
    now: Moment,
) -> Result<BudgetInfo, CommandError> {
    context.run(&table::GET_BUDGET, now, |guarded| {
        let c = guarded.database.connection();
        let role = guarded.actor.role;
        let items = budget::posted_items(c, request.fiscal_year_id)?;
        let may_change = role.allows(Permission::BudgetManage);
        let annual = budget::list_entries(c, request.fiscal_year_id, BudgetKind::Annual)?;
        let later = budget::list_entries(c, request.fiscal_year_id, BudgetKind::Supplemental)?;
        let can_start_annual = may_change && can_start(BudgetKind::Annual, &annual, &later);
        let can_start_supplemental =
            may_change && can_start(BudgetKind::Supplemental, &annual, &later);
        let continuing = budget::continuing_items(c, request.fiscal_year_id)?;
        let continuing_total = Money::checked_sum(continuing.iter().map(|c| c.item.amount))
            .map_err(StorageError::from)?;
        Ok(BudgetInfo {
            totals: totals_info(budget::totals(&items)?),
            items: items.into_iter().map(item_info).collect(),
            can_start: can_start_annual,
            entries: annual
                .into_iter()
                .map(|entry| entry_info(entry, role, can_start_annual))
                .collect(),
            supplementals: later
                .into_iter()
                .map(|entry| entry_info(entry, role, can_start_supplemental))
                .collect(),
            can_start_supplemental,
            can_mark: may_change,
            continuing: continuing
                .into_iter()
                .map(|continuing| ContinuingItemInfo {
                    year: continuing.year,
                    item: item_info(continuing.item),
                })
                .collect(),
            continuing_total: continuing_total.to_string(),
        })
    })
}

/// `get_budget_entry`: one budget with its items.
pub fn get_budget_entry(
    context: &mut CommandContext,
    request: BudgetIdRequest,
    now: Moment,
) -> Result<BudgetDetailInfo, CommandError> {
    context.run(&table::GET_BUDGET_ENTRY, now, |guarded| {
        let role = guarded.actor.role;
        Ok(detail(guarded.database.connection(), request.id, role)?)
    })
}

/// `start_annual_budget`: starts an empty draft and returns it.
pub fn start_annual_budget(
    context: &mut CommandContext,
    request: BudgetRequest,
    now: Moment,
) -> Result<BudgetDetailInfo, CommandError> {
    context.run(&table::START_ANNUAL_BUDGET, now, |guarded| {
        let role = guarded.actor.role;
        let id = budget::start_annual_budget(
            guarded.database,
            &guarded.actor,
            request.fiscal_year_id,
            now.utc,
        )?;
        Ok(detail(guarded.database.connection(), id, role)?)
    })
}

/// `start_supplemental_budget`: starts an empty draft and returns it.
pub fn start_supplemental_budget(
    context: &mut CommandContext,
    request: BudgetRequest,
    now: Moment,
) -> Result<BudgetDetailInfo, CommandError> {
    context.run(&table::START_SUPPLEMENTAL_BUDGET, now, |guarded| {
        let role = guarded.actor.role;
        let id = budget::start_supplemental_budget(
            guarded.database,
            &guarded.actor,
            request.fiscal_year_id,
            now.utc,
        )?;
        Ok(detail(guarded.database.connection(), id, role)?)
    })
}

/// `set_budget_item_continuing`: marks a posted item, or takes the mark away.
pub fn set_budget_item_continuing(
    context: &mut CommandContext,
    request: SetContinuingRequest,
    now: Moment,
) -> Result<(), CommandError> {
    context.run(&table::SET_BUDGET_ITEM_CONTINUING, now, |guarded| {
        budget::set_continuing(
            guarded.database,
            &guarded.actor,
            request.id,
            request.continuing,
        )?;
        Ok(())
    })
}

/// `copy_cancelled_budget`: starts a draft from a cancelled budget and
/// returns it.
pub fn copy_cancelled_budget(
    context: &mut CommandContext,
    request: BudgetIdRequest,
    now: Moment,
) -> Result<BudgetDetailInfo, CommandError> {
    context.run(&table::COPY_CANCELLED_BUDGET, now, |guarded| {
        let role = guarded.actor.role;
        let id =
            budget::copy_cancelled_budget(guarded.database, &guarded.actor, request.id, now.utc)?;
        Ok(detail(guarded.database.connection(), id, role)?)
    })
}

/// `save_budget_ordinance`: saves a draft's ordinance and returns the draft.
pub fn save_budget_ordinance(
    context: &mut CommandContext,
    request: SaveBudgetOrdinanceRequest,
    now: Moment,
) -> Result<BudgetDetailInfo, CommandError> {
    context.run(&table::SAVE_BUDGET_ORDINANCE, now, |guarded| {
        let role = guarded.actor.role;
        let ordinance = Ordinance {
            number: request.ordinance_number,
            date: request.ordinance_date,
        };
        let source = match request.funding_source.as_str() {
            "" => None,
            key => Some(FundingSource::from_key(key).map_err(StorageError::from)?),
        };
        budget::save_ordinance(
            guarded.database,
            &guarded.actor,
            request.id,
            &ordinance,
            source,
        )?;
        Ok(detail(guarded.database.connection(), request.id, role)?)
    })
}

/// `save_budget_item`: adds or replaces an item and returns the draft.
pub fn save_budget_item(
    context: &mut CommandContext,
    request: SaveBudgetItemRequest,
    now: Moment,
) -> Result<BudgetDetailInfo, CommandError> {
    context.run(&table::SAVE_BUDGET_ITEM, now, |guarded| {
        let role = guarded.actor.role;
        let details = BudgetItemDetails {
            fund_id: request.fund_id,
            account_id: request.account_id,
            expense_class: request.expense_class,
            amount: request.amount,
            reduces: request.reduces,
        };
        budget::save_budget_item(
            guarded.database,
            &guarded.actor,
            request.id,
            request.item_id,
            &details,
        )?;
        Ok(detail(guarded.database.connection(), request.id, role)?)
    })
}

/// `remove_budget_item`: takes an item out and returns the draft.
pub fn remove_budget_item(
    context: &mut CommandContext,
    request: RemoveBudgetItemRequest,
    now: Moment,
) -> Result<BudgetDetailInfo, CommandError> {
    context.run(&table::REMOVE_BUDGET_ITEM, now, |guarded| {
        let role = guarded.actor.role;
        budget::remove_budget_item(
            guarded.database,
            &guarded.actor,
            request.id,
            request.item_id,
        )?;
        Ok(detail(guarded.database.connection(), request.id, role)?)
    })
}

/// `discard_budget_draft`: removes a draft.
pub fn discard_budget_draft(
    context: &mut CommandContext,
    request: BudgetIdRequest,
    now: Moment,
) -> Result<(), CommandError> {
    context.run(&table::DISCARD_BUDGET_DRAFT, now, |guarded| {
        budget::discard_draft(guarded.database, &guarded.actor, request.id)?;
        Ok(())
    })
}

/// `preview_budget`: checks a draft and adds it up. Saves nothing.
pub fn preview_budget(
    context: &mut CommandContext,
    request: BudgetIdRequest,
    now: Moment,
) -> Result<BudgetDetailInfo, CommandError> {
    context.run(&table::PREVIEW_BUDGET, now, |guarded| {
        let c = guarded.database.connection();
        budget::preview_budget(c, request.id, now.utc)?;
        Ok(detail(c, request.id, guarded.actor.role)?)
    })
}

/// `post_budget`: posts a draft and returns it.
pub fn post_budget(
    context: &mut CommandContext,
    request: BudgetIdRequest,
    now: Moment,
) -> Result<BudgetDetailInfo, CommandError> {
    context.run(&table::POST_BUDGET, now, |guarded| {
        let role = guarded.actor.role;
        budget::post_budget(guarded.database, &guarded.actor, request.id, now.utc)?;
        Ok(detail(guarded.database.connection(), request.id, role)?)
    })
}

/// `cancel_budget`: cancels a posted budget and returns it.
pub fn cancel_budget(
    context: &mut CommandContext,
    request: CancelBudgetRequest,
    now: Moment,
) -> Result<BudgetDetailInfo, CommandError> {
    context.run(&table::CANCEL_BUDGET, now, |guarded| {
        let role = guarded.actor.role;
        budget::cancel_budget(
            guarded.database,
            &guarded.actor,
            request.id,
            &request.reason,
            now.utc,
        )?;
        Ok(detail(guarded.database.connection(), request.id, role)?)
    })
}

fn detail(connection: &Connection, id: i64, role: Role) -> StorageResult<BudgetDetailInfo> {
    let entry = budget::get_entry(connection, id)?;
    let lines = budget::get_budget_lines(connection, id)?;
    let list = |kind| budget::list_entries(connection, entry.fiscal_year_id, kind);
    let can_start = can_start(
        entry.kind,
        &list(BudgetKind::Annual)?,
        &list(BudgetKind::Supplemental)?,
    );
    Ok(BudgetDetailInfo {
        entry: entry_info(entry, role, can_start),
        totals: totals_info(budget::totals(&lines)?),
        items: lines.into_iter().map(item_info).collect(),
    })
}

/// Whether a year can take a new draft of `kind`. It has one draft of each
/// kind at most. An annual budget needs a year with no posted one, and a
/// supplemental budget needs a posted annual one.
fn can_start(kind: BudgetKind, annual: &[BudgetEntry], supplemental: &[BudgetEntry]) -> bool {
    let has = |entries: &[BudgetEntry], status| entries.iter().any(|e| e.status == status);
    let has_annual = has(annual, BudgetStatus::Posted);
    match kind {
        BudgetKind::Annual => !has_annual && !has(annual, BudgetStatus::Draft),
        BudgetKind::Supplemental => has_annual && !has(supplemental, BudgetStatus::Draft),
    }
}

fn entry_info(entry: BudgetEntry, role: Role, can_start: bool) -> BudgetEntryInfo {
    let may_change = role.allows(Permission::BudgetManage);
    BudgetEntryInfo {
        id: entry.id,
        year: entry.year,
        supplemental: entry.kind == BudgetKind::Supplemental,
        funding_source: entry.source.map_or("", FundingSource::key).to_owned(),
        funding_label: entry.source.map_or("", FundingSource::label).to_owned(),
        ordinance_number: entry.ordinance.number,
        ordinance_date: entry.ordinance.date,
        item_count: entry.item_count,
        total: entry.total.to_string(),
        status: match entry.status {
            BudgetStatus::Draft => "Draft",
            BudgetStatus::Posted => "Posted",
            BudgetStatus::Cancelled => "Cancelled",
        }
        .to_owned(),
        reason: entry.reason.unwrap_or_default(),
        can_edit: may_change && entry.status == BudgetStatus::Draft,
        can_cancel: may_change && entry.status == BudgetStatus::Posted,
        can_copy: may_change && can_start && entry.status == BudgetStatus::Cancelled,
    }
}

fn item_info(line: BudgetLine) -> BudgetItemInfo {
    BudgetItemInfo {
        id: line.id,
        account_id: line.account_id,
        fund_id: line.fund_id,
        expense_class: line.class.key().to_owned(),
        class_label: line.class.label().to_owned(),
        account: line.account,
        fund: line.fund_code,
        amount: line.amount.to_string(),
        reduces: line.amount.is_negative(),
        continuing: line.is_continuing,
    }
}

fn totals_info(totals: BudgetTotals) -> BudgetTotalsInfo {
    BudgetTotalsInfo {
        classes: totals
            .classes
            .into_iter()
            .map(|(class, amount)| LabelledAmount {
                label: class.label().to_owned(),
                amount: amount.to_string(),
            })
            .collect(),
        funds: totals
            .funds
            .into_iter()
            .map(|(label, amount)| LabelledAmount {
                label,
                amount: amount.to_string(),
            })
            .collect(),
        added: totals.added.to_string(),
        reduced: totals.reduced.to_string(),
        total: totals.total.to_string(),
    }
}
