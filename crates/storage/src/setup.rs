//! First-run setup (M1-14, decision 0014).
//!
//! On a new installation no account exists, so nobody can log in. The
//! setup wizard saves the barangay profile and creates the first
//! Administrator, with its recovery code, through
//! [`complete_first_run_setup`]: one audited write transaction, refused
//! inside that transaction once any Administrator exists (active or not)
//! or the profile was saved. It is the app's only write without a signed-in
//! user. The Treasurer is then created by the signed-in Administrator
//! through the normal guarded `create_user`.

use chrono::{DateTime, Utc};
use rusqlite::Connection;
use treasurer_core::auth::CredentialHasher;
use treasurer_core::{BarangayDetails, Role};

use crate::database::Database;
use crate::error::{StorageError, StorageResult};
use crate::profile::insert_profile;
use crate::users::{CreatedUser, NewUser, insert, prepare, utc_text};

/// What the wizard collects before anything is saved.
#[derive(Debug, Clone, Copy)]
pub struct FirstRunSetup<'a> {
    /// The barangay's name and location.
    pub barangay: &'a BarangayDetails,
    /// The first Administrator's login name.
    pub username: &'a str,
    /// The first Administrator's full name.
    pub full_name: &'a str,
    /// The first Administrator's password, chosen by them.
    pub password: &'a str,
}

/// `true` while no Administrator account exists (active or not), so the
/// setup wizard must run.
pub fn setup_needed(connection: &Connection) -> StorageResult<bool> {
    let administrators: i64 = connection.query_row(
        "SELECT count(*) FROM users JOIN roles ON roles.id = users.role_id \
         WHERE roles.key = 'administrator'",
        [],
        |row| row.get(0),
    )?;
    Ok(administrators == 0)
}

/// Saves the barangay profile and creates the first Administrator in one
/// write transaction, audited as system events (`users.create`,
/// `auth.recovery_issued`, `barangay_profile.create`). Returns the account
/// and its recovery code to print. The password and the code are hashed
/// before the transaction and only their hashes are stored.
///
/// # Errors
/// [`StorageError::SetupAlreadyDone`] if any Administrator exists or the
/// profile was already saved; a rule error for an invalid field. Nothing is
/// saved when any step fails.
pub fn complete_first_run_setup(
    database: &mut Database,
    hasher: &CredentialHasher,
    setup: &FirstRunSetup<'_>,
    now: DateTime<Utc>,
) -> StorageResult<CreatedUser> {
    let barangay = setup.barangay.validated()?;
    let details = NewUser {
        username: setup.username,
        full_name: setup.full_name,
        role: Role::Administrator,
        password: setup.password,
    };
    let prepared = prepare(hasher, &details)?;
    database.write(|tx| {
        let c = tx.connection();
        let profile_saved: bool = c.query_row(
            "SELECT EXISTS (SELECT 1 FROM barangay_profile)",
            [],
            |row| row.get(0),
        )?;
        if !setup_needed(c)? || profile_saved {
            return Err(StorageError::SetupAlreadyDone);
        }
        let created = insert(tx, None, &details, &prepared, false)?;
        insert_profile(tx, None, &barangay, &utc_text(now))?;
        Ok(created)
    })
}
