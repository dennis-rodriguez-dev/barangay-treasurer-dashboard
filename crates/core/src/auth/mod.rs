//! Authentication rules (M1-05, decision 0006): password and recovery-code
//! hashing, password rules, lockout and sessions.
//!
//! These are pure rules with no database access. The services that store
//! users and sessions and write their audit entries are in
//! `treasurer_storage::users` and `treasurer_storage::auth`.
//!
//! Secrets (passwords, recovery codes, session tokens) are never written to
//! errors, `Debug` output, the technical log or the audit log.

pub mod password;
pub mod recovery_code;

pub use password::{
    CredentialHasher, HashCost, MAX_PASSWORD_CHARS, MIN_PASSWORD_CHARS, check_new_password,
};
pub use recovery_code::{RECOVERY_CODE_CHARS, RecoveryCode};
