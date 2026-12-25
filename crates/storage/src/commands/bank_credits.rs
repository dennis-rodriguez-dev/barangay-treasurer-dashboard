//! The bank credit commands (M3-05, decision 0017). Each runs through the
//! guard like every other command.

use rusqlite::Connection;
use treasurer_core::auth::Moment;
use treasurer_core::bank_credits::BankCreditDetails;
use treasurer_core::receipts::MAX_RECEIPT_LINES;
use treasurer_core::{format_iso_date, format_long_date, ph_date_of};

use super::collections::{line_details, line_options};
use super::guard::CommandContext;
use super::table;
use super::types::{
    BankCreditDetailInfo, BankCreditFormInfo, BankCreditIdRequest, BankCreditInfo,
    BankCreditPreviewInfo, BankCreditRequest, BankCreditsInfo, CancelBankCreditRequest,
    CommandError, LabelledAmount, ListBankCreditsRequest, ReceiptOption,
};
use crate::bank_accounts::list_bank_accounts;
use crate::bank_credits::{self, BankCredit, BankCreditLine};
use crate::opening_balances::get_opening_balances;

/// `get_bank_credit_form`: the bank accounts, income accounts and funds.
pub fn get_bank_credit_form(
    context: &mut CommandContext,
    now: Moment,
) -> Result<BankCreditFormInfo, CommandError> {
    context.run(&table::GET_BANK_CREDIT_FORM, now, |guarded| {
        let c = guarded.database.connection();
        let start = get_opening_balances(c)?.map(|saved| saved.start_date);
        let bank_accounts: Vec<ReceiptOption> = list_bank_accounts(c)?
            .into_iter()
            .filter(|account| account.is_active)
            .map(|account| ReceiptOption {
                id: account.id,
                label: account.label(),
            })
            .collect();
        let options = line_options(c)?;
        let not_ready = if bank_accounts.is_empty() {
            "Add a bank account first, on the Bank accounts tab."
        } else if start.is_none() {
            "Save the opening balances first, on the Opening balances tab."
        } else if options.funds.is_empty() {
            "Load or add a fund first, on the Funds page."
        } else if options.accounts.is_empty() {
            "Load or add an income account first, on the Chart of accounts page."
        } else {
            ""
        };
        Ok(BankCreditFormInfo {
            not_ready: not_ready.to_owned(),
            today: format_iso_date(ph_date_of(now.utc)),
            earliest: start.unwrap_or_default(),
            bank_accounts,
            accounts: options.accounts,
            funds: options.funds,
            default_fund_id: options.default_fund_id,
            max_lines: u32::try_from(MAX_RECEIPT_LINES).unwrap_or(u32::MAX),
        })
    })
}

/// `list_bank_credits`: one page, newest first.
pub fn list_bank_credits(
    context: &mut CommandContext,
    request: ListBankCreditsRequest,
    now: Moment,
) -> Result<BankCreditsInfo, CommandError> {
    context.run(&table::LIST_BANK_CREDITS, now, |guarded| {
        let page = bank_credits::list_bank_credits(guarded.database.connection(), request.page)?;
        Ok(BankCreditsInfo {
            credits: page.credits.into_iter().map(credit_info).collect(),
            page: page.page,
            pages: page.pages,
            total: page.total,
        })
    })
}

/// `preview_bank_credit`: checks a credit and adds it up. Saves nothing.
pub fn preview_bank_credit(
    context: &mut CommandContext,
    request: BankCreditRequest,
    now: Moment,
) -> Result<BankCreditPreviewInfo, CommandError> {
    context.run(&table::PREVIEW_BANK_CREDIT, now, |guarded| {
        let preview = bank_credits::preview_bank_credit(
            guarded.database.connection(),
            &details(request),
            now.utc,
        )?;
        Ok(BankCreditPreviewInfo {
            date: format_long_date(preview.credit.date),
            account: preview.account.label(),
            reference: preview.credit.reference,
            source: preview.credit.source,
            lines: lines_info(preview.lines),
            total: preview.credit.total.to_string(),
        })
    })
}

/// `get_bank_credit`: one credit and what it is for.
pub fn get_bank_credit(
    context: &mut CommandContext,
    request: BankCreditIdRequest,
    now: Moment,
) -> Result<BankCreditDetailInfo, CommandError> {
    context.run(&table::GET_BANK_CREDIT, now, |guarded| {
        detail(guarded.database.connection(), request.id)
    })
}

/// `post_bank_credit`: posts a credit and returns it.
pub fn post_bank_credit(
    context: &mut CommandContext,
    request: BankCreditRequest,
    now: Moment,
) -> Result<BankCreditDetailInfo, CommandError> {
    context.run(&table::POST_BANK_CREDIT, now, |guarded| {
        let id = bank_credits::post_bank_credit(
            guarded.database,
            &guarded.actor,
            &details(request),
            now.utc,
        )?;
        detail(guarded.database.connection(), id)
    })
}

/// `cancel_bank_credit`: cancels a posted credit.
pub fn cancel_bank_credit(
    context: &mut CommandContext,
    request: CancelBankCreditRequest,
    now: Moment,
) -> Result<(), CommandError> {
    context.run(&table::CANCEL_BANK_CREDIT, now, |guarded| {
        bank_credits::cancel_bank_credit(
            guarded.database,
            &guarded.actor,
            request.id,
            &request.reason,
            now.utc,
        )?;
        Ok(())
    })
}

fn details(request: BankCreditRequest) -> BankCreditDetails {
    BankCreditDetails {
        date: request.date,
        bank_account_id: request.bank_account_id,
        reference: request.reference,
        source: request.source,
        lines: line_details(request.lines),
    }
}

fn detail(connection: &Connection, id: i64) -> Result<BankCreditDetailInfo, CommandError> {
    let (credit, lines) = bank_credits::get_bank_credit(connection, id)?;
    Ok(BankCreditDetailInfo {
        credit: credit_info(credit),
        lines: lines_info(lines),
    })
}

fn credit_info(credit: BankCredit) -> BankCreditInfo {
    BankCreditInfo {
        id: credit.id,
        date: credit.date,
        account: credit.account,
        reference: credit.reference,
        source: credit.source,
        total: credit.total.to_string(),
        status: if credit.reason.is_some() {
            "Cancelled"
        } else {
            "Posted"
        }
        .to_owned(),
        reason: credit.reason.unwrap_or_default(),
        can_cancel: credit.can_cancel,
    }
}

fn lines_info(lines: Vec<BankCreditLine>) -> Vec<LabelledAmount> {
    lines
        .into_iter()
        .map(|line| LabelledAmount {
            label: line.label,
            amount: line.amount.to_string(),
        })
        .collect()
}
