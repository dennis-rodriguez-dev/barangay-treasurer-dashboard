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
use treasurer_storage::audit::{
    AuditChainProblemKind, AuditChainStatus, CHAIN_HEAD_SETTING, GENESIS_HASH, NewAuditEntry,
    entry_hash, verify_chain,
};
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

    /// Opens the database, brings it to the latest schema and verifies the
    /// audit chain, as the app does at startup.
    fn open(&self) -> Database {
        let mut db = self.open_unverified();
        assert!(db.verify_audit_chain().unwrap().problem.is_none());
        db
    }

    fn open_unverified(&self) -> Database {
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
                db.verify_audit_chain().unwrap();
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

#[test]
fn nothing_is_recorded_before_the_chain_is_verified() {
    let s = Setup::new();
    let mut db = s.open_unverified();
    assert_eq!(db.audit_status(), &AuditChainStatus::NotChecked);
    let result = change_setting(&mut db, "display.theme", "dark");
    assert!(
        matches!(result, Err(StorageError::AuditChainBroken)),
        "{result:?}"
    );
    assert_eq!(count(db.connection(), "SELECT count(*) FROM settings"), 0);
    db.verify_audit_chain().unwrap();
    assert_eq!(db.audit_status(), &AuditChainStatus::Intact { entries: 0 });
    change_setting(&mut db, "display.theme", "dark").unwrap();
}

// ----- Verification and tamper detection ----------------------------------

/// A database with `entries` synthetic audit entries, closed.
fn with_entries(entries: usize) -> Setup {
    let s = Setup::new();
    let mut db = s.open();
    for i in 0..entries {
        db.write(|tx| {
            let after = format!(r#"{{"username":"encoder{i}","role":"encoder"}}"#);
            let id = i.to_string();
            tx.record(
                &NewAuditEntry::new("user.create", "user")
                    .entity_id(&id)
                    .after(&after),
            )
        })
        .unwrap();
    }
    db.close().unwrap();
    s
}

/// Opens the test database, drops the append-only triggers (what someone
/// going around the app would have to do), runs `tamper`, puts the triggers
/// back (so only the chain can reveal it) and returns the verification result.
fn tamper_and_verify(s: &Setup, tamper: &str) -> Option<(Option<i64>, AuditChainProblemKind)> {
    let mut db = s.open_unverified();
    let c = db.connection();
    c.execute_batch("DROP TRIGGER audit_log_no_update; DROP TRIGGER audit_log_no_delete;")
        .unwrap();
    c.execute_batch(tamper).unwrap();
    c.execute_batch(
        "CREATE TRIGGER audit_log_no_update BEFORE UPDATE ON audit_log \
           BEGIN SELECT RAISE(ABORT, 'audit_log entries cannot be changed'); END; \
         CREATE TRIGGER audit_log_no_delete BEFORE DELETE ON audit_log \
           BEGIN SELECT RAISE(ABORT, 'audit_log entries cannot be deleted'); END;",
    )
    .unwrap();
    let report = db.verify_audit_chain().unwrap();
    let found = report.problem.map(|p| (p.entry_id, p.kind));
    // The writer refuses to extend a chain that failed verification.
    if found.is_some() {
        assert!(!db.audit_status().is_intact());
        let result = change_setting(&mut db, "display.theme", "dark");
        assert!(
            matches!(result, Err(StorageError::AuditChainBroken)),
            "{result:?}"
        );
    }
    db.close().unwrap();
    found
}

#[test]
fn an_untouched_chain_verifies() {
    let s = with_entries(2_000);
    let mut db = s.open_unverified();
    let report = db.verify_audit_chain().unwrap();
    assert_eq!(report.entries, 2_000);
    assert_eq!(report.problem, None);
    assert_eq!(
        db.audit_status(),
        &AuditChainStatus::Intact { entries: 2_000 }
    );
    assert!(
        report.duration < std::time::Duration::from_secs(2),
        "took {:?}",
        report.duration
    );
}

#[test]
fn an_empty_log_verifies() {
    let s = Setup::new();
    let db = s.open_unverified();
    let report = verify_chain(db.connection()).unwrap();
    assert_eq!((report.entries, report.problem), (0, None));
}

#[test]
fn the_triggers_still_refuse_changes() {
    let s = with_entries(3);
    let db = s.open_unverified();
    let c = db.connection();
    assert!(
        c.execute(
            "UPDATE audit_log SET action = 'user.delete' WHERE id = 2",
            []
        )
        .is_err()
    );
    assert!(c.execute("DELETE FROM audit_log WHERE id = 3", []).is_err());
}

#[test]
fn an_edit_to_any_column_is_detected() {
    use AuditChainProblemKind::{ContentChanged, LinkBroken, OutOfSequence};
    let s = with_entries(5);
    for (tamper, expected) in [
        (
            "UPDATE audit_log SET occurred_at = '2026-01-01T00:00:00Z' WHERE id = 3",
            ContentChanged,
        ),
        // user 1 does not exist in the test database, so the reference check is
        // switched off for this edit, as a tamperer could.
        (
            "PRAGMA foreign_keys = OFF; UPDATE audit_log SET user_id = 1 WHERE id = 3",
            ContentChanged,
        ),
        (
            "UPDATE audit_log SET action = 'user.delete' WHERE id = 3",
            ContentChanged,
        ),
        (
            "UPDATE audit_log SET entity_type = 'fund' WHERE id = 3",
            ContentChanged,
        ),
        (
            "UPDATE audit_log SET entity_id = '99' WHERE id = 3",
            ContentChanged,
        ),
        (
            "UPDATE audit_log SET before_json = '{}' WHERE id = 3",
            ContentChanged,
        ),
        (
            r#"UPDATE audit_log SET after_json = '{"username":"encoder2","role":"administrator"}' WHERE id = 3"#,
            ContentChanged,
        ),
        (
            "UPDATE audit_log SET hash = '1111111111111111111111111111111111111111111111111111111111111111' WHERE id = 3",
            ContentChanged,
        ),
        (
            "UPDATE audit_log SET prev_hash = (SELECT hash FROM audit_log WHERE id = 1) WHERE id = 3",
            LinkBroken,
        ),
    ] {
        assert_eq!(
            tamper_and_verify(&copy_of(&s), tamper),
            Some((Some(3), expected)),
            "{tamper}"
        );
    }
    // Changing an id: entry 4 is found where entry 3 should be.
    assert_eq!(
        tamper_and_verify(&copy_of(&s), "UPDATE audit_log SET id = 30 WHERE id = 3"),
        Some((Some(4), OutOfSequence { expected_id: 3 }))
    );
}

/// A fresh copy of `s` with the same key, so each tamper test starts clean.
fn copy_of(s: &Setup) -> Setup {
    let copy = Setup::new();
    std::fs::copy(&s.path, &copy.path).unwrap();
    Setup {
        keys: MemoryKeyProvider::with_key(s.keys.current_key().unwrap()),
        ..copy
    }
}

#[test]
fn deleted_entries_are_detected() {
    use AuditChainProblemKind::{HeadMismatch, OutOfSequence};
    let s = with_entries(5);
    assert_eq!(
        tamper_and_verify(&copy_of(&s), "DELETE FROM audit_log WHERE id = 3"),
        Some((Some(4), OutOfSequence { expected_id: 3 }))
    );
    assert_eq!(
        tamper_and_verify(&copy_of(&s), "DELETE FROM audit_log WHERE id = 1"),
        Some((Some(2), OutOfSequence { expected_id: 1 }))
    );
    // The newest entry: only the chain head can show this.
    assert_eq!(
        tamper_and_verify(&copy_of(&s), "DELETE FROM audit_log WHERE id = 5"),
        Some((Some(4), HeadMismatch))
    );
    assert_eq!(
        tamper_and_verify(&copy_of(&s), "DELETE FROM audit_log"),
        Some((None, HeadMismatch))
    );
}

#[test]
fn deleting_entries_and_renumbering_is_detected() {
    let s = with_entries(5);
    assert_eq!(
        tamper_and_verify(
            &copy_of(&s),
            "DELETE FROM audit_log WHERE id = 3; UPDATE audit_log SET id = id - 1 WHERE id > 3;"
        ),
        Some((Some(3), AuditChainProblemKind::LinkBroken))
    );
}

#[test]
fn inserted_entries_are_detected() {
    use AuditChainProblemKind::OutOfSequence;
    let s = with_entries(5);
    // Added after the newest entry, copying its format but without the head.
    let forged = "INSERT INTO audit_log (id, occurred_at, action, entity_type, prev_hash, hash) \
                  SELECT 6, '2026-01-05T02:00:00Z', 'user.create', 'user', hash, \
                  '2222222222222222222222222222222222222222222222222222222222222222' \
                  FROM audit_log WHERE id = 5";
    assert_eq!(
        tamper_and_verify(&copy_of(&s), forged),
        Some((Some(6), AuditChainProblemKind::ContentChanged))
    );
    // Added with an id out of sequence.
    let far = "INSERT INTO audit_log (id, occurred_at, action, entity_type, prev_hash, hash) \
               VALUES (100, '2026-01-05T02:00:00Z', 'user.create', 'user', 'x', 'y')";
    assert_eq!(
        tamper_and_verify(&copy_of(&s), far),
        Some((Some(100), OutOfSequence { expected_id: 6 }))
    );
    // Inserted in the middle by shifting later entries up.
    let middle = "UPDATE audit_log SET id = id + 100 WHERE id >= 3; \
                  UPDATE audit_log SET id = id - 99 WHERE id >= 103; \
                  INSERT INTO audit_log (id, occurred_at, action, entity_type, prev_hash, hash) \
                  SELECT 3, '2026-01-05T02:00:00Z', 'user.create', 'user', hash, \
                  '3333333333333333333333333333333333333333333333333333333333333333' \
                  FROM audit_log WHERE id = 2;";
    assert_eq!(
        tamper_and_verify(&copy_of(&s), middle),
        Some((Some(3), AuditChainProblemKind::ContentChanged))
    );
}

#[test]
fn swapped_entries_are_detected() {
    let s = with_entries(5);
    let swap = "UPDATE audit_log SET id = 100 WHERE id = 2; \
                UPDATE audit_log SET id = 2 WHERE id = 3; \
                UPDATE audit_log SET id = 3 WHERE id = 100;";
    assert_eq!(
        tamper_and_verify(&copy_of(&s), swap),
        Some((Some(2), AuditChainProblemKind::LinkBroken))
    );
}

#[test]
fn a_missing_or_edited_chain_head_is_detected() {
    use AuditChainProblemKind::{HeadMismatch, HeadMissing};
    let s = with_entries(5);
    let delete_head = format!("DELETE FROM settings WHERE key = '{CHAIN_HEAD_SETTING}'");
    assert_eq!(
        tamper_and_verify(&copy_of(&s), &delete_head),
        Some((Some(5), HeadMissing))
    );
    let point_back = format!(
        "UPDATE settings SET value = (SELECT '4:' || hash FROM audit_log WHERE id = 4) \
         WHERE key = '{CHAIN_HEAD_SETTING}'"
    );
    assert_eq!(
        tamper_and_verify(&copy_of(&s), &point_back),
        Some((Some(5), HeadMismatch))
    );
    // A head on an empty log.
    let empty = Setup::new();
    empty.open().close().unwrap();
    let head = format!(
        "INSERT INTO settings (key, value, updated_at) VALUES ('{CHAIN_HEAD_SETTING}', '1:x', '2026-01-05T01:00:00Z')"
    );
    assert_eq!(tamper_and_verify(&empty, &head), Some((None, HeadMismatch)));
}

#[test]
fn missing_triggers_are_reported() {
    let s = with_entries(2);
    let mut db = s.open_unverified();
    db.connection()
        .execute_batch("DROP TRIGGER audit_log_no_delete;")
        .unwrap();
    let report = db.verify_audit_chain().unwrap();
    assert_eq!(
        report.problem.map(|p| p.kind),
        Some(AuditChainProblemKind::ProtectionMissing)
    );
}

#[test]
fn problem_descriptions_are_plain_and_name_the_entry() {
    let s = with_entries(5);
    let copy = copy_of(&s);
    let mut db = copy.open_unverified();
    db.connection()
        .execute_batch(
            "DROP TRIGGER audit_log_no_update; \
             UPDATE audit_log SET action = 'user.delete' WHERE id = 4;",
        )
        .unwrap();
    // Put the trigger back so the content check, not the trigger check, reports.
    db.connection()
        .execute_batch(
            "CREATE TRIGGER audit_log_no_update BEFORE UPDATE ON audit_log \
             BEGIN SELECT RAISE(ABORT, 'audit_log entries cannot be changed'); END;",
        )
        .unwrap();
    let report = db.verify_audit_chain().unwrap();
    let description = match db.audit_status() {
        AuditChainStatus::Broken(problem) => problem.description(),
        other => format!("{other:?}"),
    };
    assert_eq!(description, "an entry was changed at entry 4");
    assert_eq!(report.entries, 4);
}

/// A full rewrite by someone with the key and the format is NOT detected.
/// This pins the documented limitation (decision 0004) so nobody believes
/// otherwise.
#[test]
fn limitation_a_full_consistent_rewrite_is_not_detected() {
    let s = with_entries(3);
    let mut db = s.open_unverified();
    let c = db.connection();
    c.execute_batch("DROP TRIGGER audit_log_no_update; DROP TRIGGER audit_log_no_delete;")
        .unwrap();
    // Rewrite entry 3 and recompute its hash and the head, as the app would.
    let (occurred_at, prev_hash): (String, String) = c
        .query_row(
            "SELECT occurred_at, prev_hash FROM audit_log WHERE id = 3",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    let fields = treasurer_storage::audit::EntryFields {
        id: 3,
        occurred_at: &occurred_at,
        user_id: None,
        action: "user.create",
        entity_type: "user",
        entity_id: Some("2"),
        before_json: None,
        after_json: Some(r#"{"username":"forged","role":"administrator"}"#),
        prev_hash: &prev_hash,
    };
    let hash = entry_hash(&fields);
    c.execute(
        "UPDATE audit_log SET after_json = ?1, hash = ?2 WHERE id = 3",
        (fields.after_json, &hash),
    )
    .unwrap();
    c.execute(
        "UPDATE settings SET value = ?1 WHERE key = ?2",
        (format!("3:{hash}"), CHAIN_HEAD_SETTING),
    )
    .unwrap();
    c.execute_batch(
        "CREATE TRIGGER audit_log_no_update BEFORE UPDATE ON audit_log \
           BEGIN SELECT RAISE(ABORT, 'audit_log entries cannot be changed'); END; \
         CREATE TRIGGER audit_log_no_delete BEFORE DELETE ON audit_log \
           BEGIN SELECT RAISE(ABORT, 'audit_log entries cannot be deleted'); END;",
    )
    .unwrap();
    assert_eq!(db.verify_audit_chain().unwrap().problem, None);
}

/// Leaves a demonstration on disk for the Windows verification steps: a
/// synthetic database with 20 audit entries, and a copy of it in which entry
/// 7 was edited and entry 20 deleted behind the app's back. Prints what the
/// verification finds in each. Uses a throwaway in-memory key (lost when the
/// test ends), never the app's real key. Run with:
///
/// ```powershell
/// $env:M1_04_DEMO_DIR = "$env:TEMP\btd-m1-04-demo"
/// cargo test -p treasurer-storage --test audit_log leave_a_demo -- --ignored --exact --nocapture
/// ```
///
/// The folder must not exist yet or must be empty; nothing is overwritten.
#[test]
#[ignore = "manual demonstration for the Windows verification steps"]
fn leave_a_demo() {
    let folder = PathBuf::from(std::env::var_os("M1_04_DEMO_DIR").expect("set M1_04_DEMO_DIR"));
    std::fs::create_dir_all(&folder).unwrap();
    assert!(
        std::fs::read_dir(&folder).unwrap().next().is_none(),
        "{} must be empty",
        folder.display()
    );
    let original = Setup {
        _dir: TempDir::new().unwrap(),
        path: folder.join("treasurer-original.db"),
        keys: MemoryKeyProvider::new(),
    };
    let mut db = original.open();
    for i in 1..=20 {
        change_setting(&mut db, &format!("synthetic.demo{i:02}"), "on").unwrap();
    }
    // Close before copying: Windows refuses to copy a file that is still open
    // for writing, and closing folds the write-ahead log into the main file.
    db.close().unwrap();

    let tampered = Setup {
        _dir: TempDir::new().unwrap(),
        path: folder.join("treasurer-tampered.db"),
        keys: MemoryKeyProvider::with_key(original.keys.current_key().unwrap()),
    };
    std::fs::copy(&original.path, &tampered.path).unwrap();
    let found = tamper_and_verify(
        &tampered,
        "UPDATE audit_log SET after_json = '{\"key\":\"synthetic.demo07\",\"value\":\"off\"}' WHERE id = 7; \
         DELETE FROM audit_log WHERE id = 20;",
    );

    for setup in [&original, &tampered] {
        let mut db = setup.open_unverified();
        let report = db.verify_audit_chain().unwrap();
        let result = match &report.problem {
            None => "OK, the chain is intact".to_string(),
            Some(problem) => format!("PROBLEM: {}", problem.description()),
        };
        println!(
            "{}: {} entries read in {:?}. {result}",
            setup.path.display(),
            report.entries,
            report.duration
        );
        db.close().unwrap();
    }
    assert!(found.is_some());
}
