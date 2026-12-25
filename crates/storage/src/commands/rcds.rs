//! The RCD commands (M2-05, decision 0016). Each runs through the guard
//! like every other command.

use treasurer_core::auth::Moment;
use treasurer_core::rcd::{CodeTotal, NumberRange, range_count};
use treasurer_core::{format_iso_date, format_long_date, parse_iso_date, ph_date_of};

use super::guard::CommandContext;
use super::table;
use super::types::{
    CancelRcdRequest, CommandError, ListRcdsRequest, RcdBookletInfo, RcdDepositInfo, RcdDetailInfo,
    RcdFormInfo, RcdIdRequest, RcdInfo, RcdPreviewInfo, RcdQuantityInfo, RcdReceiptInfo,
    RcdReportInfo, RcdRequest, RcdTotalInfo, RcdsInfo,
};
use crate::deposits::deposits_of_rcd;
use crate::error::StorageError;
use crate::rcds::{self, RcdBooklet, RcdReport, RcdSummary};

/// `get_rcd_form`: what is waiting to be reported, and the dates allowed.
pub fn get_rcd_form(
    context: &mut CommandContext,
    now: Moment,
) -> Result<RcdFormInfo, CommandError> {
    context.run(&table::GET_RCD_FORM, now, |guarded| {
        let waiting = rcds::unreported(guarded.database.connection(), now.utc)?;
        Ok(match waiting {
            None => RcdFormInfo {
                waiting: "Every recorded receipt is already reported.".to_owned(),
                ready: false,
                earliest: String::new(),
                latest: String::new(),
            },
            Some(start) => RcdFormInfo {
                waiting: format!(
                    "{} unreported {}, the oldest from {}.",
                    start.count,
                    if start.count == 1 {
                        "receipt"
                    } else {
                        "receipts"
                    },
                    format_long_date(start.oldest)
                ),
                ready: true,
                earliest: format_iso_date(start.oldest),
                latest: format_iso_date(start.latest),
            },
        })
    })
}

/// `list_rcds`: one page, newest first.
pub fn list_rcds(
    context: &mut CommandContext,
    request: ListRcdsRequest,
    now: Moment,
) -> Result<RcdsInfo, CommandError> {
    context.run(&table::LIST_RCDS, now, |guarded| {
        let page = rcds::list_rcds(guarded.database.connection(), request.page)?;
        Ok(RcdsInfo {
            rcds: page.rcds.into_iter().map(rcd_info).collect(),
            page: page.page,
            pages: page.pages,
            total: page.total,
        })
    })
}

/// `preview_rcd`: works out an RCD. Saves nothing.
pub fn preview_rcd(
    context: &mut CommandContext,
    request: RcdRequest,
    now: Moment,
) -> Result<RcdPreviewInfo, CommandError> {
    context.run(&table::PREVIEW_RCD, now, |guarded| {
        let preview = rcds::preview_rcd(guarded.database.connection(), &request.to, now.utc)?;
        Ok(RcdPreviewInfo {
            report: report_info(preview.report)?,
            blocked: preview.blocked,
        })
    })
}

/// `get_rcd`: one RCD exactly as posted, with its deposits.
pub fn get_rcd(
    context: &mut CommandContext,
    request: RcdIdRequest,
    now: Moment,
) -> Result<RcdDetailInfo, CommandError> {
    context.run(&table::GET_RCD, now, |guarded| {
        detail(guarded.database.connection(), request.id, now)
    })
}

/// `post_rcd`: posts an RCD and returns it with its number.
pub fn post_rcd(
    context: &mut CommandContext,
    request: RcdRequest,
    now: Moment,
) -> Result<RcdDetailInfo, CommandError> {
    context.run(&table::POST_RCD, now, |guarded| {
        let id = rcds::post_rcd(guarded.database, &guarded.actor, &request.to, now.utc)?;
        detail(guarded.database.connection(), id, now)
    })
}

/// `cancel_rcd`: cancels the newest posted RCD. Its number stays used.
pub fn cancel_rcd(
    context: &mut CommandContext,
    request: CancelRcdRequest,
    now: Moment,
) -> Result<(), CommandError> {
    context.run(&table::CANCEL_RCD, now, |guarded| {
        rcds::cancel_rcd(
            guarded.database,
            &guarded.actor,
            request.id,
            &request.reason,
            now.utc,
        )?;
        Ok(())
    })
}

fn detail(
    connection: &rusqlite::Connection,
    id: i64,
    now: Moment,
) -> Result<RcdDetailInfo, CommandError> {
    let (rcd, report) = rcds::get_rcd(connection, id)?;
    Ok(RcdDetailInfo {
        rcd: rcd_info(rcd),
        report: report_info(report)?,
        deposits: deposits_of_rcd(connection, id)?
            .into_iter()
            .map(|(deposit, amount)| RcdDepositInfo {
                id: deposit.id,
                account: deposit.account,
                reference: deposit.reference,
                date: deposit.date,
                amount: amount.to_string(),
            })
            .collect(),
        printed_on: format_long_date(ph_date_of(now.utc)),
    })
}

fn rcd_info(rcd: RcdSummary) -> RcdInfo {
    RcdInfo {
        id: rcd.id,
        number: rcd.number,
        from: rcd.from,
        to: rcd.to,
        receipts: rcd.receipt_count.to_string(),
        total: rcd.total.to_string(),
        status: if rcd.is_cancelled {
            "Cancelled"
        } else {
            "Posted"
        }
        .to_owned(),
        reason: rcd.reason.unwrap_or_default(),
        can_cancel: rcd.can_cancel,
    }
}

fn report_info(report: RcdReport) -> Result<RcdReportInfo, CommandError> {
    let long = |text: &str| -> Result<String, CommandError> {
        Ok(format_long_date(
            parse_iso_date(text).map_err(StorageError::from)?,
        ))
    };
    let from = long(&report.from)?;
    Ok(RcdReportInfo {
        period: if report.from == report.to {
            from
        } else {
            format!("{from} to {}", long(&report.to)?)
        },
        barangay_name: report.barangay_name,
        municipality: report.municipality,
        province: report.province,
        treasurer_name: report.treasurer_name,
        receipts: report
            .receipts
            .into_iter()
            .map(|receipt| RcdReceiptInfo {
                id: receipt.receipt_id,
                date: receipt.date,
                number: receipt.number,
                payor: receipt.payor,
                nature: receipt.nature,
                payment: receipt.payment,
                amount: receipt.amount.to_string(),
            })
            .collect(),
        cash: report.totals.cash.to_string(),
        check: report.totals.check.to_string(),
        total: report.totals.total.to_string(),
        funds: totals_info(report.totals.funds),
        accounts: totals_info(report.totals.accounts),
        booklets: report.booklets.iter().map(booklet_info).collect(),
    })
}

fn totals_info(totals: Vec<CodeTotal>) -> Vec<RcdTotalInfo> {
    totals
        .into_iter()
        .map(|total| RcdTotalInfo {
            code: total.code,
            name: total.name,
            amount: total.amount.to_string(),
        })
        .collect()
}

fn booklet_info(booklet: &RcdBooklet) -> RcdBookletInfo {
    let part = |range: Option<NumberRange>| RcdQuantityInfo {
        quantity: if range.is_some() {
            range_count(range).to_string()
        } else {
            String::new()
        },
        numbers: booklet.show(range),
    };
    RcdBookletInfo {
        id: booklet.booklet_id,
        beginning: part(booklet.balance.beginning()),
        received: part(booklet.balance.received()),
        issued: part(booklet.balance.issued()),
        ending: part(booklet.balance.ending()),
    }
}
