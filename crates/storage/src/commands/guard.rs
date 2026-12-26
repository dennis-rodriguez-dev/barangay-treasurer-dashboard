//! The command guard (M1-08, decision 0007).
//!
//! Every command the UI can call is listed in the command table
//! ([`super::table`]) with its [`Access`], and runs through
//! [`CommandContext::run`] or, for the few public commands,
//! [`CommandContext::run_public`]. In order, the guard checks:
//!
//! 1. **Session:** someone is signed in and the session has not ended. A
//!    session idle past the auto-lock time is ended as `timeout` (audited).
//!    The user is re-read from the database on every command (decision
//!    0006, rule 12): a deactivated user, or a session ended in the
//!    database (replaced, deactivated), is refused. A user who must change
//!    the password can only run the commands that allow it.
//! 2. **Feature:** the feature is on ([`Entitlements::is_enabled`]: the
//!    license, then the local switches).
//! 3. **Permission:** the user's current role allows it ([`Role::allows`],
//!    the compiled matrix).
//!
//! Only then does the service run. A refused command never runs it.
//!
//! [`Role::allows`]: treasurer_core::Role::allows

use std::path::PathBuf;
use std::sync::Arc;

use rusqlite::OptionalExtension;
use treasurer_core::auth::{HashCost, Moment};
use treasurer_core::{Entitlements, Feature, Permission};

use super::types::{CommandError, CommandErrorKind};
use crate::auth::{Authenticator, EndReason, Session};
use crate::database::Database;
use crate::error::StorageError;
use crate::features::load_entitlements;
use crate::key::KeyProvider;
use crate::restore::PreparedRestore;
use crate::users::{Actor, User, get_user};

/// What a command needs before its service runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Access {
    /// No session: only for what must work before anyone logs in.
    Public,
    /// A session, and the feature on.
    SignedIn {
        /// The feature that must be on.
        feature: Feature,
    },
    /// A session, the feature on, and the role holding the permission.
    Permitted {
        /// The feature that must be on.
        feature: Feature,
        /// The permission the role must hold.
        permission: Permission,
    },
}

/// One command: its name as registered in the Tauri shell, and its rules.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CommandSpec {
    /// The Tauri command name.
    pub name: &'static str,
    /// What it needs.
    pub access: Access,
    /// `false` for commands that only read the session, so a screen that
    /// refreshes cannot keep a session open forever.
    pub counts_as_activity: bool,
    /// `true` for the few commands a user who must change the password may
    /// run (change it, log out, lock, read the session).
    pub allowed_before_password_change: bool,
}

/// What a guarded service receives once every check has passed.
#[derive(Debug)]
pub struct Guarded<'a> {
    /// The open database.
    pub database: &'a mut Database,
    /// The authenticator.
    pub authenticator: &'a mut Authenticator,
    /// The signed-in session.
    pub session: &'a mut Session,
    /// The user, as just re-read from the database.
    pub user: User,
    /// The user and current role, for the service's own permission check.
    pub actor: Actor,
    /// The features that are on.
    pub entitlements: Entitlements,
    /// What the license grants, before the local switches.
    pub licensed: &'a Entitlements,
}

/// What a public command receives: no session, and the database only if it
/// opened.
#[derive(Debug)]
pub struct PublicAccess<'a> {
    /// The database, if it opened at startup.
    pub database: Option<&'a mut Database>,
    /// The authenticator.
    pub authenticator: &'a mut Authenticator,
    /// The current session, which a login replaces.
    pub session: &'a mut Option<Session>,
    /// What the license grants, before the local switches.
    pub licensed: &'a Entitlements,
}

/// Where the database and its key are kept, and a restore in progress
/// (M4-05, M4-06). Without a place, nothing can be restored.
#[derive(Default)]
pub(super) struct RestoreState {
    /// The database file and its key store.
    pub(super) place: Option<(PathBuf, Arc<dyn KeyProvider + Send + Sync>)>,
    /// The backup file picked in the Windows file window.
    pub(super) file: Option<PathBuf>,
    /// The checked copy waiting for the user to confirm.
    pub(super) prepared: Option<PreparedRestore>,
}

impl std::fmt::Debug for RestoreState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RestoreState").finish_non_exhaustive()
    }
}

/// Everything the commands need, held by the app for its whole run behind
/// one lock. The session token never leaves it.
#[derive(Debug)]
pub struct CommandContext {
    database: Option<Database>,
    authenticator: Authenticator,
    session: Option<Session>,
    licensed: Entitlements,
    /// The folder picked for backups (M4-02), kept until the app closes.
    backup_folder: Option<PathBuf>,
    /// The Argon2id cost of a backup key.
    backup_cost: HashCost,
    /// Restoring a backup.
    pub(super) restore: RestoreState,
}

impl CommandContext {
    /// The app's context: the database if it opened, the authenticator, and
    /// what the license grants.
    pub fn new(
        database: Option<Database>,
        authenticator: Authenticator,
        licensed: Entitlements,
    ) -> Self {
        Self {
            database,
            authenticator,
            session: None,
            licensed,
            backup_folder: None,
            backup_cost: HashCost::BACKUP,
            restore: RestoreState::default(),
        }
    }

    /// Where the database at `path` and its key are kept, so a backup can be
    /// restored there.
    #[must_use]
    pub fn with_database_place(
        mut self,
        path: PathBuf,
        keys: Arc<dyn KeyProvider + Send + Sync>,
    ) -> Self {
        self.restore.place = Some((path, keys));
        self
    }

    /// Uses another Argon2id cost for backup keys. For tests, which would
    /// otherwise be slow.
    #[must_use]
    pub fn with_backup_cost(mut self, cost: HashCost) -> Self {
        self.backup_cost = cost;
        self
    }

    pub(super) fn backup_cost(&self) -> HashCost {
        self.backup_cost
    }

    pub(super) fn backup_folder(&self) -> Option<&PathBuf> {
        self.backup_folder.as_ref()
    }

    pub(super) fn set_backup_folder(&mut self, folder: Option<PathBuf>) {
        self.backup_folder = folder;
    }

    /// The database, if open. For startup checks and tests.
    pub fn database_mut(&mut self) -> Option<&mut Database> {
        self.database.as_mut()
    }

    /// The open database, or none, for a restore to replace.
    pub(super) fn database_slot(&mut self) -> &mut Option<Database> {
        &mut self.database
    }

    /// Drops the session without a record: the database it was in has been
    /// replaced or closed.
    pub(super) fn forget_session(&mut self) {
        self.session = None;
    }

    /// Takes the database out to close it when the app exits, and removes
    /// the files of a restore that was not confirmed.
    pub fn take_database(&mut self) -> Option<Database> {
        self.session = None;
        self.restore.prepared = None;
        self.database.take()
    }

    /// `true` while a session is held (it may have ended by time).
    pub fn has_session(&self) -> bool {
        self.session.is_some()
    }

    /// Ends the current session with `reason` and drops it. For `logout`
    /// and `lock`, after the guard has passed.
    pub(super) fn end_session(
        &mut self,
        reason: EndReason,
        now: Moment,
    ) -> Result<(), CommandError> {
        self.restore.prepared = None;
        let database = self
            .database
            .as_mut()
            .ok_or_else(|| CommandError::new(CommandErrorKind::DatabaseUnavailable))?;
        match self.session.take() {
            Some(session) => Ok(self
                .authenticator
                .end_session(database, session, reason, now)?),
            None => Err(CommandError::new(CommandErrorKind::NotSignedIn)),
        }
    }

    /// Runs a public command. Refused for any other command.
    pub fn run_public<T>(
        &mut self,
        spec: &CommandSpec,
        service: impl FnOnce(PublicAccess<'_>) -> Result<T, CommandError>,
    ) -> Result<T, CommandError> {
        if spec.access != Access::Public {
            return Err(CommandError::new(CommandErrorKind::Failed));
        }
        service(PublicAccess {
            database: self.database.as_mut(),
            authenticator: &mut self.authenticator,
            session: &mut self.session,
            licensed: &self.licensed,
        })
    }

    /// Runs a command through the guard: session, then feature, then
    /// permission, then `service`. Refused for a public command.
    pub fn run<T>(
        &mut self,
        spec: &CommandSpec,
        now: Moment,
        service: impl FnOnce(Guarded<'_>) -> Result<T, CommandError>,
    ) -> Result<T, CommandError> {
        let (feature, permission) = match spec.access {
            Access::Public => return Err(CommandError::new(CommandErrorKind::Failed)),
            Access::SignedIn { feature } => (feature, None),
            Access::Permitted {
                feature,
                permission,
            } => (feature, Some(permission)),
        };
        let Self {
            database,
            authenticator,
            session,
            licensed,
            ..
        } = self;
        let database = database
            .as_mut()
            .ok_or_else(|| CommandError::new(CommandErrorKind::DatabaseUnavailable))?;

        // 1. Session.
        let user = check_session(database, authenticator, session, now)?;
        let Some(current) = session.as_mut() else {
            return Err(CommandError::new(CommandErrorKind::NotSignedIn));
        };
        if user.must_change_password && !spec.allowed_before_password_change {
            return Err(CommandError::new(CommandErrorKind::PasswordChangeRequired));
        }

        // 2. Feature.
        let entitlements = load_entitlements(database.connection(), licensed)?;
        if !entitlements.is_enabled(feature) {
            return Err(CommandError::new(CommandErrorKind::FeatureUnavailable));
        }

        // 3. Permission, from the compiled matrix and the current role.
        if let Some(permission) = permission
            && !user.role.allows(permission)
        {
            return Err(CommandError::new(CommandErrorKind::PermissionDenied));
        }

        if spec.counts_as_activity {
            current.touch(now);
        }
        let actor = Actor {
            user_id: user.id,
            role: user.role,
        };
        service(Guarded {
            database,
            authenticator,
            session: current,
            user,
            actor,
            entitlements,
            licensed,
        })
    }
}

/// The session check. Returns the user as stored now, or ends and drops
/// the session and refuses.
fn check_session(
    database: &mut Database,
    authenticator: &mut Authenticator,
    session: &mut Option<Session>,
    now: Moment,
) -> Result<User, CommandError> {
    let Some(current) = session.as_ref() else {
        return Err(CommandError::new(CommandErrorKind::NotSignedIn));
    };
    let ended = CommandError::new(CommandErrorKind::SessionEnded);

    if current.has_ended(now) {
        let reason = if current.is_idle_expired(now) {
            EndReason::Timeout
        } else {
            EndReason::Locked
        };
        end(database, authenticator, session, reason, now);
        return Err(ended);
    }

    let user = match get_user(database.connection(), current.user().id) {
        Ok(user) if user.is_active => user,
        Ok(_) | Err(StorageError::UserNotFound) => {
            end(database, authenticator, session, EndReason::Logout, now);
            return Err(ended);
        }
        Err(error) => return Err(error.into()),
    };

    // A stored session can be ended in the database (replaced by another
    // login, or ended when the user was deactivated). A read-only session
    // is not stored.
    if !current.is_read_only() {
        let open: Option<bool> = database
            .connection()
            .query_row(
                "SELECT ended_at IS NULL FROM sessions WHERE id = ?1",
                [current.id()],
                |row| row.get(0),
            )
            .optional()
            .map_err(StorageError::from)?;
        if open != Some(true) {
            *session = None;
            return Err(ended);
        }
    }
    Ok(user)
}

/// Ends and drops the session. An error while recording the end is not
/// shown: the session is gone from memory either way, and a session left
/// open in the database is closed at the next start.
fn end(
    database: &mut Database,
    authenticator: &mut Authenticator,
    session: &mut Option<Session>,
    reason: EndReason,
    now: Moment,
) {
    if let Some(current) = session.take() {
        let _ = authenticator.end_session(database, current, reason, now);
    }
}
