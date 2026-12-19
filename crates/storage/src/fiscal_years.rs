//! Fiscal years and their accounting periods (M1-10, decision 0010).
//!
//! Creating a fiscal year creates the year (1 January to 31 December) and
//! its 12 monthly periods, all open, in one transaction with one audit
//! entry (`fiscal_years.create`) that lists the year and every period.
//! Years from 2000 to next year (Philippine time) can be created. Years and
//! periods are never edited or deleted here; closing and reopening months
//! come in later milestones. Every change needs
//! [`Permission::FiscalYearsManage`] (the Treasurer, decision 0006),
//! checked here as well as by the command guard.

use chrono::{DateTime, Utc};
use rusqlite::Connection;
use treasurer_core::periods::{check_new_fiscal_year, fiscal_year_dates, monthly_periods};
use treasurer_core::{Permission, format_iso_date, ph_date_of};

use crate::audit::NewAuditEntry;
use crate::database::Database;
use crate::error::{StorageError, StorageResult};
use crate::json::{JsonObject, array};
use crate::users::{Actor, utc_text};

/// A stored fiscal year with its periods.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FiscalYear {
    /// The row id.
    pub id: i64,
    /// The year, for example 2027.
    pub year: i32,
    /// `YYYY-MM-DD`.
    pub start_date: String,
    /// `YYYY-MM-DD`.
    pub end_date: String,
    /// `open` or `closed`.
    pub status: String,
    /// The accounting periods, January first.
    pub periods: Vec<AccountingPeriod>,
}

/// A stored accounting period.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountingPeriod {
    /// The month, 1 to 12.
    pub month: u32,
    /// `YYYY-MM-DD`.
    pub start_date: String,
    /// `YYYY-MM-DD`.
    pub end_date: String,
    /// `open` or `closed`.
    pub status: String,
}

/// Every fiscal year with its periods, newest year first.
pub fn list_fiscal_years(connection: &Connection) -> StorageResult<Vec<FiscalYear>> {
    let mut years: Vec<FiscalYear> = {
        let mut statement = connection.prepare(
            "SELECT id, year, start_date, end_date, status FROM fiscal_years ORDER BY year DESC",
        )?;
        statement
            .query_map([], |row| {
                Ok(FiscalYear {
                    id: row.get(0)?,
                    year: row.get(1)?,
                    start_date: row.get(2)?,
                    end_date: row.get(3)?,
                    status: row.get(4)?,
                    periods: Vec::new(),
                })
            })?
            .collect::<Result<_, _>>()?
    };
    let mut statement = connection.prepare(
        "SELECT month, start_date, end_date, status FROM accounting_periods \
         WHERE fiscal_year_id = ?1 ORDER BY month",
    )?;
    for year in &mut years {
        year.periods = statement
            .query_map([year.id], |row| {
                Ok(AccountingPeriod {
                    month: row.get(0)?,
                    start_date: row.get(1)?,
                    end_date: row.get(2)?,
                    status: row.get(3)?,
                })
            })?
            .collect::<Result<_, _>>()?;
    }
    Ok(years)
}

/// Creates fiscal year `year` with its 12 open monthly periods. `now`
/// decides "next year" in Philippine time.
///
/// # Errors
/// [`StorageError::PermissionDenied`] without `fiscal_years.manage`; a rule
/// error for a year outside 2000 to next year;
/// [`StorageError::FiscalYearExists`] if it exists;
/// [`StorageError::AuditChainBroken`] while the audit log failed its check.
pub fn create_fiscal_year(
    database: &mut Database,
    actor: &Actor,
    year: i32,
    now: DateTime<Utc>,
) -> StorageResult<FiscalYear> {
    actor.require(Permission::FiscalYearsManage)?;
    check_new_fiscal_year(year, ph_date_of(now))?;
    let (start, end) = fiscal_year_dates(year)?;
    let periods = monthly_periods(year)?;
    database.write(|tx| {
        let c = tx.connection();
        let exists: bool = c.query_row(
            "SELECT EXISTS (SELECT 1 FROM fiscal_years WHERE year = ?1)",
            [year],
            |row| row.get(0),
        )?;
        if exists {
            return Err(StorageError::FiscalYearExists { year });
        }
        let (start, end) = (format_iso_date(start), format_iso_date(end));
        c.execute(
            "INSERT INTO fiscal_years (year, start_date, end_date, status, created_at) \
             VALUES (?1, ?2, ?3, 'open', ?4)",
            (year, &start, &end, utc_text(now)),
        )?;
        let id = c.last_insert_rowid();
        let mut period_json = Vec::with_capacity(periods.len());
        for period in &periods {
            let (period_start, period_end) =
                (format_iso_date(period.start), format_iso_date(period.end));
            c.execute(
                "INSERT INTO accounting_periods (fiscal_year_id, month, start_date, end_date, \
                 status) VALUES (?1, ?2, ?3, ?4, 'open')",
                (id, period.month, &period_start, &period_end),
            )?;
            period_json.push(
                JsonObject::new()
                    .number("month", i64::from(period.month))
                    .string("start_date", &period_start)
                    .string("end_date", &period_end)
                    .string("status", "open")
                    .finish(),
            );
        }
        let after = JsonObject::new()
            .number("year", i64::from(year))
            .string("start_date", &start)
            .string("end_date", &end)
            .string("status", "open")
            .raw("periods", &array(&period_json))
            .finish();
        let entity_id = id.to_string();
        tx.record(
            &NewAuditEntry::new("fiscal_years.create", "fiscal_year")
                .by_user(actor.user_id)
                .entity_id(&entity_id)
                .after(&after),
        )?;
        Ok(())
    })?;
    list_fiscal_years(database.connection())?
        .into_iter()
        .find(|stored| stored.year == year)
        .ok_or_else(|| rusqlite::Error::QueryReturnedNoRows.into())
}
