//! Funds (M1-11, decision 0013).
//!
//! Funds are monitoring categories, not bank accounts. They are never
//! deleted: they can be deactivated and reactivated. The name and the
//! set-aside percentage can always be edited; the code only while no other
//! record refers to the fund ([`crate::references`]). Loading the standard
//! template adds only the template codes that are missing and never
//! changes an existing fund.
//!
//! Every change needs [`Permission::FundsManage`] (the Treasurer, decision
//! 0006), checked here as well as by the command guard, and is audited in
//! the same transaction with the before and after values of the changed
//! fields only. A save that changes nothing writes nothing.

use chrono::{DateTime, Utc};
use rusqlite::{Connection, OptionalExtension};
use treasurer_core::Permission;
use treasurer_core::funds::{FUND_TEMPLATE, FundDetails, ValidFund};

use crate::audit::{AuditedTransaction, NewAuditEntry};
use crate::database::Database;
use crate::error::{StorageError, StorageResult};
use crate::json::JsonObject;
use crate::references::{is_referenced, referenced_ids};
use crate::users::{Actor, utc_text};

/// A stored fund.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fund {
    /// The row id.
    pub id: i64,
    /// The code, in capitals.
    pub code: String,
    /// The name.
    pub name: String,
    /// The set-aside percentage in basis points. Never enforced.
    pub set_aside_bp: u32,
    /// `false` once deactivated.
    pub is_active: bool,
    /// `true` if other records refer to the fund, so its code is fixed.
    pub is_used: bool,
}

const WHAT: &str = "fund";

/// Every fund in menu order (template order first, then the order added).
pub fn list_funds(connection: &Connection) -> StorageResult<Vec<Fund>> {
    let mut funds: Vec<Fund> = {
        let mut statement = connection.prepare(
            "SELECT id, code, name, set_aside_bp, is_active FROM funds ORDER BY sort_order, id",
        )?;
        statement
            .query_map([], |row| {
                Ok(Fund {
                    id: row.get(0)?,
                    code: row.get(1)?,
                    name: row.get(2)?,
                    set_aside_bp: row.get(3)?,
                    is_active: row.get(4)?,
                    is_used: false,
                })
            })?
            .collect::<Result<_, _>>()?
    };
    let used = referenced_ids(connection, "funds")?;
    for fund in &mut funds {
        fund.is_used = used.contains(&fund.id);
    }
    Ok(funds)
}

/// Adds a fund. Its code must be new.
///
/// # Errors
/// [`StorageError::PermissionDenied`] without `funds.manage`; a rule error
/// for an invalid field; [`StorageError::CodeTaken`];
/// [`StorageError::AuditChainBroken`] while the audit log failed its check.
pub fn create_fund(
    database: &mut Database,
    actor: &Actor,
    details: &FundDetails,
    now: DateTime<Utc>,
) -> StorageResult<i64> {
    actor.require(Permission::FundsManage)?;
    let fund = details.validated()?;
    database.write(|tx| insert(tx, actor, &fund, None, now))
}

/// Saves the code, name and percentage of fund `id`. The code can change
/// only while the fund is unused. Returns `true` if anything changed.
///
/// # Errors
/// As [`create_fund`], plus [`StorageError::RecordNotFound`] and
/// [`StorageError::CodeLocked`].
pub fn update_fund(
    database: &mut Database,
    actor: &Actor,
    id: i64,
    details: &FundDetails,
    now: DateTime<Utc>,
) -> StorageResult<bool> {
    actor.require(Permission::FundsManage)?;
    let new = details.validated()?;
    database.write(|tx| {
        let c = tx.connection();
        let old = get(c, id)?;
        let mut before = JsonObject::new();
        let mut after = JsonObject::new();
        let mut changed = false;
        if new.code != old.code {
            if is_referenced(c, "funds", id)? {
                return Err(StorageError::CodeLocked {
                    what: WHAT,
                    fields: "code",
                });
            }
            refuse_taken_code(c, &new.code, Some(id))?;
            before = before.string("code", &old.code);
            after = after.string("code", &new.code);
            changed = true;
        }
        if new.name != old.name {
            before = before.string("name", &old.name);
            after = after.string("name", &new.name);
            changed = true;
        }
        if new.set_aside_bp != old.set_aside_bp {
            before = before.number("set_aside_bp", i64::from(old.set_aside_bp));
            after = after.number("set_aside_bp", i64::from(new.set_aside_bp));
            changed = true;
        }
        if !changed {
            return Ok(false);
        }
        c.execute(
            "UPDATE funds SET code = ?1, name = ?2, set_aside_bp = ?3, updated_at = ?4 \
             WHERE id = ?5",
            (&new.code, &new.name, new.set_aside_bp, utc_text(now), id),
        )?;
        record(
            tx,
            actor,
            "funds.update",
            id,
            Some(&before.finish()),
            &after.finish(),
        )?;
        Ok(true)
    })
}

/// Deactivates (`active = false`) or reactivates fund `id`. Returns `true`
/// if it changed. Funds are never deleted.
///
/// # Errors
/// [`StorageError::PermissionDenied`], [`StorageError::RecordNotFound`],
/// [`StorageError::AuditChainBroken`].
pub fn set_fund_active(
    database: &mut Database,
    actor: &Actor,
    id: i64,
    active: bool,
    now: DateTime<Utc>,
) -> StorageResult<bool> {
    actor.require(Permission::FundsManage)?;
    database.write(|tx| {
        let c = tx.connection();
        let old = get(c, id)?;
        if old.is_active == active {
            return Ok(false);
        }
        c.execute(
            "UPDATE funds SET is_active = ?1, updated_at = ?2 WHERE id = ?3",
            (active, utc_text(now), id),
        )?;
        let action = if active {
            "funds.reactivate"
        } else {
            "funds.deactivate"
        };
        record(
            tx,
            actor,
            action,
            id,
            Some(
                &JsonObject::new()
                    .number("is_active", i64::from(old.is_active))
                    .finish(),
            ),
            &JsonObject::new()
                .number("is_active", i64::from(active))
                .finish(),
        )?;
        Ok(true)
    })
}

/// Adds every template fund whose code is missing, with its provisional
/// default percentage, in one transaction. Existing funds, edited or not,
/// are never changed. Returns how many were added (0 on a second run).
///
/// # Errors
/// [`StorageError::PermissionDenied`], [`StorageError::AuditChainBroken`].
pub fn load_fund_template(
    database: &mut Database,
    actor: &Actor,
    now: DateTime<Utc>,
) -> StorageResult<usize> {
    actor.require(Permission::FundsManage)?;
    database.write(|tx| {
        let mut added = 0;
        for (position, template) in (0_i64..).zip(FUND_TEMPLATE.iter()) {
            if code_exists(tx.connection(), template.code, None)? {
                continue;
            }
            let fund = ValidFund {
                code: template.code.to_owned(),
                name: template.name.to_owned(),
                set_aside_bp: template.set_aside_bp,
            };
            insert(tx, actor, &fund, Some(position), now)?;
            added += 1;
        }
        Ok(added)
    })
}

fn insert(
    tx: &AuditedTransaction<'_>,
    actor: &Actor,
    fund: &ValidFund,
    sort_order: Option<i64>,
    now: DateTime<Utc>,
) -> StorageResult<i64> {
    let c = tx.connection();
    refuse_taken_code(c, &fund.code, None)?;
    // Template funds keep the template order; others go after every fund.
    let sort_order = match sort_order {
        Some(position) => position,
        None => c.query_row(
            "SELECT max(coalesce(max(sort_order), 0) + 1, ?1) FROM funds",
            [i64::try_from(FUND_TEMPLATE.len()).unwrap_or(i64::MAX)],
            |row| row.get(0),
        )?,
    };
    let at = utc_text(now);
    c.execute(
        "INSERT INTO funds (code, name, set_aside_bp, is_active, sort_order, created_at, \
         updated_at) VALUES (?1, ?2, ?3, 1, ?4, ?5, ?5)",
        (&fund.code, &fund.name, fund.set_aside_bp, sort_order, &at),
    )?;
    let id = c.last_insert_rowid();
    let after = JsonObject::new()
        .string("code", &fund.code)
        .string("name", &fund.name)
        .number("set_aside_bp", i64::from(fund.set_aside_bp))
        .number("is_active", 1)
        .finish();
    record(tx, actor, "funds.create", id, None, &after)?;
    Ok(id)
}

fn record(
    tx: &AuditedTransaction<'_>,
    actor: &Actor,
    action: &str,
    id: i64,
    before: Option<&str>,
    after: &str,
) -> StorageResult<()> {
    let id = id.to_string();
    let entry = NewAuditEntry::new(action, "fund")
        .by_user(actor.user_id)
        .entity_id(&id)
        .after(after);
    let entry = match before {
        Some(before) => entry.before(before),
        None => entry,
    };
    tx.record(&entry)?;
    Ok(())
}

fn get(connection: &Connection, id: i64) -> StorageResult<Fund> {
    connection
        .query_row(
            "SELECT id, code, name, set_aside_bp, is_active FROM funds WHERE id = ?1",
            [id],
            |row| {
                Ok(Fund {
                    id: row.get(0)?,
                    code: row.get(1)?,
                    name: row.get(2)?,
                    set_aside_bp: row.get(3)?,
                    is_active: row.get(4)?,
                    is_used: false,
                })
            },
        )
        .optional()?
        .ok_or(StorageError::RecordNotFound { what: WHAT })
}

fn code_exists(connection: &Connection, code: &str, except: Option<i64>) -> StorageResult<bool> {
    Ok(connection.query_row(
        "SELECT EXISTS (SELECT 1 FROM funds WHERE code = ?1 AND id IS NOT ?2)",
        (code, except),
        |row| row.get(0),
    )?)
}

fn refuse_taken_code(
    connection: &Connection,
    code: &str,
    except: Option<i64>,
) -> StorageResult<()> {
    if code_exists(connection, code, except)? {
        return Err(StorageError::CodeTaken {
            what: WHAT,
            code: code.to_owned(),
        });
    }
    Ok(())
}
