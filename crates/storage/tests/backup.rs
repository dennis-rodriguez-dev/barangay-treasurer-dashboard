//! Encrypted backup files and their commands (M4-01 to M4-03, decision
//! 0019). Synthetic data, temporary folders and in-memory keys.

#![allow(clippy::unwrap_used, clippy::panic)]

use std::fs;
use std::path::{Path, PathBuf};

use chrono::Utc;
use rusqlite::types::ValueRef;
use tempfile::TempDir;
use treasurer_core::auth::{CredentialHasher, HashCost, Moment};
use treasurer_core::{BarangayDetails, CoreError, Edition, Entitlements, Role};
use treasurer_storage::backup::{BACKUP_HEADER_BYTES, BackupHeader, create_backup, last_backup};
use treasurer_storage::commands::{
    self, CommandContext, CommandError, CommandErrorKind, CreateBackupRequest, LoginRequest, Secret,
};
use treasurer_storage::profile::save_barangay_details;
use treasurer_storage::users::{create_first_administrator, create_user};
use treasurer_storage::{
    Actor, Authenticator, DATABASE_FILE_NAME, Database, MemoryKeyProvider, Migrator, NewUser,
    SAFETY_COPY_FOLDER, StorageError,
};

const FAST: HashCost = HashCost::FAST_FOR_TESTS;
const HASHER: CredentialHasher = CredentialHasher::with_cost(FAST);
const LOGIN_PASSWORD: &str = "synthetic-password";
const BACKUP_PASSWORD: &str = "synthetic backup password";

struct Setup {
    dir: TempDir,
    keys: MemoryKeyProvider,
    db: Database,
    admin: Actor,
    treasurer: Actor,
}

fn setup() -> Setup {
    let dir = TempDir::new().unwrap();
    fs::create_dir(dir.path().join("data")).unwrap();
    fs::create_dir(dir.path().join("usb")).unwrap();
    let keys = MemoryKeyProvider::new();
    let mut db = open(&dir.path().join("data").join(DATABASE_FILE_NAME), &keys);
    let admin = create_first_administrator(&mut db, &HASHER, "admin", "Ana Admin", LOGIN_PASSWORD)
        .unwrap()
        .user
        .id;
    let admin = Actor {
        user_id: admin,
        role: Role::Administrator,
    };
    let details = BarangayDetails {
        barangay_name: "Barangay Synthetic".into(),
        municipality: "Synthetic Town".into(),
        province: "Synthetic Province".into(),
        region: "Synthetic Region".into(),
        ..BarangayDetails::default()
    };
    save_barangay_details(&mut db, &admin, &details, Utc::now()).unwrap();
    let treasurer = create_user(
        &mut db,
        &HASHER,
        &admin,
        &NewUser {
            username: "treasurer",
            full_name: "Tess Treasurer",
            role: Role::Treasurer,
            password: LOGIN_PASSWORD,
        },
    )
    .unwrap()
    .user
    .id;
    // Test set-up only: the change-at-first-login rule has its own tests.
    db.connection()
        .execute("UPDATE users SET must_change_password = 0", [])
        .unwrap();
    Setup {
        dir,
        keys,
        db,
        admin,
        treasurer: Actor {
            user_id: treasurer,
            role: Role::Treasurer,
        },
    }
}

fn open(path: &Path, keys: &MemoryKeyProvider) -> Database {
    let mut db = Database::open_or_create(path, keys).unwrap().database;
    Migrator::shipped()
        .run(&mut db, &path.with_file_name(SAFETY_COPY_FOLDER))
        .unwrap();
    db.verify_audit_chain().unwrap();
    db
}

impl Setup {
    fn usb(&self) -> PathBuf {
        self.dir.path().join("usb")
    }

    fn data(&self) -> PathBuf {
        self.dir.path().join("data")
    }

    fn back_up(&mut self) -> Result<PathBuf, StorageError> {
        let folder = self.usb();
        create_backup(
            &mut self.db,
            &self.treasurer,
            &folder,
            BACKUP_PASSWORD,
            FAST,
            Utc::now(),
        )
    }
}

/// Opens a backup file as another computer would: only the file and a
/// password, in a new folder.
fn open_elsewhere(file: &Path, password: &str) -> Result<(TempDir, Database), StorageError> {
    let bytes = fs::read(file).unwrap();
    let key = BackupHeader::parse(&bytes)?.key(password)?;
    let dir = TempDir::new().unwrap();
    let path = dir.path().join(DATABASE_FILE_NAME);
    fs::write(&path, &bytes[BACKUP_HEADER_BYTES..]).unwrap();
    let db = Database::open_or_create(&path, &MemoryKeyProvider::with_key(key))?.database;
    Ok((dir, db))
}

fn names(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

/// Every row of every table, as text.
fn contents(db: &Database) -> Vec<String> {
    let c = db.connection();
    let tables: Vec<String> = c
        .prepare("SELECT name FROM sqlite_schema WHERE type = 'table' ORDER BY name")
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    let mut all = Vec::new();
    for table in tables {
        let mut statement = c.prepare(&format!("SELECT * FROM \"{table}\"")).unwrap();
        let columns = statement.column_count();
        let mut rows = statement.query([]).unwrap();
        while let Some(row) = rows.next().unwrap() {
            let values: Vec<String> = (0..columns)
                .map(|i| match row.get_ref(i).unwrap() {
                    ValueRef::Text(text) => String::from_utf8_lossy(text).into_owned(),
                    other => format!("{other:?}"),
                })
                .collect();
            all.push(format!("{table}: {}", values.join("|")));
        }
    }
    all
}

fn assert_failed(result: Result<PathBuf, StorageError>, expected: &str) {
    match result {
        Err(error @ StorageError::BackupFailed { .. }) => {
            let message = error.to_string();
            assert!(message.contains(expected), "{message}");
            assert!(message.contains("Your records were not changed"));
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_backup_opens_elsewhere_with_its_password_and_holds_every_record() {
    let mut s = setup();
    let before = contents(&s.db);
    let file = s.back_up().unwrap();
    let (_dir, mut copy) = open_elsewhere(&file, BACKUP_PASSWORD).unwrap();
    assert_eq!(contents(&copy), before);
    assert!(copy.check_integrity().unwrap().is_ok());
    assert!(copy.verify_audit_chain().unwrap().status().is_intact());
    // The audit log is still append-only in the backup.
    assert!(
        copy.connection()
            .execute("DELETE FROM audit_log", [])
            .is_err()
    );
}

#[test]
fn nothing_else_opens_a_backup() {
    let mut s = setup();
    let file = s.back_up().unwrap();
    for wrong in ["synthetic backup passworD", LOGIN_PASSWORD, ""] {
        assert!(matches!(
            open_elsewhere(&file, wrong),
            Err(StorageError::CannotUnlock)
        ));
    }
    // Not even this computer's own database key.
    let path = s.dir.path().join(DATABASE_FILE_NAME);
    fs::write(&path, &fs::read(&file).unwrap()[BACKUP_HEADER_BYTES..]).unwrap();
    assert!(matches!(
        Database::open_or_create(&path, &s.keys),
        Err(StorageError::CannotUnlock)
    ));
}

#[test]
fn a_backup_holds_no_readable_text_and_no_key() {
    let mut s = setup();
    let bytes = fs::read(s.back_up().unwrap()).unwrap();
    let key = s.keys.current_key().unwrap();
    for text in [
        b"SQLite format 3".as_slice(),
        b"CREATE TABLE",
        b"Synthetic",
        b"treasurer",
        b"argon2id",
        BACKUP_PASSWORD.as_bytes(),
        key.as_bytes(),
    ] {
        assert!(!bytes.windows(text.len()).any(|window| window == text));
    }
}

#[test]
fn two_backups_use_different_keys() {
    let mut s = setup();
    let first = fs::read(s.back_up().unwrap()).unwrap();
    let second = fs::read(s.back_up().unwrap()).unwrap();
    assert_ne!(
        BackupHeader::parse(&first).unwrap(),
        BackupHeader::parse(&second).unwrap()
    );
}

#[test]
fn changes_still_in_the_write_ahead_log_are_included() {
    let mut s = setup();
    assert!(
        fs::metadata(s.data().join("treasurer.db-wal"))
            .unwrap()
            .len()
            > 0
    );
    let file = s.back_up().unwrap();
    let (_dir, copy) = open_elsewhere(&file, BACKUP_PASSWORD).unwrap();
    let name: String = copy
        .connection()
        .query_row("SELECT barangay_name FROM barangay_profile", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(name, "Barangay Synthetic");
}

#[test]
fn a_backup_never_replaces_a_file() {
    let mut s = setup();
    let now = Utc::now();
    let folder = s.usb();
    let mut back_up =
        || create_backup(&mut s.db, &s.treasurer, &folder, BACKUP_PASSWORD, FAST, now).unwrap();
    // The same second twice.
    let first = back_up();
    let bytes = fs::read(&first).unwrap();
    let second = back_up();
    assert_ne!(first, second);
    assert_eq!(fs::read(&first).unwrap(), bytes);
    // An unfinished file left by a power cut is not touched either.
    let name = second.file_name().unwrap().to_str().unwrap();
    let left = folder.join(name.replace("-2.btdbak", "-3.btdbak.partial"));
    fs::write(&left, b"left over").unwrap();
    let third = back_up();
    assert!(third.to_str().unwrap().ends_with("-4.btdbak"));
    assert_eq!(fs::read(&left).unwrap(), b"left over");
}

#[test]
fn a_backup_changes_only_the_audit_log_and_leaves_no_work_file() {
    let mut s = setup();
    let before = contents(&s.db);
    let files = names(&s.data());
    let file = s.back_up().unwrap();
    let after = contents(&s.db);
    let added: Vec<&String> = after.iter().filter(|row| !before.contains(row)).collect();
    // The entry, and the chain head that every entry moves.
    assert_eq!(added.len(), 2, "{added:?}");
    assert!(added.iter().any(|row| row.starts_with("audit_log:")));
    assert!(added.iter().any(|row| row.contains("audit.chain_head")));
    assert_eq!(names(&s.data()), files);
    assert_eq!(
        names(&s.usb()),
        [file.file_name().unwrap().to_str().unwrap()]
    );
    assert!(s.db.verify_audit_chain().unwrap().status().is_intact());
}

#[test]
fn the_audit_entry_names_the_file_only() {
    let mut s = setup();
    let file = s.back_up().unwrap();
    let (user, action, after): (i64, String, String) =
        s.db.connection()
            .query_row(
                "SELECT user_id, action, after_json FROM audit_log ORDER BY id DESC LIMIT 1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .unwrap();
    let name = file.file_name().unwrap().to_str().unwrap();
    assert_eq!(user, s.treasurer.user_id);
    assert_eq!(action, "backup.create");
    assert_eq!(after, format!(r#"{{"file":"{name}"}}"#));
}

#[test]
fn a_work_file_left_by_a_power_cut_is_replaced() {
    let mut s = setup();
    fs::write(s.data().join("backup-work.db.partial"), b"half a copy").unwrap();
    s.back_up().unwrap();
    assert!(!s.data().join("backup-work.db.partial").exists());
}

#[test]
fn a_missing_folder_is_refused_and_nothing_changes() {
    let mut s = setup();
    let before = contents(&s.db);
    fs::remove_dir(s.usb()).unwrap();
    assert_failed(s.back_up(), "the chosen folder was not found");
    // A file where the folder should be.
    fs::write(s.usb(), b"not a folder").unwrap();
    assert_failed(s.back_up(), "the chosen folder was not found");
    assert_eq!(contents(&s.db), before);
    assert_eq!(last_backup(s.db.connection()).unwrap(), None);
}

/// If the entry cannot be saved, no file is left that looks complete.
#[test]
fn a_backup_that_cannot_be_recorded_leaves_no_file() {
    let mut s = setup();
    s.db.connection()
        .execute_batch(
            "CREATE TEMP TRIGGER stop BEFORE INSERT ON main.audit_log \
             BEGIN SELECT RAISE(ABORT, 'synthetic failure'); END;",
        )
        .unwrap();
    assert!(s.back_up().is_err());
    assert_eq!(names(&s.usb()), Vec::<String>::new());
    assert!(!s.data().join("backup-work.db.partial").exists());
    assert_eq!(last_backup(s.db.connection()).unwrap(), None);
}

#[test]
fn a_tampered_or_unchecked_database_is_not_backed_up() {
    let mut s = setup();
    // Not checked since it was opened, as after a failed integrity check.
    let path = s.data().join(DATABASE_FILE_NAME);
    let mut unchecked = Database::open_or_create(&path, &s.keys).unwrap().database;
    let result = create_backup(
        &mut unchecked,
        &s.admin,
        &s.usb(),
        BACKUP_PASSWORD,
        FAST,
        Utc::now(),
    );
    assert_failed(result, "did not pass its checks at start-up");

    // Tampered with after the check at start-up: the copy's own check finds it.
    s.db.connection()
        .execute_batch(
            "DROP TRIGGER audit_log_no_update; \
             UPDATE audit_log SET action = 'users.changed' WHERE id = 1; \
             CREATE TRIGGER audit_log_no_update BEFORE UPDATE ON audit_log \
             BEGIN SELECT RAISE(ABORT, 'audit_log entries cannot be changed'); END;",
        )
        .unwrap();
    assert_failed(s.back_up(), "tamper check");
    // And once the check has found it.
    s.db.verify_audit_chain().unwrap();
    assert_failed(s.back_up(), "tamper check");
    assert_eq!(names(&s.usb()), Vec::<String>::new());
}

/// Damage that appears on the disk while the app is open.
#[test]
fn a_damaged_database_is_not_backed_up() {
    let mut s = setup();
    let path = s.data().join(DATABASE_FILE_NAME);
    let keys = MemoryKeyProvider::with_key(s.keys.current_key().unwrap());
    s.db.close().unwrap();
    s.db = open(&path, &keys);
    s.db.connection()
        .execute_batch("PRAGMA shrink_memory")
        .unwrap();
    let mut bytes = fs::read(&path).unwrap();
    let middle = bytes.len() / 2;
    bytes[middle] ^= 0xff;
    fs::write(&path, &bytes).unwrap();
    assert_failed(s.back_up(), "No backup was made");
    assert_eq!(names(&s.usb()), Vec::<String>::new());
}

#[test]
fn a_short_password_and_a_role_without_the_permission_are_refused() {
    let mut s = setup();
    let folder = s.usb();
    let result = create_backup(
        &mut s.db,
        &s.treasurer,
        &folder,
        "elevenchars",
        FAST,
        Utc::now(),
    );
    assert!(matches!(
        result,
        Err(StorageError::Rule(CoreError::PasswordTooShort { min: 12 }))
    ));
    let viewer = Actor {
        user_id: s.treasurer.user_id,
        role: Role::Viewer,
    };
    let result = create_backup(
        &mut s.db,
        &viewer,
        &folder,
        BACKUP_PASSWORD,
        FAST,
        Utc::now(),
    );
    assert!(matches!(result, Err(StorageError::PermissionDenied)));
    assert_eq!(names(&folder), Vec::<String>::new());
}

// ----- Through the command guard -------------------------------------------

fn context(s: Setup, licensed: Entitlements) -> (TempDir, CommandContext) {
    let context = CommandContext::new(Some(s.db), Authenticator::new(HASHER), licensed)
        .with_backup_cost(FAST);
    (s.dir, context)
}

fn standard() -> Entitlements {
    Entitlements::for_edition(Edition::Standard)
}

fn login(context: &mut CommandContext, username: &str, now: Moment) {
    commands::login(
        context,
        LoginRequest {
            username: username.to_owned(),
            password: Secret::new(LOGIN_PASSWORD),
        },
        now,
    )
    .unwrap();
}

fn request() -> CreateBackupRequest {
    CreateBackupRequest {
        password: Secret::new(BACKUP_PASSWORD),
    }
}

/// All three commands are refused with `kind`.
fn all_refused(context: &mut CommandContext, folder: &Path, kind: CommandErrorKind, now: Moment) {
    let errors: [CommandError; 3] = [
        commands::get_backup_info(context, now).unwrap_err(),
        commands::choose_backup_folder(context, Some(folder.to_path_buf()), now).unwrap_err(),
        commands::create_backup(context, request(), now).unwrap_err(),
    ];
    for error in errors {
        assert_eq!(error.kind, kind);
    }
    assert_eq!(names(folder), Vec::<String>::new());
}

#[test]
fn the_guard_checks_session_then_feature_then_permission() {
    let now = Moment::now();
    let (dir, mut c) = context(setup(), standard());
    let usb = dir.path().join("usb");
    all_refused(&mut c, &usb, CommandErrorKind::NotSignedIn, now);

    let (dir, mut c) = context(setup(), Entitlements::platform_only());
    let usb = dir.path().join("usb");
    login(&mut c, "admin", now);
    all_refused(&mut c, &usb, CommandErrorKind::FeatureUnavailable, now);
    let dashboard = commands::get_dashboard(&mut c, now);
    assert!(dashboard.is_err() || dashboard.unwrap().last_backup.is_none());

    // A Viewer (no account can be given that role any more).
    let s = setup();
    s.db.connection()
        .execute(
            "UPDATE users SET role_id = (SELECT id FROM roles WHERE key = 'viewer') \
             WHERE username = 'treasurer'",
            [],
        )
        .unwrap();
    let (dir, mut c) = context(s, standard());
    let usb = dir.path().join("usb");
    login(&mut c, "treasurer", now);
    all_refused(&mut c, &usb, CommandErrorKind::PermissionDenied, now);
    let dashboard = commands::get_dashboard(&mut c, now).unwrap();
    assert_eq!(dashboard.last_backup, None);
}

#[test]
fn both_roles_can_back_up_and_see_when() {
    for username in ["admin", "treasurer"] {
        let now = Moment::now();
        let (dir, mut c) = context(setup(), standard());
        let usb = dir.path().join("usb");
        login(&mut c, username, now);

        let info = commands::get_backup_info(&mut c, now).unwrap();
        assert_eq!(info.last_backup, "Never");
        assert_eq!((info.folder, info.min_password_chars), (None, 12));
        let dashboard = commands::get_dashboard(&mut c, now).unwrap();
        assert_eq!(dashboard.last_backup.as_deref(), Some("Never"));

        // No folder yet, then a cancelled window: nothing is chosen.
        let error = commands::create_backup(&mut c, request(), now).unwrap_err();
        assert_eq!(error.message, "Choose a folder for the backup first.");
        let info = commands::choose_backup_folder(&mut c, None, now).unwrap();
        assert_eq!(info.folder, None);

        commands::choose_backup_folder(&mut c, Some(usb.clone()), now).unwrap();
        // Cancelling later keeps the folder.
        let info = commands::choose_backup_folder(&mut c, None, now).unwrap();
        assert_eq!(info.folder, Some(usb.display().to_string()));

        let result = commands::create_backup(&mut c, request(), now).unwrap();
        assert_eq!(names(&usb), [result.file_name.as_str()]);
        assert_ne!(result.info.last_backup, "Never");
        let dashboard = commands::get_dashboard(&mut c, now).unwrap();
        assert_eq!(dashboard.last_backup, Some(result.info.last_backup));
        assert!(open_elsewhere(&usb.join(result.file_name), BACKUP_PASSWORD).is_ok());
    }
}

#[test]
fn a_failed_backup_does_not_move_the_last_backup_date() {
    let now = Moment::now();
    let (dir, mut c) = context(setup(), standard());
    login(&mut c, "treasurer", now);
    let gone = dir.path().join("unplugged");
    commands::choose_backup_folder(&mut c, Some(gone), now).unwrap();
    let error = commands::create_backup(&mut c, request(), now).unwrap_err();
    assert_eq!(error.kind, CommandErrorKind::Failed);
    assert!(!format!("{error:?}").contains(BACKUP_PASSWORD));
    let info = commands::get_backup_info(&mut c, now).unwrap();
    assert_eq!(info.last_backup, "Never");
}

#[test]
fn the_backup_password_is_redacted_and_the_ui_cannot_send_a_folder() {
    assert!(!format!("{:?}", request()).contains(BACKUP_PASSWORD));
    let extra = r#"{"password":"synthetic backup password","folder":"C:\\Windows"}"#;
    assert!(serde_json::from_str::<CreateBackupRequest>(extra).is_err());
}
