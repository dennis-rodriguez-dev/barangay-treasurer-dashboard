//! The barangay's bank accounts (M3-01, decision 0017).
//!
//! An account is deactivated, never deleted. Once it has an opening balance,
//! a deposit, a bank credit or a voucher, its bank and number are fixed. It is
//! not tied to a fund.
//!
//! Every change needs [`Permission::BankReconcile`] (the Treasurer), checked
//! here as well as by the command guard, and is audited in the same
//! transaction.

use chrono::{DateTime, Utc};
use rusqlite::{Connection, OptionalExtension, Row};
use treasurer_core::deposits::{BankAccountDetails, account_key};
use treasurer_core::{Money, Permission};

use crate::audit::NewAuditEntry;
use crate::database::Database;
use crate::error::{StorageError, StorageResult};
use crate::json::JsonObject;
use crate::users::{Actor, utc_text};

/// A stored bank account.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BankAccount {
    /// The row id.
    pub id: i64,
    /// Bank, branch, name and number.
    pub details: BankAccountDetails,
    /// Its balance on the first day of the start month.
    pub opening: Money,
    /// `false` once deactivated.
    pub is_active: bool,
    /// `true` once it has an opening balance, a deposit, a bank credit or a
    /// voucher, so its bank and number are fixed.
    pub is_used: bool,
}

impl BankAccount {
    /// The bank and number, for lists and printouts.
    pub fn label(&self) -> String {
        format!("{} {}", self.details.bank_name, self.details.account_number)
    }
}

const WHAT: &str = "bank account";
const SELECT: &str = "SELECT id, bank_name, branch, account_name, account_number, \
     opening_centavos, is_active, opening_centavos <> 0 OR EXISTS ( \
         SELECT 1 FROM deposits d WHERE d.bank_account_id = bank_accounts.id) \
     OR EXISTS (SELECT 1 FROM bank_credits c WHERE c.bank_account_id = bank_accounts.id) \
     OR EXISTS (SELECT 1 FROM vouchers v WHERE v.bank_account_id = bank_accounts.id) \
     FROM bank_accounts";

fn row(row: &Row<'_>) -> rusqlite::Result<BankAccount> {
    Ok(BankAccount {
        id: row.get(0)?,
        details: BankAccountDetails {
            bank_name: row.get(1)?,
            branch: row.get(2)?,
            account_name: row.get(3)?,
            account_number: row.get(4)?,
        },
        opening: Money::from_centavos(row.get(5)?),
        is_active: row.get(6)?,
        is_used: row.get(7)?,
    })
}

/// Every bank account, active ones first, then by bank and number.
pub fn list_bank_accounts(connection: &Connection) -> StorageResult<Vec<BankAccount>> {
    let mut statement = connection.prepare(&format!(
        "{SELECT} ORDER BY is_active DESC, bank_name COLLATE NOCASE, account_number"
    ))?;
    Ok(statement.query_map([], row)?.collect::<Result<_, _>>()?)
}

/// Bank account `id`.
pub(crate) fn get_bank_account(connection: &Connection, id: i64) -> StorageResult<BankAccount> {
    connection
        .query_row(&format!("{SELECT} WHERE id = ?1"), [id], row)
        .optional()?
        .ok_or(StorageError::RecordNotFound { what: WHAT })
}

/// Adds a bank account and returns its id. Its opening balance is zero until
/// the opening balances are saved.
///
/// # Errors
/// [`StorageError::PermissionDenied`] without `bank.reconcile`; a rule error
/// for an invalid field; [`StorageError::BankAccountTaken`];
/// [`StorageError::AuditChainBroken`] while the audit log failed its check.
pub fn create_bank_account(
    database: &mut Database,
    actor: &Actor,
    details: &BankAccountDetails,
    now: DateTime<Utc>,
) -> StorageResult<i64> {
    actor.require(Permission::BankReconcile)?;
    let new = details.validated()?;
    database.write(|tx| {
        let c = tx.connection();
        refuse_taken(c, &new, None)?;
        c.execute(
            "INSERT INTO bank_accounts (bank_name, branch, account_name, account_number, \
             created_by_user_id, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)",
            (
                &new.bank_name,
                &new.branch,
                &new.account_name,
                &new.account_number,
                actor.user_id,
                utc_text(now),
            ),
        )?;
        let id = c.last_insert_rowid();
        let entity_id = id.to_string();
        tx.record(
            &NewAuditEntry::new("bank_accounts.create", "bank_account")
                .by_user(actor.user_id)
                .entity_id(&entity_id)
                .after(&details_json(&new)),
        )?;
        Ok(id)
    })
}

/// Saves the details of bank account `id`. Returns `true` if anything
/// changed.
///
/// # Errors
/// As [`create_bank_account`], plus [`StorageError::RecordNotFound`] and
/// [`StorageError::CodeLocked`] when a used account's bank or number would
/// change.
pub fn update_bank_account(
    database: &mut Database,
    actor: &Actor,
    id: i64,
    details: &BankAccountDetails,
    now: DateTime<Utc>,
) -> StorageResult<bool> {
    actor.require(Permission::BankReconcile)?;
    let new = details.validated()?;
    database.write(|tx| {
        let c = tx.connection();
        let old = get_bank_account(c, id)?;
        if old.details == new {
            return Ok(false);
        }
        if old.is_used
            && (old.details.bank_name != new.bank_name
                || old.details.account_number != new.account_number)
        {
            return Err(StorageError::CodeLocked {
                what: WHAT,
                fields: "bank and account number",
            });
        }
        refuse_taken(c, &new, Some(id))?;
        c.execute(
            "UPDATE bank_accounts SET bank_name = ?1, branch = ?2, account_name = ?3, \
             account_number = ?4, updated_at = ?5 WHERE id = ?6",
            (
                &new.bank_name,
                &new.branch,
                &new.account_name,
                &new.account_number,
                utc_text(now),
                id,
            ),
        )?;
        let entity_id = id.to_string();
        tx.record(
            &NewAuditEntry::new("bank_accounts.update", "bank_account")
                .by_user(actor.user_id)
                .entity_id(&entity_id)
                .before(&details_json(&old.details))
                .after(&details_json(&new)),
        )?;
        Ok(true)
    })
}

/// Deactivates bank account `id`, so no new deposit can use it, or activates
/// it again. Returns `true` if it changed.
///
/// # Errors
/// [`StorageError::PermissionDenied`], [`StorageError::RecordNotFound`] or
/// [`StorageError::AuditChainBroken`].
pub fn set_bank_account_active(
    database: &mut Database,
    actor: &Actor,
    id: i64,
    active: bool,
    now: DateTime<Utc>,
) -> StorageResult<bool> {
    actor.require(Permission::BankReconcile)?;
    database.write(|tx| {
        let c = tx.connection();
        let old = get_bank_account(c, id)?;
        if old.is_active == active {
            return Ok(false);
        }
        c.execute(
            "UPDATE bank_accounts SET is_active = ?1, updated_at = ?2 WHERE id = ?3",
            (active, utc_text(now), id),
        )?;
        let state = |active: bool| {
            JsonObject::new()
                .string("account", &old.label())
                .raw("active", if active { "true" } else { "false" })
                .finish()
        };
        let entity_id = id.to_string();
        let action = if active {
            "bank_accounts.activate"
        } else {
            "bank_accounts.deactivate"
        };
        tx.record(
            &NewAuditEntry::new(action, "bank_account")
                .by_user(actor.user_id)
                .entity_id(&entity_id)
                .before(&state(old.is_active))
                .after(&state(active)),
        )?;
        Ok(true)
    })
}

/// Refuses the same number at the same bank, however its dashes and capitals
/// were typed.
fn refuse_taken(
    connection: &Connection,
    new: &BankAccountDetails,
    except: Option<i64>,
) -> StorageResult<()> {
    let taken: bool = connection.query_row(
        "SELECT EXISTS (SELECT 1 FROM bank_accounts WHERE bank_name = ?1 COLLATE NOCASE \
         AND replace(account_number, '-', '') = ?2 AND id IS NOT ?3)",
        (&new.bank_name, account_key(&new.account_number), except),
        |row| row.get(0),
    )?;
    if taken {
        return Err(StorageError::BankAccountTaken);
    }
    Ok(())
}

fn details_json(details: &BankAccountDetails) -> String {
    JsonObject::new()
        .string("bank", &details.bank_name)
        .string("branch", &details.branch)
        .string("account_name", &details.account_name)
        .string("account_number", &details.account_number)
        .finish()
}
