//! Windows-only tests of the database with the real Windows Credential
//! Manager (M1-02 security verification).
//!
//! Every test uses its own **disposable** credential, named
//! `ph.dennisrodriguez.barangaytreasurer/m1-02-test-<random>`, and a temporary
//! folder. The app's real key (`…/database-key`) and real database are never
//! read, changed or deleted. Each test deletes only its own disposable
//! credential when it finishes, even if it fails.
//!
//! These tests are ignored by default because they write to Credential
//! Manager. Run them on Windows with:
//!
//! ```powershell
//! cargo test -p treasurer-storage --test windows_credential_manager -- --ignored --test-threads=1
//! ```
#![cfg(windows)]
// Test helpers outside `#[test]` functions may unwrap too.
#![allow(clippy::unwrap_used)]

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use keyring_core::{CredentialStore, Entry};
use tempfile::TempDir;
use treasurer_core::auth::{CredentialHasher, HashCost};
use treasurer_core::{BarangayDetails, Role};
use treasurer_storage::backup::create_backup;
use treasurer_storage::key::{KEY_ACCOUNT, KEY_SERVICE, WINDOWS_CREDENTIAL_TARGET};
use treasurer_storage::restore::{allowed_without_login, prepare, replace};
use treasurer_storage::setup::{FirstRunSetup, complete_first_run_setup, setup_needed};
use treasurer_storage::{
    Actor, CredentialStoreKeyProvider, DATABASE_FILE_NAME, Database, KeyProvider, Migrator,
    SAFETY_COPY_FOLDER, StorageError,
};

/// A disposable test credential. Deleted when dropped.
struct TestCredential {
    target: String,
}

impl TestCredential {
    fn new() -> Self {
        let mut random = [0u8; 8];
        getrandom::fill(&mut random).unwrap();
        let suffix: String = random.iter().map(|b| format!("{b:02x}")).collect();
        let target = format!("ph.dennisrodriguez.barangaytreasurer/m1-02-test-{suffix}");
        assert_ne!(target, WINDOWS_CREDENTIAL_TARGET);
        Self { target }
    }

    fn provider(&self) -> CredentialStoreKeyProvider {
        CredentialStoreKeyProvider::windows_with_target(&self.target).unwrap()
    }

    /// Deletes this disposable credential (simulates a lost key).
    fn delete(&self) {
        let store: Arc<CredentialStore> = windows_native_keyring_store::Store::new().unwrap();
        let modifiers = HashMap::from([("target", self.target.as_str())]);
        let entry =
            Entry::new_in_store_with_modifiers(&store, KEY_SERVICE, KEY_ACCOUNT, &modifiers)
                .unwrap();
        // Ignore "not found": the test may already have deleted it.
        let _ = entry.delete_credential();
    }
}

impl Drop for TestCredential {
    fn drop(&mut self) {
        self.delete();
    }
}

fn db_path(dir: &TempDir) -> PathBuf {
    dir.path().join(DATABASE_FILE_NAME)
}

fn create_with_rows(path: &Path, keys: &dyn KeyProvider) {
    let opened = Database::open_or_create(path, keys).unwrap();
    assert!(opened.created);
    let conn = opened.database.connection();
    conn.execute_batch(
        "CREATE TABLE sample_records (id INTEGER PRIMARY KEY, note TEXT NOT NULL);
         INSERT INTO sample_records (note) VALUES ('synthetic one'), ('synthetic two'), ('synthetic three');",
    )
    .unwrap();
    opened.database.close().unwrap();
}

fn count_rows(db: &Database) -> i64 {
    db.connection()
        .query_row("SELECT count(*) FROM sample_records", [], |r| r.get(0))
        .unwrap()
}

/// Every file of the database (main, WAL, shared memory) as bytes.
fn snapshot(path: &Path) -> Vec<Option<Vec<u8>>> {
    ["", "-wal", "-shm"]
        .iter()
        .map(|suffix| {
            let mut p = path.as_os_str().to_owned();
            p.push(suffix);
            fs::read(PathBuf::from(p)).ok().filter(|b| !b.is_empty())
        })
        .collect()
}

#[test]
#[ignore = "writes a disposable credential to Windows Credential Manager"]
fn windows_first_run_saves_key_and_reopens() {
    let credential = TestCredential::new();
    let keys = credential.provider();
    let dir = TempDir::new().unwrap();
    let path = db_path(&dir);

    assert!(keys.load_key().unwrap().is_none());
    create_with_rows(&path, &keys);
    let saved = keys.load_key().unwrap();
    assert!(saved.is_some(), "the key must be in Credential Manager");

    // A fresh provider (as after restarting the app) finds the same key.
    let reopened = Database::open_or_create(&path, &credential.provider()).unwrap();
    assert!(!reopened.created);
    assert_eq!(count_rows(&reopened.database), 3);
    assert!(reopened.database.check_integrity().unwrap().is_ok());
    assert_eq!(keys.load_key().unwrap(), saved);
    println!("first run and reopen: OK");
}

#[test]
#[ignore = "writes a disposable credential to Windows Credential Manager"]
fn windows_missing_key_is_refused_and_nothing_changes() {
    let credential = TestCredential::new();
    let dir = TempDir::new().unwrap();
    let path = db_path(&dir);
    create_with_rows(&path, &credential.provider());
    let before = snapshot(&path);

    // Simulate a lost key: delete the disposable credential.
    credential.delete();
    let keys = credential.provider();
    assert!(keys.load_key().unwrap().is_none());

    let error = Database::open_or_create(&path, &keys).unwrap_err();
    assert!(matches!(error, StorageError::KeyMissing), "{error:?}");
    println!("missing key message: {error}");
    assert_eq!(snapshot(&path), before, "the database file must not change");
    assert!(
        keys.load_key().unwrap().is_none(),
        "no new key may be generated for an existing database"
    );
}

#[test]
#[ignore = "writes a disposable credential to Windows Credential Manager"]
fn windows_missing_file_is_refused_and_nothing_is_created() {
    let credential = TestCredential::new();
    let keys = credential.provider();
    let dir = TempDir::new().unwrap();
    let path = db_path(&dir);
    create_with_rows(&path, &keys);
    let key_before = keys.load_key().unwrap();

    let moved = dir.path().join("moved-away.db");
    fs::rename(&path, &moved).unwrap();

    let error = Database::open_or_create(&path, &keys).unwrap_err();
    assert!(matches!(error, StorageError::DatabaseMissing), "{error:?}");
    println!("missing file message: {error}");
    assert!(!path.exists(), "no empty database may be created");
    assert_eq!(
        keys.load_key().unwrap(),
        key_before,
        "the key must not change"
    );

    // Putting the file back restores every record.
    fs::rename(&moved, &path).unwrap();
    let opened = Database::open_or_create(&path, &keys).unwrap();
    assert_eq!(count_rows(&opened.database), 3);
}

#[test]
#[ignore = "writes disposable credentials to Windows Credential Manager"]
fn windows_wrong_key_is_refused_and_nothing_changes() {
    let credential_a = TestCredential::new();
    let credential_b = TestCredential::new();
    let dir_a = TempDir::new().unwrap();
    let dir_b = TempDir::new().unwrap();
    let path_a = db_path(&dir_a);
    create_with_rows(&path_a, &credential_a.provider());
    create_with_rows(&db_path(&dir_b), &credential_b.provider());
    let before = snapshot(&path_a);
    let key_b_before = credential_b.provider().load_key().unwrap();

    // Database A opened with key B.
    let error = Database::open_or_create(&path_a, &credential_b.provider()).unwrap_err();
    assert!(matches!(error, StorageError::CannotUnlock), "{error:?}");
    println!("wrong key message: {error}");
    assert_eq!(
        snapshot(&path_a),
        before,
        "the database file must not change"
    );
    assert_eq!(
        credential_b.provider().load_key().unwrap(),
        key_b_before,
        "the saved key must not change"
    );

    // The right key still opens it.
    let opened = Database::open_or_create(&path_a, &credential_a.provider()).unwrap();
    assert_eq!(count_rows(&opened.database), 3);
}

#[test]
#[ignore = "writes a disposable credential to Windows Credential Manager"]
fn windows_saved_key_is_never_replaced() {
    let credential = TestCredential::new();
    let keys = credential.provider();
    let first = treasurer_storage::DatabaseKey::generate().unwrap();
    keys.save_new_key(&first).unwrap();
    let second = treasurer_storage::DatabaseKey::generate().unwrap();
    let error = keys.save_new_key(&second).unwrap_err();
    assert!(matches!(error, StorageError::KeyAlreadyExists), "{error:?}");
    assert_eq!(keys.load_key().unwrap(), Some(first));
}

/// M4-07: from one computer's credential to another's, then again after that
/// credential is lost.
#[test]
#[ignore = "writes disposable credentials to Windows Credential Manager"]
fn windows_backup_restores_with_another_key_and_after_a_lost_key() {
    let hasher = CredentialHasher::with_cost(HashCost::FAST_FOR_TESTS);
    let password = "synthetic backup password";
    let now = chrono::Utc::now();
    let old = TestCredential::new();
    let old_dir = TempDir::new().unwrap();
    let mut db = Database::open_or_create(&db_path(&old_dir), &old.provider())
        .unwrap()
        .database;
    Migrator::shipped()
        .run(&mut db, &old_dir.path().join(SAFETY_COPY_FOLDER))
        .unwrap();
    db.verify_audit_chain().unwrap();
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
    let admin = complete_first_run_setup(&mut db, &hasher, &setup, now).unwrap();
    let admin = Actor {
        user_id: admin.user.id,
        role: Role::Administrator,
    };
    let usb = TempDir::new().unwrap();
    let file = create_backup(
        &mut db,
        &admin,
        usb.path(),
        password,
        HashCost::FAST_FOR_TESTS,
        now,
    )
    .unwrap();

    let new = TestCredential::new();
    let new_dir = TempDir::new().unwrap();
    let path = db_path(&new_dir);
    let restore = || {
        let keys = new.provider();
        assert!(allowed_without_login(None, &path, &keys));
        let prepared = prepare(&file, password, &path, None, &keys).unwrap();
        let kept = replace(&mut None, prepared, &path, &keys, None).unwrap();
        let opened = Database::open_or_create(&path, &keys).unwrap().database;
        assert!(!setup_needed(opened.connection()).unwrap());
        opened.close().unwrap();
        assert!(!allowed_without_login(None, &path, &keys));
        kept
    };
    assert_eq!(restore(), None);
    let first_key = new.provider().load_key().unwrap();
    assert_ne!(first_key, old.provider().load_key().unwrap());

    let before = snapshot(&path);
    new.delete();
    let kept = restore().unwrap();
    assert_eq!(
        snapshot(&kept),
        before,
        "the locked database is kept as it was"
    );
    assert_ne!(new.provider().load_key().unwrap(), first_key);
    println!("restore with another key and after a lost key: OK");
}
