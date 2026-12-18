//! Login, logout, auto-lock, password changes and recovery-code resets
//! (M1-05, decision 0006).
//!
//! Every login event is audited in the same transaction as the change it
//! goes with (decision 0004). Audit values never contain a password, a hash,
//! a recovery code or a session token, and a failed login with an unknown
//! username records neither a user nor the typed text (people sometimes type
//! their password into the username box).
//!
//! # When the audit chain is broken
//!
//! Decision 0004 keeps records viewable but refuses every change while the
//! audit chain is broken. Logins still work then, read-only: the password
//! and the lockout are checked, nothing is written, failed attempts are
//! counted in memory for this run, and the session exists only in memory
//! ([`Session::is_read_only`]). Every change is still refused by the audit
//! writer.

use std::collections::HashMap;

use chrono::{DateTime, Utc};
use rusqlite::{Connection, OptionalExtension};
use treasurer_core::auth::{
    AUTO_LOCK_SETTING, CredentialHasher, FailureOutcome, IdleTimer, LockState, Moment,
    RecoveryCode, SessionToken, auto_lock_minutes, check_new_password, lock_state, minutes_left,
    record_failure,
};
use treasurer_core::{CoreError, Role};

use crate::audit::{AuditedTransaction, NewAuditEntry};
use crate::database::Database;
use crate::error::{StorageError, StorageResult};
use crate::users::{Actor, User, end_open_sessions, get_user, user_from_row, utc_text};

/// Why a session ended, as stored in `sessions.end_reason`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EndReason {
    /// The user logged out.
    Logout,
    /// The user locked the screen.
    Locked,
    /// The session was idle for the auto-lock time.
    Timeout,
}

impl EndReason {
    fn key(self) -> &'static str {
        match self {
            EndReason::Logout => "logout",
            EndReason::Locked => "locked",
            EndReason::Timeout => "timeout",
        }
    }

    fn action(self) -> &'static str {
        match self {
            EndReason::Logout => "auth.logout",
            EndReason::Locked => "auth.lock",
            EndReason::Timeout => "auth.timeout",
        }
    }
}

/// A signed-in user's session. The token stays in memory only; the database
/// holds its hash. Unlocking after a lock or timeout is a new login.
#[derive(Debug)]
pub struct Session {
    token: SessionToken,
    user: User,
    idle: IdleTimer,
    read_only: bool,
    ended: bool,
}

impl Session {
    /// The signed-in user.
    pub fn user(&self) -> &User {
        &self.user
    }

    /// The user and role, for permission checks.
    pub fn actor(&self) -> Actor {
        Actor {
            user_id: self.user.id,
            role: self.user.role,
        }
    }

    /// The role.
    pub fn role(&self) -> Role {
        self.user.role
    }

    /// `true` if this session was opened while the audit chain was broken:
    /// records can be viewed, nothing can be changed, and nothing about the
    /// session is stored.
    pub fn is_read_only(&self) -> bool {
        self.read_only
    }

    /// `true` if the user must change the password before doing anything
    /// else (an account made by an Administrator).
    pub fn must_change_password(&self) -> bool {
        self.user.must_change_password
    }

    /// The session id stored in `sessions.id`: the SHA-256 of the token.
    pub fn id(&self) -> String {
        self.token.id()
    }

    /// Records activity at `now`, postponing the auto-lock.
    pub fn touch(&mut self, now: Moment) {
        self.idle.touch(now);
    }

    /// `true` once idle for the auto-lock time. The caller then ends the
    /// session with [`EndReason::Timeout`].
    pub fn is_idle_expired(&self, now: Moment) -> bool {
        self.idle.is_expired(now)
    }

    /// `true` if the session can no longer be used: idle for the auto-lock
    /// time, or ended because the account was locked during it.
    pub fn has_ended(&self, now: Moment) -> bool {
        self.ended || self.idle.is_expired(now)
    }

    /// The idle timer.
    pub fn idle_timer(&self) -> &IdleTimer {
        &self.idle
    }
}

/// Failed attempts counted in memory while the audit chain is broken.
#[derive(Debug, Clone, Copy, Default)]
struct MemoryFailures {
    failed_attempts: u32,
    locked_until: Option<DateTime<Utc>>,
}

/// Logs users in and out. One per running app, kept for its lifetime.
#[derive(Debug)]
pub struct Authenticator {
    hasher: CredentialHasher,
    memory_failures: HashMap<i64, MemoryFailures>,
}

/// What the login needs from the `users` row.
struct Account {
    user: User,
    password_hash: String,
    recovery_code_hash: Option<String>,
    failed_attempts: u32,
    locked_until: Option<DateTime<Utc>>,
}

impl Authenticator {
    /// An authenticator using `hasher` ([`CredentialHasher::standard`] in
    /// the app).
    pub fn new(hasher: CredentialHasher) -> Self {
        Self {
            hasher,
            memory_failures: HashMap::new(),
        }
    }

    /// The hasher, for the user services.
    pub fn hasher(&self) -> &CredentialHasher {
        &self.hasher
    }

    /// Logs in. Returns [`StorageError::LoginFailed`] for an unknown
    /// username, a wrong password or a deactivated account (same message),
    /// and [`StorageError::AccountLocked`] while locked. Any open session is
    /// ended as `replaced`: one session at a time.
    pub fn login(
        &mut self,
        database: &mut Database,
        username: &str,
        password: &str,
        now: Moment,
    ) -> StorageResult<Session> {
        let audited = database.audit_status().is_intact();
        let Some(account) = find_account(database.connection(), username)? else {
            self.hasher.spend_equal_time(password);
            if audited {
                record_only(
                    database,
                    NewAuditEntry::new("auth.login_failed", "user")
                        .after(r#"{"reason":"unknown_username"}"#),
                )?;
            }
            return Err(StorageError::LoginFailed);
        };
        let user_id = account.user.id;
        let id = user_id.to_string();

        let stored_lock = if audited {
            account.locked_until
        } else {
            let memory = self.memory_failures.get(&user_id).copied();
            account
                .locked_until
                .max(memory.and_then(|memory| memory.locked_until))
        };
        if let LockState::LockedUntil(until) = lock_state(stored_lock, now.utc) {
            if audited {
                let after = json_pair(database.connection(), "locked_until", &utc_text(until))?;
                record_only(
                    database,
                    NewAuditEntry::new("auth.login_refused", "user")
                        .by_user(user_id)
                        .entity_id(&id)
                        .after(&after),
                )?;
            }
            return Err(StorageError::AccountLocked {
                minutes: minutes_left(until, now.utc),
            });
        }

        let verified = self.hasher.verify(password, &account.password_hash);
        if !account.user.is_active {
            if audited {
                record_only(
                    database,
                    NewAuditEntry::new("auth.login_failed", "user")
                        .by_user(user_id)
                        .entity_id(&id)
                        .after(r#"{"reason":"inactive"}"#),
                )?;
            }
            return Err(StorageError::LoginFailed);
        }
        match verified {
            Ok(true) => {}
            Ok(false) => {
                return Err(self.failed_attempt(
                    database,
                    &account,
                    "auth.login_failed",
                    "wrong_password",
                    now,
                    StorageError::LoginFailed,
                ));
            }
            Err(error) => {
                if audited {
                    record_only(
                        database,
                        NewAuditEntry::new("auth.login_failed", "user")
                            .by_user(user_id)
                            .entity_id(&id)
                            .after(r#"{"reason":"stored_hash_unusable"}"#),
                    )?;
                }
                return Err(error.into());
            }
        }

        let minutes =
            auto_lock_minutes(read_setting(database.connection(), AUTO_LOCK_SETTING)?.as_deref());
        let token = SessionToken::generate()?;
        if !audited {
            self.memory_failures.remove(&user_id);
            return Ok(Session {
                token,
                user: account.user,
                idle: IdleTimer::new(now, minutes),
                read_only: true,
                ended: false,
            });
        }

        let upgraded_hash = if self.hasher.needs_upgrade(&account.password_hash) {
            Some(self.hasher.hash(password)?)
        } else {
            None
        };
        let session_id = token.id();
        let now_text = utc_text(now.utc);
        database.write(|tx| {
            end_open_sessions(tx, None, "replaced", "new_login", now.utc, Some(user_id))?;
            let c = tx.connection();
            c.execute(
                "INSERT INTO sessions (id, user_id, started_at, last_activity_at) \
                 VALUES (?1, ?2, ?3, ?3)",
                (&session_id, user_id, &now_text),
            )?;
            c.execute(
                "UPDATE users SET failed_attempts = 0, locked_until = NULL, last_login_at = ?1, \
                 password_hash = coalesce(?2, password_hash) WHERE id = ?3",
                (&now_text, &upgraded_hash, user_id),
            )?;
            let after = if upgraded_hash.is_some() {
                r#"{"hash_upgraded":true}"#
            } else {
                r#"{"hash_upgraded":false}"#
            };
            tx.record(
                &NewAuditEntry::new("auth.login", "user")
                    .by_user(user_id)
                    .entity_id(&id)
                    .after(after),
            )?;
            Ok(())
        })?;
        Ok(Session {
            token,
            user: account.user,
            idle: IdleTimer::new(now, minutes),
            read_only: false,
            ended: false,
        })
    }

    /// Ends a session: logout, manual lock or auto-lock timeout. A read-only
    /// session ends without writing anything.
    pub fn end_session(
        &mut self,
        database: &mut Database,
        session: Session,
        reason: EndReason,
        now: Moment,
    ) -> StorageResult<()> {
        if session.read_only {
            return Ok(());
        }
        let session_id = session.id();
        let user_id = session.user.id;
        let id = user_id.to_string();
        let last_activity = utc_text(session.idle.last_activity().utc);
        database.write(|tx| {
            let changed = tx.connection().execute(
                "UPDATE sessions SET ended_at = ?1, end_reason = ?2, last_activity_at = ?3 \
                 WHERE id = ?4 AND ended_at IS NULL",
                (utc_text(now.utc), reason.key(), &last_activity, &session_id),
            )?;
            if changed == 0 {
                // Already ended (replaced or deactivated); nothing to record.
                return Ok(());
            }
            tx.record(
                &NewAuditEntry::new(reason.action(), "user")
                    .by_user(user_id)
                    .entity_id(&id),
            )?;
            Ok(())
        })
    }

    /// Changes the signed-in user's own password. A wrong current password
    /// counts toward the lockout; the fifth one locks the account and ends
    /// the session ([`Session::has_ended`]).
    pub fn change_password(
        &mut self,
        database: &mut Database,
        session: &mut Session,
        current_password: &str,
        new_password: &str,
        now: Moment,
    ) -> StorageResult<()> {
        if session.has_ended(now) {
            return Err(StorageError::SessionEnded);
        }
        check_new_password(new_password)?;
        let account = find_account_by_id(database.connection(), session.user.id)?
            .ok_or(StorageError::UserNotFound)?;
        if !self
            .hasher
            .verify(current_password, &account.password_hash)?
        {
            let error = self.failed_attempt(
                database,
                &account,
                "auth.password_change_failed",
                "wrong_password",
                now,
                StorageError::CurrentPasswordWrong,
            );
            if matches!(error, StorageError::AccountLocked { .. }) {
                // The account is now locked, so this session ends too.
                session.ended = true;
                if !session.read_only {
                    let user_id = session.user.id;
                    database.write(|tx| {
                        end_open_sessions(
                            tx,
                            Some(user_id),
                            "locked",
                            "locked_out",
                            now.utc,
                            Some(user_id),
                        )
                    })?;
                }
            }
            return Err(error);
        }
        if current_password == new_password {
            return Err(CoreError::PasswordUnchanged.into());
        }
        let new_hash = self.hasher.hash(new_password)?;
        let user_id = session.user.id;
        let id = user_id.to_string();
        database.write(|tx| {
            tx.connection().execute(
                "UPDATE users SET password_hash = ?1, must_change_password = 0, \
                 failed_attempts = 0, locked_until = NULL, updated_at = ?2 WHERE id = ?3",
                (&new_hash, utc_text(now.utc), user_id),
            )?;
            tx.record(
                &NewAuditEntry::new("auth.password_changed", "user")
                    .by_user(user_id)
                    .entity_id(&id),
            )?;
            Ok(())
        })?;
        session.user.must_change_password = false;
        session.touch(now);
        Ok(())
    }

    /// Sets a new password for an Administrator who forgot it, using their
    /// recovery code. The code is used up: a new one is returned to print.
    /// This does not log in. Wrong codes count toward the lockout.
    pub fn reset_with_recovery_code(
        &mut self,
        database: &mut Database,
        username: &str,
        recovery_code: &str,
        new_password: &str,
        now: Moment,
    ) -> StorageResult<RecoveryCode> {
        check_new_password(new_password)?;
        let account = find_account(database.connection(), username)?;
        let usable = account.as_ref().filter(|account| {
            account.user.is_active
                && account.user.role == Role::Administrator
                && account.recovery_code_hash.is_some()
        });
        let Some(account) = usable else {
            self.hasher.spend_equal_time(recovery_code);
            let mut entry = NewAuditEntry::new("auth.recovery_failed", "user")
                .after(r#"{"reason":"not_available"}"#);
            let id = account.as_ref().map(|account| account.user.id.to_string());
            if let (Some(account), Some(id)) = (account.as_ref(), id.as_deref()) {
                entry = entry.by_user(account.user.id).entity_id(id);
            }
            record_only(database, entry)?;
            return Err(StorageError::RecoveryFailed);
        };
        let user_id = account.user.id;
        let id = user_id.to_string();
        if let LockState::LockedUntil(until) = lock_state(account.locked_until, now.utc) {
            let after = json_pair(database.connection(), "locked_until", &utc_text(until))?;
            record_only(
                database,
                NewAuditEntry::new("auth.recovery_refused", "user")
                    .by_user(user_id)
                    .entity_id(&id)
                    .after(&after),
            )?;
            return Err(StorageError::AccountLocked {
                minutes: minutes_left(until, now.utc),
            });
        }
        let matches = match RecoveryCode::parse(recovery_code) {
            Ok(code) => account
                .recovery_code_hash
                .as_deref()
                .map(|hash| self.hasher.verify(code.as_str(), hash))
                .transpose()?
                .unwrap_or(false),
            Err(_) => {
                self.hasher.spend_equal_time(recovery_code);
                false
            }
        };
        if !matches {
            return Err(self.failed_attempt(
                database,
                account,
                "auth.recovery_failed",
                "wrong_code",
                now,
                StorageError::RecoveryFailed,
            ));
        }

        let new_code = RecoveryCode::generate()?;
        let new_code_hash = self.hasher.hash(new_code.as_str())?;
        let new_password_hash = self.hasher.hash(new_password)?;
        database.write(|tx| {
            tx.connection().execute(
                "UPDATE users SET password_hash = ?1, recovery_code_hash = ?2, \
                 must_change_password = 0, failed_attempts = 0, locked_until = NULL, \
                 updated_at = ?3 WHERE id = ?4",
                (
                    &new_password_hash,
                    &new_code_hash,
                    utc_text(now.utc),
                    user_id,
                ),
            )?;
            tx.record(
                &NewAuditEntry::new("auth.recovery_used", "user")
                    .by_user(user_id)
                    .entity_id(&id),
            )?;
            tx.record(
                &NewAuditEntry::new("auth.recovery_issued", "user")
                    .by_user(user_id)
                    .entity_id(&id),
            )?;
            Ok(())
        })?;
        Ok(new_code)
    }

    /// Records a failed attempt: counts it (in the database, or in memory
    /// while the audit chain is broken), locks the account on the fifth, and
    /// audits it. Returns the error to give the user.
    fn failed_attempt(
        &mut self,
        database: &mut Database,
        account: &Account,
        action: &str,
        reason: &str,
        now: Moment,
        error: StorageError,
    ) -> StorageError {
        let user_id = account.user.id;
        if !database.audit_status().is_intact() {
            let memory = self.memory_failures.entry(user_id).or_default();
            let stored = memory.failed_attempts.max(account.failed_attempts);
            let outcome = record_failure(stored, now.utc);
            memory.failed_attempts = outcome.stored_failed_attempts;
            memory.locked_until = outcome.locked_until;
            return locked_error(&outcome, now).unwrap_or(error);
        }
        let outcome = record_failure(account.failed_attempts, now.utc);
        let id = user_id.to_string();
        let written =
            database.write(|tx| write_failure(tx, user_id, &id, action, reason, &outcome));
        match written {
            Ok(()) => locked_error(&outcome, now).unwrap_or(error),
            Err(write_error) => write_error,
        }
    }
}

fn locked_error(outcome: &FailureOutcome, now: Moment) -> Option<StorageError> {
    outcome
        .locked_until
        .map(|until| StorageError::AccountLocked {
            minutes: minutes_left(until, now.utc),
        })
}

fn write_failure(
    tx: &AuditedTransaction<'_>,
    user_id: i64,
    id: &str,
    action: &str,
    reason: &str,
    outcome: &FailureOutcome,
) -> StorageResult<()> {
    let c = tx.connection();
    let locked_until = outcome.locked_until.map(utc_text);
    c.execute(
        "UPDATE users SET failed_attempts = ?1, locked_until = ?2 WHERE id = ?3",
        (outcome.stored_failed_attempts, &locked_until, user_id),
    )?;
    let after: String = c.query_row(
        "SELECT json_object('reason', ?1, 'attempt', ?2)",
        (reason, outcome.attempt),
        |row| row.get(0),
    )?;
    tx.record(
        &NewAuditEntry::new(action, "user")
            .by_user(user_id)
            .entity_id(id)
            .after(&after),
    )?;
    if let Some(until) = &locked_until {
        let after = json_pair(c, "locked_until", until)?;
        tx.record(
            &NewAuditEntry::new("auth.locked_out", "user")
                .by_user(user_id)
                .entity_id(id)
                .after(&after),
        )?;
    }
    Ok(())
}

/// Closes sessions left open by a crash or power cut. Run once at startup,
/// after the audit chain check. Does nothing while the chain is broken.
/// Returns how many were closed.
pub fn close_stale_sessions(database: &mut Database, now: DateTime<Utc>) -> StorageResult<usize> {
    if !database.audit_status().is_intact() {
        return Ok(0);
    }
    let open: i64 = database.connection().query_row(
        "SELECT count(*) FROM sessions WHERE ended_at IS NULL",
        [],
        |row| row.get(0),
    )?;
    if open == 0 {
        return Ok(0);
    }
    database
        .write(|tx| end_open_sessions(tx, None, "timeout", "app_not_closed_normally", now, None))
}

fn record_only(database: &mut Database, entry: NewAuditEntry<'_>) -> StorageResult<()> {
    database.write(|tx| tx.record(&entry).map(|_| ()))
}

fn json_pair(connection: &Connection, name: &str, value: &str) -> StorageResult<String> {
    Ok(
        connection.query_row("SELECT json_object(?1, ?2)", (name, value), |row| {
            row.get(0)
        })?,
    )
}

fn read_setting(connection: &Connection, key: &str) -> StorageResult<Option<String>> {
    Ok(connection
        .query_row("SELECT value FROM settings WHERE key = ?1", [key], |row| {
            row.get(0)
        })
        .optional()?)
}

const ACCOUNT_COLUMNS: &str = "SELECT users.id, username, full_name, roles.key, is_active, \
     must_change_password, password_hash, recovery_code_hash, failed_attempts, locked_until \
     FROM users JOIN roles ON roles.id = users.role_id";

fn account_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Account> {
    let locked_until: Option<String> = row.get(9)?;
    Ok(Account {
        user: user_from_row(row)?,
        password_hash: row.get(6)?,
        recovery_code_hash: row.get(7)?,
        failed_attempts: row.get(8)?,
        // An unreadable stored time counts as no lock; the count still
        // applies.
        locked_until: locked_until
            .and_then(|text| DateTime::parse_from_rfc3339(&text).ok())
            .map(|time| time.with_timezone(&Utc)),
    })
}

fn find_account(connection: &Connection, username: &str) -> StorageResult<Option<Account>> {
    Ok(connection
        .query_row(
            &format!("{ACCOUNT_COLUMNS} WHERE users.username = ?1"),
            [username.trim()],
            account_from_row,
        )
        .optional()?)
}

fn find_account_by_id(connection: &Connection, user_id: i64) -> StorageResult<Option<Account>> {
    Ok(connection
        .query_row(
            &format!("{ACCOUNT_COLUMNS} WHERE users.id = ?1"),
            [user_id],
            account_from_row,
        )
        .optional()?)
}

/// Re-reads the session's user, for a caller that wants to know whether the
/// account was deactivated or its role changed since login.
pub fn current_user(connection: &Connection, session: &Session) -> StorageResult<User> {
    get_user(connection, session.user.id)
}

/// Reads the auto-lock minutes from settings (default 10).
pub fn auto_lock_setting(connection: &Connection) -> StorageResult<u32> {
    Ok(auto_lock_minutes(
        read_setting(connection, AUTO_LOCK_SETTING)?.as_deref(),
    ))
}
