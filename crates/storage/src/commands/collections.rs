//! The Collections commands (M2, decision 0015): official receipt booklets
//! and receipts. Each runs through the guard like every other command.

use chrono::{DateTime, NaiveDate, Utc};
use rusqlite::Connection;
use treasurer_core::auth::Moment;
use treasurer_core::receipts::{
    BookletDetails, MAX_RECEIPT_LINES, Payment, ReceiptDetails, ReceiptLineDetails,
    format_receipt_number,
};
use treasurer_core::{Money, format_iso_date, format_long_date, parse_iso_date, ph_date_of};

use super::guard::CommandContext;
use super::table;
use super::types::{
    BookletInfo, BookletsInfo, CancelReceiptRequest, CancelUnusedReceiptRequest, CommandError,
    CorrectReceiptRequest, CreateBookletRequest, ListReceiptsRequest, PostReceiptRequest,
    PreviewReceiptRequest, ReceiptBookletOption, ReceiptFormInfo, ReceiptInfo, ReceiptLineInfo,
    ReceiptLineRequest, ReceiptOption, ReceiptPreviewInfo, ReceiptPreviewLine, ReceiptRequest,
    ReceiptsInfo, UpdateBookletRequest,
};
use crate::accounts::search_accounts;
use crate::booklets::{Booklet, create_booklet, list_booklets, update_booklet};
use crate::error::StorageError;
use crate::funds::list_funds;
use crate::receipts::{self, Receipt, ReceiptFilter, ReceiptStatus, UnusedReceipt};

/// `list_or_booklets`: every booklet with its next and missing numbers.
pub fn list_or_booklets(
    context: &mut CommandContext,
    now: Moment,
) -> Result<BookletsInfo, CommandError> {
    context.run(&table::LIST_OR_BOOKLETS, now, |guarded| {
        booklets_info(guarded.database.connection(), now.utc)
    })
}

/// `create_or_booklet`: registers a booklet and returns the updated list.
pub fn create_or_booklet(
    context: &mut CommandContext,
    request: CreateBookletRequest,
    now: Moment,
) -> Result<BookletsInfo, CommandError> {
    context.run(&table::CREATE_OR_BOOKLET, now, |guarded| {
        let details = BookletDetails {
            series: request.series,
            first: request.first,
            last: request.last,
            next: request.next,
            received_on: request.received_on,
        };
        create_booklet(guarded.database, &guarded.actor, &details, now.utc)?;
        booklets_info(guarded.database.connection(), now.utc)
    })
}

/// `update_or_booklet`: edits a booklet that has no receipt yet.
pub fn update_or_booklet(
    context: &mut CommandContext,
    request: UpdateBookletRequest,
    now: Moment,
) -> Result<BookletsInfo, CommandError> {
    context.run(&table::UPDATE_OR_BOOKLET, now, |guarded| {
        let details = BookletDetails {
            series: request.series,
            first: request.first,
            last: request.last,
            next: request.next,
            received_on: request.received_on,
        };
        update_booklet(
            guarded.database,
            &guarded.actor,
            request.id,
            &details,
            now.utc,
        )?;
        booklets_info(guarded.database.connection(), now.utc)
    })
}

/// `get_receipt_form`: the booklets, accounts and funds to choose from.
pub fn get_receipt_form(
    context: &mut CommandContext,
    now: Moment,
) -> Result<ReceiptFormInfo, CommandError> {
    context.run(&table::GET_RECEIPT_FORM, now, |guarded| {
        let c = guarded.database.connection();
        let mut booklets = list_booklets(c)?;
        booklets.retain(|booklet| booklet.numbers.remaining > 0);
        // The booklet being written from comes first; a new one is started
        // when it is finished. Sorting keeps the oldest-first order.
        booklets.sort_by_key(|booklet| (booklet.numbers.next.is_none(), !booklet.is_used));
        let options = line_options(c)?;
        let has_year: bool = c
            .query_row(
                "SELECT EXISTS (SELECT 1 FROM fiscal_years WHERE status = 'open')",
                [],
                |row| row.get(0),
            )
            .map_err(StorageError::from)?;
        let not_ready = if !has_year {
            "Add a fiscal year first, on the Fiscal years page."
        } else if options.funds.is_empty() {
            "Load or add a fund first, on the Funds page."
        } else if options.accounts.is_empty() {
            "Load or add an income account first, on the Chart of accounts page."
        } else if booklets.is_empty() {
            "Register an official receipt booklet first, on the OR booklets tab."
        } else {
            ""
        };
        Ok(ReceiptFormInfo {
            today: format_iso_date(ph_date_of(now.utc)),
            booklets: booklets.iter().map(booklet_option).collect(),
            accounts: options.accounts,
            default_fund_id: options.default_fund_id,
            funds: options.funds,
            max_lines: u32::try_from(MAX_RECEIPT_LINES).unwrap_or(u32::MAX),
            not_ready: not_ready.to_owned(),
        })
    })
}

/// The accounts and funds a receipt or bank credit line can use.
pub(super) struct LineOptions {
    /// Active income accounts.
    pub(super) accounts: Vec<ReceiptOption>,
    /// Active funds, in menu order.
    pub(super) funds: Vec<ReceiptOption>,
    /// The General Fund, or the first active fund.
    pub(super) default_fund_id: Option<i64>,
}

pub(super) fn line_options(connection: &Connection) -> Result<LineOptions, StorageError> {
    let (funds, default_fund_id) = fund_options(connection)?;
    Ok(LineOptions {
        accounts: search_accounts(connection, "")?
            .into_iter()
            .filter(|account| account.is_active && account.class.key() == "income")
            .map(|account| ReceiptOption {
                id: account.id,
                label: format!("{} {}", account.code, account.title),
            })
            .collect(),
        funds,
        default_fund_id,
    })
}

/// The active funds in menu order, and the General Fund or the first of them.
pub(super) fn fund_options(
    connection: &Connection,
) -> Result<(Vec<ReceiptOption>, Option<i64>), StorageError> {
    let mut funds = list_funds(connection)?;
    funds.retain(|fund| fund.is_active);
    let default_fund_id = funds
        .iter()
        .find(|fund| fund.code == "GF")
        .or(funds.first())
        .map(|fund| fund.id);
    let options = funds
        .into_iter()
        .map(|fund| ReceiptOption {
            id: fund.id,
            label: format!("{} {}", fund.code, fund.name),
        })
        .collect();
    Ok((options, default_fund_id))
}

/// `list_receipts`: one page, newest date first.
pub fn list_receipts(
    context: &mut CommandContext,
    request: ListReceiptsRequest,
    now: Moment,
) -> Result<ReceiptsInfo, CommandError> {
    context.run(&table::LIST_RECEIPTS, now, |guarded| {
        let filter = ReceiptFilter {
            query: request.query,
            from: optional_date(&request.from)?,
            to: optional_date(&request.to)?,
        };
        let page = receipts::list_receipts(guarded.database.connection(), &filter, request.page)?;
        Ok(ReceiptsInfo {
            receipts: page.receipts.into_iter().map(receipt_info).collect(),
            page: page.page,
            pages: page.pages,
            total: page.total,
        })
    })
}

/// `preview_receipt`: checks a receipt and adds it up. Saves nothing.
pub fn preview_receipt(
    context: &mut CommandContext,
    request: PreviewReceiptRequest,
    now: Moment,
) -> Result<ReceiptPreviewInfo, CommandError> {
    context.run(&table::PREVIEW_RECEIPT, now, |guarded| {
        let preview = receipts::preview_receipt(
            guarded.database.connection(),
            &details(request.receipt),
            request.replaces,
            now.utc,
        )?;
        let receipt = preview.receipt;
        Ok(ReceiptPreviewInfo {
            number: preview.number,
            date: format_long_date(receipt.date),
            payment: receipt.payment.label(),
            lines: receipt
                .lines
                .iter()
                .zip(preview.line_labels)
                .map(|(line, label)| ReceiptPreviewLine {
                    label,
                    amount: line.amount.to_string(),
                })
                .collect(),
            total: receipt.total.to_string(),
            payor: receipt.payor,
            skipped: preview.skipped,
        })
    })
}

/// `post_receipt`: records a receipt.
pub fn post_receipt(
    context: &mut CommandContext,
    request: PostReceiptRequest,
    now: Moment,
) -> Result<(), CommandError> {
    context.run(&table::POST_RECEIPT, now, |guarded| {
        receipts::post_receipt(
            guarded.database,
            &guarded.actor,
            &details(request.receipt),
            request.allow_skipped,
            now.utc,
        )?;
        Ok(())
    })
}

/// `cancel_receipt`: cancels a recorded receipt. Its number stays used.
pub fn cancel_receipt(
    context: &mut CommandContext,
    request: CancelReceiptRequest,
    now: Moment,
) -> Result<(), CommandError> {
    context.run(&table::CANCEL_RECEIPT, now, |guarded| {
        receipts::cancel_receipt(
            guarded.database,
            &guarded.actor,
            request.id,
            &request.reason,
            now.utc,
        )?;
        Ok(())
    })
}

/// `cancel_unused_receipt`: records a spoiled form nothing was collected
/// with.
pub fn cancel_unused_receipt(
    context: &mut CommandContext,
    request: CancelUnusedReceiptRequest,
    now: Moment,
) -> Result<(), CommandError> {
    context.run(&table::CANCEL_UNUSED_RECEIPT, now, |guarded| {
        let unused = UnusedReceipt {
            booklet_id: request.booklet_id,
            number: request.number,
            date: request.date,
            reason: request.reason,
            allow_skipped: request.allow_skipped,
        };
        receipts::cancel_unused_receipt(guarded.database, &guarded.actor, &unused, now.utc)?;
        Ok(())
    })
}

/// `correct_receipt`: replaces a wrongly typed entry.
pub fn correct_receipt(
    context: &mut CommandContext,
    request: CorrectReceiptRequest,
    now: Moment,
) -> Result<(), CommandError> {
    context.run(&table::CORRECT_RECEIPT, now, |guarded| {
        receipts::correct_receipt(
            guarded.database,
            &guarded.actor,
            request.id,
            &details(request.receipt),
            &request.reason,
            request.allow_skipped,
            now.utc,
        )?;
        Ok(())
    })
}

fn optional_date(text: &str) -> Result<Option<NaiveDate>, CommandError> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    Ok(Some(parse_iso_date(text).map_err(StorageError::from)?))
}

pub(super) fn line_details(lines: Vec<ReceiptLineRequest>) -> Vec<ReceiptLineDetails> {
    lines
        .into_iter()
        .map(|line| ReceiptLineDetails {
            account_id: line.account_id,
            fund_id: line.fund_id,
            amount: line.amount,
        })
        .collect()
}

fn details(request: ReceiptRequest) -> ReceiptDetails {
    ReceiptDetails {
        booklet_id: request.booklet_id,
        number: request.number,
        date: request.date,
        payor: request.payor,
        payment_mode: request.payment_mode,
        check_bank: request.check_bank,
        check_number: request.check_number,
        check_date: request.check_date,
        lines: line_details(request.lines),
    }
}

fn booklets_info(
    connection: &Connection,
    now: DateTime<Utc>,
) -> Result<BookletsInfo, CommandError> {
    Ok(BookletsInfo {
        booklets: list_booklets(connection)?
            .iter()
            .map(booklet_info)
            .collect(),
        today: format_iso_date(ph_date_of(now)),
    })
}

fn booklet_info(booklet: &Booklet) -> BookletInfo {
    let digits = |number| format_receipt_number(number, booklet.width, "");
    BookletInfo {
        id: booklet.id,
        range: booklet.range(),
        next_number: booklet
            .numbers
            .next
            .map(|number| booklet.number(number))
            .unwrap_or_default(),
        missing: booklet.describe(&booklet.numbers.missing),
        remaining: booklet.numbers.remaining.to_string(),
        received_on: booklet.received_on.clone(),
        used: booklet.is_used || booklet.is_reported,
        status: if booklet.numbers.remaining == 0 {
            "Finished"
        } else if booklet.is_used {
            "In use"
        } else {
            "Unused"
        }
        .to_owned(),
        series: booklet.series.clone(),
        first: digits(booklet.first),
        last: digits(booklet.last),
        start: digits(booklet.start),
    }
}

fn booklet_option(booklet: &Booklet) -> ReceiptBookletOption {
    let missing = &booklet.numbers.missing;
    ReceiptBookletOption {
        id: booklet.id,
        label: if missing.is_empty() {
            booklet.range()
        } else {
            format!(
                "{} (missing {})",
                booklet.range(),
                booklet.describe(missing)
            )
        },
        next: booklet
            .numbers
            .next
            .or(missing.first().copied())
            .map(|number| format_receipt_number(number, booklet.width, ""))
            .unwrap_or_default(),
    }
}

/// An amount as the form shows it, without the peso sign.
pub(super) fn amount_input(amount: Money) -> String {
    amount.to_string().replace('₱', "")
}

fn receipt_info(receipt: Receipt) -> ReceiptInfo {
    let posted = receipt.status == ReceiptStatus::Posted;
    let (mode, bank, check_number, check_date) = match &receipt.payment {
        Some(Payment::Check { bank, number, date }) => (
            "check",
            bank.clone(),
            number.clone(),
            format_iso_date(*date),
        ),
        _ => ("cash", String::new(), String::new(), String::new()),
    };
    let payor = receipt.payor.unwrap_or_default();
    ReceiptInfo {
        id: receipt.id,
        form: ReceiptRequest {
            booklet_id: receipt.booklet_id,
            number: receipt.digits,
            date: receipt.date.clone(),
            payor: payor.clone(),
            payment_mode: mode.to_owned(),
            check_bank: bank,
            check_number,
            check_date,
            lines: receipt
                .lines
                .iter()
                .map(|line| ReceiptLineRequest {
                    account_id: line.account_id,
                    fund_id: line.fund_id,
                    amount: amount_input(line.amount),
                })
                .collect(),
        },
        number: receipt.number,
        date: receipt.date,
        payor,
        payment: receipt
            .payment
            .as_ref()
            .map(Payment::label)
            .unwrap_or_default(),
        total: if posted {
            receipt.total
        } else {
            Money::from_centavos(0)
        }
        .to_string(),
        status: receipt.status.label().to_owned(),
        reason: receipt.reason.unwrap_or_default(),
        can_change: posted && receipt.rcd.is_none(),
        rcd: receipt.rcd.unwrap_or_default(),
        lines: receipt
            .lines
            .into_iter()
            .map(|line| ReceiptLineInfo {
                account: format!("{} {}", line.account_code, line.account_title),
                fund: line.fund_code,
                amount: line.amount.to_string(),
            })
            .collect(),
    }
}
