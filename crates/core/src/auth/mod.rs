//! Authentication rules (M1-05, decision 0006): password and recovery-code
//! hashing, password rules, lockout and sessions.
//!
//! These are pure rules with no database access. The services that store
//! users and sessions and write their audit entries are in
//! `treasurer_storage::users` and `treasurer_storage::auth`.
//!
//! Secrets (passwords, recovery codes, session tokens) are never written to
//! errors, `Debug` output, the technical log or the audit log.

pub mod backup_password;
pub mod lockout;
pub mod password;
pub mod recovery_code;
pub mod session;
pub mod temporary_password;

pub use backup_password::{
    BACKUP_KEY_BYTES, BACKUP_SALT_BYTES, MIN_BACKUP_PASSWORD_CHARS, check_new_backup_password,
    derive_backup_key,
};
pub use lockout::{
    FailureOutcome, LOCKOUT_DURATION, LOCKOUT_MINUTES, LockState, MAX_FAILED_ATTEMPTS, lock_state,
    minutes_left, record_failure,
};
pub use password::{
    CredentialHasher, HashCost, MAX_PASSWORD_CHARS, MIN_PASSWORD_CHARS, check_new_password,
};
pub use recovery_code::{RECOVERY_CODE_CHARS, RecoveryCode};
pub use session::{
    AUTO_LOCK_SETTING, DEFAULT_AUTO_LOCK_MINUTES, IdleTimer, MAX_AUTO_LOCK_MINUTES,
    MIN_AUTO_LOCK_MINUTES, Moment, SessionToken, auto_lock_minutes,
};
pub use temporary_password::{TEMPORARY_PASSWORD_CHARS, TemporaryPassword};
