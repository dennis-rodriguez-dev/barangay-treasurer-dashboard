//! The startup integrity check.

use rusqlite::{Connection, ErrorCode};

use crate::error::{StorageError, StorageResult};

/// Result of [`crate::Database::check_integrity`].
///
/// Problem descriptions come from SQLite and SQLCipher. They name pages and
/// tables, never record contents, so they are safe for the technical log.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct IntegrityReport {
    /// Pages whose encryption check (HMAC) failed: the file was damaged or
    /// altered outside the app.
    pub cipher_problems: Vec<String>,
    /// Structural problems found by SQLite's `quick_check`.
    pub structure_problems: Vec<String>,
}

impl IntegrityReport {
    pub(crate) fn run(connection: &Connection) -> StorageResult<Self> {
        let cipher_problems = collect(connection, "PRAGMA cipher_integrity_check")?;
        let structure_problems = match collect(connection, "PRAGMA quick_check") {
            Ok(lines) => lines.into_iter().filter(|line| line != "ok").collect(),
            // Damage bad enough to stop the check is itself the finding.
            Err(StorageError::Sqlite(error))
                if matches!(
                    error.sqlite_error_code(),
                    Some(ErrorCode::DatabaseCorrupt | ErrorCode::NotADatabase)
                ) =>
            {
                vec![String::from(
                    "the check stopped because the database is damaged",
                )]
            }
            Err(error) => return Err(error),
        };
        Ok(Self {
            cipher_problems,
            structure_problems,
        })
    }

    /// `true` when no problem was found.
    pub fn is_ok(&self) -> bool {
        self.cipher_problems.is_empty() && self.structure_problems.is_empty()
    }

    /// Total number of problems found.
    pub fn problem_count(&self) -> usize {
        self.cipher_problems.len() + self.structure_problems.len()
    }
}

fn collect(connection: &Connection, sql: &str) -> StorageResult<Vec<String>> {
    let mut statement = connection.prepare(sql)?;
    let rows = statement.query_map([], |row| row.get::<_, String>(0))?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}
