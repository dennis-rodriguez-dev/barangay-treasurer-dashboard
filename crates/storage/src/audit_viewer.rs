//! Reading the audit log for the audit log viewer (M1-13, decision 0004).
//!
//! The viewer only reads: nothing here writes to the database, so it also
//! works while the database is read-only because the audit chain is broken.
//! Entries are shown newest first, 50 to a page, and can be limited to a
//! range of Philippine dates.

use chrono::{DateTime, Duration, NaiveDate, NaiveTime, Utc};
use rusqlite::Connection;
use treasurer_core::Permission;
use treasurer_core::dates::PH_OFFSET;

use crate::error::{StorageError, StorageResult};
use crate::users::Actor;

/// Entries on one page of the viewer.
pub const AUDIT_PAGE_SIZE: u32 = 50;

/// One audit entry as the viewer shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditListEntry {
    /// Position in the chain.
    pub id: i64,
    /// UTC time, `YYYY-MM-DDTHH:MM:SSZ`.
    pub occurred_at: String,
    /// The username of who did it; `None` for system events.
    pub username: Option<String>,
    /// What was done, `module.verb`.
    pub action: String,
    /// Kind of record affected.
    pub entity_type: String,
    /// Which record, if any.
    pub entity_id: Option<String>,
    /// The fields of the before and after values. A value is `None` when
    /// the field is not on that side.
    pub fields: Vec<AuditField>,
}

/// One field of an entry's before and after values.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditField {
    /// The field name.
    pub name: String,
    /// The value before: text as typed, other values as JSON.
    pub before: Option<String>,
    /// The value after: text as typed, other values as JSON.
    pub after: Option<String>,
}

/// One page of entries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditPage {
    /// The entries, newest first.
    pub entries: Vec<AuditListEntry>,
    /// The page shown, from 1.
    pub page: u32,
    /// Pages in the filtered list (at least 1).
    pub pages: u32,
    /// Entries in the filtered list.
    pub total: u64,
}

/// A Philippine date range. Either end may be open.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct AuditDateRange {
    /// The first Philippine date shown.
    pub from: Option<NaiveDate>,
    /// The last Philippine date shown.
    pub to: Option<NaiveDate>,
}

/// One page of the audit log, newest first. The acting user needs
/// [`Permission::AuditView`]. A page past the end shows the last page.
pub fn audit_page(
    connection: &Connection,
    actor: &Actor,
    range: AuditDateRange,
    page: u32,
) -> StorageResult<AuditPage> {
    actor.require(Permission::AuditView)?;
    if let (Some(from), Some(to)) = (range.from, range.to)
        && from > to
    {
        return Err(StorageError::InvalidAuditDateRange);
    }
    // Stored times are UTC text of one fixed form, so they compare as text.
    let from = range.from.map(ph_day_start_utc);
    let before = range.to.and_then(|to| to.succ_opt()).map(ph_day_start_utc);
    let total: i64 = connection.query_row(
        "SELECT count(*) FROM audit_log \
         WHERE (?1 IS NULL OR occurred_at >= ?1) AND (?2 IS NULL OR occurred_at < ?2)",
        (&from, &before),
        |row| row.get(0),
    )?;
    let total = u64::try_from(total).unwrap_or(0);
    let pages = u32::try_from(total.div_ceil(u64::from(AUDIT_PAGE_SIZE)))
        .unwrap_or(u32::MAX)
        .max(1);
    let page = page.clamp(1, pages);
    let offset = i64::from(page - 1) * i64::from(AUDIT_PAGE_SIZE);
    let mut statement = connection.prepare(
        "SELECT audit_log.id, occurred_at, users.username, action, entity_type, entity_id, \
                before_json, after_json \
         FROM audit_log LEFT JOIN users ON users.id = audit_log.user_id \
         WHERE (?1 IS NULL OR occurred_at >= ?1) AND (?2 IS NULL OR occurred_at < ?2) \
         ORDER BY audit_log.id DESC LIMIT ?3 OFFSET ?4",
    )?;
    let rows: Vec<(AuditListEntry, Option<String>, Option<String>)> = statement
        .query_map((&from, &before, AUDIT_PAGE_SIZE, offset), |row| {
            Ok((
                AuditListEntry {
                    id: row.get(0)?,
                    occurred_at: row.get(1)?,
                    username: row.get(2)?,
                    action: row.get(3)?,
                    entity_type: row.get(4)?,
                    entity_id: row.get(5)?,
                    fields: Vec::new(),
                },
                row.get(6)?,
                row.get(7)?,
            ))
        })?
        .collect::<Result<_, _>>()?;
    let mut entries = Vec::with_capacity(rows.len());
    for (mut entry, before_json, after_json) in rows {
        entry.fields = fields(connection, before_json.as_deref(), after_json.as_deref())?;
        entries.push(entry);
    }
    Ok(AuditPage {
        entries,
        page,
        pages,
        total,
    })
}

/// The UTC instant a Philippine date starts, as stored text.
fn ph_day_start_utc(date: NaiveDate) -> String {
    let offset = Duration::seconds(i64::from(PH_OFFSET.local_minus_utc()));
    let start: DateTime<Utc> = (date.and_time(NaiveTime::MIN) - offset).and_utc();
    start.format("%Y-%m-%dT%H:%M:%SZ").to_string()
}

/// The top-level fields of the before and after JSON, in the order they
/// first appear.
fn fields(
    connection: &Connection,
    before_json: Option<&str>,
    after_json: Option<&str>,
) -> StorageResult<Vec<AuditField>> {
    let mut fields: Vec<AuditField> = Vec::new();
    for (json, is_after) in [(before_json, false), (after_json, true)] {
        let Some(json) = json else { continue };
        // Text is shown as typed, everything else as JSON, and a null as
        // "(none)".
        let mut statement = connection.prepare_cached(
            "SELECT key, CASE type WHEN 'null' THEN '(none)' WHEN 'true' THEN 'true' \
             WHEN 'false' THEN 'false' ELSE CAST(value AS TEXT) END \
             FROM json_each(?1) WHERE json_type(?1) = 'object'",
        )?;
        let pairs: Vec<(String, String)> = statement
            .query_map([json], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect::<Result<_, _>>()?;
        for (name, value) in pairs {
            let value = Some(value);
            match fields.iter_mut().find(|field| field.name == name) {
                Some(field) if is_after => field.after = value,
                Some(field) => field.before = value,
                None => fields.push(AuditField {
                    before: if is_after { None } else { value.clone() },
                    after: if is_after { value } else { None },
                    name,
                }),
            }
        }
    }
    Ok(fields)
}
