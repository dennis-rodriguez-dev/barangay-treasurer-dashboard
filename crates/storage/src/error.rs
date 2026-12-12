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
         Restore it from a backup, or ask for help."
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

    /// The operating system could not produce random numbers for a new key.
    #[error("The app could not create a new encryption key. Try again.")]
    RandomUnavailable,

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
        ] {
            assert!(
                error.to_string().contains("was not changed"),
                "message should reassure the user: {error}"
            );
        }
    }
}
