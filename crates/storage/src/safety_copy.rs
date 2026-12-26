//! Safety copies taken before a migration (decision 0003).
//!
//! # How a copy is made
//!
//! 1. A new file `<name>.db.partial` is created in the safety copy folder.
//!    Creation fails if any file is already there, so nothing is overwritten.
//! 2. The open database is copied into it with SQLite's online backup API,
//!    encrypted with the same key. The backup reads a consistent snapshot of
//!    all committed data, including changes still in the write-ahead log, so
//!    no WAL checkpoint is needed and a checkpoint failure cannot affect it.
//!    Other open connections may keep reading while it runs.
//! 3. The copy is closed and flushed to disk (`sync_all`).
//! 4. The copy is **verified**: opened with the key, `cipher_integrity_check`
//!    and `quick_check` must pass, its `application_id` and schema version must
//!    match the original, and every table must hold the same number of rows.
//! 5. Only then is it renamed to `<name>.db`. A file without `.partial` is
//!    therefore always a complete, verified copy.
//!
//! If any step fails, the `.partial` file made by this attempt is removed,
//! an error is returned, and the caller does **not** migrate. If the app is
//! interrupted (power cut, crash) during steps 1 to 5, a `.partial` file may
//! remain. It is never used as a copy and the database itself was not
//! touched, because migration only starts after step 5.
//!
//! Safety copies are never deleted by the app. They are encrypted with this
//! computer's database key, so they are **not** backups: they cannot be opened
//! on another computer or after the key is lost.

use std::fs::{self, OpenOptions};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use chrono::Utc;
use rusqlite::Connection;
use rusqlite::backup::{Backup, StepResult};

use crate::database::{APPLICATION_ID, Database, unlock};
use crate::error::{StorageError, StorageResult};
use crate::integrity::IntegrityReport;
use crate::key::DatabaseKey;

/// Name of the folder, next to the database, that holds safety copies.
pub const SAFETY_COPY_FOLDER: &str = "safety-copies";

/// Ending of a copy that is still being made or was interrupted.
pub const PARTIAL_SUFFIX: &str = ".partial";

/// A complete, verified safety copy on disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SafetyCopy {
    path: PathBuf,
}

impl SafetyCopy {
    /// Where the copy is.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Where the copy is, by value.
    pub fn into_path(self) -> PathBuf {
        self.path
    }
}

/// Makes and verifies a safety copy of `database` in `folder`.
pub(crate) fn create_verified(
    database: &Database,
    folder: &Path,
    schema_version: u32,
) -> StorageResult<SafetyCopy> {
    fs::create_dir_all(folder).map_err(|source| failed("create the safety copy folder", source))?;

    let (final_path, partial_path) = claim_names(folder, schema_version)?;
    match copy_and_verify(database, &partial_path, database.key()) {
        Ok(()) => {}
        Err(error) => {
            // Remove only the incomplete file this attempt created. The
            // database itself was not touched.
            let _ = fs::remove_file(&partial_path);
            return Err(error);
        }
    }

    // `rename` would replace an existing file on Windows, so check first.
    // The name contains the time to the second and was free when claimed.
    if final_path.exists() {
        let _ = fs::remove_file(&partial_path);
        return Err(StorageError::SafetyCopyFailed {
            reason: "a file with the safety copy's name appeared",
        });
    }
    if let Err(source) = retry_if_busy(|| fs::rename(&partial_path, &final_path)) {
        let _ = fs::remove_file(&partial_path);
        return Err(failed("finish the safety copy", source));
    }
    Ok(SafetyCopy { path: final_path })
}

/// Picks a free name and creates the empty `.partial` file, refusing to
/// reuse any existing file.
fn claim_names(folder: &Path, schema_version: u32) -> StorageResult<(PathBuf, PathBuf)> {
    let stamp = Utc::now().format("%Y%m%dT%H%M%SZ");
    for attempt in 0..100u32 {
        let base = if attempt == 0 {
            format!("treasurer-v{schema_version:04}-{stamp}.db")
        } else {
            format!("treasurer-v{schema_version:04}-{stamp}-{attempt}.db")
        };
        let final_path = folder.join(&base);
        let partial_path = folder.join(format!("{base}{PARTIAL_SUFFIX}"));
        if final_path.exists() {
            continue;
        }
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&partial_path)
        {
            Ok(_) => return Ok((final_path, partial_path)),
            Err(error) if error.kind() == ErrorKind::AlreadyExists => continue,
            Err(source) => return Err(failed("create the safety copy file", source)),
        }
    }
    Err(StorageError::SafetyCopyFailed {
        reason: "no free file name was found in the safety copy folder",
    })
}

/// Copies `database` into the empty file at `partial_path`, encrypted with
/// `key`, and verifies the copy. `key` is the database's own key for a safety
/// copy, and the backup key for a backup ([`crate::backup`]). Pages are
/// decrypted in memory only, so nothing unencrypted reaches the disk.
pub(crate) fn copy_and_verify(
    database: &Database,
    partial_path: &Path,
    key: &DatabaseKey,
) -> StorageResult<()> {
    {
        let mut copy = unlock(partial_path, key)?;
        {
            let backup = Backup::new(database.connection(), &mut copy)?;
            // -1 copies every page in one step, under one read snapshot, so
            // the copy can never mix data from before and after a change.
            if backup.step(-1)? != StepResult::Done {
                return Err(StorageError::SafetyCopyFailed {
                    reason: "the database was busy and could not be copied",
                });
            }
        }
        copy.close()
            .map_err(|(_, error)| StorageError::from(error))?;
    }
    flush_to_disk(partial_path)?;

    let copy = unlock(partial_path, key)?;
    let result = verify(database.connection(), &copy);
    copy.close()
        .map_err(|(_, error)| StorageError::from(error))?;
    result
}

/// Forces the file's contents onto the disk, so a power cut right after the
/// copy cannot leave it half-written.
///
/// The file is opened for **writing** (without truncating or changing it):
/// on Windows, `sync_all` calls `FlushFileBuffers`, which requires write
/// access and fails with "Access is denied" on a read-only handle. Linux
/// allows `fsync` on a read-only handle, which is why CI did not catch this.
pub(crate) fn flush_to_disk(path: &Path) -> StorageResult<()> {
    OpenOptions::new()
        .write(true)
        .open(path)
        .and_then(|file| file.sync_all())
        .map_err(|source| failed("save the safety copy to disk", source))
}

/// Checks that `copy` is undamaged and holds the same tables and row counts
/// as `original`.
fn verify(original: &Connection, copy: &Connection) -> StorageResult<()> {
    if !IntegrityReport::run(copy)?.is_ok() {
        return Err(StorageError::SafetyCopyFailed {
            reason: "the copy did not pass the integrity check",
        });
    }
    let application_id: i32 = copy.query_row("PRAGMA application_id", [], |row| row.get(0))?;
    if application_id != APPLICATION_ID {
        return Err(StorageError::SafetyCopyFailed {
            reason: "the copy is not marked as a Barangay Treasurer database",
        });
    }
    if table_row_counts(original)? != table_row_counts(copy)? {
        return Err(StorageError::SafetyCopyFailed {
            reason: "the copy does not hold the same records as the database",
        });
    }
    if structure(original)? != structure(copy)? {
        return Err(StorageError::SafetyCopyFailed {
            reason: "the copy does not have the same structure as the database",
        });
    }
    Ok(())
}

/// Every table, index, trigger and view with the SQL that made it.
pub(crate) fn structure(connection: &Connection) -> StorageResult<Vec<(String, String)>> {
    let mut statement = connection
        .prepare("SELECT name, coalesce(sql, '') FROM sqlite_schema ORDER BY type, name")?;
    let rows = statement.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Every ordinary table with its number of rows, in name order.
pub(crate) fn table_row_counts(connection: &Connection) -> StorageResult<Vec<(String, i64)>> {
    let names: Vec<String> = {
        let mut statement = connection.prepare(
            "SELECT name FROM sqlite_schema
             WHERE type = 'table' AND name NOT LIKE 'sqlite_%' ORDER BY name",
        )?;
        let rows = statement.query_map([], |row| row.get(0))?;
        rows.collect::<Result<_, _>>()?
    };
    let mut counts = Vec::with_capacity(names.len());
    for name in names {
        // Table names come from sqlite_schema, not from the user; quoting
        // keeps any name valid as an identifier.
        let quoted = format!("\"{}\"", name.replace('"', "\"\""));
        let count: i64 =
            connection.query_row(&format!("SELECT count(*) FROM {quoted}"), [], |row| {
                row.get(0)
            })?;
        counts.push((name, count));
    }
    Ok(counts)
}

/// Runs a file operation, retrying briefly if Windows reports the file as
/// in use. Antivirus scanners and the search indexer often open a new file
/// for a moment right after it is written, which makes a rename fail with
/// "Access is denied" or a sharing violation. Waits about one second at most.
pub(crate) fn retry_if_busy(
    mut operation: impl FnMut() -> std::io::Result<()>,
) -> std::io::Result<()> {
    const ATTEMPTS: u32 = 10;
    let mut attempt = 1;
    loop {
        match operation() {
            Err(error) if attempt < ATTEMPTS && is_busy(&error) => {
                std::thread::sleep(std::time::Duration::from_millis(100));
                attempt += 1;
            }
            result => return result,
        }
    }
}

/// `true` for "Access is denied" and, on Windows, sharing and lock
/// violations (error codes 32 and 33).
fn is_busy(error: &std::io::Error) -> bool {
    error.kind() == ErrorKind::PermissionDenied
        || (cfg!(windows) && matches!(error.raw_os_error(), Some(32 | 33)))
}

fn failed(action: &'static str, source: std::io::Error) -> StorageError {
    StorageError::Io { action, source }
}

#[cfg(test)]
mod tests {
    use super::flush_to_disk;

    /// Regression test for the Windows "Access is denied" failure: flushing
    /// must work on an existing, closed file and must not change it.
    #[test]
    fn flushing_a_closed_file_works_and_leaves_it_unchanged() {
        let dir = tempfile::TempDir::new().unwrap();
        let path = dir.path().join("copy.db.partial");
        std::fs::write(&path, b"synthetic bytes").unwrap();
        flush_to_disk(&path).unwrap();
        flush_to_disk(&path).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"synthetic bytes");
    }

    /// Flushing never creates a file: a missing copy is an error.
    #[test]
    fn flushing_a_missing_file_is_an_error_and_creates_nothing() {
        let dir = tempfile::TempDir::new().unwrap();
        let path = dir.path().join("missing.db.partial");
        assert!(flush_to_disk(&path).is_err());
        assert!(!path.exists());
    }

    #[test]
    fn a_busy_file_is_retried_and_other_errors_are_not() {
        use std::io::{Error, ErrorKind};
        let mut calls = 0;
        let result = super::retry_if_busy(|| {
            calls += 1;
            if calls < 3 {
                Err(Error::from(ErrorKind::PermissionDenied))
            } else {
                Ok(())
            }
        });
        assert!(result.is_ok());
        assert_eq!(calls, 3);

        let mut calls = 0;
        let result = super::retry_if_busy(|| {
            calls += 1;
            Err(Error::from(ErrorKind::NotFound))
        });
        assert!(result.is_err());
        assert_eq!(calls, 1);
    }
}
