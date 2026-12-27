//! The disbursement commands (M6-04, M6-07, decision 0021). Each runs through
//! the guard like every other command. Whoever sees reports reads vouchers
//! and the check register; only the Treasurer posts, cancels or replaces.

use rusqlite::Connection;
use treasurer_core::auth::Moment;
use treasurer_core::disbursements::{
    MAX_VOUCHER_LINES, PayeeDetails, VoucherDetails, VoucherLineDetails,
};
use treasurer_core::{Permission, Role, format_iso_date, format_long_date, ph_date_of};

use super::deposits::month_label;
use super::guard::CommandContext;
use super::table;
use super::types::{
    CancelVoucherRequest, CheckInfo, CheckRegisterInfo, CommandError, LabelledAmount,
    ListChecksRequest, ListVouchersRequest, ReceiptOption, ReplaceCheckRequest, VoucherDetailInfo,
    VoucherFormInfo, VoucherFormRequest, VoucherIdRequest, VoucherInfo, VoucherPreviewInfo,
    VoucherRequest, VouchersInfo,
};
use crate::bank_accounts::list_bank_accounts;
use crate::cashbook::cashbook_months;
use crate::checks::{self, Check, CheckFilter};
use crate::opening_balances::get_opening_balances;
use crate::profile::printed_names;
use crate::suppliers::search_suppliers;
use crate::vouchers::{self, Voucher};

/// `get_voucher_form`: the bank accounts, suppliers, and the budget items a
/// voucher of the date can be charged to.
pub fn get_voucher_form(
    context: &mut CommandContext,
    request: VoucherFormRequest,
    now: Moment,
) -> Result<VoucherFormInfo, CommandError> {
    context.run(&table::GET_VOUCHER_FORM, now, |guarded| {
        let c = guarded.database.connection();
        let today = format_iso_date(ph_date_of(now.utc));
        let start = get_opening_balances(c)?.map(|saved| saved.start_date);
        let bank_accounts: Vec<ReceiptOption> = list_bank_accounts(c)?
            .into_iter()
            .filter(|account| account.is_active)
            .map(|account| ReceiptOption {
                id: account.id,
                label: account.label(),
            })
            .collect();
        let date = if request.date.is_empty() {
            &today
        } else {
            &request.date
        };
        let items: Vec<ReceiptOption> = vouchers::chargeable_items(c, date)?
            .into_iter()
            .map(|item| ReceiptOption {
                id: item.id,
                label: format!("{}: {} left", item.label, item.available),
            })
            .collect();
        let missing_name = printed_names(c)?.1.map(|reason| format!("{reason}."));
        let not_ready = if bank_accounts.is_empty() {
            "Add a bank account first, on the Deposits page."
        } else if start.is_none() {
            "Save the opening balances first, on the Deposits page."
        } else if let Some(reason) = &missing_name {
            reason
        } else {
            ""
        };
        Ok(VoucherFormInfo {
            not_ready: not_ready.to_owned(),
            items_note: if items.is_empty() {
                format!(
                    "No budget is posted for {}. Post it first, on the Budget page.",
                    date.get(..4).unwrap_or_default()
                )
            } else {
                String::new()
            },
            items,
            earliest: start.unwrap_or_default(),
            bank_accounts,
            suppliers: search_suppliers(c, "")?
                .into_iter()
                .filter(|supplier| supplier.is_active)
                .map(|supplier| ReceiptOption {
                    id: supplier.id,
                    label: supplier.details.name,
                })
                .collect(),
            max_lines: u32::try_from(MAX_VOUCHER_LINES).unwrap_or(u32::MAX),
            today,
        })
    })
}

/// `list_vouchers`: one page of the vouchers that match a search.
pub fn list_vouchers(
    context: &mut CommandContext,
    request: ListVouchersRequest,
    now: Moment,
) -> Result<VouchersInfo, CommandError> {
    context.run(&table::LIST_VOUCHERS, now, |guarded| {
        let page =
            vouchers::list_vouchers(guarded.database.connection(), &request.query, request.page)?;
        Ok(VouchersInfo {
            vouchers: page.vouchers.into_iter().map(voucher_info).collect(),
            page: page.page,
            pages: page.pages,
            total: page.total,
            can_post: guarded.actor.role.allows(Permission::DisbursementsPost),
        })
    })
}

/// `preview_voucher`: checks a voucher and adds it up. Saves nothing.
pub fn preview_voucher(
    context: &mut CommandContext,
    request: VoucherRequest,
    now: Moment,
) -> Result<VoucherPreviewInfo, CommandError> {
    context.run(&table::PREVIEW_VOUCHER, now, |guarded| {
        let preview =
            vouchers::preview_voucher(guarded.database.connection(), &details(request), now.utc)?;
        let total = preview.voucher.total;
        Ok(VoucherPreviewInfo {
            date: format_long_date(preview.voucher.date),
            payee: preview.payee.name,
            address: preview.payee.address,
            tin: preview.payee.tin,
            particulars: preview.voucher.particulars,
            account: preview.account.label(),
            check_number: preview.voucher.check_number,
            lines: preview
                .items
                .into_iter()
                .map(|item| LabelledAmount {
                    label: item.label,
                    amount: item.amount.to_string(),
                })
                .collect(),
            total: total.to_string(),
            warning: if total > preview.bank_balance {
                format!(
                    "This check is more than the bank book can cover: {} on this date, counting \
                     later entries. Check that every deposit and bank credit is recorded.",
                    preview.bank_balance
                )
            } else {
                String::new()
            },
        })
    })
}

/// `get_voucher`: one voucher, what it is charged to and its checks.
pub fn get_voucher(
    context: &mut CommandContext,
    request: VoucherIdRequest,
    now: Moment,
) -> Result<VoucherDetailInfo, CommandError> {
    context.run(&table::GET_VOUCHER, now, |guarded| {
        detail(
            guarded.database.connection(),
            guarded.actor.role,
            request.id,
        )
    })
}

/// `post_voucher`: posts a voucher with its check and returns it.
pub fn post_voucher(
    context: &mut CommandContext,
    request: VoucherRequest,
    now: Moment,
) -> Result<VoucherDetailInfo, CommandError> {
    context.run(&table::POST_VOUCHER, now, |guarded| {
        let id =
            vouchers::post_voucher(guarded.database, &guarded.actor, &details(request), now.utc)?;
        detail(guarded.database.connection(), guarded.actor.role, id)
    })
}

/// `cancel_voucher`: cancels a posted voucher and its check.
pub fn cancel_voucher(
    context: &mut CommandContext,
    request: CancelVoucherRequest,
    now: Moment,
) -> Result<VoucherDetailInfo, CommandError> {
    context.run(&table::CANCEL_VOUCHER, now, |guarded| {
        vouchers::cancel_voucher(
            guarded.database,
            &guarded.actor,
            request.id,
            &request.reason,
            now.utc,
        )?;
        detail(
            guarded.database.connection(),
            guarded.actor.role,
            request.id,
        )
    })
}

/// `replace_check`: replaces the spoiled check of a voucher.
pub fn replace_check(
    context: &mut CommandContext,
    request: ReplaceCheckRequest,
    now: Moment,
) -> Result<VoucherDetailInfo, CommandError> {
    context.run(&table::REPLACE_CHECK, now, |guarded| {
        checks::replace_check(
            guarded.database,
            &guarded.actor,
            request.id,
            &request.check_number,
            &request.reason,
            now.utc,
        )?;
        detail(
            guarded.database.connection(),
            guarded.actor.role,
            request.id,
        )
    })
}

/// `list_checks`: one page of the check register, with its totals.
pub fn list_checks(
    context: &mut CommandContext,
    request: ListChecksRequest,
    now: Moment,
) -> Result<CheckRegisterInfo, CommandError> {
    context.run(&table::LIST_CHECKS, now, |guarded| {
        let c = guarded.database.connection();
        let filter = CheckFilter {
            bank_account_id: request.bank_account_id,
            period_id: request.month_id,
        };
        let register = checks::list_checks(c, filter, request.page)?;
        Ok(CheckRegisterInfo {
            accounts: list_bank_accounts(c)?
                .into_iter()
                .map(|account| ReceiptOption {
                    id: account.id,
                    label: account.label(),
                })
                .collect(),
            months: cashbook_months(c, now.utc)?
                .into_iter()
                .map(|(id, date)| ReceiptOption {
                    id,
                    label: month_label(date),
                })
                .collect(),
            checks: register.checks.into_iter().map(check_info).collect(),
            page: register.page,
            pages: register.pages,
            issued: register.issued,
            cancelled: register.cancelled,
            issued_total: register.issued_total.to_string(),
        })
    })
}

fn details(request: VoucherRequest) -> VoucherDetails {
    VoucherDetails {
        date: request.date,
        payee: match request.supplier_id {
            Some(id) => PayeeDetails::Supplier(id),
            None => PayeeDetails::Typed {
                name: request.payee_name,
                address: request.payee_address,
                tin: request.payee_tin,
            },
        },
        particulars: request.particulars,
        bank_account_id: request.bank_account_id,
        check_number: request.check_number,
        lines: request
            .lines
            .into_iter()
            .map(|line| VoucherLineDetails {
                appropriation_id: line.item_id,
                amount: line.amount,
            })
            .collect(),
    }
}

fn detail(connection: &Connection, role: Role, id: i64) -> Result<VoucherDetailInfo, CommandError> {
    let (voucher, lines) = vouchers::get_voucher(connection, id)?;
    Ok(VoucherDetailInfo {
        address: voucher.payee.address.clone(),
        tin: voucher.payee.tin.clone(),
        lines: lines
            .into_iter()
            .map(|(label, amount)| LabelledAmount {
                label,
                amount: amount.to_string(),
            })
            .collect(),
        checks: checks::checks_of(connection, id)?
            .into_iter()
            .map(check_info)
            .collect(),
        can_cancel: voucher.is_open && role.allows(Permission::TransactionsCancel),
        can_replace_check: voucher.is_open && role.allows(Permission::ChecksPost),
        voucher: voucher_info(voucher),
    })
}

fn voucher_info(voucher: Voucher) -> VoucherInfo {
    VoucherInfo {
        id: voucher.id,
        number: voucher.number,
        date: voucher.date,
        payee: voucher.payee.name,
        particulars: voucher.particulars,
        account: voucher.account,
        check_number: voucher.check_number,
        total: voucher.total.to_string(),
        status: status(&voucher.reason, "Posted"),
        reason: voucher.reason.unwrap_or_default(),
    }
}

fn check_info(check: Check) -> CheckInfo {
    CheckInfo {
        id: check.id,
        date: check.date,
        number: check.number,
        account: check.account,
        voucher: check.voucher,
        payee: check.payee,
        amount: check.amount.to_string(),
        status: status(&check.reason, "Issued"),
        reason: check.reason.unwrap_or_default(),
    }
}

/// `Cancelled` with a reason, otherwise `in_effect`.
fn status(reason: &Option<String>, in_effect: &str) -> String {
    if reason.is_some() {
        "Cancelled".to_owned()
    } else {
        in_effect.to_owned()
    }
}
