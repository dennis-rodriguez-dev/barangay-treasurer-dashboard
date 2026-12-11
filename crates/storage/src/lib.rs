//! Encrypted local storage for the Barangay Treasurer Dashboard.
//!
//! This crate will own the SQLite (SQLCipher) database: opening and
//! encrypting the file, migrations with a safety copy, repositories, and
//! backup and restore. Business rules stay in `treasurer-core`.
//!
//! The encrypted database is added in task M1-02 and the migration runner in
//! task M1-03.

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
