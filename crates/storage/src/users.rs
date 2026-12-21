//! User accounts and roles (M1-05 + M1-06, decision 0006).
//!
//! Every change is made through [`Database::write`] with its audit entry in
//! the same transaction. Audit values are built from an explicit list of
//! safe fields ([`user_audit_json`]); password hashes and recovery-code
//! hashes are never put in them.
//!
//! Rules:
//!
//! - The first Administrator can be created only while no Administrator
//!   exists (first-run setup, M1-14).
//! - There is always at least one active Administrator: deactivating, or
//!   giving another role to, the last one is refused.
//! - Only the Administrator and Treasurer roles can be given to an account
//!   ([`Role::ASSIGNABLE`], decision 0011). Existing Encoder and Viewer
//!   accounts keep working and can be moved to an assignable role.
//! - Administrator accounts have a recovery code; other accounts do not.
//!   Their password is reset by an Administrator ([`reset_password`],
//!   M1-13), which changes only the account and its sessions.
//! - Every other change needs the acting user's role to hold
//!   [`Permission::UsersManage`], checked here as well as by the command
//!   guard (M1-08).

use chrono::{DateTime, Utc};
use rusqlite::{Connection, OptionalExtension};
use treasurer_core::auth::{CredentialHasher, RecoveryCode, TemporaryPassword, check_new_password};
use treasurer_core::{Permission, Role};

use crate::audit::{AuditedTransaction, NewAuditEntry};
use crate::database::Database;
use crate::error::{StorageError, StorageResult};

/// Most characters in a username.
pub const MAX_USERNAME_CHARS: usize = 32;

/// Most characters in a full name.
pub const MAX_FULL_NAME_CHARS: usize = 100;

/// Who is doing something: the signed-in user and their role.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Actor {
    /// The user's id.
    pub user_id: i64,
    /// The user's role.
    pub role: Role,
}

impl Actor {
    /// Refuses with [`StorageError::PermissionDenied`] unless the role holds
    /// `permission`.
    pub fn require(&self, permission: Permission) -> StorageResult<()> {
        if self.role.allows(permission) {
            Ok(())
        } else {
            Err(StorageError::PermissionDenied)
        }
    }
}

/// A user account, without its password or recovery-code hash.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct User {
    /// The id.
    pub id: i64,
    /// The login name (not case-sensitive).
    pub username: String,
    /// The person's full name.
    pub full_name: String,
    /// The role.
    pub role: Role,
    /// `false` once deactivated. Deactivated accounts cannot log in.
    pub is_active: bool,
    /// `true` if the password must be changed at the next login.
    pub must_change_password: bool,
}

/// Details of a new account.
#[derive(Debug, Clone, Copy)]
pub struct NewUser<'a> {
    /// The login name.
    pub username: &'a str,
    /// The person's full name.
    pub full_name: &'a str,
    /// The role.
    pub role: Role,
    /// The first password. Accounts made by an Administrator must change it
    /// at their first login.
    pub password: &'a str,
}

/// A created account, with its recovery code if it is an Administrator.
/// The code is shown once and never stored in readable form.
#[derive(Debug)]
pub struct CreatedUser {
    /// The account.
    pub user: User,
    /// The recovery code to print, for an Administrator.
    pub recovery_code: Option<RecoveryCode>,
}

/// Creates the first Administrator during first-run setup. Refused with
/// [`StorageError::AdministratorExists`] if an Administrator already exists,
/// active or not. Audited as a system event (no acting user).
pub fn create_first_administrator(
    database: &mut Database,
    hasher: &CredentialHasher,
    username: &str,
    full_name: &str,
    password: &str,
) -> StorageResult<CreatedUser> {
    let details = NewUser {
        username,
        full_name,
        role: Role::Administrator,
        password,
    };
    let prepared = prepare(hasher, &details)?;
    database.write(|tx| {
        let administrators: i64 = tx.connection().query_row(
            "SELECT count(*) FROM users JOIN roles ON roles.id = users.role_id \
             WHERE roles.key = 'administrator'",
            [],
            |row| row.get(0),
        )?;
        if administrators > 0 {
            return Err(StorageError::AdministratorExists);
        }
        insert(tx, None, &details, &prepared, false)
    })
}

/// Creates an account. The acting user needs [`Permission::UsersManage`].
/// The new user must change the password at the first login.
pub fn create_user(
    database: &mut Database,
    hasher: &CredentialHasher,
    actor: &Actor,
    details: &NewUser<'_>,
) -> StorageResult<CreatedUser> {
    actor.require(Permission::UsersManage)?;
    require_assignable(details.role)?;
    let prepared = prepare(hasher, details)?;
    database.write(|tx| insert(tx, Some(actor.user_id), details, &prepared, true))
}

/// Gives an account another role. The acting user needs
/// [`Permission::UsersManage`]. Refused if it would leave no active
/// Administrator. An account that becomes an Administrator gets a new
/// recovery code, returned to print; one that stops being an Administrator
/// loses its code.
pub fn change_role(
    database: &mut Database,
    hasher: &CredentialHasher,
    actor: &Actor,
    user_id: i64,
    role: Role,
) -> StorageResult<Option<RecoveryCode>> {
    actor.require(Permission::UsersManage)?;
    require_assignable(role)?;
    let new_code = match role {
        Role::Administrator => Some(RecoveryCode::generate()?),
        _ => None,
    };
    let new_code_hash = new_code
        .as_ref()
        .map(|code| hasher.hash(code.as_str()))
        .transpose()?;
    let changed = database.write(|tx| {
        let c = tx.connection();
        let user = get_user(c, user_id)?;
        if user.role == role {
            return Ok(false);
        }
        if user.role == Role::Administrator && user.is_active {
            refuse_if_last_administrator(c)?;
        }
        let before = user_audit_json(c, user_id)?;
        c.execute(
            "UPDATE users SET role_id = (SELECT id FROM roles WHERE key = ?1), \
             recovery_code_hash = ?2, updated_at = ?3 WHERE id = ?4",
            (role.key(), &new_code_hash, utc_text(Utc::now()), user_id),
        )?;
        let after = user_audit_json(c, user_id)?;
        let id = user_id.to_string();
        tx.record(
            &NewAuditEntry::new("users.change_role", "user")
                .by_user(actor.user_id)
                .entity_id(&id)
                .before(&before)
                .after(&after),
        )?;
        if new_code.is_some() {
            tx.record(
                &NewAuditEntry::new("auth.recovery_issued", "user")
                    .by_user(actor.user_id)
                    .entity_id(&id),
            )?;
        }
        Ok(true)
    })?;
    Ok(if changed { new_code } else { None })
}

/// Deactivates an account. The acting user needs
/// [`Permission::UsersManage`]. Refused if it is the last active
/// Administrator. Accounts are never deleted, so the audit log keeps
/// pointing at them.
pub fn deactivate(database: &mut Database, actor: &Actor, user_id: i64) -> StorageResult<()> {
    actor.require(Permission::UsersManage)?;
    database.write(|tx| {
        let c = tx.connection();
        let user = get_user(c, user_id)?;
        if !user.is_active {
            return Ok(());
        }
        if user.role == Role::Administrator {
            refuse_if_last_administrator(c)?;
        }
        let before = user_audit_json(c, user_id)?;
        c.execute(
            "UPDATE users SET is_active = 0, updated_at = ?1 WHERE id = ?2",
            (utc_text(Utc::now()), user_id),
        )?;
        let after = user_audit_json(c, user_id)?;
        let id = user_id.to_string();
        tx.record(
            &NewAuditEntry::new("users.deactivate", "user")
                .by_user(actor.user_id)
                .entity_id(&id)
                .before(&before)
                .after(&after),
        )?;
        // A deactivated user's open session ends now.
        end_open_sessions(
            tx,
            Some(user_id),
            "locked",
            "deactivated",
            Utc::now(),
            Some(actor.user_id),
        )?;
        Ok(())
    })
}

/// Resets the password of an account that is not an Administrator, for a
/// user who forgot it (M1-13). The acting user needs
/// [`Permission::UsersManage`]. Returns a new random temporary password to
/// hand over once; only its hash is stored, and it is never audited or
/// logged. The account must choose its own password at the next login, its
/// lockout is cleared and its open session ends. Nothing but the account,
/// its sessions and their `users.*` and `auth.*` audit entries changes.
///
/// Administrators reset their own password with their recovery code, so an
/// Administrator account, the acting user's own account and a deactivated
/// account are refused.
pub fn reset_password(
    database: &mut Database,
    hasher: &CredentialHasher,
    actor: &Actor,
    user_id: i64,
    now: DateTime<Utc>,
) -> StorageResult<TemporaryPassword> {
    actor.require(Permission::UsersManage)?;
    let refused = |reason| Err(StorageError::PasswordResetNotAllowed { reason });
    let user = get_user(database.connection(), user_id)?;
    if user.id == actor.user_id {
        return refused("change your own password under Change password instead");
    }
    if user.role == Role::Administrator {
        return refused("an Administrator resets their password with their recovery code");
    }
    if !user.is_active {
        return refused("the account is deactivated");
    }
    // The slow hashing happens before the write transaction starts.
    let temporary = TemporaryPassword::generate()?;
    let password_hash = hasher.hash(temporary.as_str())?;
    database.write(|tx| {
        let c = tx.connection();
        let before = user_audit_json(c, user_id)?;
        c.execute(
            "UPDATE users SET password_hash = ?1, must_change_password = 1, \
             failed_attempts = 0, locked_until = NULL, updated_at = ?2 WHERE id = ?3",
            (&password_hash, utc_text(now), user_id),
        )?;
        let after = user_audit_json(c, user_id)?;
        let id = user_id.to_string();
        tx.record(
            &NewAuditEntry::new("users.password_reset", "user")
                .by_user(actor.user_id)
                .entity_id(&id)
                .before(&before)
                .after(&after),
        )?;
        // Whoever was using the old password is signed out now.
        end_open_sessions(
            tx,
            Some(user_id),
            "locked",
            "password_reset",
            now,
            Some(actor.user_id),
        )?;
        Ok(())
    })?;
    Ok(temporary)
}

/// Every account, active ones first, then by role and username.
pub fn list_users(connection: &Connection) -> StorageResult<Vec<User>> {
    let mut statement = connection.prepare(
        "SELECT users.id, username, full_name, roles.key, is_active, must_change_password \
         FROM users JOIN roles ON roles.id = users.role_id \
         ORDER BY is_active DESC, roles.id, username",
    )?;
    let users = statement
        .query_map([], user_from_row)?
        .collect::<Result<_, _>>()?;
    Ok(users)
}

/// The account with this id.
pub fn get_user(connection: &Connection, user_id: i64) -> StorageResult<User> {
    connection
        .query_row(
            "SELECT users.id, username, full_name, roles.key, is_active, must_change_password \
             FROM users JOIN roles ON roles.id = users.role_id WHERE users.id = ?1",
            [user_id],
            user_from_row,
        )
        .optional()?
        .ok_or(StorageError::UserNotFound)
}

/// The number of active Administrators.
pub fn active_administrators(connection: &Connection) -> StorageResult<i64> {
    Ok(connection.query_row(
        "SELECT count(*) FROM users JOIN roles ON roles.id = users.role_id \
         WHERE roles.key = 'administrator' AND users.is_active = 1",
        [],
        |row| row.get(0),
    )?)
}

pub(crate) fn user_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<User> {
    let role_key: String = row.get(3)?;
    let role = Role::from_key(&role_key).ok_or_else(|| {
        rusqlite::Error::FromSqlConversionFailure(
            3,
            rusqlite::types::Type::Text,
            "unknown role".into(),
        )
    })?;
    Ok(User {
        id: row.get(0)?,
        username: row.get(1)?,
        full_name: row.get(2)?,
        role,
        is_active: row.get(4)?,
        must_change_password: row.get(5)?,
    })
}

/// The account's audit values: only safe fields, never a hash. Field names
/// avoid "password" and "recovery_code", which the audit writer refuses.
pub(crate) fn user_audit_json(connection: &Connection, user_id: i64) -> StorageResult<String> {
    Ok(connection.query_row(
        "SELECT json_object(\
             'username', users.username, \
             'full_name', users.full_name, \
             'role', roles.key, \
             'active', json(CASE users.is_active WHEN 1 THEN 'true' ELSE 'false' END), \
             'change_required_at_login', \
                 json(CASE users.must_change_password WHEN 1 THEN 'true' ELSE 'false' END), \
             'recovery_set', \
                 json(CASE WHEN users.recovery_code_hash IS NULL THEN 'false' ELSE 'true' END)) \
         FROM users JOIN roles ON roles.id = users.role_id WHERE users.id = ?1",
        [user_id],
        |row| row.get(0),
    )?)
}

/// A UTC time as stored: `YYYY-MM-DDTHH:MM:SSZ`.
pub(crate) fn utc_text(time: DateTime<Utc>) -> String {
    time.format("%Y-%m-%dT%H:%M:%SZ").to_string()
}

/// Ends every open session (of one user, or of everyone) with `reason` (a
/// `sessions.end_reason` value), recording one audit entry per session with
/// `cause` (for example `deactivated`). Used for replaced, deactivated and
/// stale sessions.
pub(crate) fn end_open_sessions(
    tx: &AuditedTransaction<'_>,
    user_id: Option<i64>,
    reason: &str,
    cause: &str,
    now: DateTime<Utc>,
    by_user: Option<i64>,
) -> StorageResult<usize> {
    let c = tx.connection();
    let open: Vec<(String, i64)> = {
        let mut statement = c.prepare(
            "SELECT id, user_id FROM sessions \
             WHERE ended_at IS NULL AND (?1 IS NULL OR user_id = ?1)",
        )?;
        statement
            .query_map([user_id], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect::<Result<_, _>>()?
    };
    let now_text = utc_text(now);
    for (session_id, owner) in &open {
        c.execute(
            "UPDATE sessions SET ended_at = ?1, end_reason = ?2 WHERE id = ?3",
            (&now_text, reason, session_id),
        )?;
        let after: String = c.query_row(
            "SELECT json_object('end_reason', ?1, 'cause', ?2)",
            [reason, cause],
            |row| row.get(0),
        )?;
        let owner = owner.to_string();
        let mut entry = NewAuditEntry::new("auth.session_closed", "user")
            .entity_id(&owner)
            .after(&after);
        if let Some(by_user) = by_user {
            entry = entry.by_user(by_user);
        }
        tx.record(&entry)?;
    }
    Ok(open.len())
}

pub(crate) struct Prepared {
    password_hash: String,
    recovery_code: Option<RecoveryCode>,
    recovery_code_hash: Option<String>,
}

/// Validates the details and does the slow hashing before the write
/// transaction starts, so the database is not locked while hashing.
pub(crate) fn prepare(hasher: &CredentialHasher, details: &NewUser<'_>) -> StorageResult<Prepared> {
    check_username(details.username)?;
    check_full_name(details.full_name)?;
    check_new_password(details.password)?;
    let password_hash = hasher.hash(details.password)?;
    let (recovery_code, recovery_code_hash) = match details.role {
        Role::Administrator => {
            let code = RecoveryCode::generate()?;
            let hash = hasher.hash(code.as_str())?;
            (Some(code), Some(hash))
        }
        _ => (None, None),
    };
    Ok(Prepared {
        password_hash,
        recovery_code,
        recovery_code_hash,
    })
}

pub(crate) fn insert(
    tx: &AuditedTransaction<'_>,
    by_user: Option<i64>,
    details: &NewUser<'_>,
    prepared: &Prepared,
    must_change_password: bool,
) -> StorageResult<CreatedUser> {
    let c = tx.connection();
    let username = details.username.trim();
    let taken: bool = c.query_row(
        "SELECT EXISTS (SELECT 1 FROM users WHERE username = ?1)",
        [username],
        |row| row.get(0),
    )?;
    if taken {
        return Err(StorageError::UsernameTaken);
    }
    let now = utc_text(Utc::now());
    c.execute(
        "INSERT INTO users (username, full_name, role_id, password_hash, recovery_code_hash, \
         must_change_password, created_at, updated_at) \
         VALUES (?1, ?2, (SELECT id FROM roles WHERE key = ?3), ?4, ?5, ?6, ?7, ?7)",
        (
            username,
            details.full_name.trim(),
            details.role.key(),
            &prepared.password_hash,
            &prepared.recovery_code_hash,
            must_change_password,
            &now,
        ),
    )?;
    let user_id = c.last_insert_rowid();
    let after = user_audit_json(c, user_id)?;
    let id = user_id.to_string();
    let mut created = NewAuditEntry::new("users.create", "user")
        .entity_id(&id)
        .after(&after);
    let mut issued = NewAuditEntry::new("auth.recovery_issued", "user").entity_id(&id);
    if let Some(by_user) = by_user {
        created = created.by_user(by_user);
        issued = issued.by_user(by_user);
    }
    tx.record(&created)?;
    if prepared.recovery_code.is_some() {
        tx.record(&issued)?;
    }
    Ok(CreatedUser {
        user: get_user(c, user_id)?,
        recovery_code: prepared.recovery_code.clone(),
    })
}

fn require_assignable(role: Role) -> StorageResult<()> {
    if role.is_assignable() {
        Ok(())
    } else {
        Err(StorageError::RoleNotAssignable { role: role.name() })
    }
}

fn refuse_if_last_administrator(connection: &Connection) -> StorageResult<()> {
    if active_administrators(connection)? <= 1 {
        return Err(StorageError::LastAdministrator);
    }
    Ok(())
}

fn check_username(username: &str) -> StorageResult<()> {
    let invalid = |reason| {
        Err(StorageError::InvalidUserDetails {
            field: "username",
            reason,
        })
    };
    let username = username.trim();
    if username.is_empty() {
        return invalid("it is empty");
    }
    if username.chars().count() > MAX_USERNAME_CHARS {
        return invalid("use at most 32 characters");
    }
    if username
        .chars()
        .any(|c| c.is_whitespace() || c.is_control())
    {
        return invalid("it cannot contain spaces");
    }
    Ok(())
}

fn check_full_name(full_name: &str) -> StorageResult<()> {
    let invalid = |reason| {
        Err(StorageError::InvalidUserDetails {
            field: "full name",
            reason,
        })
    };
    let full_name = full_name.trim();
    if full_name.is_empty() {
        return invalid("it is empty");
    }
    if full_name.chars().count() > MAX_FULL_NAME_CHARS {
        return invalid("use at most 100 characters");
    }
    if full_name.chars().any(char::is_control) {
        return invalid("it contains a control character");
    }
    Ok(())
}
