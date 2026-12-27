//! Opening, creating and closing the encrypted database.
//!
//! # Safety rules (decision 0002)
//!
//! - An existing database is **never** overwritten, deleted or recreated.
//!   If its key is missing, wrong or unreadable, opening fails with a clear
//!   error and the file is left exactly as it was.
//! - A new key is generated only for a genuinely new database: no database
//!   file (or an empty, zero-byte one) **and** no saved key.
//! - If a key is saved but the database file is missing, nothing is created
//!   ([`StorageError::DatabaseMissing`]), so an empty database never silently
//!   takes the place of real records.
//! - The app refuses to work with a SQLite library that has no encryption.

use std::fs::OpenOptions;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use rusqlite::config::DbConfig;
use rusqlite::{Connection, ErrorCode, OpenFlags, TransactionBehavior};
use zeroize::Zeroizing;

use crate::audit::{self, AuditChainReport, AuditChainStatus, AuditedTransaction};
use crate::error::{StorageError, StorageResult};
use crate::integrity::IntegrityReport;
use crate::key::{DatabaseKey, KeyProvider};

/// File name of the database inside the app's local data folder.
pub const DATABASE_FILE_NAME: &str = "treasurer.db";

/// SQLite `application_id` that marks a file as a Barangay Treasurer
/// database: the ASCII bytes `BTDB`.
pub const APPLICATION_ID: i32 = 0x4254_4442;

/// How long a statement waits for a lock before giving up.
const BUSY_TIMEOUT: Duration = Duration::from_secs(5);

/// An open, unlocked, encrypted database connection.
#[derive(Debug)]
pub struct Database {
    connection: Connection,
    path: PathBuf,
    /// Kept so a safety copy can be encrypted with the same key. Wiped from
    /// memory when the database is dropped; never logged.
    key: DatabaseKey,
    /// Result of the last audit chain check on this connection.
    audit_status: AuditChainStatus,
}

/// The result of [`Database::open_or_create`].
#[derive(Debug)]
pub struct OpenedDatabase {
    /// The open database.
    pub database: Database,
    /// `true` if a new, empty database was created by this call.
    pub created: bool,
    /// Time taken to read the key, unlock and configure the database.
    pub open_time: Duration,
}

/// What is on disk at the database path before opening.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FileState {
    /// No database file.
    Missing,
    /// A zero-byte file (with no write-ahead log content): holds no records.
    Empty,
    /// A file with content: treated as a real database that must be kept.
    Existing,
}

impl Database {
    /// Opens the encrypted database at `path`, or creates it if this is
    /// genuinely the first run. See the module documentation for the rules.
    ///
    /// The folder containing `path` must already exist.
    pub fn open_or_create(path: &Path, keys: &dyn KeyProvider) -> StorageResult<OpenedDatabase> {
        let started = Instant::now();
        let (database, created) = match inspect(path)? {
            FileState::Existing => {
                let key = keys.load_key()?.ok_or(StorageError::KeyMissing)?;
                (Self::open_existing(path, &key)?, false)
            }
            FileState::Missing => {
                if keys.load_key()?.is_some() {
                    return Err(StorageError::DatabaseMissing);
                }
                claim_new_file(path)?;
                (Self::initialize_new(path, keys)?, true)
            }
            FileState::Empty => (Self::initialize_new(path, keys)?, true),
        };
        Ok(OpenedDatabase {
            database,
            created,
            open_time: started.elapsed(),
        })
    }

    /// Opens an existing database with `key`. Nothing is written until the
    /// key is proven correct.
    pub(crate) fn open_existing(path: &Path, key: &DatabaseKey) -> StorageResult<Self> {
        let connection = unlock(path, key)?;
        let has_tables = connection
            .query_row("SELECT count(*) FROM sqlite_schema", [], |row| {
                row.get::<_, i64>(0)
            })
            .map_err(map_unlock_error)?
            > 0;
        let application_id: i32 =
            connection.query_row("PRAGMA application_id", [], |row| row.get(0))?;
        if application_id != APPLICATION_ID {
            // An empty database with no mark is one this app started to
            // create and was interrupted; finish creating it. Anything else
            // belongs to something else and is left alone.
            if application_id != 0 || has_tables {
                return Err(StorageError::NotOurDatabase);
            }
            mark_as_ours(&connection)?;
        }
        configure(&connection)?;
        Ok(Self {
            connection,
            path: path.to_path_buf(),
            key: key.clone(),
            audit_status: AuditChainStatus::NotChecked,
        })
    }

    /// Sets up a new database in an empty file. Reuses a saved key if one
    /// exists (left by an interrupted earlier attempt); otherwise generates
    /// and saves a new key **before** any data is written with it.
    fn initialize_new(path: &Path, keys: &dyn KeyProvider) -> StorageResult<Self> {
        let key = match keys.load_key()? {
            Some(key) => key,
            None => {
                let key = DatabaseKey::generate()?;
                keys.save_new_key(&key)?;
                key
            }
        };
        let connection = unlock(path, &key)?;
        mark_as_ours(&connection)?;
        configure(&connection)?;
        Ok(Self {
            connection,
            path: path.to_path_buf(),
            key,
            audit_status: AuditChainStatus::NotChecked,
        })
    }

    /// Checks that every page is authentic (SQLCipher's HMAC check) and that
    /// the database structure is sound (SQLite's `quick_check`).
    pub fn check_integrity(&self) -> StorageResult<IntegrityReport> {
        IntegrityReport::run(&self.connection)
    }

    /// Verifies the audit log's hash chain ([`audit::verify_chain`]) and
    /// keeps the result, readable with [`Self::audit_status`]. Audit entries
    /// can be recorded only after this passed. Run it after migrating.
    pub fn verify_audit_chain(&mut self) -> StorageResult<AuditChainReport> {
        let report = audit::verify_chain(&self.connection)?;
        self.audit_status = report.status();
        Ok(report)
    }

    /// The audit chain's state as of the last [`Self::verify_audit_chain`].
    /// Later modules read this to show or act on a broken chain.
    pub fn audit_status(&self) -> &AuditChainStatus {
        &self.audit_status
    }

    /// Runs `change` in one write transaction and commits it if `change`
    /// returns `Ok`; any error rolls everything back.
    ///
    /// Every data change goes through here and records its audit entry with
    /// [`AuditedTransaction::record`] inside `change`, so the change and its
    /// entry are saved together or not at all. The transaction starts with
    /// `BEGIN IMMEDIATE`, taking the write lock first, so two writers can
    /// never both extend the audit chain from the same entry.
    pub fn write<T>(
        &mut self,
        change: impl FnOnce(&AuditedTransaction<'_>) -> StorageResult<T>,
    ) -> StorageResult<T> {
        let tx = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let write = AuditedTransaction::new(tx, self.audit_status.is_intact());
        let value = change(&write)?;
        write.commit()?;
        Ok(value)
    }

    /// The underlying connection, for the migration runner and repositories.
    pub fn connection(&self) -> &Connection {
        &self.connection
    }

    /// Mutable access to the connection, for transactions in this crate.
    pub(crate) fn connection_mut(&mut self) -> &mut Connection {
        &mut self.connection
    }

    /// The key this database was unlocked with, for its safety copies.
    pub(crate) fn key(&self) -> &DatabaseKey {
        &self.key
    }

    /// The schema version recorded in the database: the highest migration
    /// applied, or 0 if none was ever applied.
    pub fn schema_version(&self) -> StorageResult<u32> {
        let has_table: bool = self.connection.query_row(
            "SELECT count(*) > 0 FROM sqlite_schema WHERE type = 'table' AND name = 'schema_version'",
            [],
            |row| row.get(0),
        )?;
        if !has_table {
            return Ok(0);
        }
        Ok(self.connection.query_row(
            "SELECT coalesce(max(version), 0) FROM schema_version",
            [],
            |row| row.get(0),
        )?)
    }

    /// The database file's path.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Folds the write-ahead log into the main file and locks the database
    /// for this connection alone, until [`Self::share_again`] or closing.
    /// Fails if another copy of the app has it open (M4-04): replacing the
    /// file then could mix old and new records.
    pub(crate) fn take_exclusively(&self) -> StorageResult<()> {
        // Leaving WAL mode needs every other connection to be closed.
        let mode: String =
            self.connection
                .pragma_update_and_check(None, "journal_mode", "DELETE", |row| row.get(0))?;
        if !mode.eq_ignore_ascii_case("delete") {
            return Err(StorageError::Sqlite(rusqlite::Error::InvalidQuery));
        }
        self.connection
            .pragma_update(None, "locking_mode", "EXCLUSIVE")?;
        self.connection.execute_batch("BEGIN EXCLUSIVE; COMMIT;")?;
        Ok(())
    }

    /// Undoes [`Self::take_exclusively`].
    pub(crate) fn share_again(&self) -> StorageResult<()> {
        self.connection
            .pragma_update(None, "locking_mode", "NORMAL")?;
        // The lock is let go at the next read.
        self.schema_version()?;
        configure(&self.connection)
    }

    /// Closes the database without folding the write-ahead log into the main
    /// file, so a damaged database is left as it is (M4-04).
    pub(crate) fn close_untouched(self) -> StorageResult<()> {
        self.connection
            .set_db_config(DbConfig::SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE, true)?;
        self.close()
    }

    /// Closes the database, writing any pending changes from the write-ahead
    /// log back into the main file.
    pub fn close(self) -> StorageResult<()> {
        self.connection.close().map_err(|(_, error)| error.into())
    }
}

fn inspect(path: &Path) -> StorageResult<FileState> {
    let main_len = match std::fs::metadata(path) {
        Ok(meta) => Some(meta.len()),
        Err(error) if error.kind() == ErrorKind::NotFound => None,
        Err(source) => {
            return Err(StorageError::Io {
                action: "check the database file",
                source,
            });
        }
    };
    let mut wal = path.as_os_str().to_owned();
    wal.push("-wal");
    let wal_has_content = std::fs::metadata(PathBuf::from(wal)).is_ok_and(|meta| meta.len() > 0);
    Ok(match main_len {
        Some(len) if len > 0 => FileState::Existing,
        _ if wal_has_content => FileState::Existing,
        Some(_) => FileState::Empty,
        None => FileState::Missing,
    })
}

/// Creates the empty database file, failing if any file is already there.
/// This guarantees a new database is never created on top of an existing
/// one, even if one appeared since the path was inspected.
fn claim_new_file(path: &Path) -> StorageResult<()> {
    match OpenOptions::new().write(true).create_new(true).open(path) {
        Ok(_) => Ok(()),
        Err(error) if error.kind() == ErrorKind::AlreadyExists => Err(StorageError::Io {
            action: "create the database file, because a file appeared at the same time",
            source: error,
        }),
        Err(source) => Err(StorageError::Io {
            action: "create the database file",
            source,
        }),
    }
}

/// Opens the file (never creating it) and applies the key. Proves that the
/// library has encryption and that the key unlocks the file.
pub(crate) fn unlock(path: &Path, key: &DatabaseKey) -> StorageResult<Connection> {
    let flags = OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let connection = Connection::open_with_flags(path, flags)?;

    let mut sql = Zeroizing::new(String::with_capacity(96));
    sql.push_str("PRAGMA key = \"");
    sql.push_str(&key.sqlcipher_literal());
    sql.push_str("\";");
    connection.execute_batch(&sql)?;

    let cipher_version: Option<String> = connection
        .query_row("PRAGMA cipher_version", [], |row| row.get(0))
        .ok();
    if cipher_version.is_none_or(|version| version.is_empty()) {
        return Err(StorageError::EncryptionUnavailable);
    }

    // The first read decrypts page 1; a wrong key or damaged file fails here
    // before anything is written.
    connection
        .query_row("SELECT count(*) FROM sqlite_schema", [], |row| {
            row.get::<_, i64>(0)
        })
        .map_err(map_unlock_error)?;
    Ok(connection)
}

fn map_unlock_error(error: rusqlite::Error) -> StorageError {
    match error.sqlite_error_code() {
        Some(ErrorCode::NotADatabase | ErrorCode::DatabaseCorrupt) => StorageError::CannotUnlock,
        _ => StorageError::Sqlite(error),
    }
}

fn mark_as_ours(connection: &Connection) -> StorageResult<()> {
    connection.pragma_update(None, "application_id", APPLICATION_ID)?;
    Ok(())
}

/// Connection settings applied on every open.
fn configure(connection: &Connection) -> StorageResult<()> {
    connection.busy_timeout(BUSY_TIMEOUT)?;
    // Write-ahead log: readers never block the writer, and a crash during a
    // write cannot damage committed data.
    let journal_mode: String =
        connection.pragma_update_and_check(None, "journal_mode", "WAL", |row| row.get(0))?;
    if !journal_mode.eq_ignore_ascii_case("wal") {
        return Err(StorageError::Sqlite(rusqlite::Error::InvalidQuery));
    }
    // FULL: a committed transaction survives a power cut, which is common in
    // barangay offices. Slightly slower writes are an accepted cost.
    connection.pragma_update(None, "synchronous", "FULL")?;
    connection.pragma_update(None, "foreign_keys", true)?;
    // Temporary tables and sort files stay in memory, so no unencrypted
    // temporary file is ever written to disk.
    connection.pragma_update(None, "temp_store", "MEMORY")?;
    let foreign_keys: bool = connection.query_row("PRAGMA foreign_keys", [], |row| row.get(0))?;
    if !foreign_keys {
        return Err(StorageError::Sqlite(rusqlite::Error::InvalidQuery));
    }
    Ok(())
}
