//! The Statement of Appropriations, Obligations and Balances (M5-06, decision
//! 0020): what a fiscal year may spend, up to the end of a month.
//!
//! It is computed from posted budgets and disbursement vouchers (M6-05,
//! decision 0021) each time it is opened. Nothing in it is
//! stored or typed. It has two parts, the current year and what continues from
//! earlier years, each grouped by expense class.

use chrono::{Datelike, NaiveDate};
use rusqlite::Connection;
use treasurer_core::budget::ExpenseClass;
use treasurer_core::periods::monthly_periods;
use treasurer_core::{Money, format_iso_date};

use crate::budget::{LINE_COLUMNS, LINE_ORDER, fiscal_year, unknown_key};
use crate::error::{StorageError, StorageResult};
use crate::vouchers::obligated;

/// The amounts of one item, or of several added up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SaobAmounts {
    /// From the annual budget.
    pub original: Money,
    /// What supplemental budgets added, less what they took out.
    pub supplemental: Money,
    /// Original and supplemental together.
    pub total: Money,
    /// What posted disbursement vouchers obligate.
    pub obligations: Money,
    /// The total less the obligations.
    pub balance: Money,
}

impl SaobAmounts {
    fn new(original: Money, supplemental: Money, obligations: Money) -> StorageResult<Self> {
        let total = original.checked_add(supplemental)?;
        Ok(Self {
            original,
            supplemental,
            total,
            obligations,
            balance: total.checked_sub(obligations)?,
        })
    }

    fn sum(amounts: &[SaobAmounts]) -> StorageResult<Self> {
        let sum = |field: fn(&SaobAmounts) -> Money| Money::checked_sum(amounts.iter().map(field));
        Self::new(
            sum(|a| a.original)?,
            sum(|a| a.supplemental)?,
            sum(|a| a.obligations)?,
        )
    }
}

/// One budget item in the statement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaobLine {
    /// The fiscal year it was appropriated in.
    pub year: i32,
    /// The account's code and title.
    pub account: String,
    /// The fund's short code.
    pub fund_code: String,
    /// Its amounts.
    pub amounts: SaobAmounts,
}

/// The items of one expense class.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaobClass {
    /// The class.
    pub class: ExpenseClass,
    /// Its items, by year, fund and account.
    pub lines: Vec<SaobLine>,
    /// Their sum.
    pub subtotal: SaobAmounts,
}

/// The current year, or what continues from earlier ones.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaobPart {
    /// Each class that has items, in the order of the statement.
    pub classes: Vec<SaobClass>,
    /// The sum of the classes.
    pub total: SaobAmounts,
}

/// The statement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Saob {
    /// The fiscal year.
    pub year: i32,
    /// The last day it covers: the end of a month.
    pub as_of: NaiveDate,
    /// The year's own appropriations.
    pub current: SaobPart,
    /// The marked items of earlier years that still have a balance, or had
    /// one this year.
    pub continuing: SaobPart,
    /// Both parts together.
    pub total: SaobAmounts,
}

/// The statement of a fiscal year up to the end of `month` (1 to 12).
///
/// The annual budget counts from 1 January, and a supplemental one from its
/// ordinance date. Obligations are the vouchers dated up to that day. Those of
/// a continuing item count from the year it was appropriated in, so its row
/// still adds up, and an item used up this year stays listed for the year.
///
/// # Errors
/// [`StorageError::RecordNotFound`] for a year or month that does not exist; a
/// rule error if a total is too large.
pub fn get_saob(connection: &Connection, fiscal_year_id: i64, month: u32) -> StorageResult<Saob> {
    let year = fiscal_year(connection, fiscal_year_id)?;
    let as_of = monthly_periods(year)?
        .into_iter()
        .find(|period| period.month == month)
        .ok_or(StorageError::RecordNotFound { what: "month" })?
        .end;
    let mut current = Vec::new();
    let mut continuing = Vec::new();
    for item in items(connection, as_of)? {
        if item.line.year == year {
            current.push(item);
        } else if item.is_continuing
            && (item.line.amounts.balance.is_positive() || item.is_used_this_year)
        {
            continuing.push(item);
        }
    }
    let current = part(&current)?;
    let continuing = part(&continuing)?;
    Ok(Saob {
        year,
        as_of,
        total: SaobAmounts::sum(&[current.total, continuing.total])?,
        current,
        continuing,
    })
}

struct Item {
    class: ExpenseClass,
    is_continuing: bool,
    is_used_this_year: bool,
    line: SaobLine,
}

/// Every item that a posted budget of the year of `as_of`, or of an earlier
/// one, has set by that day.
fn items(connection: &Connection, as_of: NaiveDate) -> StorageResult<Vec<Item>> {
    let last_day = format_iso_date(as_of);
    let obligated_so_far = obligated(connection, "", &last_day)?;
    let obligated_this_year =
        obligated(connection, &format!("{:04}-01-01", as_of.year()), &last_day)?;
    let mut statement = connection.prepare(&format!(
        "SELECT {LINE_COLUMNS}, x.expense_class, y.year, x.is_continuing, \
             sum(CASE WHEN e.kind = 'annual' THEN l.amount_centavos ELSE 0 END), \
             sum(CASE WHEN e.kind = 'annual' THEN 0 ELSE l.amount_centavos END), x.id \
         FROM budget_entries e JOIN fiscal_years y ON y.id = e.fiscal_year_id \
         JOIN budget_entry_lines l ON l.entry_id = e.id \
         JOIN appropriations x ON x.fiscal_year_id = e.fiscal_year_id \
             AND x.fund_id = l.fund_id AND x.account_id = l.account_id \
         JOIN funds f ON f.id = x.fund_id JOIN accounts a ON a.id = x.account_id \
         WHERE e.status = 'posted' AND y.year <= ?1 \
             AND (e.kind = 'annual' OR e.ordinance_date <= ?2) \
         GROUP BY x.id ORDER BY y.year, {LINE_ORDER}"
    ))?;
    let rows = statement
        .query_map((as_of.year(), &last_day), |row| {
            let class: String = row.get(5)?;
            Ok((
                ExpenseClass::from_key(&class).map_err(|error| unknown_key(5, error))?,
                (row.get(1)?, row.get(4)?, row.get(6)?, row.get(7)?),
                Money::from_centavos(row.get(8)?),
                Money::from_centavos(row.get(9)?),
                row.get::<_, i64>(10)?,
            ))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    rows.into_iter()
        .map(
            |(class, (fund_code, account, year, is_continuing), original, supplemental, id)| {
                let obligations = obligated_so_far.get(&id).copied().unwrap_or(Money::ZERO);
                Ok(Item {
                    class,
                    is_continuing,
                    is_used_this_year: obligated_this_year.contains_key(&id),
                    line: SaobLine {
                        year,
                        account,
                        fund_code,
                        amounts: SaobAmounts::new(original, supplemental, obligations)?,
                    },
                })
            },
        )
        .collect()
}

fn part(items: &[Item]) -> StorageResult<SaobPart> {
    let mut classes = Vec::new();
    for class in ExpenseClass::ALL {
        let lines: Vec<SaobLine> = items
            .iter()
            .filter(|item| item.class == class)
            .map(|item| item.line.clone())
            .collect();
        if !lines.is_empty() {
            let amounts: Vec<SaobAmounts> = lines.iter().map(|line| line.amounts).collect();
            classes.push(SaobClass {
                class,
                lines,
                subtotal: SaobAmounts::sum(&amounts)?,
            });
        }
    }
    let subtotals: Vec<SaobAmounts> = classes.iter().map(|class| class.subtotal).collect();
    Ok(SaobPart {
        total: SaobAmounts::sum(&subtotals)?,
        classes,
    })
}
