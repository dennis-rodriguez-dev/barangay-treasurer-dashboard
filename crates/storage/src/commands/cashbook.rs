//! The cashbook commands (M3-06, decision 0017). They only read: no command
//! can type or change a balance.

use chrono::{DateTime, Utc};
use treasurer_core::auth::Moment;
use treasurer_core::cashbook::{BookLine, Movement};
use treasurer_core::{format_long_date, ph_date_of};

use super::deposits::month_label;
use super::guard::CommandContext;
use super::table;
use super::types::{
    CashbookFormInfo, CashbookInfo, CashbookLineInfo, CashbookRequest, CommandError, ReceiptOption,
};
use crate::bank_accounts::list_bank_accounts;
use crate::cashbook::{self, Book, Unreported};
use crate::opening_balances::get_opening_balances;

/// `get_cashbook_form`: the months and bank accounts to choose from.
pub fn get_cashbook_form(
    context: &mut CommandContext,
    now: Moment,
) -> Result<CashbookFormInfo, CommandError> {
    context.run(&table::GET_CASHBOOK_FORM, now, |guarded| {
        let c = guarded.database.connection();
        Ok(CashbookFormInfo {
            not_ready: if get_opening_balances(c)?.is_none() {
                "There is no cashbook yet. The Treasurer saves the opening balances first, on \
                 the Deposits page."
                    .to_owned()
            } else {
                String::new()
            },
            months: cashbook::cashbook_months(c, now.utc)?
                .into_iter()
                .map(|(id, date)| ReceiptOption {
                    id,
                    label: month_label(date),
                })
                .collect(),
            accounts: list_bank_accounts(c)?
                .into_iter()
                .map(|account| ReceiptOption {
                    id: account.id,
                    label: if account.is_active {
                        account.label()
                    } else {
                        format!("{} (inactive)", account.label())
                    },
                })
                .collect(),
        })
    })
}

/// `get_cashbook`: one month, computed from posted records.
pub fn get_cashbook(
    context: &mut CommandContext,
    request: CashbookRequest,
    now: Moment,
) -> Result<CashbookInfo, CommandError> {
    context.run(&table::GET_CASHBOOK, now, |guarded| {
        let book = request.bank_account_id.map_or(Book::Treasury, Book::Bank);
        let cashbook = cashbook::get_cashbook(
            guarded.database.connection(),
            book,
            request.month_id,
            now.utc,
        )?;
        let page = cashbook.page;
        let account = cashbook.account.unwrap_or_default();
        Ok(CashbookInfo {
            month: month_label(cashbook.month),
            opening: page.opening.to_string(),
            lines: page.lines.into_iter().map(line_info).collect(),
            total_in: page.total_in.to_string(),
            total_out: page.total_out.to_string(),
            closing: page.closing.to_string(),
            unreported: unreported_note(cashbook.unreported),
            barangay_name: cashbook.names.barangay_name,
            municipality: cashbook.names.municipality,
            province: cashbook.names.province,
            treasurer_name: cashbook.names.treasurer_name,
            bank: if account.branch.is_empty() {
                account.bank_name
            } else {
                format!("{}, {}", account.bank_name, account.branch)
            },
            account_name: account.account_name,
            account_number: account.account_number,
            closed_on: cashbook
                .closed_at
                .map(|at| long_date_of(&at))
                .unwrap_or_default(),
            printed_on: format_long_date(ph_date_of(now.utc)),
        })
    })
}

/// The Philippine date of a stored UTC time, in words.
pub(super) fn long_date_of(utc: &str) -> String {
    DateTime::parse_from_rfc3339(utc).map_or_else(
        |_| utc.to_owned(),
        |at| format_long_date(ph_date_of(at.with_timezone(&Utc))),
    )
}

fn line_info(line: BookLine) -> CashbookLineInfo {
    let amount = line.entry.amount.to_string();
    let (received, paid) = match line.entry.movement {
        Movement::In => (amount, String::new()),
        Movement::Out => (String::new(), amount),
    };
    CashbookLineInfo {
        date: line.entry.date,
        particulars: line.entry.particulars,
        reference: line.entry.reference,
        received,
        paid,
        balance: line.balance.to_string(),
    }
}

fn unreported_note(unreported: Unreported) -> String {
    match unreported.count {
        0 => String::new(),
        1 => format!(
            "1 receipt of {} is not in an RCD yet, so it is not in this book.",
            unreported.total
        ),
        count => format!(
            "{count} receipts, {} in all, are not in an RCD yet, so they are not in this book.",
            unreported.total
        ),
    }
}
