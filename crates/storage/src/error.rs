//! The error type for the storage layer.
//!
//! Messages are written for the person using the app, in plain language.
//! They never contain encryption keys, file contents or money amounts, so
//! they are safe for the technical log (see `docs/dev/standards.md`). Where a
//! message describes a failure to open an existing database, it also says that
//! the database was not changed, because that is the first thing a treasurer
//! needs to know.

/// An error returned by the storage layer.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum StorageError {
    /// A database file exists, but no encryption key for it is saved on this
    /// computer (for example, the key was deleted from Windows Credential
    /// Manager, or the file was copied from another computer).
    #[error(
        "The database exists, but its encryption key was not found on this computer. \
         The database was not changed. Restore it from a backup, or ask for help."
    )]
    KeyMissing,

    /// The key store (Windows Credential Manager) could not be reached.
    #[error(
        "The app could not read its encryption key from Windows Credential Manager, \
         so the database was not opened and was not changed. Restart the computer and try again."
    )]
    KeyStoreUnavailable,

    /// The key store holds a value that is not a valid database key.
    #[error(
        "The saved encryption key is damaged, so the database was not opened and was not changed. \
         Ask for help."
    )]
    KeyInvalid,

    /// A new key was about to be saved, but a key already exists. Existing
    /// keys are never replaced.
    #[error("An encryption key already exists on this computer and was not replaced.")]
    KeyAlreadyExists,

    /// The database file could not be unlocked with the saved key. Either the
    /// key does not belong to this file, or the file is damaged or is not a
    /// database.
    #[error(
        "The database could not be unlocked with the encryption key saved on this computer. \
         The file may be damaged or may come from another computer. The database was not changed."
    )]
    CannotUnlock,

    /// A key exists on this computer, but the database file it belongs to is
    /// missing. A new database is not created, so that no records are
    /// silently replaced by an empty database.
    #[error(
        "The database file is missing, but this computer has an encryption key for one. \
         A new, empty database was not created, so that no records are hidden or replaced. \
         Put the database file back or restore it from a backup."
    )]
    DatabaseMissing,

    /// The file opened, but it is not a Barangay Treasurer database.
    #[error("This file is not a Barangay Treasurer database. It was not changed.")]
    NotOurDatabase,

    /// The SQLite library in the build has no encryption. The app refuses to
    /// create or open an unencrypted database.
    #[error("This build of the app cannot encrypt its database, so the database was not opened.")]
    EncryptionUnavailable,

    /// This platform has no supported key store.
    #[error("Encrypted storage is not supported on this operating system.")]
    UnsupportedPlatform,

    /// The disposable development profile name is not valid (debug builds
    /// only). The real database is not used instead.
    #[error(
        "The development profile name in BTD_DEV_PROFILE is not valid. Use 1 to 32 lowercase \
         letters, digits or hyphens. No database was opened."
    )]
    InvalidDevProfile,

    /// The operating system could not produce random numbers for a new key.
    #[error("The app could not create a new encryption key. Try again.")]
    RandomUnavailable,

    /// The database was made by a newer version of the app: it has a
    /// migration this version does not know.
    #[error(
        "This database was upgraded by a newer version of the app. \
         Install the newer version to open it. The database was not changed."
    )]
    DatabaseTooNew,

    /// A migration already applied to this database differs from the one
    /// shipped with this app. Shipped migrations must never be edited.
    #[error(
        "The database structure does not match this version of the app (step {version} differs). \
         The database was not changed. Ask for help."
    )]
    MigrationChanged {
        /// The migration whose checksum differs.
        version: u32,
    },

    /// The record of applied migrations has a gap or is out of order.
    #[error(
        "The database's upgrade history is not in order, so it was not upgraded. \
         The database was not changed. Ask for help."
    )]
    MigrationHistoryInvalid,

    /// The app's own list of migrations is not numbered 1, 2, 3 … (a
    /// programming error caught by tests).
    #[error("This version of the app has an invalid list of database upgrades.")]
    MigrationListInvalid,

    /// A migration failed. Everything it and the other pending migrations
    /// did was rolled back.
    #[error(
        "Upgrading the database failed at step {version}. All upgrade changes were undone, \
         so the database was not changed."
    )]
    MigrationFailed {
        /// The migration that failed.
        version: u32,
        /// The SQLite error.
        #[source]
        source: rusqlite::Error,
    },

    /// After the migrations ran, some records referred to records that do
    /// not exist. Everything was rolled back.
    #[error(
        "Upgrading the database would have broken links between records, so all upgrade \
         changes were undone. The database was not changed."
    )]
    MigrationBrokeReferences,

    /// The triggers that keep the audit log append-only are missing, either
    /// in the database or after a migration. Nothing was migrated.
    #[error(
        "The protection on the audit log is missing, so the database was not upgraded. \
         The database was not changed. Ask for help."
    )]
    AuditProtectionMissing,

    /// Another copy of the app changed the database between the safety copy
    /// and the migration.
    #[error(
        "The database was changed by another window of the app during the upgrade, so the \
         upgrade was stopped. The database was not changed. Close other windows and restart."
    )]
    ChangedDuringMigration,

    /// The integrity check found damage, so the database was not migrated.
    #[error(
        "The integrity check found damage, so the database was not upgraded. \
         The database was not changed. Restore it from a backup, or ask for help."
    )]
    NotMigratedBecauseDamaged,

    /// The safety copy could not be made or did not pass verification, so
    /// nothing was migrated.
    #[error(
        "A safety copy of the database could not be made ({reason}), so the database was \
         not upgraded. The database was not changed. Check that the disk has free space and restart."
    )]
    SafetyCopyFailed {
        /// What went wrong, in plain language.
        reason: &'static str,
    },

    /// An audit entry was refused because it is malformed or contains a
    /// field that looks like a secret. The change it described was not
    /// saved.
    #[error(
        "The change was not saved because its audit record was refused ({reason}). \
         The database was not changed."
    )]
    InvalidAuditEntry {
        /// What is wrong, in plain language.
        reason: &'static str,
    },

    /// The audit log failed its tamper check, or has not been checked since
    /// the database was opened, so no entry is added to it. The change was
    /// not saved.
    #[error(
        "The change was not saved because the audit log did not pass its tamper check. \
         The database was not changed. Ask for help."
    )]
    AuditChainBroken,

    /// A login failed. The same message for an unknown username, a wrong
    /// password and a deactivated account, so nobody can learn which
    /// usernames exist.
    #[error("The username or password is incorrect.")]
    LoginFailed,

    /// The account is locked after too many failed attempts.
    #[error("This account is locked after 5 failed attempts. Try again in {minutes} minute(s).")]
    AccountLocked {
        /// Whole minutes left, rounded up.
        minutes: i64,
    },

    /// The current password given when changing the password is wrong.
    #[error("The current password is incorrect.")]
    CurrentPasswordWrong,

    /// A password reset with a recovery code failed. The same message for an
    /// unknown username, a wrong code and an account without a code.
    #[error("The username or recovery code is incorrect.")]
    RecoveryFailed,

    /// The signed-in user's role does not allow this.
    #[error("Your role does not allow this.")]
    PermissionDenied,

    /// The session ended (logged out, locked or timed out). Log in again.
    #[error("Your session has ended. Log in again.")]
    SessionEnded,

    /// The change would leave no active Administrator.
    #[error(
        "This is the only active Administrator, so it cannot be deactivated or given another \
         role. Create another Administrator first. Nothing was changed."
    )]
    LastAdministrator,

    /// First-run setup was already done: an Administrator exists or the
    /// barangay profile was saved (M1-14, decision 0014).
    #[error("The app is already set up. Log in instead. Nothing was changed.")]
    SetupAlreadyDone,

    /// The first Administrator can be created only while none exists.
    #[error("An Administrator already exists, so first-run setup cannot create another one.")]
    AdministratorExists,

    /// The username is already used by another account.
    #[error("This username is already used. Choose another one.")]
    UsernameTaken,

    /// A username or full name is empty, too long or has control
    /// characters.
    #[error("The {field} is not valid: {reason}.")]
    InvalidUserDetails {
        /// Which field, for example "username".
        field: &'static str,
        /// Why, in plain language.
        reason: &'static str,
    },

    /// The feature is part of the product and cannot be switched off.
    #[error("This feature is part of the app and cannot be turned on or off. Nothing was changed.")]
    FeatureNotSwitchable,

    /// The license does not include the feature, so it cannot be turned on.
    #[error("The license does not include this feature. Nothing was changed.")]
    FeatureNotLicensed,

    /// The signatories were saved before the barangay profile exists.
    #[error("Save the barangay profile first. Nothing was changed.")]
    ProfileMissing,

    /// A fiscal year with this year already exists.
    #[error("Fiscal year {year} already exists. Nothing was changed.")]
    FiscalYearExists {
        /// The year.
        year: i32,
    },

    /// A fund or account with this code already exists (M1-11, M1-12).
    #[error("The {what} code {code} is already used. Nothing was changed.")]
    CodeTaken {
        /// `fund` or `account`.
        what: &'static str,
        /// The code.
        code: String,
    },

    /// A record is already referred to by other records, so its code (and
    /// an account's class) cannot change (M1-11, M1-12). Records are never
    /// deleted.
    #[error(
        "This {what} is already used in other records, so its {fields} cannot be changed. \
         Nothing was changed."
    )]
    CodeLocked {
        /// `fund` or `account`.
        what: &'static str,
        /// `code`, or `code and class`.
        fields: &'static str,
    },

    /// No fund or account with this id.
    #[error("The {what} was not found. Nothing was changed.")]
    RecordNotFound {
        /// `fund` or `account`.
        what: &'static str,
    },

    /// No user account with this id.
    #[error("The user account was not found.")]
    UserNotFound,

    /// Only the Administrator and Treasurer roles can be given to an
    /// account (M1-13, decision 0011).
    #[error(
        "The {role} role cannot be given to an account. Choose Administrator or Treasurer. \
         Nothing was changed."
    )]
    RoleNotAssignable {
        /// The role's name.
        role: &'static str,
    },

    /// A list's "from" date is after its "to" date: the audit log viewer
    /// (M1-13) or the receipts (M2-03).
    #[error("The \"from\" date is after the \"to\" date.")]
    InvalidAuditDateRange,

    /// A booklet's numbers overlap another booklet's (M2-02).
    #[error("These numbers overlap another booklet, {range}. Nothing was changed.")]
    BookletOverlaps {
        /// The other booklet's range.
        range: String,
    },

    /// A booklet already has receipts or is in a posted RCD, so it is fixed
    /// (M2-02, M2-05).
    #[error(
        "This booklet already has recorded receipts or is in a posted RCD, so it cannot be edited. Nothing was changed."
    )]
    BookletInUse,

    /// The receipt number is outside the chosen booklet (M2-03).
    #[error("Receipt {number} is not in this booklet, which has {range}. Nothing was changed.")]
    ReceiptNumberNotInBooklet {
        /// The number.
        number: String,
        /// The numbers the booklet has.
        range: String,
    },

    /// The receipt number already has an entry (M2-03).
    #[error("Receipt {number} is already recorded. Nothing was changed.")]
    ReceiptNumberTaken {
        /// The number.
        number: String,
    },

    /// The receipt would skip numbers and that was not confirmed (M2-03).
    #[error("This skips {numbers}, which are not recorded yet. Nothing was changed.")]
    ReceiptNumbersSkipped {
        /// The skipped numbers.
        numbers: String,
    },

    /// The receipt's date is not allowed (M2-03).
    #[error("The receipt date cannot be used: {reason}. Nothing was changed.")]
    ReceiptDateRefused {
        /// Why, in plain language.
        reason: String,
    },

    /// A receipt line's account or fund cannot be used (M2-03).
    #[error("The receipt was not saved: {reason}.")]
    ReceiptLineRefused {
        /// Why, in plain language.
        reason: &'static str,
    },

    /// The receipt is already cancelled or replaced (M2-04).
    #[error("This receipt is already cancelled or replaced. Nothing was changed.")]
    ReceiptNotPosted,

    /// The receipt is in a posted RCD, so it is fixed (M2-05).
    #[error(
        "This receipt is in RCD {rcd}. Cancel that RCD before you cancel or correct the receipt. Nothing was changed."
    )]
    ReceiptReported {
        /// The RCD's number.
        rcd: String,
    },

    /// Every receipt is already in a posted RCD (M2-05).
    #[error("There are no unreported receipts. Nothing was changed.")]
    NothingToReport,

    /// Something must be put right before the RCD can be posted (M2-05).
    #[error("The RCD cannot be posted yet. {reason}. Nothing was changed.")]
    RcdNotReady {
        /// What, in plain language.
        reason: String,
    },

    /// A changed number format produced a number that already exists
    /// (M2-05).
    #[error(
        "The RCD number {number} is already used. Ask the Administrator to check the RCD number format in Settings. Nothing was changed."
    )]
    RcdNumberTaken {
        /// The number.
        number: String,
    },

    /// The RCD cannot be cancelled (M2-05).
    #[error("This RCD cannot be cancelled: {reason}. Nothing was changed.")]
    RcdNotCancellable {
        /// Why, in plain language.
        reason: &'static str,
    },

    /// Another bank account has the same bank and number (M3-01).
    #[error("This bank already has an account with this number. Nothing was changed.")]
    BankAccountTaken,

    /// The start month cannot be used (M3-02).
    #[error("The start month cannot be used: {reason}. Nothing was changed.")]
    StartMonthRefused {
        /// Why, in plain language.
        reason: String,
    },

    /// The opening balances can no longer be corrected (M3-02).
    #[error("The opening balances cannot be changed: {reason}. Nothing was changed.")]
    OpeningBalancesLocked {
        /// Why, in plain language.
        reason: &'static str,
    },

    /// The deposit cannot be posted (M3-03).
    #[error("The deposit was not posted: {reason}. Nothing was changed.")]
    DepositRefused {
        /// Why, in plain language.
        reason: String,
    },

    /// The deposit cannot be cancelled (M3-03).
    #[error("This deposit cannot be cancelled: {reason}. Nothing was changed.")]
    DepositNotCancellable {
        /// Why, in plain language.
        reason: &'static str,
    },

    /// The bank credit cannot be posted (M3-05).
    #[error("The bank credit was not posted: {reason}. Nothing was changed.")]
    BankCreditRefused {
        /// Why, in plain language.
        reason: String,
    },

    /// The bank credit cannot be cancelled (M3-05).
    #[error("This bank credit cannot be cancelled: {reason}. Nothing was changed.")]
    BankCreditNotCancellable {
        /// Why, in plain language.
        reason: &'static str,
    },

    /// The month cannot be closed (M3-07).
    #[error("The month was not closed: {reason}. Nothing was changed.")]
    MonthNotClosable {
        /// Why, in plain language.
        reason: String,
    },

    /// The month cannot be reopened (M3-07).
    #[error("The month was not reopened: {reason}. Nothing was changed.")]
    MonthNotReopenable {
        /// Why, in plain language.
        reason: &'static str,
    },

    /// A change to a budget was refused (M5, decision 0020).
    #[error("This budget change was refused: {reason}. Nothing was changed.")]
    BudgetRefused {
        /// Why, in plain language.
        reason: String,
    },

    /// Another supplier has the same name (M6-02).
    #[error("A supplier with this name is already in the directory. Nothing was changed.")]
    SupplierTaken,

    /// The voucher cannot be posted (M6, decision 0021).
    #[error("The voucher was not posted: {reason}. Nothing was changed.")]
    VoucherRefused {
        /// Why, in plain language.
        reason: String,
    },

    /// The voucher cannot be cancelled (M6, decision 0021).
    #[error("This voucher cannot be cancelled: {reason}. Nothing was changed.")]
    VoucherNotCancellable {
        /// Why, in plain language.
        reason: &'static str,
    },

    /// A spoiled check cannot be replaced (M6-07, decision 0021).
    #[error("The check was not replaced: {reason}. Nothing was changed.")]
    CheckNotReplaced {
        /// Why, in plain language.
        reason: String,
    },

    /// No backup was made (M4-01, decision 0019).
    #[error("No backup was made: {reason}. Your records were not changed.")]
    BackupFailed {
        /// What went wrong, in plain language.
        reason: &'static str,
    },

    /// The file is not a backup this version of the app can read (M4-01).
    #[error("This is not a backup file that this version of the app can read.")]
    NotABackup,

    /// Nothing was restored (M4-04, decision 0019).
    #[error("Nothing was restored: {reason}. The records on this computer were not changed.")]
    RestoreFailed {
        /// What went wrong, in plain language.
        reason: &'static str,
    },

    /// A restore without a login outside the cases that allow it (M4-06,
    /// decision 0019, rule 18).
    #[error(
        "A backup can be restored without logging in only during first-run setup, or when the \
         database is missing or cannot be unlocked. Log in as an Administrator to restore a \
         backup. Nothing was changed."
    )]
    RestoreNeedsLogin,

    /// A correction is the same as the entry it would replace (M2-04).
    #[error("The correction is the same as the recorded receipt. Nothing was changed.")]
    NothingToCorrect,

    /// An Administrator's password reset was refused (M1-13).
    #[error("This password cannot be reset here: {reason}. Nothing was changed.")]
    PasswordResetNotAllowed {
        /// Why, in plain language.
        reason: &'static str,
    },

    /// A business rule refused the request (for example a password that is
    /// too short).
    #[error(transparent)]
    Rule(#[from] treasurer_core::CoreError),

    /// A file system operation failed.
    #[error("The database folder could not be used ({action}).")]
    Io {
        /// What was being done, for example "create the database file".
        action: &'static str,
        /// The underlying error.
        #[source]
        source: std::io::Error,
    },

    /// SQLite reported an error.
    #[error("The database reported an error.")]
    Sqlite(#[from] rusqlite::Error),
}

/// Shorthand for results from the storage layer.
pub type StorageResult<T> = Result<T, StorageError>;

#[cfg(test)]
mod tests {
    use super::StorageError;

    #[test]
    fn open_failures_say_the_database_was_not_changed() {
        for error in [
            StorageError::KeyMissing,
            StorageError::KeyStoreUnavailable,
            StorageError::KeyInvalid,
            StorageError::CannotUnlock,
            StorageError::NotOurDatabase,
            StorageError::DatabaseTooNew,
            StorageError::MigrationChanged { version: 1 },
            StorageError::MigrationHistoryInvalid,
            StorageError::MigrationFailed {
                version: 2,
                source: rusqlite::Error::InvalidQuery,
            },
            StorageError::MigrationBrokeReferences,
            StorageError::AuditProtectionMissing,
            StorageError::ChangedDuringMigration,
            StorageError::NotMigratedBecauseDamaged,
            StorageError::SafetyCopyFailed { reason: "test" },
            StorageError::InvalidAuditEntry { reason: "test" },
            StorageError::AuditChainBroken,
        ] {
            assert!(
                error.to_string().contains("was not changed"),
                "message should reassure the user: {error}"
            );
        }
    }
}
