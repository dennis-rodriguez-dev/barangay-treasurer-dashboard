//! The bank account, opening balance and deposit commands (M3-01 to M3-03,
//! decision 0017). Each runs through the guard like every other command.

use chrono::{DateTime, Datelike, NaiveDate, Utc};
use rusqlite::Connection;
use treasurer_core::auth::Moment;
use treasurer_core::deposits::{
    BankAccountDetails, DepositDetails, DepositSource, MAX_OPENING_LINES, OpeningLineDetails,
};
use treasurer_core::periods::month_name;
use treasurer_core::{format_iso_date, format_long_date, parse_iso_date, ph_date_of};

use super::collections::amount_input;
use super::guard::CommandContext;
use super::table;
use super::types::{
    BankAccountInfo, BankAccountsInfo, CancelDepositRequest, CommandError,
    CreateBankAccountRequest, DepositDetailInfo, DepositFormInfo, DepositIdRequest, DepositInfo,
    DepositItemInfo, DepositPreviewInfo, DepositRequest, DepositsInfo, LabelledAmount,
    ListDepositsRequest, OpeningAccountInfo, OpeningBalancesInfo, OpeningBalancesRequest,
    OpeningLineInfo, OpeningPreviewInfo, ReceiptOption, SetActiveRequest, UpdateBankAccountRequest,
};
use crate::bank_accounts;
use crate::deposits::{self, Deposit, DepositItem};
use crate::error::StorageError;
use crate::opening_balances::{self, OpeningDetails};

// ----- Bank accounts -----------------------------------------------------------

/// `list_bank_accounts`: every account, active ones first.
pub fn list_bank_accounts(
    context: &mut CommandContext,
    now: Moment,
) -> Result<BankAccountsInfo, CommandError> {
    context.run(&table::LIST_BANK_ACCOUNTS, now, |guarded| {
        accounts_info(guarded.database.connection())
    })
}

/// `create_bank_account`: adds an account and returns the list.
pub fn create_bank_account(
    context: &mut CommandContext,
    request: CreateBankAccountRequest,
    now: Moment,
) -> Result<BankAccountsInfo, CommandError> {
    context.run(&table::CREATE_BANK_ACCOUNT, now, |guarded| {
        let details = BankAccountDetails {
            bank_name: request.bank_name,
            branch: request.branch,
            account_name: request.account_name,
            account_number: request.account_number,
        };
        bank_accounts::create_bank_account(guarded.database, &guarded.actor, &details, now.utc)?;
        accounts_info(guarded.database.connection())
    })
}

/// `update_bank_account`: saves an account and returns the list.
pub fn update_bank_account(
    context: &mut CommandContext,
    request: UpdateBankAccountRequest,
    now: Moment,
) -> Result<BankAccountsInfo, CommandError> {
    context.run(&table::UPDATE_BANK_ACCOUNT, now, |guarded| {
        let details = BankAccountDetails {
            bank_name: request.bank_name,
            branch: request.branch,
            account_name: request.account_name,
            account_number: request.account_number,
        };
        bank_accounts::update_bank_account(
            guarded.database,
            &guarded.actor,
            request.id,
            &details,
            now.utc,
        )?;
        accounts_info(guarded.database.connection())
    })
}

/// `set_bank_account_active`: deactivates or reactivates an account and
/// returns the list.
pub fn set_bank_account_active(
    context: &mut CommandContext,
    request: SetActiveRequest,
    now: Moment,
) -> Result<BankAccountsInfo, CommandError> {
    context.run(&table::SET_BANK_ACCOUNT_ACTIVE, now, |guarded| {
        bank_accounts::set_bank_account_active(
            guarded.database,
            &guarded.actor,
            request.id,
            request.active,
            now.utc,
        )?;
        accounts_info(guarded.database.connection())
    })
}

fn accounts_info(connection: &Connection) -> Result<BankAccountsInfo, CommandError> {
    Ok(BankAccountsInfo {
        accounts: bank_accounts::list_bank_accounts(connection)?
            .into_iter()
            .map(|account| BankAccountInfo {
                id: account.id,
                bank_name: account.details.bank_name,
                branch: account.details.branch,
                account_name: account.details.account_name,
                account_number: account.details.account_number,
                active: account.is_active,
                status: if account.is_active {
                    "Active"
                } else {
                    "Inactive"
                }
                .to_owned(),
                used: account.is_used,
            })
            .collect(),
    })
}

// ----- Opening balances --------------------------------------------------------

/// `get_opening_balances`: what is saved and what the form offers.
pub fn get_opening_balances(
    context: &mut CommandContext,
    now: Moment,
) -> Result<OpeningBalancesInfo, CommandError> {
    context.run(&table::GET_OPENING_BALANCES, now, |guarded| {
        opening_info(guarded.database.connection(), now.utc)
    })
}

/// `preview_opening_balances`: checks them and adds them up. Saves nothing.
pub fn preview_opening_balances(
    context: &mut CommandContext,
    request: OpeningBalancesRequest,
    now: Moment,
) -> Result<OpeningPreviewInfo, CommandError> {
    context.run(&table::PREVIEW_OPENING_BALANCES, now, |guarded| {
        let summary = opening_balances::preview_opening_balances(
            guarded.database.connection(),
            &opening_details(request),
            now.utc,
        )?;
        Ok(OpeningPreviewInfo {
            start_month: month_label(summary.start),
            cash: summary.cash.to_string(),
            check: summary.check.to_string(),
            accounts: summary
                .accounts
                .into_iter()
                .map(|(account, opening)| LabelledAmount {
                    label: account.label(),
                    amount: opening.to_string(),
                })
                .collect(),
        })
    })
}

/// `save_opening_balances`: saves or corrects them.
pub fn save_opening_balances(
    context: &mut CommandContext,
    request: OpeningBalancesRequest,
    now: Moment,
) -> Result<OpeningBalancesInfo, CommandError> {
    context.run(&table::SAVE_OPENING_BALANCES, now, |guarded| {
        opening_balances::save_opening_balances(
            guarded.database,
            &guarded.actor,
            &opening_details(request),
            now.utc,
        )?;
        opening_info(guarded.database.connection(), now.utc)
    })
}

fn opening_details(request: OpeningBalancesRequest) -> OpeningDetails {
    OpeningDetails {
        start_period_id: request.start_month_id,
        lines: request
            .lines
            .into_iter()
            .map(|line| OpeningLineDetails {
                description: line.description,
                form: line.form,
                amount: line.amount,
            })
            .collect(),
        accounts: request
            .accounts
            .into_iter()
            .map(|account| (account.id, account.amount))
            .collect(),
    }
}

fn opening_info(
    connection: &Connection,
    now: DateTime<Utc>,
) -> Result<OpeningBalancesInfo, CommandError> {
    let saved = opening_balances::get_opening_balances(connection)?;
    let months = opening_balances::start_months(connection, now)?;
    let accounts = bank_accounts::list_bank_accounts(connection)?;
    let start = saved
        .as_ref()
        .map(|saved| parse_iso_date(&saved.start_date))
        .transpose()
        .map_err(StorageError::from)?;
    let start_month_id = match (start, months.as_slice()) {
        (Some(start), months) => months.iter().find(|(_, date)| *date == start),
        (None, [only]) => Some(only),
        (None, _) => None,
    }
    .map_or(0, |(id, _)| *id);
    Ok(OpeningBalancesInfo {
        saved: saved.is_some(),
        not_ready: if saved.is_none() && months.is_empty() {
            "Add the fiscal year of your oldest records first, on the Fiscal years page.".to_owned()
        } else {
            String::new()
        },
        locked: saved
            .as_ref()
            .and_then(|saved| saved.locked)
            .unwrap_or_default()
            .to_owned(),
        months: months
            .into_iter()
            .map(|(id, date)| ReceiptOption {
                id,
                label: month_label(date),
            })
            .collect(),
        start_month_id,
        start_month: start.map(month_label).unwrap_or_default(),
        lines: saved
            .map(|saved| saved.lines)
            .unwrap_or_default()
            .into_iter()
            .map(|line| OpeningLineInfo {
                description: line.description,
                form: line.form.key().to_owned(),
                amount: amount_input(line.amount),
            })
            .collect(),
        account_labels: accounts
            .iter()
            .map(|account| ReceiptOption {
                id: account.id,
                label: account.label(),
            })
            .collect(),
        accounts: accounts
            .into_iter()
            .map(|account| OpeningAccountInfo {
                id: account.id,
                amount: amount_input(account.opening),
            })
            .collect(),
        max_lines: u32::try_from(MAX_OPENING_LINES).unwrap_or(u32::MAX),
    })
}

pub(super) fn month_label(date: NaiveDate) -> String {
    format!("{} {}", month_name(date.month()), date.year())
}

// ----- Deposits ----------------------------------------------------------------

/// `get_deposit_form`: what is undeposited, and the bank accounts.
pub fn get_deposit_form(
    context: &mut CommandContext,
    now: Moment,
) -> Result<DepositFormInfo, CommandError> {
    context.run(&table::GET_DEPOSIT_FORM, now, |guarded| {
        let c = guarded.database.connection();
        let start = opening_balances::get_opening_balances(c)?.map(|saved| saved.start_date);
        let accounts: Vec<ReceiptOption> = bank_accounts::list_bank_accounts(c)?
            .into_iter()
            .filter(|account| account.is_active)
            .map(|account| ReceiptOption {
                id: account.id,
                label: account.label(),
            })
            .collect();
        let not_ready = if accounts.is_empty() {
            "Add a bank account first, on the Bank accounts tab."
        } else if start.is_none() {
            "Save the opening balances first, on the Opening balances tab."
        } else {
            ""
        };
        Ok(DepositFormInfo {
            not_ready: not_ready.to_owned(),
            today: format_iso_date(ph_date_of(now.utc)),
            earliest: start.unwrap_or_default(),
            accounts,
            items: items_info(deposits::undeposited(c)?),
        })
    })
}

/// `list_deposits`: one page, newest first.
pub fn list_deposits(
    context: &mut CommandContext,
    request: ListDepositsRequest,
    now: Moment,
) -> Result<DepositsInfo, CommandError> {
    context.run(&table::LIST_DEPOSITS, now, |guarded| {
        let page = deposits::list_deposits(guarded.database.connection(), request.page)?;
        Ok(DepositsInfo {
            deposits: page.deposits.into_iter().map(deposit_info).collect(),
            page: page.page,
            pages: page.pages,
            total: page.total,
        })
    })
}

/// `preview_deposit`: checks a deposit and works out its amount. Saves
/// nothing.
pub fn preview_deposit(
    context: &mut CommandContext,
    request: DepositRequest,
    now: Moment,
) -> Result<DepositPreviewInfo, CommandError> {
    context.run(&table::PREVIEW_DEPOSIT, now, |guarded| {
        let details = deposit_details(request)?;
        let preview = deposits::preview_deposit(guarded.database.connection(), &details, now.utc)?;
        Ok(DepositPreviewInfo {
            date: format_long_date(parse_iso_date(&preview.date).map_err(StorageError::from)?),
            account: preview.account.label(),
            reference: preview.reference,
            items: items_info(preview.items),
            total: preview.total.to_string(),
        })
    })
}

/// `get_deposit`: one deposit and what it covers.
pub fn get_deposit(
    context: &mut CommandContext,
    request: DepositIdRequest,
    now: Moment,
) -> Result<DepositDetailInfo, CommandError> {
    context.run(&table::GET_DEPOSIT, now, |guarded| {
        detail(guarded.database.connection(), request.id)
    })
}

/// `post_deposit`: posts a deposit and returns it.
pub fn post_deposit(
    context: &mut CommandContext,
    request: DepositRequest,
    now: Moment,
) -> Result<DepositDetailInfo, CommandError> {
    context.run(&table::POST_DEPOSIT, now, |guarded| {
        let details = deposit_details(request)?;
        let id = deposits::post_deposit(guarded.database, &guarded.actor, &details, now.utc)?;
        detail(guarded.database.connection(), id)
    })
}

/// `cancel_deposit`: cancels a posted deposit.
pub fn cancel_deposit(
    context: &mut CommandContext,
    request: CancelDepositRequest,
    now: Moment,
) -> Result<(), CommandError> {
    context.run(&table::CANCEL_DEPOSIT, now, |guarded| {
        deposits::cancel_deposit(
            guarded.database,
            &guarded.actor,
            request.id,
            &request.reason,
            now.utc,
        )?;
        Ok(())
    })
}

fn deposit_details(request: DepositRequest) -> Result<DepositDetails, StorageError> {
    Ok(DepositDetails {
        date: request.date,
        bank_account_id: request.bank_account_id,
        reference: request.reference,
        sources: request
            .items
            .iter()
            .map(|key| DepositSource::from_key(key))
            .collect::<Result<_, _>>()?,
    })
}

fn detail(connection: &Connection, id: i64) -> Result<DepositDetailInfo, CommandError> {
    let (deposit, items) = deposits::get_deposit(connection, id)?;
    Ok(DepositDetailInfo {
        deposit: deposit_info(deposit),
        items: items_info(items),
    })
}

fn deposit_info(deposit: Deposit) -> DepositInfo {
    DepositInfo {
        id: deposit.id,
        date: deposit.date,
        account: deposit.account,
        reference: deposit.reference,
        total: deposit.total.to_string(),
        status: if deposit.reason.is_some() {
            "Cancelled"
        } else {
            "Posted"
        }
        .to_owned(),
        reason: deposit.reason.unwrap_or_default(),
        can_cancel: deposit.can_cancel,
    }
}

fn items_info(items: Vec<DepositItem>) -> Vec<DepositItemInfo> {
    items
        .into_iter()
        .map(|item| DepositItemInfo {
            key: item.source.key(),
            description: match item.source {
                DepositSource::Rcd { .. } => format!("RCD {}", item.description),
                DepositSource::Opening { .. } => item.description,
            },
            date: item.date,
            form: item.form.label().to_owned(),
            amount: item.amount.to_string(),
        })
        .collect()
}
