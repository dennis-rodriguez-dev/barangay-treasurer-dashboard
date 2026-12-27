//! Encrypted local storage for the Barangay Treasurer Dashboard.
//!
//! This crate owns the SQLite database, encrypted with SQLCipher. It opens
//! and creates the database safely ([`Database`]), keeps the encryption key in
//! the operating system's credential store ([`key`]), and checks integrity at
//! startup ([`IntegrityReport`]). It upgrades the schema with numbered,
//! forward-only migrations ([`Migrator`]), after taking a verified safety copy
//! ([`safety_copy`]). Every data change is written with its tamper-evident,
//! hash-chained audit entry in the same transaction ([`audit`],
//! [`Database::write`]). It keeps user accounts ([`users`]), logins
//! and sessions ([`auth`]), and checks the stored copy of the role matrix
//! ([`roles`]). It keeps the local feature switches ([`features`]), and
//! runs every command the UI can call through one guard ([`commands`]). M1-10
//! adds the barangay profile ([`profile`]), the editable settings
//! ([`settings`]) and fiscal years with their periods ([`fiscal_years`]).
//! M1-11 adds funds ([`funds`]) and M1-12 the chart of accounts ([`accounts`]).
//! M1-13 adds password resets by the Administrator ([`users`]) and the audit
//! log viewer ([`audit_viewer`]), and M1-14 first-run setup ([`setup`]).
//! M2 adds official receipt booklets ([`booklets`]), receipts ([`receipts`])
//! and the Report of Collections and Deposits ([`rcds`]). M3 adds bank accounts
//! ([`bank_accounts`]), opening balances ([`opening_balances`]) and deposits
//! ([`deposits`]). M4 adds the encrypted backup file ([`backup`])
//! and restoring one ([`restore`]). M5 adds budgets ([`budget`])
//! and the statement computed from them ([`saob`]). M6 adds suppliers
//! ([`suppliers`]), disbursement vouchers with their checks ([`vouchers`])
//! and the check register ([`checks`]).
//! Business rules stay in `treasurer-core`.
//!
//! The rules that protect existing records are recorded in
//! `docs/dev/decisions/0002-database-encryption-key.md`,
//! `docs/dev/decisions/0003-migrations-and-safety-copies.md` and
//! `docs/dev/decisions/0004-audit-log-hash-chain.md`.

pub mod accounts;
pub mod audit;
pub mod audit_viewer;
pub mod auth;
pub mod backup;
pub mod bank_accounts;
pub mod bank_credits;
pub mod booklets;
pub mod budget;
pub mod cashbook;
pub mod checks;
pub mod commands;
pub mod database;
pub mod deposits;
pub mod dev_profile;
pub mod error;
pub mod features;
pub mod fiscal_years;
pub mod funds;
pub mod integrity;
mod json;
pub mod key;
pub mod migrations;
pub mod month_closing;
pub mod opening_balances;
pub mod profile;
pub mod rcds;
pub mod receipts;
mod references;
pub mod restore;
pub mod roles;
pub mod safety_copy;
pub mod saob;
pub mod settings;
pub mod setup;
pub mod suppliers;
pub mod users;
pub mod vouchers;

pub use audit::{AuditChainReport, AuditChainStatus, AuditedTransaction, NewAuditEntry};
pub use auth::{Authenticator, EndReason, Session, close_stale_sessions};
pub use commands::{CommandContext, CommandError, CommandErrorKind};
pub use database::{APPLICATION_ID, DATABASE_FILE_NAME, Database, OpenedDatabase};
pub use dev_profile::{DEV_PROFILE_ENV, DevProfile};
pub use error::{StorageError, StorageResult};
pub use integrity::IntegrityReport;
pub use key::{CredentialStoreKeyProvider, DatabaseKey, KeyProvider, MemoryKeyProvider};
pub use migrations::{MIGRATIONS, Migration, MigrationPlan, MigrationReport, Migrator};
pub use roles::{RoleMatrixDifference, role_matrix_differences};
pub use safety_copy::{SAFETY_COPY_FOLDER, SafetyCopy};
pub use users::{Actor, CreatedUser, NewUser, User};

/// Bytes as lowercase hexadecimal text, as used for SHA-256 checksums and
/// audit hashes.
pub(crate) fn lowercase_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut hex = String::with_capacity(bytes.len() * 2);
    for &byte in bytes {
        hex.push(char::from(HEX[usize::from(byte >> 4)]));
        hex.push(char::from(HEX[usize::from(byte & 0x0f)]));
    }
    hex
}

/// Version of the business-rules crate this storage layer was built with.
pub fn core_version() -> &'static str {
    treasurer_core::VERSION
}

#[cfg(test)]
mod tests {
    use super::core_version;

    #[test]
    fn links_to_core() {
        assert_eq!(core_version(), treasurer_core::VERSION);
    }
}
