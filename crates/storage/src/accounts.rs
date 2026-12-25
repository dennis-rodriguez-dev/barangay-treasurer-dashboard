//! The chart of accounts (M1-12, decisions 0011 and 0013).
//!
//! A flat list of income and expense codes. Accounts are never deleted:
//! they can be deactivated and reactivated. The title can always be
//! edited; the code and the class only while no other record refers to the
//! account ([`crate::references`]). Loading the bundled standard list adds
//! only the codes that are missing and never changes an existing account.
//!
//! Every change needs [`Permission::AccountsManage`] (the Treasurer,
//! decision 0006), checked here as well as by the command guard, and is
//! audited in the same transaction with the before and after values of the
//! changed fields only. A save that changes nothing writes nothing.

use chrono::{DateTime, Utc};
use rusqlite::{Connection, OptionalExtension};
use treasurer_core::Permission;
use treasurer_core::accounts::{AccountClass, AccountDetails, ValidAccount, seed_accounts};

use crate::audit::{AuditedTransaction, NewAuditEntry};
use crate::database::Database;
use crate::error::{StorageError, StorageResult};
use crate::json::JsonObject;
use crate::references::{is_referenced, referenced_ids};
use crate::users::{Actor, utc_text};

/// A stored account.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    /// The row id.
    pub id: i64,
    /// The code, in capitals.
    pub code: String,
    /// The title.
    pub title: String,
    /// Income or expense.
    pub class: AccountClass,
    /// `false` once deactivated.
    pub is_active: bool,
    /// `true` if other records refer to the account, so its code and class
    /// are fixed.
    pub is_used: bool,
}

const WHAT: &str = "account";

/// The accounts whose code or title contains `query` (not case-sensitive),
/// ordered by code. An empty query lists every account. Accounts of a
/// class version 1.0 does not offer are left out.
pub fn search_accounts(connection: &Connection, query: &str) -> StorageResult<Vec<Account>> {
    let pattern = format!("%{}%", escape_like(query.trim()));
    let used = referenced_ids(connection, "accounts")?;
    let mut statement = connection.prepare(
        "SELECT id, code, title, account_class, is_active FROM accounts \
         WHERE code LIKE ?1 ESCAPE '\\' OR title LIKE ?1 ESCAPE '\\' ORDER BY code",
    )?;
    let rows = statement.query_map([&pattern], |row| {
        Ok((
            row.get::<_, i64>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, String>(2)?,
            row.get::<_, String>(3)?,
            row.get::<_, bool>(4)?,
        ))
    })?;
    let mut accounts = Vec::new();
    for row in rows {
        let (id, code, title, class, is_active) = row?;
        if let Some(class) = AccountClass::from_key(&class) {
            accounts.push(Account {
                is_used: used.contains(&id),
                id,
                code,
                title,
                class,
                is_active,
            });
        }
    }
    Ok(accounts)
}

/// How many accounts exist.
pub fn account_count(connection: &Connection) -> StorageResult<i64> {
    Ok(connection.query_row("SELECT count(*) FROM accounts", [], |row| row.get(0))?)
}

/// Adds an account. Its code must be new. Returns its id.
///
/// # Errors
/// [`StorageError::PermissionDenied`] without `accounts.manage`; a rule
/// error for an invalid field; [`StorageError::CodeTaken`];
/// [`StorageError::AuditChainBroken`] while the audit log failed its check.
pub fn create_account(
    database: &mut Database,
    actor: &Actor,
    details: &AccountDetails,
    now: DateTime<Utc>,
) -> StorageResult<i64> {
    actor.require(Permission::AccountsManage)?;
    let account = details.validated()?;
    database.write(|tx| insert(tx, actor, &account, now))
}

/// Saves the title of account `id`, and its code and class while it is
/// unused. Returns `true` if anything changed.
///
/// # Errors
/// As [`create_account`], plus [`StorageError::RecordNotFound`] and
/// [`StorageError::CodeLocked`].
pub fn update_account(
    database: &mut Database,
    actor: &Actor,
    id: i64,
    details: &AccountDetails,
    now: DateTime<Utc>,
) -> StorageResult<bool> {
    actor.require(Permission::AccountsManage)?;
    let new = details.validated()?;
    database.write(|tx| {
        let c = tx.connection();
        let old = get(c, id)?;
        let mut before = JsonObject::new();
        let mut after = JsonObject::new();
        let code_or_class = new.code != old.code || new.class != old.class;
        if code_or_class && is_referenced(c, "accounts", id)? {
            return Err(StorageError::CodeLocked {
                what: WHAT,
                fields: "code and class",
            });
        }
        if new.code != old.code {
            refuse_taken_code(c, &new.code, Some(id))?;
            before = before.string("code", &old.code);
            after = after.string("code", &new.code);
        }
        if new.title != old.title {
            before = before.string("title", &old.title);
            after = after.string("title", &new.title);
        }
        if new.class != old.class {
            before = before
                .string("account_class", old.class.key())
                .string("normal_balance", old.class.normal_balance());
            after = after
                .string("account_class", new.class.key())
                .string("normal_balance", new.class.normal_balance());
        }
        if !code_or_class && new.title == old.title {
            return Ok(false);
        }
        c.execute(
            "UPDATE accounts SET code = ?1, title = ?2, account_class = ?3, normal_balance = ?4, \
             updated_at = ?5 WHERE id = ?6",
            (
                &new.code,
                &new.title,
                new.class.key(),
                new.class.normal_balance(),
                utc_text(now),
                id,
            ),
        )?;
        record(
            tx,
            actor,
            "accounts.update",
            id,
            Some(&before.finish()),
            &after.finish(),
        )?;
        Ok(true)
    })
}

/// Deactivates (`active = false`) or reactivates account `id`. Returns
/// `true` if it changed. Accounts are never deleted.
///
/// # Errors
/// [`StorageError::PermissionDenied`], [`StorageError::RecordNotFound`],
/// [`StorageError::AuditChainBroken`].
pub fn set_account_active(
    database: &mut Database,
    actor: &Actor,
    id: i64,
    active: bool,
    now: DateTime<Utc>,
) -> StorageResult<bool> {
    actor.require(Permission::AccountsManage)?;
    database.write(|tx| {
        let c = tx.connection();
        let old = get(c, id)?;
        if old.is_active == active {
            return Ok(false);
        }
        c.execute(
            "UPDATE accounts SET is_active = ?1, updated_at = ?2 WHERE id = ?3",
            (active, utc_text(now), id),
        )?;
        let action = if active {
            "accounts.reactivate"
        } else {
            "accounts.deactivate"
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

/// Adds every account of the bundled standard list whose code is missing,
/// in one transaction. Existing accounts, edited or not, are never changed.
/// Returns how many were added (0 on a second run).
///
/// # Errors
/// [`StorageError::PermissionDenied`], [`StorageError::AuditChainBroken`].
pub fn load_account_seed(
    database: &mut Database,
    actor: &Actor,
    now: DateTime<Utc>,
) -> StorageResult<usize> {
    actor.require(Permission::AccountsManage)?;
    let seed = seed_accounts()?;
    database.write(|tx| {
        let mut added = 0;
        for account in &seed {
            if code_exists(tx.connection(), &account.code, None)? {
                continue;
            }
            insert(tx, actor, account, now)?;
            added += 1;
        }
        Ok(added)
    })
}

fn insert(
    tx: &AuditedTransaction<'_>,
    actor: &Actor,
    account: &ValidAccount,
    now: DateTime<Utc>,
) -> StorageResult<i64> {
    let c = tx.connection();
    refuse_taken_code(c, &account.code, None)?;
    let at = utc_text(now);
    c.execute(
        "INSERT INTO accounts (code, title, account_class, normal_balance, parent_id, \
         is_active, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, NULL, 1, ?5, ?5)",
        (
            &account.code,
            &account.title,
            account.class.key(),
            account.class.normal_balance(),
            &at,
        ),
    )?;
    let id = c.last_insert_rowid();
    let after = JsonObject::new()
        .string("code", &account.code)
        .string("title", &account.title)
        .string("account_class", account.class.key())
        .string("normal_balance", account.class.normal_balance())
        .number("is_active", 1)
        .finish();
    record(tx, actor, "accounts.create", id, None, &after)?;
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
    let entry = NewAuditEntry::new(action, "account")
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

fn get(connection: &Connection, id: i64) -> StorageResult<Account> {
    let row: Option<(String, String, String, bool)> = connection
        .query_row(
            "SELECT code, title, account_class, is_active FROM accounts WHERE id = ?1",
            [id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )
        .optional()?;
    let (code, title, class, is_active) = row.ok_or(StorageError::RecordNotFound { what: WHAT })?;
    // An account of a class version 1.0 does not offer is not managed
    // here.
    let class =
        AccountClass::from_key(&class).ok_or(StorageError::RecordNotFound { what: WHAT })?;
    Ok(Account {
        id,
        code,
        title,
        class,
        is_active,
        is_used: false,
    })
}

fn code_exists(connection: &Connection, code: &str, except: Option<i64>) -> StorageResult<bool> {
    Ok(connection.query_row(
        "SELECT EXISTS (SELECT 1 FROM accounts WHERE code = ?1 AND id IS NOT ?2)",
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

/// `text` with the LIKE wildcards `%` and `_` (and the escape `\`) made
/// literal.
pub(crate) fn escape_like(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for c in text.chars() {
        if matches!(c, '%' | '_' | '\\') {
            escaped.push('\\');
        }
        escaped.push(c);
    }
    escaped
}
