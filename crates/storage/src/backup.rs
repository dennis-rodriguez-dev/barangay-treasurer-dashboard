//! Encrypted backup files (M4-01, decision 0019).
//!
//! # The file, format version 1
//!
//! | Bytes | Holds |
//! | --- | --- |
//! | 0 to 11 | The mark `BTDASHBACKUP` |
//! | 12 to 15 | Format version |
//! | 16 to 27 | Argon2id memory in KiB, passes and lanes |
//! | 28 to 43 | Random salt |
//! | 44 to the end | A complete SQLCipher database, encrypted with the backup key |
//!
//! Numbers are 4 bytes, big-endian. The backup key is made from the backup
//! password and the salt, so the file opens on any computer with its password
//! and with nothing else. The header is readable by anyone and holds nothing
//! about the barangay.
//!
//! # How a backup is made
//!
//! 1. The open database is copied, in one consistent step, into a work file
//!    next to it, already encrypted with the backup key, and the copy is
//!    verified: integrity, same tables and row counts, audit chain.
//! 2. The header and the work file are written to the chosen folder as
//!    `<name>.partial`, flushed, read back and compared.
//! 3. The file gets its final name in the same step that saves the
//!    `backup.create` audit entry.
//!
//! No existing file is ever replaced. After a failure the files made by that
//! attempt are removed, and a file without `.partial` is always complete.

use std::fs::{self, File, OpenOptions};
use std::io::{ErrorKind, Read, Write};
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use rusqlite::{Connection, OptionalExtension};
use sha2::{Digest, Sha256};
use treasurer_core::auth::{
    BACKUP_SALT_BYTES, HashCost, check_new_backup_password, derive_backup_key,
};
use treasurer_core::{Permission, to_ph_time};

use crate::audit::{AuditChainStatus, NewAuditEntry, verify_chain};
use crate::database::{Database, unlock};
use crate::error::{StorageError, StorageResult};
use crate::json::JsonObject;
use crate::key::DatabaseKey;
use crate::safety_copy::{PARTIAL_SUFFIX, copy_and_verify, retry_if_busy};
use crate::users::Actor;

/// Ending of a backup file.
pub const BACKUP_EXTENSION: &str = "btdbak";

/// Length of the readable header, in bytes.
pub const BACKUP_HEADER_BYTES: usize = 44;

const MARK: &[u8; 12] = b"BTDASHBACKUP";
const FORMAT_VERSION: u32 = 1;
const WORK_FILE_NAME: &str = "backup-work.db.partial";

/// The main database file's own ending (none), then those of the files
/// SQLite keeps beside it.
pub(crate) const DATABASE_FILE_ENDINGS: [&str; 4] = ["", "-wal", "-shm", "-journal"];

/// The readable start of a backup file: what is needed, with the password,
/// to make its key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BackupHeader {
    cost: HashCost,
    salt: [u8; BACKUP_SALT_BYTES],
}

impl BackupHeader {
    /// A header with a new random salt.
    fn new(cost: HashCost) -> StorageResult<Self> {
        let mut salt = [0u8; BACKUP_SALT_BYTES];
        getrandom::fill(&mut salt).map_err(|_| StorageError::RandomUnavailable)?;
        Ok(Self { cost, salt })
    }

    /// The header as written to the file.
    fn to_bytes(self) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(BACKUP_HEADER_BYTES);
        bytes.extend_from_slice(MARK);
        for number in [
            FORMAT_VERSION,
            self.cost.memory_kib,
            self.cost.iterations,
            self.cost.parallelism,
        ] {
            bytes.extend_from_slice(&number.to_be_bytes());
        }
        bytes.extend_from_slice(&self.salt);
        bytes
    }

    /// Reads a header. Refuses a file without the mark, one that is too
    /// short, and a format this version does not know.
    pub fn parse(bytes: &[u8]) -> StorageResult<Self> {
        let rest = bytes
            .strip_prefix(MARK.as_slice())
            .ok_or(StorageError::NotABackup)?;
        let (numbers, rest) = rest
            .split_first_chunk::<16>()
            .ok_or(StorageError::NotABackup)?;
        let (salt, _) = rest
            .split_first_chunk::<BACKUP_SALT_BYTES>()
            .ok_or(StorageError::NotABackup)?;
        let mut values = numbers
            .as_chunks::<4>()
            .0
            .iter()
            .map(|chunk| u32::from_be_bytes(*chunk));
        let mut next = || values.next().ok_or(StorageError::NotABackup);
        if next()? != FORMAT_VERSION {
            return Err(StorageError::NotABackup);
        }
        Ok(Self {
            cost: HashCost {
                memory_kib: next()?,
                iterations: next()?,
                parallelism: next()?,
            },
            salt: *salt,
        })
    }

    /// The key `password` gives for this file. Whether it is the right one
    /// is known only when the database after the header is opened with it.
    pub fn key(&self, password: &str) -> StorageResult<DatabaseKey> {
        let key = derive_backup_key(password, &self.salt, self.cost)?;
        DatabaseKey::from_bytes(key.as_slice())
    }
}

/// Makes an encrypted backup of `database` in `folder` and returns the new
/// file's path. The acting user needs [`Permission::BackupCreate`].
///
/// A database whose audit log or integrity is in doubt is refused, so every
/// backup file is known to be good.
pub fn create_backup(
    database: &mut Database,
    actor: &Actor,
    folder: &Path,
    password: &str,
    cost: HashCost,
    now: DateTime<Utc>,
) -> StorageResult<PathBuf> {
    actor.require(Permission::BackupCreate)?;
    check_new_backup_password(password)?;
    match database.audit_status() {
        AuditChainStatus::Intact { .. } => {}
        AuditChainStatus::Broken(_) => {
            return Err(refused("the audit log did not pass its tamper check"));
        }
        AuditChainStatus::NotChecked => {
            return Err(refused("the database did not pass its checks at start-up"));
        }
    }
    if !folder.is_dir() {
        return Err(refused(
            "the chosen folder was not found. Check that the USB drive is connected",
        ));
    }

    let header = BackupHeader::new(cost)?;
    let key = header.key(password)?;
    let work = WorkFile::claim(database.path(), WORK_FILE_NAME).map_err(plain_reason)?;
    make_work_copy(database, work.path(), &key).map_err(plain_reason)?;

    let target = Target::claim(folder, now)?;
    write_and_compare(&header, work.path(), &target.partial).map_err(plain_reason)?;
    finish(database, actor, &target)?;
    Ok(target.path.clone())
}

/// When the last successful backup was made, from the audit log, or `None`.
pub fn last_backup(connection: &Connection) -> StorageResult<Option<DateTime<Utc>>> {
    let at: Option<String> = connection
        .query_row(
            "SELECT occurred_at FROM audit_log \
             WHERE entity_type = 'backup' AND action = 'backup.create' \
             ORDER BY id DESC LIMIT 1",
            [],
            |row| row.get(0),
        )
        .optional()?;
    Ok(at
        .and_then(|at| DateTime::parse_from_rfc3339(&at).ok())
        .map(|at| at.with_timezone(&Utc)))
}

fn make_work_copy(database: &Database, path: &Path, key: &DatabaseKey) -> StorageResult<()> {
    copy_and_verify(database, path, key)?;
    // The chain is checked again on the copy: the check at start-up says
    // nothing about what happened to the file since.
    let copy = unlock(path, key)?;
    let report = verify_chain(&copy)?;
    copy.close()
        .map_err(|(_, error)| StorageError::from(error))?;
    if !report.status().is_intact() {
        return Err(refused("the audit log did not pass its tamper check"));
    }
    Ok(())
}

/// Writes the header and the work file to `partial`, flushes it to the disk
/// and reads it back to compare.
fn write_and_compare(header: &BackupHeader, work: &Path, partial: &Path) -> StorageResult<()> {
    let io = |source| StorageError::Io {
        action: "write the backup file",
        source,
    };
    let mut source = File::open(work).map_err(io)?;
    let mut target = OpenOptions::new().write(true).open(partial).map_err(io)?;
    let mut written = Sha256::new();
    let head = header.to_bytes();
    target.write_all(&head).map_err(io)?;
    written.update(&head);
    each_block(&mut source, |block| {
        written.update(block);
        target.write_all(block)
    })
    .map_err(io)?;
    target.sync_all().map_err(io)?;
    drop(target);

    let mut read_back = Sha256::new();
    each_block(&mut File::open(partial).map_err(io)?, |block| {
        read_back.update(block);
        Ok(())
    })
    .map_err(io)?;
    if written.finalize() != read_back.finalize() {
        return Err(refused("the saved file is not the same as the records"));
    }
    Ok(())
}

fn each_block(
    file: &mut File,
    mut use_block: impl FnMut(&[u8]) -> std::io::Result<()>,
) -> std::io::Result<()> {
    let mut buffer = vec![0u8; 64 * 1024];
    loop {
        match file.read(&mut buffer)? {
            0 => return Ok(()),
            length => use_block(buffer.get(..length).unwrap_or_default())?,
        }
    }
}

/// Saves the audit entry and gives the file its final name, together. The
/// entry holds the file's name only: no folder, password or key.
fn finish(database: &mut Database, actor: &Actor, target: &Target) -> StorageResult<()> {
    let mut renamed = false;
    let result = database.write(|tx| {
        let after = JsonObject::new().string("file", &target.name).finish();
        tx.record(
            &NewAuditEntry::new("backup.create", "backup")
                .by_user(actor.user_id)
                .after(&after),
        )?;
        // `rename` would replace an existing file on Windows.
        if target.path.exists() {
            return Err(refused("a file with the backup's name appeared"));
        }
        retry_if_busy(|| fs::rename(&target.partial, &target.path)).map_err(|source| {
            plain_reason(StorageError::Io {
                action: "finish the backup file",
                source,
            })
        })?;
        renamed = true;
        Ok(())
    });
    if result.is_err() && renamed {
        // The entry could not be saved, so this attempt's file goes too.
        let _ = fs::remove_file(&target.path);
    }
    result
}

/// The file being written in the chosen folder. Its `.partial` file is
/// removed when dropped, unless it was renamed.
struct Target {
    name: String,
    path: PathBuf,
    partial: PathBuf,
}

impl Target {
    /// Picks a free name from the Philippine time and creates the empty
    /// `.partial` file, never reusing an existing file.
    fn claim(folder: &Path, now: DateTime<Utc>) -> StorageResult<Self> {
        let stamp = to_ph_time(now).format("%Y-%m-%d-%H%M%S");
        for attempt in 1..100u32 {
            let suffix = if attempt == 1 {
                String::new()
            } else {
                format!("-{attempt}")
            };
            let name = format!("BarangayTreasurer-backup-{stamp}{suffix}.{BACKUP_EXTENSION}");
            let path = folder.join(&name);
            let partial = folder.join(format!("{name}{PARTIAL_SUFFIX}"));
            if path.exists() {
                continue;
            }
            match OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&partial)
            {
                Ok(_) => {
                    return Ok(Self {
                        name,
                        path,
                        partial,
                    });
                }
                Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
                Err(source) => {
                    return Err(plain_reason(StorageError::Io {
                        action: "create the backup file",
                        source,
                    }));
                }
            }
        }
        Err(refused("no free file name was found in the chosen folder"))
    }
}

impl Drop for Target {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.partial);
    }
}

/// An encrypted work file next to the database, with the files SQLite puts
/// beside it. Removed when dropped. One left by a power cut is replaced: it
/// is only ever this app's unfinished copy.
#[derive(Debug)]
pub(crate) struct WorkFile(PathBuf);

impl WorkFile {
    /// Creates the empty file `name` in the folder of `database`.
    pub(crate) fn claim(database: &Path, name: &str) -> StorageResult<Self> {
        let work = Self(database.with_file_name(name));
        work.remove();
        OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(work.path())
            .map_err(|source| StorageError::Io {
                action: "create the work file",
                source,
            })?;
        Ok(work)
    }

    pub(crate) fn path(&self) -> &Path {
        &self.0
    }

    fn remove(&self) {
        for ending in DATABASE_FILE_ENDINGS {
            let _ = fs::remove_file(with_ending(&self.0, ending));
        }
    }
}

impl Drop for WorkFile {
    fn drop(&mut self) {
        self.remove();
    }
}

/// `path` with `ending` added to its file name.
pub(crate) fn with_ending(path: &Path, ending: &str) -> PathBuf {
    let mut path = path.as_os_str().to_owned();
    path.push(ending);
    PathBuf::from(path)
}

fn refused(reason: &'static str) -> StorageError {
    StorageError::BackupFailed { reason }
}

/// Turns a copy, disk or database error into a message about the backup.
fn plain_reason(error: StorageError) -> StorageError {
    match error {
        StorageError::BackupFailed { .. } => error,
        StorageError::SafetyCopyFailed { reason } => refused(reason),
        StorageError::Io { source, .. } => refused(match source.kind() {
            ErrorKind::StorageFull => "there is not enough free space",
            ErrorKind::PermissionDenied | ErrorKind::ReadOnlyFilesystem => {
                "Windows does not allow saving in the chosen folder"
            }
            ErrorKind::NotFound => {
                "the chosen folder was not found. Check that the USB drive is connected"
            }
            _ => "the file could not be written. Check the drive and its free space",
        }),
        _ => refused("the records could not be copied. Check the free space and try again"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Pins format version 1. If this fails, existing backup files can no
    /// longer be read: keep reading version 1 and add a new version instead.
    #[test]
    fn header_format_v1_is_pinned() {
        let header = BackupHeader {
            cost: HashCost {
                memory_kib: 65_536,
                iterations: 3,
                parallelism: 1,
            },
            salt: *b"synthetic-salt-1",
        };
        let bytes = header.to_bytes();
        assert_eq!(
            bytes,
            b"BTDASHBACKUP\0\0\0\x01\0\x01\0\0\0\0\0\x03\0\0\0\x01synthetic-salt-1"
        );
        assert_eq!(bytes.len(), BACKUP_HEADER_BYTES);
        assert_eq!(BackupHeader::parse(&bytes).unwrap(), header);
    }

    /// Pins the key derivation of format version 1, for the same reason.
    #[test]
    fn key_derivation_v1_is_pinned() {
        let header = BackupHeader {
            cost: HashCost::FAST_FOR_TESTS,
            salt: *b"synthetic-salt-1",
        };
        let key = header.key("synthetic backup password").unwrap();
        assert_eq!(
            crate::lowercase_hex(key.as_bytes()),
            "ec7a48904bcd7797791a327cd094168c3d1d840c517d006d9a514d956ce20df0"
        );
    }

    #[test]
    fn other_files_and_unknown_versions_are_refused() {
        let good = BackupHeader {
            cost: HashCost::BACKUP,
            salt: [1; BACKUP_SALT_BYTES],
        }
        .to_bytes();
        let mut newer = good.clone();
        newer[15] = 2;
        for bytes in [
            &b""[..],
            b"SQLite format 3\0 and more text that is long enough to be a header",
            &good[..BACKUP_HEADER_BYTES - 1],
            &newer,
        ] {
            assert!(matches!(
                BackupHeader::parse(bytes),
                Err(StorageError::NotABackup)
            ));
        }
    }

    /// A header that asks for gigabytes is refused before any are used.
    #[test]
    fn a_crafted_cost_is_refused() {
        let header = BackupHeader {
            cost: HashCost {
                memory_kib: u32::MAX,
                iterations: 1,
                parallelism: 1,
            },
            salt: [1; BACKUP_SALT_BYTES],
        };
        assert!(
            BackupHeader::parse(&header.to_bytes())
                .unwrap()
                .key("x")
                .is_err()
        );
    }
}
