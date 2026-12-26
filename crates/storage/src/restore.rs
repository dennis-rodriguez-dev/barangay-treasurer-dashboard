//! Restoring an encrypted backup file (M4-04, decision 0019, rules 11 to 20).
//!
//! A restore has two halves, and the user confirms in between:
//!
//! 1. [`prepare`] copies the backup next to the database, re-encrypts the
//!    copy with **this computer's own key**, upgrades it if it is older, and
//!    checks it: password, integrity, structure, version and audit chain.
//!    Nothing else on the computer changes, and the backup file is only read.
//! 2. [`replace`] checks the prepared copy again, records `backup.restore`
//!    in its audit log, **keeps the current records** in the safety copy
//!    folder, and only then puts the prepared copy in their place, in one
//!    rename.
//!
//! | Current database | What is kept |
//! | --- | --- |
//! | Open and healthy | A verified safety copy. No verified copy, no restore |
//! | Damaged, or cannot be unlocked | The original files, moved aside unchanged |
//! | Missing | Nothing: there is nothing to keep |
//!
//! No kept file is ever deleted, and a saved key is never replaced. A new key
//! is saved only if none exists, just before the rename.

use std::fs::{self, File, OpenOptions};
use std::io::{ErrorKind, Read};
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use rusqlite::OptionalExtension;
use treasurer_core::BarangayDetails;

use crate::audit::NewAuditEntry;
use crate::backup::{
    BACKUP_HEADER_BYTES, BackupHeader, DATABASE_FILE_ENDINGS, WorkFile, with_ending,
};
use crate::database::{APPLICATION_ID, Database, unlock};
use crate::error::{StorageError, StorageResult};
use crate::json::JsonObject;
use crate::key::{DatabaseKey, KeyProvider};
use crate::migrations::Migrator;
use crate::profile::get_profile;
use crate::safety_copy::{
    SAFETY_COPY_FOLDER, copy_and_verify, create_verified, flush_to_disk, retry_if_busy,
};
use crate::setup::setup_needed;

const RECEIVED_FILE_NAME: &str = "restore-received.db.partial";
const PREPARED_FILE_NAME: &str = "restore-prepared.db.partial";

const DAMAGED: &str = "the backup file is damaged or incomplete";
const NOT_COMPLETE: &str = "the backup file does not hold a complete set of records";

/// A checked copy of a backup, ready to take the place of the database. Its
/// file is removed when this is dropped.
#[derive(Debug)]
pub struct PreparedRestore {
    file: WorkFile,
    key: DatabaseKey,
    backup_name: String,
    summary: RestoreSummary,
}

/// What a checked backup holds, for the user to confirm.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RestoreSummary {
    /// The barangay the records belong to, if its profile was saved.
    pub barangay: Option<BarangayDetails>,
    /// When the newest entry in the audit log was made.
    pub newest_record: DateTime<Utc>,
    /// `true` if the backup came from an older version and was upgraded.
    pub upgraded: bool,
}

impl PreparedRestore {
    /// What the backup holds.
    pub fn summary(&self) -> &RestoreSummary {
        &self.summary
    }

    /// The backup file's name.
    pub fn backup_name(&self) -> &str {
        &self.backup_name
    }
}

/// `true` in the only cases that allow a restore without a login (rule 18):
/// no Administrator exists yet, or the database is missing or cannot be
/// unlocked. `database` is the open database, if there is one; otherwise the
/// file itself is tried again, so a passing problem does not count.
pub fn allowed_without_login(
    database: Option<&Database>,
    path: &Path,
    keys: &dyn KeyProvider,
) -> bool {
    if let Some(database) = database {
        return setup_needed(database.connection()).unwrap_or(false);
    }
    // Without the key store the restore could not work either.
    let Ok(key) = keys.load_key() else {
        return false;
    };
    match fs::metadata(path) {
        Err(error) => error.kind() == ErrorKind::NotFound,
        Ok(file) if file.len() == 0 => true,
        Ok(_) => {
            key.is_none_or(|key| matches!(unlock(path, &key), Err(StorageError::CannotUnlock)))
        }
    }
}

/// Checks the backup in `backup` with its `password` and prepares a copy for
/// the database at `path`. `live` is the open database, if any.
///
/// # Errors
/// [`StorageError::NotABackup`], or [`StorageError::RestoreFailed`] with the
/// reason. Nothing is changed and no work file is left.
pub fn prepare(
    backup: &Path,
    password: &str,
    path: &Path,
    live: Option<&Database>,
    keys: &dyn KeyProvider,
) -> StorageResult<PreparedRestore> {
    prepare_copy(backup, password, path, live, keys).map_err(plain_reason)
}

fn prepare_copy(
    backup: &Path,
    password: &str,
    path: &Path,
    live: Option<&Database>,
    keys: &dyn KeyProvider,
) -> StorageResult<PreparedRestore> {
    let (received, backup_key) = receive(backup, password, path)?;
    let source = match Database::open_existing(received.path(), &backup_key) {
        Err(StorageError::CannotUnlock) => {
            return Err(refused(
                "the backup password is wrong, or the backup file is damaged",
            ));
        }
        other => other?,
    };
    if !is_sound(&source) {
        return Err(refused(DAMAGED));
    }

    // The saved key, or the open database's if it is no longer saved, or a
    // new one, which is saved only when the database is replaced.
    let key = match (keys.load_key()?, live) {
        (Some(key), _) => key,
        (None, Some(live)) => live.key().clone(),
        (None, None) => DatabaseKey::generate()?,
    };
    let file = WorkFile::claim(path, PREPARED_FILE_NAME)?;
    copy_and_verify(&source, file.path(), &key)?;
    source.close()?;
    drop(received);

    let mut copy = Database::open_existing(file.path(), &key)?;
    let version = Migrator::shipped().upgrade_work_copy(&mut copy)?;
    let summary = summarize(&copy, version)?;
    check(&mut copy)?;
    copy.close()?;
    Ok(PreparedRestore {
        file,
        key,
        backup_name: backup
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default(),
        summary,
    })
}

/// Copies the encrypted database out of the backup file into a work file, as
/// it is, and makes its key.
fn receive(backup: &Path, password: &str, path: &Path) -> StorageResult<(WorkFile, DatabaseKey)> {
    let io = |source| StorageError::Io {
        action: "read the backup file",
        source,
    };
    let mut file = File::open(backup).map_err(io)?;
    let mut header = Vec::with_capacity(BACKUP_HEADER_BYTES);
    (&mut file)
        .take(BACKUP_HEADER_BYTES as u64)
        .read_to_end(&mut header)
        .map_err(io)?;
    // A header made by hand can ask for a cost that is refused.
    let key = BackupHeader::parse(&header)?
        .key(password)
        .map_err(|_| refused(DAMAGED))?;
    let received = WorkFile::claim(path, RECEIVED_FILE_NAME)?;
    let mut work = OpenOptions::new()
        .write(true)
        .open(received.path())
        .map_err(io)?;
    std::io::copy(&mut file, &mut work).map_err(io)?;
    Ok((received, key))
}

fn is_sound(database: &Database) -> bool {
    database
        .check_integrity()
        .is_ok_and(|report| report.is_ok())
}

/// Every check a copy must pass before it may replace the database.
fn check(copy: &mut Database) -> StorageResult<()> {
    let application_id: i32 = copy
        .connection()
        .query_row("PRAGMA application_id", [], |row| row.get(0))?;
    if application_id != APPLICATION_ID || !is_sound(copy) {
        return Err(refused(DAMAGED));
    }
    if !Migrator::shipped().structure_matches(copy.connection())? {
        return Err(refused(NOT_COMPLETE));
    }
    if !copy.verify_audit_chain()?.status().is_intact() {
        return Err(refused(
            "the audit log in the backup did not pass its tamper check",
        ));
    }
    Ok(())
}

/// Reads what the backup holds. Refuses one without records: no version,
/// Administrator or audit entry. Every database that can be backed up has
/// all three.
fn summarize(copy: &Database, version: u32) -> StorageResult<RestoreSummary> {
    let c = copy.connection();
    let newest: Option<String> = c
        .query_row(
            "SELECT occurred_at FROM audit_log ORDER BY id DESC LIMIT 1",
            [],
            |row| row.get(0),
        )
        .optional()?;
    let newest = newest.and_then(|at| DateTime::parse_from_rfc3339(&at).ok());
    match newest {
        Some(newest) if version > 0 && !setup_needed(c)? => Ok(RestoreSummary {
            barangay: get_profile(c)?.map(|profile| profile.details),
            newest_record: newest.with_timezone(&Utc),
            upgraded: version < Migrator::shipped().target_version(),
        }),
        _ => Err(refused(NOT_COMPLETE)),
    }
}

/// The moments a restore could be interrupted, for the tests.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    CheckAgain,
    KeepCurrent,
    SaveKey,
    Swap,
}

/// Puts the prepared copy in the place of the database at `path`, after
/// keeping the current records. `restored_by` is the signed-in user's
/// username, for the audit entry. Returns where the current records are kept,
/// or `None` if there were none.
///
/// `live` is the open database, if there is one. It is closed just before the
/// change and is then `None`, whether or not the restore succeeded, and the
/// caller must open the database again. If it is still there after an error,
/// it is open and unchanged.
///
/// # Errors
/// [`StorageError::RestoreFailed`] with the reason. The records on the
/// computer are as they were.
pub fn replace(
    live: &mut Option<Database>,
    prepared: PreparedRestore,
    path: &Path,
    keys: &dyn KeyProvider,
    restored_by: Option<&str>,
) -> StorageResult<Option<PathBuf>> {
    replace_with(live, prepared, path, keys, restored_by, &mut |_| Ok(())).map_err(plain_reason)
}

fn replace_with(
    live: &mut Option<Database>,
    prepared: PreparedRestore,
    path: &Path,
    keys: &dyn KeyProvider,
    restored_by: Option<&str>,
    before: &mut dyn FnMut(Step) -> StorageResult<()>,
) -> StorageResult<Option<PathBuf>> {
    before(Step::CheckAgain)?;
    let new_key = match keys.load_key()? {
        None => true,
        Some(key) if key == prepared.key => false,
        Some(_) => {
            return Err(refused(
                "the saved encryption key changed. Check the backup again",
            ));
        }
    };
    record_restore(&prepared, restored_by)?;

    before(Step::KeepCurrent)?;
    let folder = path.with_file_name(SAFETY_COPY_FOLDER);
    let kept = keep_current(live, path, &folder)?;

    let swapped = (|| {
        before(Step::SaveKey)?;
        if new_key {
            keys.save_new_key(&prepared.key)?;
        }
        before(Step::Swap)?;
        // Replaces a healthy database, whose verified copy exists. Every
        // other database was moved aside, so nothing is there.
        retry_if_busy(|| fs::rename(prepared.file.path(), path)).map_err(|source| {
            StorageError::Io {
                action: "put the restored database in place",
                source,
            }
        })
    })();
    if let Err(error) = swapped {
        kept.put_back();
        return Err(error);
    }
    Ok(kept.shown)
}

/// Checks the prepared copy again, because it waited on the disk while the
/// user decided, and records the restore in its audit log.
fn record_restore(prepared: &PreparedRestore, restored_by: Option<&str>) -> StorageResult<()> {
    let path = prepared.file.path();
    let mut copy = Database::open_existing(path, &prepared.key)?;
    check(&mut copy)?;
    let after = JsonObject::new()
        .string("file", &prepared.backup_name)
        .optional_string("restored_by", restored_by)
        .finish();
    copy.write(|tx| {
        // The user may not exist in the restored records, so the entry holds
        // the name and is not linked to an account.
        tx.record(&NewAuditEntry::new("backup.restore", "backup").after(&after))
            .map(|_| ())
    })?;
    copy.close()?;
    // Closing folds the write-ahead log into the file. If it did not, the
    // file alone is not complete.
    if has_content(&with_ending(path, "-wal"))? {
        return Err(refused("the checked copy could not be finished"));
    }
    flush_to_disk(path)
}

/// Where the current records are kept, and how to undo it.
#[derive(Debug, Default)]
struct Kept {
    /// The kept copy, to show the user.
    shown: Option<PathBuf>,
    /// Files moved aside: from, to.
    moved: Vec<(PathBuf, PathBuf)>,
}

impl Kept {
    /// Moves files that were moved aside back. A verified safety copy stays:
    /// it is complete, and nothing here deletes one.
    fn put_back(&self) {
        for (from, to) in self.moved.iter().rev() {
            if !from.exists() {
                let _ = retry_if_busy(|| fs::rename(to, from));
            }
        }
    }
}

/// Keeps the current database in `folder` and closes it.
fn keep_current(live: &mut Option<Database>, path: &Path, folder: &Path) -> StorageResult<Kept> {
    let Some(database) = live.take_if(|database| !is_sound(database)) else {
        let Some(database) = live.as_ref() else {
            return move_aside(path, folder);
        };
        let copied = database
            .take_exclusively()
            .map_err(|_| {
                refused(
                    "the records are in use. Close every other window of this app and try again",
                )
            })
            .and_then(|()| create_verified(database, folder, database.schema_version()?));
        let copy = match copied {
            Ok(copy) => copy,
            Err(error) => {
                if database.share_again().is_err() {
                    // Closing it lets go of the lock; the caller opens it again.
                    live.take();
                }
                return Err(error);
            }
        };
        if let Some(database) = live.take() {
            database.close()?;
        }
        return Ok(Kept {
            shown: Some(copy.into_path()),
            moved: Vec::new(),
        });
    };
    // Damaged: it cannot be copied and verified, so its files are kept as
    // they are.
    database.close_untouched()?;
    move_aside(path, folder)
}

/// Moves the database's files into `folder` unchanged, the main file first:
/// without it the app sees a missing database and offers a restore again.
fn move_aside(path: &Path, folder: &Path) -> StorageResult<Kept> {
    let io = |source| StorageError::Io {
        action: "keep the current database",
        source,
    };
    let mut endings = Vec::new();
    for ending in DATABASE_FILE_ENDINGS {
        if has_content(&with_ending(path, ending))? {
            endings.push(ending);
        }
    }
    if endings.is_empty() {
        return Ok(Kept::default());
    }
    fs::create_dir_all(folder).map_err(io)?;
    let target = free_name(folder)?;
    let mut kept = Kept {
        shown: Some(target.clone()),
        moved: Vec::new(),
    };
    for ending in endings {
        let (from, to) = (with_ending(path, ending), with_ending(&target, ending));
        if let Err(source) = retry_if_busy(|| fs::rename(&from, &to)) {
            kept.put_back();
            return Err(io(source));
        }
        kept.moved.push((from, to));
    }
    Ok(kept)
}

/// A name in `folder` that no file uses, with any of the endings.
fn free_name(folder: &Path) -> StorageResult<PathBuf> {
    let stamp = Utc::now().format("%Y%m%dT%H%M%SZ");
    (1..100u32)
        .map(|attempt| folder.join(format!("treasurer-replaced-{stamp}-{attempt}.db")))
        .find(|name| {
            DATABASE_FILE_ENDINGS
                .iter()
                .all(|ending| !with_ending(name, ending).exists())
        })
        .ok_or(refused(
            "no free file name was found for the current records",
        ))
}

fn has_content(path: &Path) -> StorageResult<bool> {
    match fs::metadata(path) {
        Ok(file) => Ok(file.len() > 0),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(false),
        Err(source) => Err(StorageError::Io {
            action: "check the current database",
            source,
        }),
    }
}

fn refused(reason: &'static str) -> StorageError {
    StorageError::RestoreFailed { reason }
}

/// Turns a copy, disk or database error into a message about the restore.
fn plain_reason(error: StorageError) -> StorageError {
    match error {
        StorageError::RestoreFailed { .. }
        | StorageError::NotABackup
        | StorageError::KeyStoreUnavailable
        | StorageError::KeyInvalid => error,
        StorageError::SafetyCopyFailed { reason } => refused(reason),
        StorageError::DatabaseTooNew => {
            refused("the backup was made by a newer version of the app. Install that version first")
        }
        StorageError::MigrationChanged { .. } | StorageError::AuditProtectionMissing => {
            refused(NOT_COMPLETE)
        }
        StorageError::Io { source, .. } => refused(match source.kind() {
            ErrorKind::StorageFull => "there is not enough free space on this computer",
            ErrorKind::NotFound => {
                "the backup file was not found. Check that the USB drive is connected"
            }
            ErrorKind::PermissionDenied => {
                "Windows did not allow it. Close every other window of this app and try again"
            }
            _ => "a file could not be read or written. Check the drive and the free space",
        }),
        _ => refused("the backup could not be checked or put in place. Try again"),
    }
}

#[cfg(test)]
mod tests {
    use treasurer_core::Role;
    use treasurer_core::auth::{CredentialHasher, HashCost};

    use super::*;
    use crate::DATABASE_FILE_NAME;
    use crate::backup::create_backup;
    use crate::key::MemoryKeyProvider;
    use crate::safety_copy::table_row_counts;
    use crate::setup::{FirstRunSetup, complete_first_run_setup};
    use crate::users::Actor;

    const HASHER: CredentialHasher = CredentialHasher::with_cost(HashCost::FAST_FOR_TESTS);
    const PASSWORD: &str = "synthetic backup password";
    const STEPS: [Step; 4] = [
        Step::CheckAgain,
        Step::KeepCurrent,
        Step::SaveKey,
        Step::Swap,
    ];

    struct Pc {
        _dir: tempfile::TempDir,
        path: PathBuf,
        keys: MemoryKeyProvider,
        db: Option<Database>,
        backup: PathBuf,
    }

    fn open(path: &Path, keys: &MemoryKeyProvider) -> StorageResult<Database> {
        let mut db = Database::open_or_create(path, keys)?.database;
        Migrator::shipped().run(&mut db, &path.with_file_name(SAFETY_COPY_FOLDER))?;
        db.verify_audit_chain()?;
        Ok(db)
    }

    /// A computer whose database has one more record than its backup.
    fn pc() -> Pc {
        let dir = tempfile::TempDir::new().unwrap();
        fs::create_dir(dir.path().join("data")).unwrap();
        let path = dir.path().join("data").join(DATABASE_FILE_NAME);
        let keys = MemoryKeyProvider::new();
        let mut db = open(&path, &keys).unwrap();
        let barangay = BarangayDetails {
            barangay_name: "Barangay Synthetic".into(),
            municipality: "Synthetic Town".into(),
            province: "Synthetic Province".into(),
            region: "Synthetic Region".into(),
            ..BarangayDetails::default()
        };
        let setup = FirstRunSetup {
            barangay: &barangay,
            username: "admin",
            full_name: "Ana Admin",
            password: "synthetic-password",
        };
        let admin = complete_first_run_setup(&mut db, &HASHER, &setup, Utc::now()).unwrap();
        let actor = Actor {
            user_id: admin.user.id,
            role: Role::Administrator,
        };
        let backup = create_backup(
            &mut db,
            &actor,
            dir.path(),
            PASSWORD,
            HashCost::FAST_FOR_TESTS,
            Utc::now(),
        )
        .unwrap();
        db.write(|tx| {
            tx.record(&NewAuditEntry::new("test.newer_record", "test"))
                .map(|_| ())
        })
        .unwrap();
        Pc {
            _dir: dir,
            path,
            keys,
            db: Some(db),
            backup,
        }
    }

    fn has_newer_record(db: &Database) -> bool {
        db.connection()
            .query_row(
                "SELECT count(*) FROM audit_log WHERE action = 'test.newer_record'",
                [],
                |row| row.get::<_, i64>(0),
            )
            .unwrap()
            == 1
    }

    fn stop_at(stop: Step) -> impl FnMut(Step) -> StorageResult<()> {
        move |step| {
            if step == stop {
                Err(refused("the test stopped here"))
            } else {
                Ok(())
            }
        }
    }

    fn files(folder: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(folder)
            .into_iter()
            .flatten()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn a_failure_at_any_step_leaves_a_healthy_database_as_it_was() {
        for stop in STEPS {
            let mut pc = pc();
            let counts = table_row_counts(pc.db.as_ref().unwrap().connection()).unwrap();
            let prepared =
                prepare(&pc.backup, PASSWORD, &pc.path, pc.db.as_ref(), &pc.keys).unwrap();
            replace_with(
                &mut pc.db,
                prepared,
                &pc.path,
                &pc.keys,
                None,
                &mut stop_at(stop),
            )
            .unwrap_err();
            // Early failures do not even close it.
            assert_eq!(
                pc.db.is_some(),
                matches!(stop, Step::CheckAgain | Step::KeepCurrent),
                "{stop:?}"
            );
            let db = pc
                .db
                .take()
                .unwrap_or_else(|| open(&pc.path, &pc.keys).unwrap());
            assert!(has_newer_record(&db), "{stop:?}");
            assert_eq!(table_row_counts(db.connection()).unwrap(), counts);
            db.close().unwrap();
            let left = files(pc.path.parent().unwrap());
            assert!(
                !left.iter().any(|name| name.contains("partial")),
                "{left:?}"
            );
        }
    }

    #[test]
    fn a_failure_at_any_step_puts_a_locked_database_back_byte_for_byte() {
        for stop in STEPS {
            let mut pc = pc();
            pc.db.take().unwrap().close().unwrap();
            // The key of this database is lost.
            let keys = MemoryKeyProvider::new();
            let before = fs::read(&pc.path).unwrap();
            let prepared = prepare(&pc.backup, PASSWORD, &pc.path, None, &keys).unwrap();
            replace_with(
                &mut None,
                prepared,
                &pc.path,
                &keys,
                None,
                &mut stop_at(stop),
            )
            .unwrap_err();
            assert_eq!(fs::read(&pc.path).unwrap(), before, "{stop:?}");
            assert!(allowed_without_login(None, &pc.path, &keys), "{stop:?}");
            // A second try works.
            let prepared = prepare(&pc.backup, PASSWORD, &pc.path, None, &keys).unwrap();
            let kept = replace(&mut None, prepared, &pc.path, &keys, None)
                .unwrap()
                .unwrap();
            assert_eq!(fs::read(kept).unwrap(), before, "{stop:?}");
            open(&pc.path, &keys).unwrap();
        }
    }

    /// What a power cut at each step would leave, copied while the restore
    /// runs: the records open as before, or the app offers a restore and the
    /// kept copy holds them.
    #[test]
    fn a_power_cut_at_any_step_never_loses_the_records() {
        for healthy in [true, false] {
            for cut in STEPS {
                let mut pc = pc();
                let real_key = MemoryKeyProvider::with_key(pc.keys.current_key().unwrap());
                let keys = if healthy {
                    pc.keys
                } else {
                    pc.db.take().unwrap().close().unwrap();
                    MemoryKeyProvider::new()
                };
                let prepared =
                    prepare(&pc.backup, PASSWORD, &pc.path, pc.db.as_ref(), &keys).unwrap();
                let after = tempfile::TempDir::new().unwrap();
                let data = pc.path.parent().unwrap().to_path_buf();
                let mut key_then = None;
                replace_with(&mut pc.db, prepared, &pc.path, &keys, None, &mut |step| {
                    if step == cut {
                        key_then = keys.current_key();
                        for from in [data.clone(), data.join(SAFETY_COPY_FOLDER)] {
                            let to = after.path().join(from.strip_prefix(&data).unwrap());
                            fs::create_dir_all(&to).unwrap();
                            for name in files(&from) {
                                if from.join(&name).is_file() {
                                    fs::copy(from.join(&name), to.join(&name)).unwrap();
                                }
                            }
                        }
                    }
                    Ok(())
                })
                .unwrap();

                let path = after.path().join(DATABASE_FILE_NAME);
                let keys_then = key_then.map_or_else(MemoryKeyProvider::new, |key| {
                    MemoryKeyProvider::with_key(key)
                });
                if healthy {
                    assert!(has_newer_record(&open(&path, &keys_then).unwrap()));
                } else {
                    assert!(allowed_without_login(None, &path, &keys_then), "{cut:?}");
                    let kept = files(&after.path().join(SAFETY_COPY_FOLDER));
                    let records = kept.first().map_or(path, |name| {
                        after.path().join(SAFETY_COPY_FOLDER).join(name)
                    });
                    assert!(has_newer_record(&open(&records, &real_key).unwrap()));
                }
            }
        }
    }

    #[test]
    fn a_prepared_copy_that_changed_on_the_disk_is_refused() {
        let mut pc = pc();
        let prepared = prepare(&pc.backup, PASSWORD, &pc.path, pc.db.as_ref(), &pc.keys).unwrap();
        let mut bytes = fs::read(prepared.file.path()).unwrap();
        let middle = bytes.len() / 2;
        bytes[middle] ^= 1;
        fs::write(prepared.file.path(), bytes).unwrap();
        assert!(matches!(
            replace(&mut pc.db, prepared, &pc.path, &pc.keys, None),
            Err(StorageError::RestoreFailed { .. })
        ));
        assert!(has_newer_record(pc.db.as_ref().unwrap()));
    }

    #[test]
    fn a_saved_key_that_changed_since_the_check_is_refused() {
        let mut pc = pc();
        let prepared = prepare(&pc.backup, PASSWORD, &pc.path, pc.db.as_ref(), &pc.keys).unwrap();
        let other = MemoryKeyProvider::with_key(DatabaseKey::generate().unwrap());
        let held = other.current_key();
        assert!(replace(&mut pc.db, prepared, &pc.path, &other, None).is_err());
        assert_eq!(other.current_key(), held);
        assert!(has_newer_record(pc.db.as_ref().unwrap()));
    }
}
