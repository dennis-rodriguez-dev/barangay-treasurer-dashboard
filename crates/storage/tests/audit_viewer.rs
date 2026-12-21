//! The audit log viewer's query (M1-13): newest first, pages of 50, a
//! Philippine date filter, the permission check, and no writes. Synthetic
//! data, temporary folders, in-memory key.
//!
//! Entries with chosen times are inserted directly into a throwaway test
//! database. That breaks its hash chain, which the viewer does not need:
//! it only reads.

#![allow(clippy::unwrap_used)]

use chrono::NaiveDate;
use tempfile::TempDir;
use treasurer_core::Role;
use treasurer_core::auth::{CredentialHasher, HashCost};
use treasurer_storage::audit_viewer::{AUDIT_PAGE_SIZE, AuditDateRange, audit_page};
use treasurer_storage::users::create_first_administrator;
use treasurer_storage::{
    Actor, DATABASE_FILE_NAME, Database, MemoryKeyProvider, Migrator, SAFETY_COPY_FOLDER,
    StorageError,
};

const HASHER: CredentialHasher = CredentialHasher::with_cost(HashCost::FAST_FOR_TESTS);

struct Setup {
    _dir: TempDir,
    db: Database,
    admin: Actor,
}

fn setup() -> Setup {
    let dir = TempDir::new().unwrap();
    let keys = MemoryKeyProvider::new();
    let mut db = Database::open_or_create(&dir.path().join(DATABASE_FILE_NAME), &keys)
        .unwrap()
        .database;
    Migrator::shipped()
        .run(&mut db, &dir.path().join(SAFETY_COPY_FOLDER))
        .unwrap();
    db.verify_audit_chain().unwrap();
    let admin = create_first_administrator(&mut db, &HASHER, "admin", "Ana Admin", "synthetic-1")
        .unwrap()
        .user
        .id;
    Setup {
        _dir: dir,
        db,
        admin: Actor {
            user_id: admin,
            role: Role::Administrator,
        },
    }
}

/// Test data only: an entry at a chosen UTC time, inserted directly.
fn insert(db: &Database, occurred_at: &str, action: &str, after: Option<&str>) -> i64 {
    let c = db.connection();
    let id: i64 = c
        .query_row("SELECT coalesce(max(id), 0) + 1 FROM audit_log", [], |r| {
            r.get(0)
        })
        .unwrap();
    c.execute(
        "INSERT INTO audit_log (id, occurred_at, user_id, action, entity_type, after_json, \
         prev_hash, hash) VALUES (?1, ?2, NULL, ?3, 'test', ?4, 'synthetic', ?5)",
        (id, occurred_at, action, after, format!("synthetic-{id}")),
    )
    .unwrap();
    id
}

fn clear(db: &Database) {
    // Test data only: start from an empty log (triggers dropped on this
    // throwaway database).
    db.connection()
        .execute_batch("DROP TRIGGER IF EXISTS audit_log_no_delete; DELETE FROM audit_log;")
        .unwrap();
}

fn date(text: &str) -> NaiveDate {
    NaiveDate::parse_from_str(text, "%Y-%m-%d").unwrap()
}

#[test]
fn entries_are_newest_first_in_pages_of_50() {
    let s = setup();
    clear(&s.db);
    for n in 0..120 {
        let time = format!("2026-05-01T00:{:02}:{:02}Z", n / 60, n % 60);
        insert(&s.db, &time, "test.entry", None);
    }
    let range = AuditDateRange::default();
    let first = audit_page(s.db.connection(), &s.admin, range, 1).unwrap();
    assert_eq!(AUDIT_PAGE_SIZE, 50);
    assert_eq!((first.total, first.pages, first.page), (120, 3, 1));
    assert_eq!(first.entries.len(), 50);
    assert_eq!(first.entries[0].id, 120);
    assert!(first.entries.windows(2).all(|pair| pair[0].id > pair[1].id));
    let last = audit_page(s.db.connection(), &s.admin, range, 3).unwrap();
    assert_eq!(last.entries.len(), 20);
    assert_eq!(last.entries.last().unwrap().id, 1);
    // Out-of-range pages show the nearest page.
    assert_eq!(
        audit_page(s.db.connection(), &s.admin, range, 99)
            .unwrap()
            .page,
        3
    );
    assert_eq!(
        audit_page(s.db.connection(), &s.admin, range, 0)
            .unwrap()
            .page,
        1
    );

    clear(&s.db);
    let empty = audit_page(s.db.connection(), &s.admin, range, 1).unwrap();
    assert_eq!((empty.total, empty.pages, empty.page), (0, 1, 1));
    assert!(empty.entries.is_empty());
}

#[test]
fn the_date_filter_uses_philippine_dates() {
    let s = setup();
    clear(&s.db);
    // 31 March 23:59:59 and 1 April 00:00:00 in Manila, then 30 April
    // 23:59:59 and 1 May 00:00:00.
    let march = insert(&s.db, "2026-03-31T15:59:59Z", "test.march", None);
    let april_first = insert(&s.db, "2026-03-31T16:00:00Z", "test.april", None);
    let april_last = insert(&s.db, "2026-04-30T15:59:59Z", "test.april", None);
    let may = insert(&s.db, "2026-04-30T16:00:00Z", "test.may", None);
    let ids = |from: Option<&str>, to: Option<&str>| -> Vec<i64> {
        let range = AuditDateRange {
            from: from.map(date),
            to: to.map(date),
        };
        audit_page(s.db.connection(), &s.admin, range, 1)
            .unwrap()
            .entries
            .iter()
            .map(|entry| entry.id)
            .collect()
    };
    assert_eq!(
        ids(Some("2026-04-01"), Some("2026-04-30")),
        [april_last, april_first]
    );
    assert_eq!(
        ids(Some("2026-04-01"), None),
        [may, april_last, april_first]
    );
    assert_eq!(ids(None, Some("2026-03-31")), [march]);
    assert_eq!(ids(Some("2026-05-01"), Some("2026-05-01")), [may]);
    assert_eq!(ids(None, None), [may, april_last, april_first, march]);

    let error = audit_page(
        s.db.connection(),
        &s.admin,
        AuditDateRange {
            from: Some(date("2026-04-30")),
            to: Some(date("2026-04-01")),
        },
        1,
    )
    .unwrap_err();
    assert!(
        matches!(error, StorageError::InvalidAuditDateRange),
        "{error:?}"
    );
}

#[test]
fn only_roles_with_audit_view_can_read_the_log() {
    let s = setup();
    for role in Role::ALL {
        let actor = Actor {
            user_id: s.admin.user_id,
            role,
        };
        let result = audit_page(s.db.connection(), &actor, AuditDateRange::default(), 1);
        if matches!(role, Role::Administrator | Role::Treasurer) {
            assert!(result.is_ok(), "{role:?}");
        } else {
            assert!(
                matches!(result, Err(StorageError::PermissionDenied)),
                "{role:?}"
            );
        }
    }
}

#[test]
fn entries_show_who_and_each_field_before_and_after() {
    let mut s = setup();
    let admin = s.admin.user_id;
    s.db.write(|tx| {
        tx.record(
            &treasurer_storage::NewAuditEntry::new("funds.update", "fund")
                .by_user(admin)
                .entity_id("7")
                .before(r#"{"name":"Old","rate":10,"active":true,"note":null}"#)
                .after(r#"{"name":"New","rate":20,"active":false,"extra":[1,2]}"#),
        )?;
        Ok(())
    })
    .unwrap();
    let page = audit_page(s.db.connection(), &s.admin, AuditDateRange::default(), 1).unwrap();
    let newest = &page.entries[0];
    assert_eq!(newest.action, "funds.update");
    assert_eq!(newest.username.as_deref(), Some("admin"));
    assert_eq!(newest.entity_id.as_deref(), Some("7"));
    let fields: Vec<(&str, Option<&str>, Option<&str>)> = newest
        .fields
        .iter()
        .map(|f| (f.name.as_str(), f.before.as_deref(), f.after.as_deref()))
        .collect();
    assert_eq!(
        fields,
        [
            ("name", Some("Old"), Some("New")),
            ("rate", Some("10"), Some("20")),
            ("active", Some("true"), Some("false")),
            ("note", Some("(none)"), None),
            ("extra", None, Some("[1,2]")),
        ]
    );
    // The first Administrator was created during set-up, by no one.
    let oldest = page.entries.last().unwrap();
    assert_eq!(oldest.username, None);
}

#[test]
fn reading_the_log_writes_nothing() {
    let s = setup();
    let snapshot = |db: &Database| -> (i64, String) {
        db.connection()
            .query_row(
                "SELECT (SELECT count(*) FROM audit_log), \
                 (SELECT group_concat(key || '=' || value, ';') FROM settings)",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap()
    };
    let before = snapshot(&s.db);
    for page in 1..=3 {
        audit_page(s.db.connection(), &s.admin, AuditDateRange::default(), page).unwrap();
    }
    assert_eq!(snapshot(&s.db), before);
}
