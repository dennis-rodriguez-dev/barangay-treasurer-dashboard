//! The month closing commands (M3-07, decision 0018). Each runs through the
//! guard like every other command.

use treasurer_core::Permission;
use treasurer_core::auth::Moment;

use super::cashbook::long_date_of;
use super::deposits::month_label;
use super::guard::{CommandContext, Guarded};
use super::table;
use super::types::{
    ClosePreviewInfo, CommandError, LabelledAmount, MonthIdRequest, MonthInfo, MonthsInfo,
    ReopenMonthRequest,
};
use crate::bank_accounts::BankAccount;
use crate::month_closing::{self, Month};

/// `list_months`: from the start month to the current one, newest first.
pub fn list_months(context: &mut CommandContext, now: Moment) -> Result<MonthsInfo, CommandError> {
    context.run(&table::LIST_MONTHS, now, |guarded| {
        months_info(guarded, now)
    })
}

/// `preview_close_month`: the balances, and what stops the closing. Saves
/// nothing.
pub fn preview_close_month(
    context: &mut CommandContext,
    request: MonthIdRequest,
    now: Moment,
) -> Result<ClosePreviewInfo, CommandError> {
    context.run(&table::PREVIEW_CLOSE_MONTH, now, |guarded| {
        let preview =
            month_closing::preview_close_month(guarded.database.connection(), request.id, now.utc)?;
        Ok(ClosePreviewInfo {
            month: month_label(preview.start),
            blocked: preview.blocked,
            warnings: preview.warnings,
            balances: preview
                .balances
                .into_iter()
                .map(|balance| LabelledAmount {
                    label: balance
                        .account
                        .as_ref()
                        .map_or_else(|| "Cash in treasury".to_owned(), BankAccount::label),
                    amount: balance.amount.to_string(),
                })
                .collect(),
            treasurer_name: preview.names.treasurer_name,
        })
    })
}

/// `close_month`: closes the next month and returns the list.
pub fn close_month(
    context: &mut CommandContext,
    request: MonthIdRequest,
    now: Moment,
) -> Result<MonthsInfo, CommandError> {
    context.run(&table::CLOSE_MONTH, now, |guarded| {
        month_closing::close_month(guarded.database, &guarded.actor, request.id, now.utc)?;
        months_info(guarded, now)
    })
}

/// `reopen_month`: reopens the newest closed month and returns the list.
pub fn reopen_month(
    context: &mut CommandContext,
    request: ReopenMonthRequest,
    now: Moment,
) -> Result<MonthsInfo, CommandError> {
    context.run(&table::REOPEN_MONTH, now, |guarded| {
        month_closing::reopen_month(
            guarded.database,
            &guarded.actor,
            request.id,
            &request.reason,
            now.utc,
        )?;
        months_info(guarded, now)
    })
}

fn months_info(guarded: Guarded<'_>, now: Moment) -> Result<MonthsInfo, CommandError> {
    let role = guarded.actor.role;
    let months = month_closing::list_months(guarded.database.connection(), now.utc)?;
    Ok(MonthsInfo {
        months: months
            .into_iter()
            .map(|month| MonthInfo {
                id: month.period_id,
                label: month_label(month.start),
                status: if month.is_closed() { "Closed" } else { "Open" }.to_owned(),
                note: note(&month),
                can_close: month.is_next_to_close && role.allows(Permission::PeriodsClose),
                can_reopen: month.is_newest_closed && role.allows(Permission::PeriodsReopen),
            })
            .collect(),
    })
}

fn note(month: &Month) -> String {
    let Some(closing) = &month.closing else {
        return String::new();
    };
    match &closing.reopened {
        Some((event, reason)) => format!(
            "Reopened on {} by {}: {reason}",
            long_date_of(&event.at),
            event.by
        ),
        None => format!(
            "Closed on {} by {}",
            long_date_of(&closing.closed.at),
            closing.closed.by
        ),
    }
}
