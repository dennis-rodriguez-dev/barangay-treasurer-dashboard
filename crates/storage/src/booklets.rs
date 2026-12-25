//! Booklets of official receipts (M2-02, decision 0015).
//!
//! A booklet is a range of pre-numbered receipts the barangay received.
//! Ranges of the same series never overlap. A booklet is never deleted; its
//! details can be edited only until its first receipt is recorded or a posted
//! RCD lists it.
//!
//! Every change needs [`Permission::CollectionsPost`] (the Treasurer),
//! checked here as well as by the command guard, and is audited in the same
//! transaction.

use std::collections::BTreeSet;

use chrono::{DateTime, NaiveDate, Utc};
use rusqlite::{Connection, OptionalExtension, Row};
use treasurer_core::receipts::{
    BookletDetails, BookletNumbers, ValidBooklet, describe_numbers, format_receipt_number,
};
use treasurer_core::{Permission, format_iso_date, ph_date_of};

use crate::audit::NewAuditEntry;
use crate::database::Database;
use crate::error::{StorageError, StorageResult};
use crate::json::JsonObject;
use crate::users::{Actor, utc_text};

/// A stored booklet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Booklet {
    /// The row id.
    pub id: i64,
    /// The series letters, or empty.
    pub series: String,
    /// Digits in the printed number.
    pub width: u32,
    /// The first number.
    pub first: i64,
    /// The first number the app records.
    pub start: i64,
    /// The last number.
    pub last: i64,
    /// The date received, `YYYY-MM-DD`.
    pub received_on: String,
    /// `true` once a receipt was recorded, so the booklet is fixed.
    pub is_used: bool,
    /// `true` while a posted RCD lists it, which fixes it too.
    pub is_reported: bool,
    /// The next, missing and remaining numbers.
    pub numbers: BookletNumbers,
}

impl Booklet {
    /// A number as printed on this booklet's receipts.
    pub fn number(&self, number: i64) -> String {
        format_receipt_number(number, self.width, &self.series)
    }

    /// Several numbers as printed, with runs shortened.
    pub fn describe(&self, numbers: &[i64]) -> String {
        describe_numbers(numbers, self.width, &self.series)
    }

    /// The whole range, for example `0000051 to 0000100`.
    pub fn range(&self) -> String {
        format!("{} to {}", self.number(self.first), self.number(self.last))
    }
}

const WHAT: &str = "booklet";
const COLUMNS: &str = "SELECT id, series, number_width, first_number, start_number, last_number, received_on \
     FROM or_booklets";

/// Every booklet, oldest first.
pub fn list_booklets(connection: &Connection) -> StorageResult<Vec<Booklet>> {
    let rows: Vec<Booklet> = {
        let mut statement = connection.prepare(&format!(
            "{COLUMNS} ORDER BY received_on, series, first_number"
        ))?;
        statement
            .query_map([], booklet_row)?
            .collect::<Result<_, _>>()?
    };
    rows.into_iter()
        .map(|booklet| with_numbers(connection, booklet, None))
        .collect()
}

/// Booklet `id`. `except` is a receipt entry to leave out of its numbers:
/// the one a correction would replace.
pub(crate) fn get_booklet(
    connection: &Connection,
    id: i64,
    except: Option<i64>,
) -> StorageResult<Booklet> {
    let booklet = connection
        .query_row(&format!("{COLUMNS} WHERE id = ?1"), [id], booklet_row)
        .optional()?
        .ok_or(StorageError::RecordNotFound { what: WHAT })?;
    with_numbers(connection, booklet, except)
}

fn booklet_row(row: &Row<'_>) -> rusqlite::Result<Booklet> {
    let (start, last) = (row.get(4)?, row.get(5)?);
    Ok(Booklet {
        id: row.get(0)?,
        series: row.get(1)?,
        width: row.get(2)?,
        first: row.get(3)?,
        start,
        last,
        received_on: row.get(6)?,
        is_used: false,
        is_reported: false,
        numbers: BookletNumbers::new(start, last, &BTreeSet::new()),
    })
}

fn with_numbers(
    connection: &Connection,
    mut booklet: Booklet,
    except: Option<i64>,
) -> StorageResult<Booklet> {
    let mut statement = connection.prepare_cached(
        "SELECT receipt_number FROM official_receipts \
         WHERE booklet_id = ?1 AND status <> 'replaced' AND id IS NOT ?2",
    )?;
    let used: BTreeSet<i64> = statement
        .query_map((booklet.id, except), |row| row.get(0))?
        .collect::<Result<_, _>>()?;
    booklet.numbers = BookletNumbers::new(booklet.start, booklet.last, &used);
    booklet.is_used = has_receipts(connection, booklet.id)?;
    booklet.is_reported = connection.query_row(
        "SELECT EXISTS (SELECT 1 FROM rcd_booklets b JOIN rcds d ON d.id = b.rcd_id \
         WHERE b.booklet_id = ?1 AND d.status = 'posted')",
        [booklet.id],
        |row| row.get(0),
    )?;
    Ok(booklet)
}

/// `true` if any entry, replaced ones included, came from this booklet.
fn has_receipts(connection: &Connection, id: i64) -> StorageResult<bool> {
    Ok(connection.query_row(
        "SELECT EXISTS (SELECT 1 FROM official_receipts WHERE booklet_id = ?1)",
        [id],
        |row| row.get(0),
    )?)
}

/// Registers a booklet and returns its id.
///
/// # Errors
/// [`StorageError::PermissionDenied`] without `collections.post`; a rule
/// error for an invalid field; [`StorageError::BookletOverlaps`];
/// [`StorageError::AuditChainBroken`] while the audit log failed its check.
pub fn create_booklet(
    database: &mut Database,
    actor: &Actor,
    details: &BookletDetails,
    now: DateTime<Utc>,
) -> StorageResult<i64> {
    actor.require(Permission::CollectionsPost)?;
    let booklet = details.validated(ph_date_of(now))?;
    database.write(|tx| {
        let c = tx.connection();
        refuse_overlap(c, &booklet, None)?;
        let at = utc_text(now);
        c.execute(
            "INSERT INTO or_booklets (series, number_width, first_number, start_number, \
             last_number, received_on, created_by_user_id, created_at, updated_at) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8)",
            (
                &booklet.series,
                booklet.width,
                booklet.first,
                booklet.start,
                booklet.last,
                format_iso_date(booklet.received_on),
                actor.user_id,
                &at,
            ),
        )?;
        let id = c.last_insert_rowid();
        let entity_id = id.to_string();
        tx.record(
            &NewAuditEntry::new("or_booklets.create", "or_booklet")
                .by_user(actor.user_id)
                .entity_id(&entity_id)
                .after(&valid_json(&booklet)),
        )?;
        Ok(id)
    })
}

/// Saves the details of booklet `id`, which must have no receipt yet.
/// Returns `true` if anything changed.
///
/// # Errors
/// As [`create_booklet`], plus [`StorageError::RecordNotFound`] and
/// [`StorageError::BookletInUse`].
pub fn update_booklet(
    database: &mut Database,
    actor: &Actor,
    id: i64,
    details: &BookletDetails,
    now: DateTime<Utc>,
) -> StorageResult<bool> {
    actor.require(Permission::CollectionsPost)?;
    let new = details.validated(ph_date_of(now))?;
    database.write(|tx| {
        let c = tx.connection();
        let old = get_booklet(c, id, None)?;
        if old.is_used || old.is_reported {
            return Err(StorageError::BookletInUse);
        }
        let before = booklet_json(
            [&old.series, &old.received_on],
            old.width,
            [old.first, old.start, old.last],
        );
        let after = valid_json(&new);
        if before == after {
            return Ok(false);
        }
        refuse_overlap(c, &new, Some(id))?;
        c.execute(
            "UPDATE or_booklets SET series = ?1, number_width = ?2, first_number = ?3, \
             start_number = ?4, last_number = ?5, received_on = ?6, updated_at = ?7 \
             WHERE id = ?8",
            (
                &new.series,
                new.width,
                new.first,
                new.start,
                new.last,
                format_iso_date(new.received_on),
                utc_text(now),
                id,
            ),
        )?;
        let entity_id = id.to_string();
        tx.record(
            &NewAuditEntry::new("or_booklets.update", "or_booklet")
                .by_user(actor.user_id)
                .entity_id(&entity_id)
                .before(&before)
                .after(&after),
        )?;
        Ok(true)
    })
}

fn refuse_overlap(
    connection: &Connection,
    booklet: &ValidBooklet,
    except: Option<i64>,
) -> StorageResult<()> {
    let other = connection
        .query_row(
            &format!(
                "{COLUMNS} WHERE series = ?1 AND first_number <= ?2 AND last_number >= ?3 \
                 AND id IS NOT ?4 ORDER BY first_number LIMIT 1"
            ),
            (&booklet.series, booklet.last, booklet.first, except),
            booklet_row,
        )
        .optional()?;
    match other {
        Some(other) => Err(StorageError::BookletOverlaps {
            range: other.range(),
        }),
        None => Ok(()),
    }
}

/// The Philippine date a booklet was received.
pub(crate) fn received_date(booklet: &Booklet) -> StorageResult<NaiveDate> {
    Ok(treasurer_core::parse_iso_date(&booklet.received_on)?)
}

fn valid_json(booklet: &ValidBooklet) -> String {
    booklet_json(
        [&booklet.series, &format_iso_date(booklet.received_on)],
        booklet.width,
        [booklet.first, booklet.start, booklet.last],
    )
}

fn booklet_json(
    [series, received_on]: [&str; 2],
    width: u32,
    [first, start, last]: [i64; 3],
) -> String {
    let number = |number| format_receipt_number(number, width, "");
    JsonObject::new()
        .string("series", series)
        .string("first_number", &number(first))
        .string("last_number", &number(last))
        .string("first_recorded_number", &number(start))
        .string("received_on", received_on)
        .finish()
}
