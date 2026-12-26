//! Restoring a backup and the restore commands (M4-04 to M4-06, decision
//! 0019). Synthetic data, temporary folders and in-memory keys. What happens
//! when a restore stops halfway is tested in `src/restore.rs`.

#![allow(clippy::unwrap_used, clippy::panic)]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use chrono::Utc;
use tempfile::TempDir;
use treasurer_core::auth::{CredentialHasher, HashCost, Moment};
use treasurer_core::{BarangayDetails, Edition, Entitlements, Role};
use treasurer_storage::backup::{BACKUP_HEADER_BYTES, BackupHeader, create_backup};
use treasurer_storage::commands::{
    self, CheckRestoreRequest, CommandContext, CommandError, CommandErrorKind, LoginRequest,
    RestorePreview, RestoreRequest, RestoreResult, Secret,
};
use treasurer_storage::restore::{PreparedRestore, prepare, replace};
use treasurer_storage::setup::{FirstRunSetup, complete_first_run_setup};
use treasurer_storage::users::{create_first_administrator, create_user};
use treasurer_storage::{
    Actor, Authenticator, DATABASE_FILE_NAME, Database, DatabaseKey, KeyProvider, MIGRATIONS,
    MemoryKeyProvider, Migration, Migrator, NewUser, SAFETY_COPY_FOLDER, StorageError,
    close_stale_sessions,
};

const FAST: HashCost = HashCost::FAST_FOR_TESTS;
const HASHER: CredentialHasher = CredentialHasher::with_cost(FAST);
const LOGIN_PASSWORD: &str = "synthetic-password";
const BACKUP_PASSWORD: &str = "synthetic backup password";

/// One computer: a data folder and a key store.
struct Pc {
    dir: TempDir,
    keys: Arc<MemoryKeyProvider>,
}

impl Pc {
    fn new() -> Self {
        let dir = TempDir::new().unwrap();
        fs::create_dir(dir.path().join("data")).unwrap();
        Self {
            dir,
            keys: Arc::new(MemoryKeyProvider::new()),
        }
    }

    /// A computer that is set up for `barangay`, and its open database.
    fn set_up(barangay: &str) -> (Self, Database) {
        let pc = Self::new();
        let mut db = pc.open().unwrap();
        fill(&mut db, barangay);
        (pc, db)
    }

    fn data(&self) -> PathBuf {
        self.dir.path().join("data")
    }

    fn path(&self) -> PathBuf {
        self.data().join(DATABASE_FILE_NAME)
    }

    fn open(&self) -> Result<Database, StorageError> {
        open(&self.path(), &self.keys)
    }

    fn kept(&self) -> Vec<PathBuf> {
        files(&self.data().join(SAFETY_COPY_FOLDER))
    }

    fn prepare(&self, backup: &Path, live: Option<&Database>) -> PreparedRestore {
        prepare(backup, BACKUP_PASSWORD, &self.path(), live, &*self.keys).unwrap()
    }

    fn context(&self, database: Option<Database>) -> CommandContext {
        CommandContext::new(
            database,
            Authenticator::new(HASHER),
            Entitlements::for_edition(Edition::Standard),
        )
        .with_backup_cost(FAST)
        .with_database_place(self.path(), self.keys.clone())
    }
}

/// The start-up steps, as the shell runs them.
fn open(path: &Path, keys: &MemoryKeyProvider) -> Result<Database, StorageError> {
    let mut db = Database::open_or_create(path, keys)?.database;
    Migrator::shipped().run_if_healthy(&mut db, &path.with_file_name(SAFETY_COPY_FOLDER))?;
    db.verify_audit_chain()?;
    close_stale_sessions(&mut db, Utc::now())?;
    Ok(db)
}

/// First-run setup for `barangay`, and a Treasurer.
fn fill(db: &mut Database, barangay: &str) {
    let barangay = BarangayDetails {
        barangay_name: barangay.into(),
        municipality: "Synthetic Town".into(),
        province: "Synthetic Province".into(),
        region: "Synthetic Region".into(),
        ..BarangayDetails::default()
    };
    let setup = FirstRunSetup {
        barangay: &barangay,
        username: "admin",
        full_name: "Ana Admin",
        password: LOGIN_PASSWORD,
    };
    let admin = complete_first_run_setup(db, &HASHER, &setup, Utc::now()).unwrap();
    let treasurer = NewUser {
        username: "treasurer",
        full_name: "Tess Treasurer",
        role: Role::Treasurer,
        password: LOGIN_PASSWORD,
    };
    create_user(db, &HASHER, &administrator(admin.user.id), &treasurer).unwrap();
    // Test set-up only: the change-at-first-login rule has its own tests.
    db.connection()
        .execute("UPDATE users SET must_change_password = 0", [])
        .unwrap();
}

fn administrator(user_id: i64) -> Actor {
    Actor {
        user_id,
        role: Role::Administrator,
    }
}

fn back_up(db: &mut Database, folder: &Path) -> PathBuf {
    create_backup(
        db,
        &administrator(1),
        folder,
        BACKUP_PASSWORD,
        FAST,
        Utc::now(),
    )
    .unwrap()
}

fn files(folder: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = fs::read_dir(folder)
        .into_iter()
        .flatten()
        .map(|entry| entry.unwrap().path())
        .collect();
    files.sort();
    files
}

fn barangay(db: &Database) -> String {
    db.connection()
        .query_row("SELECT barangay_name FROM barangay_profile", [], |row| {
            row.get(0)
        })
        .unwrap()
}

fn assert_refused<T: std::fmt::Debug>(result: Result<T, StorageError>, expected: &str) {
    match result {
        Err(error @ StorageError::RestoreFailed { .. }) => {
            let message = error.to_string();
            assert!(message.contains(expected), "{message}");
            assert!(message.contains("were not changed"));
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_new_computer_gets_every_record_from_the_file_and_its_password() {
    let (old, mut db) = Pc::set_up("Barangay Old");
    let file = back_up(&mut db, old.dir.path());
    let bytes = fs::read(&file).unwrap();

    let new = Pc::new();
    let prepared = new.prepare(&file, None);
    let shown = prepared.summary().barangay.as_ref().unwrap();
    assert_eq!(shown.barangay_name, "Barangay Old");
    assert!(!prepared.summary().upgraded);
    // Until it is confirmed, the computer has no database and no key.
    assert!(!new.path().exists());
    assert!(new.keys.current_key().is_none());

    let kept = replace(&mut None, prepared, &new.path(), &*new.keys, None).unwrap();
    assert_eq!(kept, None);
    let restored = new.open().unwrap();
    assert_eq!(barangay(&restored), "Barangay Old");
    assert!(restored.audit_status().is_intact());
    // It has its own key, and the backup file was only read.
    assert_ne!(new.keys.current_key(), old.keys.current_key());
    assert_eq!(fs::read(&file).unwrap(), bytes);
    // The audit log is still append-only.
    assert!(
        restored
            .connection()
            .execute("DELETE FROM audit_log", [])
            .is_err()
    );
}

#[test]
fn replaced_records_are_kept_and_the_key_stays() {
    let (pc, mut db) = Pc::set_up("Barangay Before");
    let (other, mut other_db) = Pc::set_up("Barangay Restored");
    let file = back_up(&mut other_db, other.dir.path());
    let key = pc.keys.current_key();
    db.write(|_| Ok(())).unwrap();

    let mut kept = Vec::new();
    for _ in 0..2 {
        let prepared = pc.prepare(&file, Some(&db));
        let mut live = Some(db);
        kept.push(
            replace(&mut live, prepared, &pc.path(), &*pc.keys, Some("admin"))
                .unwrap()
                .unwrap(),
        );
        assert!(live.is_none());
        db = pc.open().unwrap();
        assert_eq!(barangay(&db), "Barangay Restored");
    }
    assert_eq!(pc.keys.current_key(), key);
    // Both copies are there (the second name may sort first), and the first opens with the records it kept.
    let mut names = kept.clone();
    names.sort();
    assert_eq!(pc.kept(), names);
    assert_eq!(
        barangay(&open(&kept[0], &pc.keys).unwrap()),
        "Barangay Before"
    );

    let (action, after): (String, String) = db
        .connection()
        .query_row(
            "SELECT action, after_json FROM audit_log WHERE entity_type = 'backup' \
             ORDER BY id DESC LIMIT 1",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    assert_eq!(action, "backup.restore");
    let name = file.file_name().unwrap().to_str().unwrap();
    assert_eq!(
        after,
        format!(r#"{{"file":"{name}","restored_by":"admin"}}"#)
    );
}

#[test]
fn a_damaged_database_is_moved_aside_unchanged() {
    let (pc, mut db) = Pc::set_up("Barangay Synthetic");
    let file = back_up(&mut db, pc.dir.path());
    db.close().unwrap();
    // Damage one page that is not needed to open the file, so an
    // Administrator can still log in and restore over it.
    let good = fs::read(pc.path()).unwrap();
    let page = 4096;
    let (bytes, damaged) = (1..good.len() / page)
        .rev()
        .find_map(|number| {
            let mut bytes = good.clone();
            bytes[number * page + 100] ^= 0xff;
            fs::write(pc.path(), &bytes).unwrap();
            let opened = Database::open_or_create(&pc.path(), &*pc.keys).ok()?;
            Some((bytes, opened.database))
        })
        .unwrap();
    assert!(!damaged.check_integrity().unwrap().is_ok());
    let prepared = pc.prepare(&file, Some(&damaged));
    let kept = replace(
        &mut Some(damaged),
        prepared,
        &pc.path(),
        &*pc.keys,
        Some("admin"),
    )
    .unwrap()
    .unwrap();
    assert_eq!(fs::read(&kept).unwrap(), bytes);
    assert!(pc.open().unwrap().check_integrity().unwrap().is_ok());
}

#[test]
fn wrong_passwords_and_bad_files_change_nothing() {
    let (pc, mut db) = Pc::set_up("Barangay Synthetic");
    let file = back_up(&mut db, pc.dir.path());
    let good = fs::read(&file).unwrap();
    let before = files(&pc.data());
    let try_bytes = |bytes: &[u8], password: &str| {
        let path = pc.dir.path().join("tried.btdbak");
        fs::write(&path, bytes).unwrap();
        let result = prepare(&path, password, &pc.path(), Some(&db), &*pc.keys);
        assert_eq!(files(&pc.data()), before);
        result
    };
    assert_refused(
        try_bytes(&good, "synthetic backup passworD"),
        "password is wrong",
    );
    assert_refused(try_bytes(&good, ""), "password is wrong");
    for text in [
        &b""[..],
        b"BTDASHBACKUP",
        b"SQLite format 3\0 something else",
    ] {
        assert!(matches!(
            try_bytes(text, BACKUP_PASSWORD),
            Err(StorageError::NotABackup)
        ));
    }

    // Cut short anywhere, down to the header alone.
    let page = 4096;
    for length in [
        BACKUP_HEADER_BYTES,
        BACKUP_HEADER_BYTES + 100,
        BACKUP_HEADER_BYTES + page,
        good.len() / 2,
        good.len() - page,
        good.len() - 1,
    ] {
        match try_bytes(&good[..length], BACKUP_PASSWORD) {
            Err(StorageError::RestoreFailed { .. }) => {}
            other => panic!("{length}: {other:?}"),
        }
    }
    // One changed bit in any part.
    for part in 1..8 {
        let mut bytes = good.clone();
        let at = BACKUP_HEADER_BYTES + (bytes.len() - BACKUP_HEADER_BYTES) * part / 8 + 9;
        bytes[at] ^= 1;
        assert_refused(try_bytes(&bytes, BACKUP_PASSWORD), "damaged");
    }
    // A header that asks for far too much memory.
    let mut crafted = good.clone();
    crafted[16..20].copy_from_slice(&u32::MAX.to_be_bytes());
    assert_refused(try_bytes(&crafted, BACKUP_PASSWORD), "damaged");

    assert_refused(
        prepare(
            &pc.dir.path().join("missing.btdbak"),
            BACKUP_PASSWORD,
            &pc.path(),
            Some(&db),
            &*pc.keys,
        ),
        "not found",
    );
}

/// Turns `db` into a backup file, whatever it holds, as someone with the
/// format's description could.
fn wrap(db: Database, keys: &MemoryKeyProvider, folder: &Path) -> PathBuf {
    let source = db.path().to_path_buf();
    db.close().unwrap();
    // A backup's key comes from its header, so the copy is made with it.
    let mut header = Vec::from(&b"BTDASHBACKUP"[..]);
    for number in [1, FAST.memory_kib, FAST.iterations, FAST.parallelism] {
        header.extend_from_slice(&number.to_be_bytes());
    }
    header.extend_from_slice(b"synthetic-salt-1");
    let key = BackupHeader::parse(&header)
        .unwrap()
        .key(BACKUP_PASSWORD)
        .unwrap();
    let copy = folder.join("wrapped.db");
    rekey(&source, &keys.current_key().unwrap(), &copy, &key);
    header.extend(fs::read(&copy).unwrap());
    let file = folder.join("wrapped.btdbak");
    fs::write(&file, header).unwrap();
    file
}

fn rekey(from: &Path, old: &DatabaseKey, to: &Path, new: &DatabaseKey) {
    fs::write(to, b"").unwrap();
    let hex = |key: &DatabaseKey| {
        key.as_bytes()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
    };
    let unlock = |path: &Path, key: &DatabaseKey| {
        let c = rusqlite::Connection::open(path).unwrap();
        c.execute_batch(&format!("PRAGMA key = \"x'{}'\";", hex(key)))
            .unwrap();
        c
    };
    let source = unlock(from, old);
    let mut target = unlock(to, new);
    rusqlite::backup::Backup::new(&source, &mut target)
        .unwrap()
        .step(-1)
        .unwrap();
}

#[test]
fn an_older_backup_is_upgraded_and_a_newer_one_refused() {
    // Made by the version before the last migration.
    let old = Pc::new();
    let mut db = Database::open_or_create(&old.path(), &*old.keys)
        .unwrap()
        .database;
    let before = &MIGRATIONS[..MIGRATIONS.len() - 1];
    Migrator::new(before, "0.0.1")
        .unwrap()
        .run(&mut db, &old.data().join(SAFETY_COPY_FOLDER))
        .unwrap();
    db.verify_audit_chain().unwrap();
    fill(&mut db, "Barangay Older");
    let file = back_up(&mut db, old.dir.path());

    let new = Pc::new();
    let prepared = new.prepare(&file, None);
    assert!(prepared.summary().upgraded);
    replace(&mut None, prepared, &new.path(), &*new.keys, None).unwrap();
    let restored = new.open().unwrap();
    assert_eq!(barangay(&restored), "Barangay Older");
    assert_eq!(
        restored.schema_version().unwrap(),
        Migrator::shipped().target_version()
    );
    // Upgrading the copy made no safety copy of its own.
    assert!(new.kept().is_empty());

    // Made by a version with one more migration.
    let mut newer: Vec<Migration> = MIGRATIONS.to_vec();
    newer.push(Migration {
        version: Migrator::shipped().target_version() + 1,
        name: "newer",
        sql: "CREATE TABLE newer (id INTEGER PRIMARY KEY) STRICT;",
    });
    Migrator::new(&newer, "9.9.9")
        .unwrap()
        .run(&mut db, &old.data().join(SAFETY_COPY_FOLDER))
        .unwrap();
    let file = wrap(db, &old.keys, old.dir.path());
    let pc = Pc::new();
    assert_refused(
        prepare(&file, BACKUP_PASSWORD, &pc.path(), None, &*pc.keys),
        "newer version",
    );
    assert!(files(&pc.data()).is_empty());
}

#[test]
fn a_backup_changed_by_someone_who_knows_its_password_is_refused() {
    let changes = [
        (
            "DROP TRIGGER audit_log_no_update; \
             UPDATE audit_log SET after_json = '{\"x\":1}' WHERE id = 1; \
             CREATE TRIGGER audit_log_no_update BEFORE UPDATE ON audit_log \
             BEGIN SELECT RAISE(ABORT, 'no'); END;",
            "",
        ),
        (
            "CREATE TRIGGER extra AFTER INSERT ON audit_log BEGIN DELETE FROM users; END;",
            "complete set of records",
        ),
        ("PRAGMA application_id = 7;", ""),
    ];
    for (change, reason) in changes {
        let (pc, db) = Pc::set_up("Barangay Synthetic");
        db.connection().execute_batch(change).unwrap();
        let file = wrap(db, &pc.keys, pc.dir.path());
        let new = Pc::new();
        match prepare(&file, BACKUP_PASSWORD, &new.path(), None, &*new.keys) {
            Err(error @ StorageError::RestoreFailed { .. }) => {
                assert!(error.to_string().contains(reason), "{error}");
            }
            other => panic!("{change}: {other:?}"),
        }
        assert!(files(&new.data()).is_empty());
    }
}

#[test]
fn a_backup_without_records_is_refused() {
    let pc = Pc::new();
    let empty = pc.open().unwrap();
    let file = wrap(empty, &pc.keys, pc.dir.path());
    let new = Pc::new();
    assert_refused(
        prepare(&file, BACKUP_PASSWORD, &new.path(), None, &*new.keys),
        "complete set of records",
    );
}

/// Every backup the app can make can be restored, also one made before the
/// barangay profile was saved.
#[test]
fn a_backup_without_a_barangay_profile_is_restored() {
    let old = Pc::new();
    let mut db = old.open().unwrap();
    create_first_administrator(&mut db, &HASHER, "admin", "Ana Admin", LOGIN_PASSWORD).unwrap();
    let file = back_up(&mut db, old.dir.path());
    let new = Pc::new();
    let mut context = new.context(Some(new.open().unwrap()));
    commands::choose_recovery_file(&mut context, Some(file)).unwrap();
    let preview = check(&mut context, false, BACKUP_PASSWORD).unwrap();
    assert_eq!(preview.barangay_name, "Barangay profile not set up");
    assert_eq!(preview.place, None);
    confirm(&mut context, false, true, &new).unwrap();
    log_in(&mut context, "admin");
}

#[test]
fn without_a_verified_copy_nothing_is_replaced() {
    let (pc, mut db) = Pc::set_up("Barangay Synthetic");
    let file = back_up(&mut db, pc.dir.path());
    // A file is in the way of the safety copy folder.
    fs::write(pc.data().join(SAFETY_COPY_FOLDER), b"in the way").unwrap();
    let prepared = pc.prepare(&file, Some(&db));
    let mut live = Some(db);
    assert!(matches!(
        replace(&mut live, prepared, &pc.path(), &*pc.keys, None),
        Err(StorageError::RestoreFailed { .. })
    ));
    // The database was never closed, and can still be changed.
    let mut db = live.unwrap();
    back_up(&mut db, pc.dir.path());
}

#[test]
fn a_second_window_stops_the_restore() {
    let (pc, mut db) = Pc::set_up("Barangay Synthetic");
    let file = back_up(&mut db, pc.dir.path());
    let second = pc.open().unwrap();
    let prepared = pc.prepare(&file, Some(&db));
    let mut live = Some(db);
    assert_refused(
        replace(&mut live, prepared, &pc.path(), &*pc.keys, None),
        "Close every other window",
    );
    assert!(pc.kept().is_empty());
    // Both windows still work.
    second.close().unwrap();
    back_up(live.as_mut().unwrap(), pc.dir.path());
}

// The commands.

fn log_in(context: &mut CommandContext, username: &str) {
    let request = LoginRequest {
        username: username.into(),
        password: Secret::new(LOGIN_PASSWORD),
    };
    commands::login(context, request, Moment::now()).unwrap();
}

fn check(
    context: &mut CommandContext,
    signed_in: bool,
    password: &str,
) -> Result<RestorePreview, CommandError> {
    let request = CheckRestoreRequest {
        password: Secret::new(password),
    };
    if signed_in {
        commands::check_restore_file(context, request, Moment::now())
    } else {
        commands::check_recovery_file(context, request)
    }
}

fn confirm(
    context: &mut CommandContext,
    signed_in: bool,
    confirmed: bool,
    pc: &Pc,
) -> Result<RestoreResult, CommandError> {
    let request = RestoreRequest { confirmed };
    let reopen = || pc.open().ok();
    if signed_in {
        commands::restore_backup(context, request, reopen, Moment::now())
    } else {
        commands::restore_recovery_file(context, request, reopen)
    }
}

#[test]
fn an_administrator_checks_confirms_and_everyone_logs_in_again() {
    let (pc, mut db) = Pc::set_up("Barangay Synthetic");
    let file = back_up(&mut db, pc.dir.path());
    let mut context = pc.context(Some(db));
    log_in(&mut context, "admin");
    let now = Moment::now();

    // Nothing is picked, then nothing is checked.
    assert!(
        check(&mut context, true, BACKUP_PASSWORD)
            .unwrap_err()
            .message
            .contains("Choose the backup file")
    );
    let chosen = commands::choose_restore_file(&mut context, Some(file.clone()), now).unwrap();
    assert_eq!(chosen.file, Some(file.display().to_string()));
    // Closing the file window keeps the file.
    assert_eq!(
        commands::choose_restore_file(&mut context, None, now).unwrap(),
        chosen
    );
    assert!(
        confirm(&mut context, true, true, &pc)
            .unwrap_err()
            .message
            .contains("Check the backup file first")
    );

    let preview = check(&mut context, true, BACKUP_PASSWORD).unwrap();
    assert_eq!(preview.barangay_name, "Barangay Synthetic");
    assert_eq!(
        preview.place.as_deref(),
        Some("Synthetic Town, Synthetic Province")
    );
    assert!(preview.newest_record.ends_with('M'));
    assert_eq!(
        preview.kept_in,
        Some(pc.data().join(SAFETY_COPY_FOLDER).display().to_string())
    );
    // Without the confirmation nothing happens, and it can still be given.
    assert!(
        confirm(&mut context, true, false, &pc)
            .unwrap_err()
            .message
            .contains("Confirm")
    );
    assert!(context.has_session());
    assert!(pc.kept().is_empty());

    let result = confirm(&mut context, true, true, &pc).unwrap();
    assert_eq!(result.kept, Some(pc.kept()[0].display().to_string()));
    assert_eq!(
        commands::get_session(&mut context, now).unwrap_err().kind,
        CommandErrorKind::NotSignedIn
    );
    log_in(&mut context, "admin");
    let open: i64 = context
        .database_mut()
        .unwrap()
        .connection()
        .query_row(
            "SELECT count(*) FROM sessions WHERE ended_at IS NULL",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(open, 1);
    // The confirmation was used up.
    assert!(confirm(&mut context, true, true, &pc).is_err());
}

#[test]
fn a_new_choice_or_a_wrong_password_needs_a_new_check() {
    let (pc, mut db) = Pc::set_up("Barangay Synthetic");
    let file = back_up(&mut db, pc.dir.path());
    let mut context = pc.context(Some(db));
    log_in(&mut context, "admin");
    let now = Moment::now();
    for change in 0..3 {
        commands::choose_restore_file(&mut context, Some(file.clone()), now).unwrap();
        check(&mut context, true, BACKUP_PASSWORD).unwrap();
        match change {
            0 => {
                commands::choose_restore_file(&mut context, Some(file.clone()), now).unwrap();
            }
            1 => {
                check(&mut context, true, "not the backup password").unwrap_err();
            }
            _ => {
                commands::lock(&mut context, now).unwrap();
                log_in(&mut context, "admin");
            }
        }
        assert!(
            confirm(&mut context, true, true, &pc)
                .unwrap_err()
                .message
                .contains("Check the backup file first")
        );
    }
    assert!(pc.kept().is_empty());
}

#[test]
fn nobody_else_can_restore_over_working_records() {
    let (pc, mut db) = Pc::set_up("Barangay Synthetic");
    let file = back_up(&mut db, pc.dir.path());
    let mut context = pc.context(Some(db));
    let now = Moment::now();
    let attempt = |context: &mut CommandContext, expected: CommandErrorKind| {
        let kinds = [
            commands::choose_restore_file(context, Some(file.clone()), now)
                .unwrap_err()
                .kind,
            check(context, true, BACKUP_PASSWORD).unwrap_err().kind,
            confirm(context, true, true, &pc).unwrap_err().kind,
        ];
        assert_eq!(kinds, [expected; 3]);
        // The recovery commands are no way around it.
        assert!(!context.restore_allowed_without_login());
        for message in [
            commands::choose_recovery_file(context, Some(file.clone()))
                .unwrap_err()
                .message,
            check(context, false, BACKUP_PASSWORD).unwrap_err().message,
            confirm(context, false, true, &pc).unwrap_err().message,
        ] {
            assert!(message.contains("only during first-run setup"), "{message}");
        }
    };
    attempt(&mut context, CommandErrorKind::NotSignedIn);
    log_in(&mut context, "treasurer");
    attempt(&mut context, CommandErrorKind::PermissionDenied);

    // Nor the Administrator while the feature is off.
    let (pc, db) = Pc::set_up("Barangay Synthetic");
    let mut context = CommandContext::new(
        Some(db),
        Authenticator::new(HASHER),
        Entitlements::platform_only(),
    )
    .with_database_place(pc.path(), pc.keys.clone());
    log_in(&mut context, "admin");
    assert_eq!(
        commands::choose_restore_file(&mut context, None, now)
            .unwrap_err()
            .kind,
        CommandErrorKind::FeatureUnavailable
    );
}

/// Runs the whole recovery on `pc` and returns the kept path.
fn recover(pc: &Pc, database: Option<Database>, file: &Path) -> Option<String> {
    let mut context = pc.context(database);
    assert!(context.restore_allowed_without_login());
    commands::choose_recovery_file(&mut context, Some(file.to_path_buf())).unwrap();
    check(&mut context, false, BACKUP_PASSWORD).unwrap();
    let result = confirm(&mut context, false, true, pc).unwrap();
    // Records are there now, so the way in is closed.
    assert!(!context.restore_allowed_without_login());
    log_in(&mut context, "admin");
    result.kept
}

#[test]
fn recovery_works_in_first_run_setup_and_without_a_usable_database() {
    let (old, mut db) = Pc::set_up("Barangay Synthetic");
    let file = back_up(&mut db, old.dir.path());

    // First-run setup: a new, empty database.
    let new = Pc::new();
    let empty = new.open().unwrap();
    recover(&new, Some(empty), &file);

    // The database file is missing, but its key is saved.
    let (pc, db) = Pc::set_up("Barangay Synthetic");
    db.close().unwrap();
    fs::remove_file(pc.path()).unwrap();
    let key = pc.keys.current_key();
    assert!(matches!(pc.open(), Err(StorageError::DatabaseMissing)));
    assert_eq!(recover(&pc, None, &file), None);
    assert_eq!(pc.keys.current_key(), key);

    // The key is lost.
    let (mut pc, db) = Pc::set_up("Barangay Synthetic");
    db.close().unwrap();
    let bytes = fs::read(pc.path()).unwrap();
    pc.keys = Arc::new(MemoryKeyProvider::new());
    assert!(matches!(pc.open(), Err(StorageError::KeyMissing)));
    let kept = recover(&pc, None, &file).unwrap();
    assert_eq!(fs::read(kept).unwrap(), bytes);

    // The saved key is of another database. It is not replaced.
    let (mut pc, db) = Pc::set_up("Barangay Synthetic");
    db.close().unwrap();
    pc.keys = Arc::new(MemoryKeyProvider::with_key(
        DatabaseKey::generate().unwrap(),
    ));
    let key = pc.keys.current_key();
    assert!(matches!(pc.open(), Err(StorageError::CannotUnlock)));
    recover(&pc, None, &file).unwrap();
    assert_eq!(pc.keys.current_key(), key);
}

#[test]
fn recovery_is_refused_for_every_other_problem() {
    let (pc, db) = Pc::set_up("Barangay Synthetic");
    db.close().unwrap();
    // The database is fine but was not opened, for example because it comes
    // from a newer version.
    let mut context = pc.context(None);
    assert!(!context.restore_allowed_without_login());
    assert!(commands::choose_recovery_file(&mut context, None).is_err());
    // The key store cannot be read.
    pc.keys.set_unavailable(true);
    assert!(!context.restore_allowed_without_login());
    // The app does not know where its database is.
    let mut context = CommandContext::new(
        None,
        Authenticator::new(HASHER),
        Entitlements::for_edition(Edition::Standard),
    );
    assert!(!context.restore_allowed_without_login());
}

#[test]
fn a_broken_audit_chain_is_recovered_from_a_read_only_login() {
    let (pc, mut db) = Pc::set_up("Barangay Synthetic");
    let file = back_up(&mut db, pc.dir.path());
    db.connection()
        .execute_batch(
            "DROP TRIGGER audit_log_no_update; UPDATE audit_log SET occurred_at = \
             '2020-01-01T00:00:00Z' WHERE id = 2;",
        )
        .unwrap();
    db.verify_audit_chain().unwrap();
    let mut context = pc.context(Some(db));
    log_in(&mut context, "admin");
    let now = Moment::now();
    assert!(commands::get_session(&mut context, now).unwrap().read_only);
    commands::choose_restore_file(&mut context, Some(file), now).unwrap();
    check(&mut context, true, BACKUP_PASSWORD).unwrap();
    confirm(&mut context, true, true, &pc).unwrap();
    log_in(&mut context, "admin");
    assert!(!commands::get_session(&mut context, now).unwrap().read_only);
}

#[test]
fn no_password_or_key_reaches_a_response_or_the_audit_log() {
    let (pc, mut db) = Pc::set_up("Barangay Synthetic");
    let file = back_up(&mut db, pc.dir.path());
    let mut context = pc.context(Some(db));
    log_in(&mut context, "admin");
    let now = Moment::now();
    let request = CheckRestoreRequest {
        password: Secret::new(BACKUP_PASSWORD),
    };
    assert!(!format!("{request:?}").contains(BACKUP_PASSWORD));
    commands::choose_restore_file(&mut context, Some(file), now).unwrap();
    let preview = check(&mut context, true, BACKUP_PASSWORD).unwrap();
    let shown = format!("{context:?}{}", serde_json::to_string(&preview).unwrap());
    let result = confirm(&mut context, true, true, &pc).unwrap();
    let audit: String = context
        .database_mut()
        .unwrap()
        .connection()
        .query_row(
            "SELECT group_concat(coalesce(after_json, '')) FROM audit_log",
            [],
            |row| row.get(0),
        )
        .unwrap();
    let key = pc.keys.load_key().unwrap().unwrap();
    let key: String = key.as_bytes().iter().map(|b| format!("{b:02x}")).collect();
    for text in [shown, serde_json::to_string(&result).unwrap(), audit] {
        assert!(!text.contains(BACKUP_PASSWORD), "{text}");
        assert!(!text.contains(&key), "{text}");
    }
}
