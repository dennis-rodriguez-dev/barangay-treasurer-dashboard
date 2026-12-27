//! Tests for the encrypted database (M1-02).
//!
//! These run on Linux in CI with `MemoryKeyProvider`. The Windows Credential
//! Manager provider is checked manually on Windows (see the pull request).

// Test helpers outside `#[test]` functions may unwrap too (clippy.toml only
// covers the test functions themselves).
#![allow(clippy::unwrap_used)]

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use rusqlite::{Connection, OpenFlags};
use tempfile::TempDir;
use treasurer_storage::{
    APPLICATION_ID, DATABASE_FILE_NAME, Database, DatabaseKey, KeyProvider, MemoryKeyProvider,
    StorageError,
};

const SQLITE_HEADER: &[u8; 16] = b"SQLite format 3\0";
const PAGE_SIZE: usize = 4096;

fn db_path(dir: &TempDir) -> PathBuf {
    dir.path().join(DATABASE_FILE_NAME)
}

/// Creates a database with a few synthetic rows and closes it.
fn create_with_rows(path: &Path, keys: &MemoryKeyProvider, rows: usize) {
    let opened = Database::open_or_create(path, keys).unwrap();
    assert!(opened.created);
    let conn = opened.database.connection();
    conn.execute_batch(
        "CREATE TABLE sample_records (id INTEGER PRIMARY KEY, note TEXT NOT NULL, amount_centavos INTEGER NOT NULL);",
    )
    .unwrap();
    for i in 0..rows {
        conn.execute(
            "INSERT INTO sample_records (note, amount_centavos) VALUES (?1, ?2)",
            (
                format!("synthetic record {i:05} {}", "x".repeat(200)),
                12_345,
            ),
        )
        .unwrap();
    }
    opened.database.close().unwrap();
}

fn count_rows(db: &Database) -> i64 {
    db.connection()
        .query_row("SELECT count(*) FROM sample_records", [], |r| r.get(0))
        .unwrap()
}

/// Everything on disk for the database: main file, WAL and shared memory.
fn snapshot(path: &Path) -> Vec<(String, Option<Vec<u8>>)> {
    ["", "-wal", "-shm"]
        .iter()
        .map(|suffix| {
            let mut p = path.as_os_str().to_owned();
            p.push(suffix);
            (suffix.to_string(), fs::read(PathBuf::from(p)).ok())
        })
        .map(|(s, bytes)| (s, bytes.filter(|b| !b.is_empty())))
        .collect()
}

fn other_key() -> DatabaseKey {
    DatabaseKey::generate().unwrap()
}

// ----- Creating and reopening -------------------------------------------

#[test]
fn first_run_creates_a_database_and_saves_a_new_key() {
    let dir = TempDir::new().unwrap();
    let keys = MemoryKeyProvider::new();
    let opened = Database::open_or_create(&db_path(&dir), &keys).unwrap();
    assert!(opened.created);
    assert!(keys.current_key().is_some());
    let app_id: i32 = opened
        .database
        .connection()
        .query_row("PRAGMA application_id", [], |r| r.get(0))
        .unwrap();
    assert_eq!(app_id, APPLICATION_ID);
}

#[test]
fn reopening_keeps_records_and_the_same_key() {
    let dir = TempDir::new().unwrap();
    let path = db_path(&dir);
    let keys = MemoryKeyProvider::new();
    create_with_rows(&path, &keys, 25);
    let key_before = keys.current_key();

    for _ in 0..3 {
        let opened = Database::open_or_create(&path, &keys).unwrap();
        assert!(!opened.created);
        assert_eq!(count_rows(&opened.database), 25);
        opened.database.close().unwrap();
    }
    assert_eq!(keys.current_key(), key_before);
}

#[test]
fn connection_settings_are_applied() {
    let dir = TempDir::new().unwrap();
    let keys = MemoryKeyProvider::new();
    let opened = Database::open_or_create(&db_path(&dir), &keys).unwrap();
    let conn = opened.database.connection();
    let journal: String = conn
        .query_row("PRAGMA journal_mode", [], |r| r.get(0))
        .unwrap();
    let fk: i64 = conn
        .query_row("PRAGMA foreign_keys", [], |r| r.get(0))
        .unwrap();
    let sync: i64 = conn
        .query_row("PRAGMA synchronous", [], |r| r.get(0))
        .unwrap();
    let temp: i64 = conn
        .query_row("PRAGMA temp_store", [], |r| r.get(0))
        .unwrap();
    assert_eq!(journal, "wal");
    assert_eq!(fk, 1);
    assert_eq!(sync, 2, "synchronous should be FULL");
    assert_eq!(temp, 2, "temp_store should be MEMORY");
}

#[test]
fn foreign_keys_are_enforced() {
    let dir = TempDir::new().unwrap();
    let keys = MemoryKeyProvider::new();
    let opened = Database::open_or_create(&db_path(&dir), &keys).unwrap();
    let conn = opened.database.connection();
    conn.execute_batch(
        "CREATE TABLE parents (id INTEGER PRIMARY KEY);
         CREATE TABLE children (id INTEGER PRIMARY KEY, parent_id INTEGER NOT NULL REFERENCES parents(id));",
    )
    .unwrap();
    let result = conn.execute("INSERT INTO children (parent_id) VALUES (99)", []);
    assert!(result.is_err());
}

#[test]
fn an_empty_file_is_treated_as_new() {
    let dir = TempDir::new().unwrap();
    let path = db_path(&dir);
    fs::write(&path, b"").unwrap();
    let keys = MemoryKeyProvider::new();
    let opened = Database::open_or_create(&path, &keys).unwrap();
    assert!(opened.created);
}

#[test]
fn interrupted_creation_reuses_the_saved_key() {
    // Simulates a crash after the key was saved but before the file was
    // written: an empty file plus a saved key.
    let dir = TempDir::new().unwrap();
    let path = db_path(&dir);
    fs::write(&path, b"").unwrap();
    let key = other_key();
    let keys = MemoryKeyProvider::with_key(key.clone());
    let opened = Database::open_or_create(&path, &keys).unwrap();
    assert!(opened.created);
    assert_eq!(keys.current_key(), Some(key));
}

// ----- Encryption -------------------------------------------------------

#[test]
fn file_has_no_plain_sqlite_header_and_no_readable_text() {
    let dir = TempDir::new().unwrap();
    let path = db_path(&dir);
    let keys = MemoryKeyProvider::new();
    create_with_rows(&path, &keys, 50);
    let bytes = fs::read(&path).unwrap();
    assert!(bytes.len() > PAGE_SIZE);
    assert_ne!(&bytes[..16], SQLITE_HEADER);
    let needle = b"synthetic record";
    assert!(!bytes.windows(needle.len()).any(|w| w == needle));
    let table = b"sample_records";
    assert!(!bytes.windows(table.len()).any(|w| w == table));
}

#[test]
fn plain_sqlite_without_a_key_cannot_read_the_file() {
    let dir = TempDir::new().unwrap();
    let path = db_path(&dir);
    let keys = MemoryKeyProvider::new();
    create_with_rows(&path, &keys, 5);
    let before = snapshot(&path);

    // Same as a plain SQLite tool: open without a key and try to read.
    let conn = Connection::open_with_flags(&path, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    let result = conn.query_row("SELECT count(*) FROM sqlite_schema", [], |r| {
        r.get::<_, i64>(0)
    });
    let error = result.unwrap_err();
    assert_eq!(
        error.sqlite_error_code(),
        Some(rusqlite::ErrorCode::NotADatabase),
        "{error}"
    );
    drop(conn);
    assert_eq!(snapshot(&path), before);
}

// ----- Missing, wrong and unavailable keys --------------------------------

#[test]
fn missing_key_is_refused_and_nothing_changes() {
    let dir = TempDir::new().unwrap();
    let path = db_path(&dir);
    create_with_rows(&path, &MemoryKeyProvider::new(), 10);
    let before = snapshot(&path);

    let empty_store = MemoryKeyProvider::new();
    let error = Database::open_or_create(&path, &empty_store).unwrap_err();
    assert!(matches!(error, StorageError::KeyMissing), "{error:?}");
    assert!(
        empty_store.current_key().is_none(),
        "no new key may be generated for an existing database"
    );
    assert_eq!(snapshot(&path), before);
}

#[test]
fn wrong_key_is_refused_and_nothing_changes() {
    let dir = TempDir::new().unwrap();
    let path = db_path(&dir);
    let keys = MemoryKeyProvider::new();
    create_with_rows(&path, &keys, 10);
    let before = snapshot(&path);

    let wrong = MemoryKeyProvider::with_key(other_key());
    let wrong_key = wrong.current_key();
    let error = Database::open_or_create(&path, &wrong).unwrap_err();
    assert!(matches!(error, StorageError::CannotUnlock), "{error:?}");
    assert_eq!(
        wrong.current_key(),
        wrong_key,
        "the saved key must not be replaced"
    );
    assert_eq!(snapshot(&path), before);

    // The right key still opens it with every record.
    let opened = Database::open_or_create(&path, &keys).unwrap();
    assert_eq!(count_rows(&opened.database), 10);
}

#[test]
fn unavailable_key_store_is_refused_and_nothing_changes() {
    let dir = TempDir::new().unwrap();
    let path = db_path(&dir);
    let keys = MemoryKeyProvider::new();
    create_with_rows(&path, &keys, 10);
    let before = snapshot(&path);

    keys.set_unavailable(true);
    let error = Database::open_or_create(&path, &keys).unwrap_err();
    assert!(
        matches!(error, StorageError::KeyStoreUnavailable),
        "{error:?}"
    );
    assert_eq!(snapshot(&path), before);

    keys.set_unavailable(false);
    let opened = Database::open_or_create(&path, &keys).unwrap();
    assert_eq!(count_rows(&opened.database), 10);
}

#[test]
fn unavailable_key_store_on_first_run_creates_nothing() {
    let dir = TempDir::new().unwrap();
    let path = db_path(&dir);
    let keys = MemoryKeyProvider::new();
    keys.set_unavailable(true);
    let error = Database::open_or_create(&path, &keys).unwrap_err();
    assert!(
        matches!(error, StorageError::KeyStoreUnavailable),
        "{error:?}"
    );
    assert!(!path.exists());
}

#[test]
fn missing_file_with_a_saved_key_is_not_replaced_by_an_empty_database() {
    let dir = TempDir::new().unwrap();
    let path = db_path(&dir);
    let keys = MemoryKeyProvider::new();
    create_with_rows(&path, &keys, 10);
    let key_before = keys.current_key();

    // The file is moved away (deleted, quarantined, or on another drive).
    let moved = dir.path().join("moved-away.db");
    fs::rename(&path, &moved).unwrap();

    let error = Database::open_or_create(&path, &keys).unwrap_err();
    assert!(matches!(error, StorageError::DatabaseMissing), "{error:?}");
    assert!(!path.exists(), "no empty database may be created");
    assert_eq!(keys.current_key(), key_before);

    // Putting the file back restores everything.
    fs::rename(&moved, &path).unwrap();
    let opened = Database::open_or_create(&path, &keys).unwrap();
    assert_eq!(count_rows(&opened.database), 10);
}

#[test]
fn a_file_that_is_not_a_database_is_refused_and_left_alone() {
    let dir = TempDir::new().unwrap();
    let path = db_path(&dir);
    fs::write(&path, b"this is a spreadsheet, not a database".repeat(200)).unwrap();
    let before = snapshot(&path);
    let keys = MemoryKeyProvider::with_key(other_key());
    let error = Database::open_or_create(&path, &keys).unwrap_err();
    assert!(matches!(error, StorageError::CannotUnlock), "{error:?}");
    assert_eq!(snapshot(&path), before);
}

#[test]
fn another_apps_encrypted_database_is_refused() {
    // Encrypted with our key but without our application_id and with tables.
    let dir = TempDir::new().unwrap();
    let path = db_path(&dir);
    let key = other_key();
    {
        let conn = Connection::open(&path).unwrap();
        let hex: String = key.as_bytes().iter().map(|b| format!("{b:02x}")).collect();
        conn.execute_batch(&format!("PRAGMA key = \"x'{hex}'\"; CREATE TABLE t (x);"))
            .unwrap();
    }
    let before = snapshot(&path);
    let keys = MemoryKeyProvider::with_key(key);
    let error = Database::open_or_create(&path, &keys).unwrap_err();
    assert!(matches!(error, StorageError::NotOurDatabase), "{error:?}");
    assert_eq!(snapshot(&path), before);
}

// ----- Corruption and integrity check -------------------------------------

#[test]
fn healthy_database_passes_the_integrity_check() {
    let dir = TempDir::new().unwrap();
    let path = db_path(&dir);
    let keys = MemoryKeyProvider::new();
    create_with_rows(&path, &keys, 100);
    let opened = Database::open_or_create(&path, &keys).unwrap();
    let report = opened.database.check_integrity().unwrap();
    assert!(report.is_ok(), "{report:?}");
}

#[test]
fn a_damaged_page_is_found_by_the_integrity_check() {
    let dir = TempDir::new().unwrap();
    let path = db_path(&dir);
    let keys = MemoryKeyProvider::new();
    create_with_rows(&path, &keys, 100);

    // Flip bytes in the middle of page 3 (outside the header page).
    let mut bytes = fs::read(&path).unwrap();
    assert!(bytes.len() > 4 * PAGE_SIZE);
    for b in &mut bytes[2 * PAGE_SIZE + 1000..2 * PAGE_SIZE + 1016] {
        *b ^= 0xff;
    }
    fs::write(&path, &bytes).unwrap();

    let opened = Database::open_or_create(&path, &keys).unwrap();
    let report = opened.database.check_integrity().unwrap();
    assert!(!report.is_ok());
    assert!(!report.cipher_problems.is_empty(), "{report:?}");
}

#[test]
fn a_damaged_first_page_is_refused_and_left_alone() {
    let dir = TempDir::new().unwrap();
    let path = db_path(&dir);
    let keys = MemoryKeyProvider::new();
    create_with_rows(&path, &keys, 20);

    let mut bytes = fs::read(&path).unwrap();
    for b in &mut bytes[100..132] {
        *b ^= 0xff;
    }
    fs::write(&path, &bytes).unwrap();
    let before = snapshot(&path);

    let error = Database::open_or_create(&path, &keys).unwrap_err();
    assert!(matches!(error, StorageError::CannotUnlock), "{error:?}");
    assert_eq!(snapshot(&path), before);
    assert!(keys.current_key().is_some());
}

#[test]
fn a_truncated_database_is_reported() {
    let dir = TempDir::new().unwrap();
    let path = db_path(&dir);
    let keys = MemoryKeyProvider::new();
    create_with_rows(&path, &keys, 100);
    let bytes = fs::read(&path).unwrap();
    fs::write(&path, &bytes[..bytes.len() / 2]).unwrap();

    match Database::open_or_create(&path, &keys) {
        Ok(opened) => {
            let report = opened.database.check_integrity();
            assert!(
                report.as_ref().map_or(true, |r| !r.is_ok()),
                "truncation must not pass the check: {report:?}"
            );
        }
        Err(error) => assert!(matches!(
            error,
            StorageError::CannotUnlock | StorageError::Sqlite(_)
        )),
    }
}

// ----- Performance --------------------------------------------------------

fn time_open_close(path: &Path, keys: &dyn KeyProvider) -> Duration {
    let started = Instant::now();
    let opened = Database::open_or_create(path, keys).unwrap();
    opened.database.close().unwrap();
    started.elapsed()
}

#[test]
fn open_and_close_is_fast() {
    // A loose bound for shared CI machines and debug builds. The real target
    // (under 200 ms) is measured with the release test below on the PC.
    let dir = TempDir::new().unwrap();
    let path = db_path(&dir);
    let keys = MemoryKeyProvider::new();
    create_with_rows(&path, &keys, 200);
    let elapsed = time_open_close(&path, &keys);
    assert!(elapsed < Duration::from_secs(2), "took {elapsed:?}");
}

/// Prints open and close timings. Run on the target PC with:
/// `cargo test -p treasurer-storage --release --test encrypted_database -- --ignored --nocapture`
#[test]
#[ignore = "timing measurement, run by hand on the target PC"]
fn measure_open_close() {
    let dir = TempDir::new().unwrap();
    let path = db_path(&dir);
    let keys = MemoryKeyProvider::new();
    create_with_rows(&path, &keys, 5_000);
    let mut times: Vec<Duration> = (0..20).map(|_| time_open_close(&path, &keys)).collect();
    times.sort();
    let opened = Database::open_or_create(&path, &keys).unwrap();
    let started = Instant::now();
    let report = opened.database.check_integrity().unwrap();
    let check = started.elapsed();
    assert!(report.is_ok());
    println!(
        "open+close over 20 runs: min {:?}, median {:?}, max {:?}; integrity check {:?}; file {} KB",
        times[0],
        times[times.len() / 2],
        times[times.len() - 1],
        check,
        fs::metadata(&path).unwrap().len() / 1024
    );
}

/// The build option that lets no thread open a database before SQLCipher has
/// finished starting (M6-01, `.cargo/config.toml`). Without it, opening
/// several databases at once sometimes fails with a `PRAGMA key` error.
#[test]
fn sqlcipher_starts_under_sqlites_own_start_up_lock() {
    let dir = TempDir::new().unwrap();
    let keys = MemoryKeyProvider::new();
    let database = Database::open_or_create(&db_path(&dir), &keys)
        .unwrap()
        .database;
    let has_option: bool = database
        .connection()
        .query_row(
            "SELECT sqlite_compileoption_used('EXTRA_INIT_MUTEXED=sqlcipher_extra_init')",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert!(
        has_option,
        "libsqlite3-sys was built without .cargo/config.toml"
    );
}
