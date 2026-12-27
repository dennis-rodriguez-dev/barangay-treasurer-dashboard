//! The suppliers directory (M6-02, decision 0021).
//!
//! A supplier is deactivated, never deleted. A voucher keeps its own copy of
//! the payee, so editing a supplier never changes one.
//!
//! Every change needs [`Permission::SuppliersManage`] (the Treasurer),
//! checked here as well as by the command guard, and is audited in the same
//! transaction.

use chrono::{DateTime, Utc};
use rusqlite::{Connection, OptionalExtension, Row};
use treasurer_core::Permission;
use treasurer_core::disbursements::SupplierDetails;

use crate::accounts::escape_like;
use crate::audit::NewAuditEntry;
use crate::database::Database;
use crate::error::{StorageError, StorageResult};
use crate::json::JsonObject;
use crate::users::{Actor, utc_text};

/// A stored supplier.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Supplier {
    /// The row id.
    pub id: i64,
    /// Name, address, TIN and contact number.
    pub details: SupplierDetails,
    /// `false` once deactivated.
    pub is_active: bool,
}

const WHAT: &str = "supplier";
const SELECT: &str = "SELECT id, name, address, tin, contact_number, is_active FROM suppliers";

fn row(row: &Row<'_>) -> rusqlite::Result<Supplier> {
    Ok(Supplier {
        id: row.get(0)?,
        details: SupplierDetails {
            name: row.get(1)?,
            address: row.get(2)?,
            tin: row.get(3)?,
            contact_number: row.get(4)?,
        },
        is_active: row.get(5)?,
    })
}

/// The suppliers whose name or TIN contains `query` (all of them if it is
/// empty), active ones first, then by name.
pub fn search_suppliers(connection: &Connection, query: &str) -> StorageResult<Vec<Supplier>> {
    let pattern = format!("%{}%", escape_like(query.trim()));
    let mut statement = connection.prepare(&format!(
        "{SELECT} WHERE name LIKE ?1 ESCAPE '\\' OR tin LIKE ?1 ESCAPE '\\' \
         ORDER BY is_active DESC, name COLLATE NOCASE"
    ))?;
    Ok(statement
        .query_map([pattern], row)?
        .collect::<Result<_, _>>()?)
}

/// How many suppliers exist.
pub fn supplier_count(connection: &Connection) -> StorageResult<i64> {
    Ok(connection.query_row("SELECT count(*) FROM suppliers", [], |row| row.get(0))?)
}

/// Supplier `id`.
pub(crate) fn get_supplier(connection: &Connection, id: i64) -> StorageResult<Supplier> {
    connection
        .query_row(&format!("{SELECT} WHERE id = ?1"), [id], row)
        .optional()?
        .ok_or(StorageError::RecordNotFound { what: WHAT })
}

/// Adds a supplier and returns its id.
///
/// # Errors
/// [`StorageError::PermissionDenied`] without `suppliers.manage`; a rule
/// error for an invalid field; [`StorageError::SupplierTaken`];
/// [`StorageError::AuditChainBroken`] while the audit log failed its check.
pub fn create_supplier(
    database: &mut Database,
    actor: &Actor,
    details: &SupplierDetails,
    now: DateTime<Utc>,
) -> StorageResult<i64> {
    actor.require(Permission::SuppliersManage)?;
    let new = details.validated()?;
    database.write(|tx| {
        let c = tx.connection();
        refuse_taken(c, &new.name, None)?;
        c.execute(
            "INSERT INTO suppliers (name, address, tin, contact_number, created_by_user_id, \
             created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)",
            (
                &new.name,
                &new.address,
                &new.tin,
                &new.contact_number,
                actor.user_id,
                utc_text(now),
            ),
        )?;
        let id = c.last_insert_rowid();
        tx.record(
            &NewAuditEntry::new("suppliers.create", WHAT)
                .by_user(actor.user_id)
                .entity_id(&id.to_string())
                .after(&details_json(&new)),
        )?;
        Ok(id)
    })
}

/// Saves the details of supplier `id`. Returns `true` if anything changed.
///
/// # Errors
/// As [`create_supplier`], plus [`StorageError::RecordNotFound`].
pub fn update_supplier(
    database: &mut Database,
    actor: &Actor,
    id: i64,
    details: &SupplierDetails,
    now: DateTime<Utc>,
) -> StorageResult<bool> {
    actor.require(Permission::SuppliersManage)?;
    let new = details.validated()?;
    database.write(|tx| {
        let c = tx.connection();
        let old = get_supplier(c, id)?.details;
        if old == new {
            return Ok(false);
        }
        refuse_taken(c, &new.name, Some(id))?;
        c.execute(
            "UPDATE suppliers SET name = ?1, address = ?2, tin = ?3, contact_number = ?4, \
             updated_at = ?5 WHERE id = ?6",
            (
                &new.name,
                &new.address,
                &new.tin,
                &new.contact_number,
                utc_text(now),
                id,
            ),
        )?;
        tx.record(
            &NewAuditEntry::new("suppliers.update", WHAT)
                .by_user(actor.user_id)
                .entity_id(&id.to_string())
                .before(&details_json(&old))
                .after(&details_json(&new)),
        )?;
        Ok(true)
    })
}

/// Deactivates supplier `id`, so no new voucher can use it, or activates it
/// again. Returns `true` if it changed. There is no delete.
///
/// # Errors
/// [`StorageError::PermissionDenied`], [`StorageError::RecordNotFound`] or
/// [`StorageError::AuditChainBroken`].
pub fn set_supplier_active(
    database: &mut Database,
    actor: &Actor,
    id: i64,
    active: bool,
    now: DateTime<Utc>,
) -> StorageResult<bool> {
    actor.require(Permission::SuppliersManage)?;
    database.write(|tx| {
        let c = tx.connection();
        let old = get_supplier(c, id)?;
        if old.is_active == active {
            return Ok(false);
        }
        c.execute(
            "UPDATE suppliers SET is_active = ?1, updated_at = ?2 WHERE id = ?3",
            (active, utc_text(now), id),
        )?;
        let state = |active: bool| {
            JsonObject::new()
                .string("name", &old.details.name)
                .raw("active", if active { "true" } else { "false" })
                .finish()
        };
        let action = if active {
            "suppliers.reactivate"
        } else {
            "suppliers.deactivate"
        };
        tx.record(
            &NewAuditEntry::new(action, WHAT)
                .by_user(actor.user_id)
                .entity_id(&id.to_string())
                .before(&state(old.is_active))
                .after(&state(active)),
        )?;
        Ok(true)
    })
}

fn refuse_taken(connection: &Connection, name: &str, except: Option<i64>) -> StorageResult<()> {
    let taken: bool = connection.query_row(
        "SELECT EXISTS (SELECT 1 FROM suppliers WHERE name = ?1 COLLATE NOCASE AND id IS NOT ?2)",
        (name, except),
        |row| row.get(0),
    )?;
    if taken {
        return Err(StorageError::SupplierTaken);
    }
    Ok(())
}

fn details_json(details: &SupplierDetails) -> String {
    JsonObject::new()
        .string("name", &details.name)
        .string("address", &details.address)
        .string("tin", &details.tin)
        .string("contact_number", &details.contact_number)
        .finish()
}
