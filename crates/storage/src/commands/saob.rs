//! The statement's command (M5-06, decision 0020). It only reads: no command
//! can type or change a figure of it.

use chrono::{Datelike, NaiveDate};
use treasurer_core::auth::Moment;
use treasurer_core::periods::{PERIODS_PER_YEAR, month_name};
use treasurer_core::{format_long_date, ph_date_of};

use super::guard::CommandContext;
use super::table;
use super::types::{
    CommandError, ReceiptOption, SaobAmountsInfo, SaobClassInfo, SaobInfo, SaobItemInfo,
    SaobPartInfo, SaobRequest,
};
use crate::budget::fiscal_year;
use crate::profile::get_profile;
use crate::saob::{self, SaobAmounts, SaobPart};

const OBLIGATIONS_NOTE: &str = "Obligations are ₱0.00 because this version does not record \
     disbursement vouchers yet. Amounts already obligated are not deducted from the balances.";
const LAYOUT_NOTE: &str = "Provisional layout, not yet checked against the official COA form.";

/// `get_saob`: the statement of a fiscal year up to the end of a month,
/// computed from posted budgets.
pub fn get_saob(
    context: &mut CommandContext,
    request: SaobRequest,
    now: Moment,
) -> Result<SaobInfo, CommandError> {
    context.run(&table::GET_SAOB, now, |guarded| {
        let c = guarded.database.connection();
        let today = ph_date_of(now.utc);
        let month = match request.month {
            0 => current_month(fiscal_year(c, request.fiscal_year_id)?, today),
            month => month,
        };
        let saob = saob::get_saob(c, request.fiscal_year_id, month)?;
        let profile = get_profile(c)?;
        let (details, signatories) = profile
            .map(|profile| (profile.details, profile.signatories))
            .unwrap_or_default();
        let (year, as_of) = (saob.year, saob.as_of);
        Ok(SaobInfo {
            year,
            month,
            months: (1..=PERIODS_PER_YEAR)
                .map(|month| ReceiptOption {
                    id: i64::from(month),
                    label: month_name(month).to_owned(),
                })
                .collect(),
            as_of: format!("{} {} {year}", as_of.day(), month_name(month)),
            state: if as_of < today {
                String::new()
            } else {
                format!(
                    "{} {year} has not ended yet, so these figures may change.",
                    month_name(month)
                )
            },
            obligations_note: OBLIGATIONS_NOTE.to_owned(),
            layout_note: LAYOUT_NOTE.to_owned(),
            current: part_info(saob.current),
            continuing: part_info(saob.continuing),
            total: amounts_info(&saob.total),
            barangay_name: details.barangay_name,
            municipality: details.municipality,
            province: details.province,
            punong_barangay_name: signatories.punong_barangay_name,
            printed_on: format_long_date(today),
        })
    })
}

/// The month a year is first shown at: the current one, or the end of a past
/// year, or the start of a later one.
fn current_month(year: i32, today: NaiveDate) -> u32 {
    match year.cmp(&today.year()) {
        std::cmp::Ordering::Less => PERIODS_PER_YEAR,
        std::cmp::Ordering::Equal => today.month(),
        std::cmp::Ordering::Greater => 1,
    }
}

fn part_info(part: SaobPart) -> SaobPartInfo {
    SaobPartInfo {
        classes: part
            .classes
            .into_iter()
            .map(|class| SaobClassInfo {
                label: class.class.label().to_owned(),
                items: class
                    .lines
                    .into_iter()
                    .map(|line| SaobItemInfo {
                        year: line.year,
                        account: line.account,
                        fund: line.fund_code,
                        amounts: amounts_info(&line.amounts),
                    })
                    .collect(),
                subtotal: amounts_info(&class.subtotal),
            })
            .collect(),
        total: amounts_info(&part.total),
    }
}

fn amounts_info(amounts: &SaobAmounts) -> SaobAmountsInfo {
    SaobAmountsInfo {
        original: amounts.original.to_string(),
        supplemental: amounts.supplemental.to_string(),
        total: amounts.total.to_string(),
        obligations: amounts.obligations.to_string(),
        balance: amounts.balance.to_string(),
    }
}
