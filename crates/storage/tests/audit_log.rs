//! Tests for the audit service (M1-04, decision 0004).
//!
//! Run on Linux in CI with `MemoryKeyProvider` and temporary folders. All data
//! is synthetic. Tamper tests drop the append-only triggers on a throwaway
//! test database, which is exactly what someone going around the app would
//! have to do.

// Test helpers outside `#[test]` functions may unwrap too.
#![allow(clippy::unwrap_used)]

use std::path::PathBuf;

use rusqlite::Connection;
use tempfile::TempDir;
use treasurer_storage::audit::{CHAIN_HEAD_SETTING, GENESIS_HASH, NewAuditEntry, entry_hash};
use treasurer_storage::{
    DATABASE_FILE_NAME, Database, MemoryKeyProvider, Migrator, SAFETY_COPY_FOLDER, StorageError,
};

// ----- Helpers ------------------------------------------------------------

struct Setup {
    _dir: TempDir,
    path: PathBuf,
    keys: MemoryKeyProvider,
}

impl Setup {
    fn new() -> Self {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join(DATABASE_FILE_NAME);
        Self {
            _dir: dir,
            path,
            keys: MemoryKeyProvider::new(),
        }
    }

    /// Opens the database and brings it to the latest schema.
    fn open(&self) -> Database {
        let mut db = Database::open_or_create(&self.path, &self.keys)
            .unwrap()
            .database;
        let copies = self.path.parent().unwrap().join(SAFETY_COPY_FOLDER);
        Migrator::shipped().run(&mut db, &copies).unwrap();
        db
    }
}

/// A synthetic setting change with its audit entry, in one transaction.
fn change_setting(db: &mut Database, key: &str, value: &str) -> Result<i64, StorageError> {
    db.write(|tx| {
        tx.connection().execute(
            "INSERT INTO settings (key, value, updated_at) VALUES (?1, ?2, '2026-01-05T01:00:00Z') \
             ON CONFLICT (key) DO UPDATE SET value = excluded.value",
            (key, value),
        )?;
        let after = format!(r#"{{"key":"{key}","value":"{value}"}}"#);
        let entry = NewAuditEntry::new("settings.update", "settings")
            .entity_id(key)
            .after(&after);
        Ok(tx.record(&entry)?.id)
    })
}

fn count(connection: &Connection, sql: &str) -> i64 {
    connection.query_row(sql, [], |row| row.get(0)).unwrap()
}

fn chain_head(connection: &Connection) -> Option<String> {
    connection
        .query_row(
            "SELECT value FROM settings WHERE key = ?1",
            [CHAIN_HEAD_SETTING],
            |row| row.get(0),
        )
        .ok()
}

// ----- Writing --------------------------------------------------------------

#[test]
fn entries_chain_from_the_genesis_hash() {
    let s = Setup::new();
    let mut db = s.open();
    let first = db
        .write(|tx| {
            tx.record(&NewAuditEntry::new(
                "system.setup_started",
                "barangay_profile",
            ))
        })
        .unwrap();
    let second = db
        .write(|tx| {
            tx.record(
                &NewAuditEntry::new("settings.update", "settings")
                    .entity_id("display.theme")
                    .before(r#"{"value":"light"}"#)
                    .after(r#"{"value":"dark"}"#),
            )
        })
        .unwrap();

    assert_eq!(first.id, 1);
    assert_eq!(first.prev_hash, GENESIS_HASH);
    assert_eq!(first.hash, entry_hash(&first.fields()));
    assert_eq!(second.id, 2);
    assert_eq!(second.prev_hash, first.hash);
    assert!(second.hash_matches());
    assert_eq!(
        chain_head(db.connection()),
        Some(format!("2:{}", second.hash))
    );
    // The time is UTC in the schema's format.
    assert_eq!(second.occurred_at.len(), 20);
    assert!(second.occurred_at.ends_with('Z'));
}

#[test]
fn the_change_and_its_entry_are_saved_together() {
    let s = Setup::new();
    let mut db = s.open();
    assert_eq!(change_setting(&mut db, "display.theme", "dark").unwrap(), 1);
    let c = db.connection();
    assert_eq!(count(c, "SELECT count(*) FROM audit_log"), 1);
    assert_eq!(
        count(
            c,
            "SELECT count(*) FROM settings WHERE key = 'display.theme'"
        ),
        1
    );
}

#[test]
fn a_rolled_back_change_leaves_no_entry_and_the_chain_continues() {
    let s = Setup::new();
    let mut db = s.open();
    change_setting(&mut db, "display.theme", "dark").unwrap();
    let head_before = chain_head(db.connection());

    let failed: Result<(), StorageError> = db.write(|tx| {
        tx.connection().execute(
            "INSERT INTO settings (key, value, updated_at) VALUES ('display.font', 'large', '2026-01-05T01:00:00Z')",
            [],
        )?;
        tx.record(&NewAuditEntry::new("settings.update", "settings").entity_id("display.font"))?;
        // Something later in the same change fails.
        Err(StorageError::InvalidAuditEntry {
            reason: "synthetic failure",
        })
    });
    assert!(failed.is_err());
    let c = db.connection();
    assert_eq!(count(c, "SELECT count(*) FROM audit_log"), 1);
    assert_eq!(
        count(
            c,
            "SELECT count(*) FROM settings WHERE key = 'display.font'"
        ),
        0
    );
    assert_eq!(chain_head(c), head_before);

    // The next entry takes id 2 and links to entry 1.
    assert_eq!(change_setting(&mut db, "display.font", "large").unwrap(), 2);
}

#[test]
fn invalid_entries_are_refused_and_nothing_is_saved() {
    let s = Setup::new();
    let mut db = s.open();
    let cases = [
        NewAuditEntry::new("", "user"),
        NewAuditEntry::new("usercreate", "user"),
        NewAuditEntry::new("User.Create", "user"),
        NewAuditEntry::new("user.create.now", "user"),
        NewAuditEntry::new(".create", "user"),
        NewAuditEntry::new("user.create", ""),
        NewAuditEntry::new("user.create", "User Account"),
        NewAuditEntry::new("user.create", "user").entity_id("  "),
        NewAuditEntry::new("user.create", "user").after("{not json"),
        NewAuditEntry::new("user.create", "user").before("'single quotes'"),
    ];
    for entry in cases {
        let result = db.write(|tx| {
            tx.connection().execute(
                "INSERT INTO settings (key, value, updated_at) VALUES ('synthetic', 'x', '2026-01-05T01:00:00Z')",
                [],
            )?;
            tx.record(&entry)
        });
        assert!(
            matches!(result, Err(StorageError::InvalidAuditEntry { .. })),
            "{entry:?}: {result:?}"
        );
    }
    let c = db.connection();
    assert_eq!(count(c, "SELECT count(*) FROM audit_log"), 0);
    assert_eq!(count(c, "SELECT count(*) FROM settings"), 0);
}

#[test]
fn secrets_are_refused_in_before_and_after_values() {
    let s = Setup::new();
    let mut db = s.open();
    for json in [
        r#"{"username":"encoder1","password":"synthetic"}"#,
        r#"{"password_hash":"$argon2id$synthetic"}"#,
        r#"{"user":{"recovery_code_hash":"synthetic"}}"#,
        r#"{"session_token":"synthetic"}"#,
        r#"{"Token":"synthetic"}"#,
        r#"{"encryption_key":"00"}"#,
        r#"{"database_key":"00"}"#,
        r#"[{"client_secret":"synthetic"}]"#,
    ] {
        let after =
            db.write(|tx| tx.record(&NewAuditEntry::new("user.update", "user").after(json)));
        let before =
            db.write(|tx| tx.record(&NewAuditEntry::new("user.update", "user").before(json)));
        for result in [after, before] {
            assert!(
                matches!(result, Err(StorageError::InvalidAuditEntry { .. })),
                "{json}: {result:?}"
            );
        }
    }
    assert_eq!(count(db.connection(), "SELECT count(*) FROM audit_log"), 0);

    // Ordinary fields, including a settings "key" and a permission key, are fine.
    db.write(|tx| {
        tx.record(&NewAuditEntry::new("settings.update", "settings").after(
            r#"{"key":"security.auto_lock_minutes","value":"10","permission_key":"settings.edit"}"#,
        ))
    })
    .unwrap();
}

#[test]
fn the_writer_refuses_when_the_chain_head_does_not_match() {
    let s = Setup::new();
    let mut db = s.open();
    change_setting(&mut db, "display.theme", "dark").unwrap();
    // Settings rows are not protected by triggers, so this needs no trigger change.
    db.connection()
        .execute("DELETE FROM settings WHERE key = ?1", [CHAIN_HEAD_SETTING])
        .unwrap();
    let result = change_setting(&mut db, "display.font", "large");
    assert!(
        matches!(result, Err(StorageError::AuditChainBroken)),
        "{result:?}"
    );
    // Nothing from the refused change was saved.
    assert_eq!(
        count(
            db.connection(),
            "SELECT count(*) FROM settings WHERE key = 'display.font'"
        ),
        0
    );
}

#[test]
fn two_connections_writing_at_once_never_fork_the_chain() {
    let s = Setup::new();
    s.open().close().unwrap();
    let key = s.keys.current_key().unwrap();
    let workers: Vec<_> = (0..2)
        .map(|worker| {
            let path = s.path.clone();
            let keys = MemoryKeyProvider::with_key(key.clone());
            std::thread::spawn(move || {
                let mut db = Database::open_or_create(&path, &keys).unwrap().database;
                for i in 0..50 {
                    change_setting(
                        &mut db,
                        &format!("synthetic.worker{worker}"),
                        &i.to_string(),
                    )
                    .unwrap();
                }
                db.close().unwrap();
            })
        })
        .collect();
    for worker in workers {
        worker.join().unwrap();
    }
    let db = s.open();
    let c = db.connection();
    assert_eq!(count(c, "SELECT count(*) FROM audit_log"), 100);
    assert_eq!(count(c, "SELECT max(id) FROM audit_log"), 100);
    // Every entry links to the one before it.
    assert_eq!(
        count(
            c,
            "SELECT count(*) FROM audit_log a JOIN audit_log b ON b.id = a.id - 1 WHERE a.prev_hash <> b.hash"
        ),
        0
    );
}
