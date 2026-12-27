//! Tests for the migration runner, safety copies and baseline schema (M1-03).
//!
//! Run on Linux in CI with `MemoryKeyProvider` and temporary folders. All data
//! is synthetic.

// Test helpers outside `#[test]` functions may unwrap too.
#![allow(clippy::unwrap_used)]

use std::fs;
use std::path::{Path, PathBuf};

use rusqlite::{Connection, OpenFlags};
use tempfile::TempDir;
use treasurer_storage::{
    DATABASE_FILE_NAME, Database, KeyProvider, MIGRATIONS, MemoryKeyProvider, Migration, Migrator,
    SAFETY_COPY_FOLDER, StorageError,
};

const PAGE_SIZE: usize = 4096;

/// The version the shipped migrations bring a database to.
const SHIPPED: u32 = MIGRATIONS.len() as u32;
/// The number a test migration takes when added after the shipped ones.
const NEXT: u32 = SHIPPED + 1;

// ----- Helpers ------------------------------------------------------------

struct Setup {
    _dir: TempDir,
    path: PathBuf,
    copies: PathBuf,
    keys: MemoryKeyProvider,
}

fn setup() -> Setup {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join(DATABASE_FILE_NAME);
    let copies = dir.path().join(SAFETY_COPY_FOLDER);
    Setup {
        _dir: dir,
        path,
        copies,
        keys: MemoryKeyProvider::new(),
    }
}

fn open(s: &Setup) -> Database {
    Database::open_or_create(&s.path, &s.keys).unwrap().database
}

/// The state M1-02 left behind on a PC that has records: an encrypted,
/// marked database with a table of synthetic rows and no `schema_version`.
fn create_m1_02_database_with_records(s: &Setup, rows: usize) {
    let db = open(s);
    db.connection()
        .execute_batch(
            "CREATE TABLE sample_records (id INTEGER PRIMARY KEY, note TEXT NOT NULL, amount_centavos INTEGER NOT NULL);",
        )
        .unwrap();
    for i in 0..rows {
        db.connection()
            .execute(
                "INSERT INTO sample_records (note, amount_centavos) VALUES (?1, ?2)",
                (
                    format!("synthetic record {i:05} {}", "x".repeat(100)),
                    10_000 + i64::try_from(i).unwrap(),
                ),
            )
            .unwrap();
    }
    db.close().unwrap();
}

/// Everything the database holds: its structure and every row of every
/// table, as text. Two equal dumps mean nothing was changed.
fn dump(connection: &Connection) -> Vec<String> {
    let mut out = Vec::new();
    let mut schema = connection
        .prepare("SELECT type, name, coalesce(sql, '') FROM sqlite_schema ORDER BY type, name")
        .unwrap();
    let entries: Vec<(String, String, String)> = schema
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    for (kind, name, sql) in &entries {
        out.push(format!("{kind} {name}: {sql}"));
        if kind == "table" && !name.starts_with("sqlite_") {
            let mut rows = connection
                .prepare(&format!("SELECT * FROM \"{name}\""))
                .unwrap();
            let columns = rows.column_count();
            let mut query = rows.query([]).unwrap();
            let mut lines = Vec::new();
            while let Some(row) = query.next().unwrap() {
                let values: Vec<String> = (0..columns)
                    .map(|i| format!("{:?}", row.get_ref(i).unwrap()))
                    .collect();
                lines.push(format!("  {name}: {}", values.join(" | ")));
            }
            lines.sort();
            out.extend(lines);
        }
    }
    let app_id: i32 = connection
        .query_row("PRAGMA application_id", [], |r| r.get(0))
        .unwrap();
    out.push(format!("application_id {app_id}"));
    out
}

/// A fingerprint of the main file and the write-ahead log, byte for byte.
/// (The `-shm` file is SQLite's shared-memory index; reading changes it, and
/// it holds no records.)
fn file_snapshot(path: &Path) -> Vec<(usize, u64)> {
    ["", "-wal"]
        .iter()
        .map(|suffix| {
            let mut p = path.as_os_str().to_owned();
            p.push(suffix);
            let bytes = fs::read(PathBuf::from(p)).unwrap_or_default();
            let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
            for b in &bytes {
                hash = (hash ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3);
            }
            (bytes.len(), hash)
        })
        .collect()
}

fn files_in(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = match fs::read_dir(folder) {
        Ok(entries) => entries
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect(),
        Err(_) => Vec::new(),
    };
    names.sort();
    names
}

fn count(db: &Database, sql: &str) -> i64 {
    db.connection().query_row(sql, [], |r| r.get(0)).unwrap()
}

const GOOD_NEXT: Migration = Migration {
    version: NEXT,
    name: "add_test_notes",
    sql: "CREATE TABLE test_notes (id INTEGER PRIMARY KEY, note TEXT NOT NULL) STRICT;
          INSERT INTO test_notes (note) VALUES ('synthetic');",
};

/// Creates a table and then fails, to prove the table is rolled back.
const FAILING_NEXT: Migration = Migration {
    version: NEXT,
    name: "fails_halfway",
    sql: "CREATE TABLE half_done (id INTEGER PRIMARY KEY) STRICT;
          INSERT INTO half_done (id) VALUES (1);
          INSERT INTO table_that_does_not_exist (id) VALUES (1);",
};

const FAILING_AFTER_NEXT: Migration = Migration {
    version: NEXT + 1,
    name: "fails",
    sql: "SELECT no_such_function();",
};

fn with(extra: &[Migration]) -> Vec<Migration> {
    let mut list = MIGRATIONS.to_vec();
    list.extend_from_slice(extra);
    list
}

// ----- Applying migrations ------------------------------------------------

#[test]
fn a_new_database_is_migrated_to_the_latest_version_without_a_copy() {
    let s = setup();
    let mut db = open(&s);
    let report = Migrator::shipped().run(&mut db, &s.copies).unwrap();
    assert_eq!(report.from_version, 0);
    assert_eq!(report.to_version, MIGRATIONS.len() as u32);
    assert_eq!(report.applied, (1..=SHIPPED).collect::<Vec<_>>());
    // An empty database holds nothing to protect.
    assert_eq!(report.safety_copy, None);
    assert!(files_in(&s.copies).is_empty());
    assert_eq!(db.schema_version().unwrap(), SHIPPED);
    assert!(db.check_integrity().unwrap().is_ok());
}

#[test]
fn schema_version_records_each_migration() {
    let s = setup();
    let mut db = open(&s);
    Migrator::shipped().run(&mut db, &s.copies).unwrap();
    let rows: Vec<(u32, String, String, String, String)> = {
        let mut st = db
            .connection()
            .prepare(
                "SELECT version, name, checksum, applied_at, app_version FROM schema_version \
                 ORDER BY version",
            )
            .unwrap();
        st.query_map([], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
        })
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
    };
    let names: Vec<(u32, &str)> = rows.iter().map(|r| (r.0, r.1.as_str())).collect();
    assert_eq!(
        names,
        [
            (1, "baseline"),
            (2, "role_permissions"),
            (3, "official_receipts"),
            (4, "rcd"),
            (5, "deposits"),
            (6, "bank_credits"),
            (7, "month_closing"),
            (8, "budget"),
            (9, "disbursements"),
            (10, "never_replaced")
        ]
    );
    for ((_, _, checksum, applied_at, app_version), migration) in rows.iter().zip(MIGRATIONS) {
        assert_eq!(*checksum, migration.checksum());
        assert!(
            applied_at.ends_with('Z') && applied_at.len() == 20,
            "{applied_at}"
        );
        assert_eq!(app_version, env!("CARGO_PKG_VERSION"));
    }
}

#[test]
fn a_version_1_database_is_upgraded_to_the_role_matrix_with_a_copy() {
    // The state PR 5 (M1-04) left on a PC: version 1, with records and an
    // audit entry.
    let s = setup();
    let mut db = open(&s);
    Migrator::new(&MIGRATIONS[..1], "test")
        .unwrap()
        .run(&mut db, &s.copies)
        .unwrap();
    insert_audit(&db, 1);
    let audit_before = count(&db, "SELECT count(*) FROM audit_log");
    assert_eq!(count(&db, "SELECT count(*) FROM role_permissions"), 0);

    let report = Migrator::shipped().run(&mut db, &s.copies).unwrap();
    assert_eq!((report.from_version, report.to_version), (1, SHIPPED));
    assert!(
        report.safety_copy.is_some(),
        "a database with content is copied first"
    );
    assert_eq!(count(&db, "SELECT count(*) FROM audit_log"), audit_before);
    assert!(
        treasurer_storage::role_matrix_differences(db.connection())
            .unwrap()
            .is_empty()
    );
}

#[test]
fn a_version_2_database_gets_the_receipt_tables_and_keeps_its_records() {
    // The state Milestone 1 left on a PC: version 2, with records.
    let s = setup();
    let mut db = open(&s);
    Migrator::new(&MIGRATIONS[..2], "test")
        .unwrap()
        .run(&mut db, &s.copies)
        .unwrap();
    insert_audit(&db, 1);
    db.connection()
        .execute_batch(
            "INSERT INTO funds (code, name, created_at, updated_at) \
             VALUES ('GF', 'General Fund', 'x', 'x'); \
             INSERT INTO accounts (code, title, account_class, normal_balance, created_at, \
             updated_at) VALUES ('4-01', 'Synthetic Fees', 'income', 'credit', 'x', 'x');",
        )
        .unwrap();
    // Everything but the version table and the schema itself.
    let rows = |db: &Database| {
        [
            "users",
            "funds",
            "accounts",
            "role_permissions",
            "audit_log",
        ]
        .map(|table| count(db, &format!("SELECT count(*) FROM {table}")))
    };
    let before = rows(&db);

    let report = Migrator::shipped().run(&mut db, &s.copies).unwrap();
    assert_eq!((report.from_version, report.to_version), (2, SHIPPED));
    assert!(report.safety_copy.is_some());
    assert_eq!(rows(&db), before);
    for table in ["or_booklets", "official_receipts", "official_receipt_lines"] {
        assert_eq!(count(&db, &format!("SELECT count(*) FROM {table}")), 0);
    }
}

#[test]
fn a_version_3_database_gets_the_rcd_tables_and_keeps_its_receipts() {
    // The state PR #21 left on a PC: version 3, with a receipt.
    let s = setup();
    let mut db = open(&s);
    Migrator::new(&MIGRATIONS[..3], "test")
        .unwrap()
        .run(&mut db, &s.copies)
        .unwrap();
    insert_audit(&db, 1);
    db.connection()
        .execute_batch(
            "INSERT INTO users (id, username, full_name, role_id, password_hash, created_at, \
             updated_at) VALUES (1, 'u', 'Synthetic', 1, 'x', 'x', 'x'); \
             INSERT INTO fiscal_years (id, year, start_date, end_date, created_at) \
             VALUES (1, 2027, '2027-01-01', '2027-12-31', 'x'); \
             INSERT INTO accounting_periods (id, fiscal_year_id, month, start_date, end_date, \
             status) VALUES (1, 1, 1, '2027-01-01', '2027-01-31', 'open'); \
             INSERT INTO or_booklets (id, series, number_width, first_number, start_number, \
             last_number, received_on, created_by_user_id, created_at, updated_at) \
             VALUES (1, '', 7, 1, 1, 50, '2027-01-02', 1, 'x', 'x'); \
             INSERT INTO official_receipts (booklet_id, receipt_number, receipt_date, period_id, \
             payor, payment_mode, total_centavos, status, created_by_user_id, created_at) \
             VALUES (1, 1, '2027-01-05', 1, 'Synthetic Payor', 'cash', 5000, 'posted', 1, 'x');",
        )
        .unwrap();
    let receipts = |db: &Database| {
        db.connection()
            .query_row("SELECT * FROM official_receipts", [], |row| {
                (0..row.as_ref().column_count())
                    .map(|i| row.get::<_, rusqlite::types::Value>(i))
                    .collect::<Result<Vec<_>, _>>()
            })
            .unwrap()
    };
    let before = receipts(&db);

    let report = Migrator::shipped().run(&mut db, &s.copies).unwrap();
    assert_eq!((report.from_version, report.to_version), (3, SHIPPED));
    assert!(report.safety_copy.is_some());
    assert_eq!(receipts(&db), before);
    for table in ["rcds", "rcd_receipts", "rcd_totals", "rcd_booklets"] {
        assert_eq!(count(&db, &format!("SELECT count(*) FROM {table}")), 0);
    }
}

#[test]
fn a_version_4_database_gets_the_deposit_tables_and_keeps_its_receipts_and_rcds() {
    // The state Milestone 2 left on a PC: version 4, with a reported receipt.
    let s = setup();
    let mut db = open(&s);
    Migrator::new(&MIGRATIONS[..4], "test")
        .unwrap()
        .run(&mut db, &s.copies)
        .unwrap();
    insert_audit(&db, 1);
    db.connection()
        .execute_batch(
            "INSERT INTO users (id, username, full_name, role_id, password_hash, created_at, \
             updated_at) VALUES (1, 'u', 'Synthetic', 1, 'x', 'x', 'x'); \
             INSERT INTO fiscal_years (id, year, start_date, end_date, created_at) \
             VALUES (1, 2027, '2027-01-01', '2027-12-31', 'x'); \
             INSERT INTO accounting_periods (id, fiscal_year_id, month, start_date, end_date, \
             status) VALUES (1, 1, 1, '2027-01-01', '2027-01-31', 'open'); \
             INSERT INTO or_booklets (id, series, number_width, first_number, start_number, \
             last_number, received_on, created_by_user_id, created_at, updated_at) \
             VALUES (1, '', 7, 1, 1, 50, '2027-01-02', 1, 'x', 'x'); \
             INSERT INTO official_receipts (booklet_id, receipt_number, receipt_date, period_id, \
             payor, payment_mode, total_centavos, status, created_by_user_id, created_at) \
             VALUES (1, 1, '2027-01-05', 1, 'Synthetic Payor', 'cash', 5000, 'posted', 1, 'x'); \
             INSERT INTO rcds (id, number, serial, fiscal_year_id, period_id, from_date, to_date, \
             receipt_count, cash_centavos, check_centavos, total_centavos, barangay_name, \
             municipality, province, treasurer_name, status, created_by_user_id, created_at) \
             VALUES (1, '2027-01-0001', 1, 1, 1, '2027-01-05', '2027-01-05', 1, 5000, 0, 5000, \
             'Synthetic', 'x', 'x', 'Tess', 'posted', 1, 'x'); \
             INSERT INTO rcd_receipts VALUES (1, 1, 'Synthetic Fees', 0, 5000); \
             INSERT INTO rcd_totals VALUES (1, 'fund', 'GF', 'General Fund', 5000); \
             INSERT INTO rcd_booklets VALUES (1, 1, '', 7, 1, 50, 1, 1);",
        )
        .unwrap();
    let new_tables = [
        "bank_accounts",
        "opening_balances",
        "opening_cash_items",
        "deposits",
        "deposit_items",
    ];
    // Every row of every table that was there before.
    let records = |db: &Database| -> Vec<String> {
        dump(db.connection())
            .into_iter()
            .filter(|row| !row.contains("schema_version"))
            .collect()
    };
    let before = records(&db);
    assert!(before.iter().any(|row| row.starts_with("  rcds: ")));

    let report = Migrator::shipped().run(&mut db, &s.copies).unwrap();
    assert_eq!((report.from_version, report.to_version), (4, SHIPPED));
    assert!(report.safety_copy.is_some());
    let after = records(&db);
    for row in &before {
        assert!(after.contains(row), "changed by the upgrade: {row}");
    }
    for table in new_tables {
        assert_eq!(count(&db, &format!("SELECT count(*) FROM {table}")), 0);
    }
}

#[test]
fn a_version_5_database_gets_the_bank_credit_tables_and_keeps_every_record() {
    // The state M3 part 1 left: version 5, with a posted deposit.
    let s = setup();
    let mut db = open(&s);
    Migrator::new(&MIGRATIONS[..5], "test")
        .unwrap()
        .run(&mut db, &s.copies)
        .unwrap();
    insert_audit(&db, 1);
    db.connection()
        .execute_batch(
            "INSERT INTO users (id, username, full_name, role_id, password_hash, created_at, \
             updated_at) VALUES (1, 'u', 'Synthetic', 1, 'x', 'x', 'x'); \
             INSERT INTO fiscal_years (id, year, start_date, end_date, created_at) \
             VALUES (1, 2027, '2027-01-01', '2027-12-31', 'x'); \
             INSERT INTO accounting_periods (id, fiscal_year_id, month, start_date, end_date, \
             status) VALUES (1, 1, 1, '2027-01-01', '2027-01-31', 'open'); \
             INSERT INTO bank_accounts (id, bank_name, branch, account_name, account_number, \
             opening_centavos, created_by_user_id, created_at, updated_at) \
             VALUES (1, 'Synthetic Bank', '', 'Synthetic', '00-1', 700, 1, 'x', 'x'); \
             INSERT INTO opening_balances VALUES (1, '2027-01-01', 1, 'x', 'x'); \
             INSERT INTO opening_cash_items (id, description, form, amount_centavos, start_date, \
             created_by_user_id, created_at) VALUES (1, 'Old', 'cash', 500, '2027-01-01', 1, 'x'); \
             INSERT INTO deposits (id, deposit_date, period_id, bank_account_id, reference, \
             item_count, total_centavos, status, created_by_user_id, created_at) \
             VALUES (1, '2027-01-05', 1, 1, 'DS-1', 1, 500, 'posted', 1, 'x'); \
             INSERT INTO deposit_items (deposit_id, opening_cash_item_id, form, amount_centavos) \
             VALUES (1, 1, 'cash', 500);",
        )
        .unwrap();
    let records = |db: &Database| -> Vec<String> {
        dump(db.connection())
            .into_iter()
            .filter(|row| !row.contains("schema_version"))
            .collect()
    };
    let before = records(&db);
    assert!(
        before
            .iter()
            .any(|row| row.starts_with("  deposit_items: "))
    );

    let report = Migrator::shipped().run(&mut db, &s.copies).unwrap();
    assert_eq!((report.from_version, report.to_version), (5, SHIPPED));
    assert!(report.safety_copy.is_some());
    let after = records(&db);
    for row in &before {
        assert!(after.contains(row), "changed by the upgrade: {row}");
    }
    for table in ["bank_credits", "bank_credit_lines"] {
        assert_eq!(count(&db, &format!("SELECT count(*) FROM {table}")), 0);
    }
}

#[test]
fn a_version_6_database_gets_the_month_closing_tables_and_keeps_every_record() {
    // The state M3 part 2 left: version 6, with a posted deposit and bank
    // credit.
    let s = setup();
    let mut db = open(&s);
    Migrator::new(&MIGRATIONS[..6], "test")
        .unwrap()
        .run(&mut db, &s.copies)
        .unwrap();
    insert_audit(&db, 1);
    db.connection()
        .execute_batch(
            "INSERT INTO users (id, username, full_name, role_id, password_hash, created_at, \
             updated_at) VALUES (1, 'u', 'Synthetic', 1, 'x', 'x', 'x'); \
             INSERT INTO fiscal_years (id, year, start_date, end_date, created_at) \
             VALUES (1, 2027, '2027-01-01', '2027-12-31', 'x'); \
             INSERT INTO accounting_periods (id, fiscal_year_id, month, start_date, end_date, \
             status) VALUES (1, 1, 1, '2027-01-01', '2027-01-31', 'open'); \
             INSERT INTO bank_accounts (id, bank_name, branch, account_name, account_number, \
             opening_centavos, created_by_user_id, created_at, updated_at) \
             VALUES (1, 'Synthetic Bank', '', 'Synthetic', '00-1', 700, 1, 'x', 'x'); \
             INSERT INTO opening_balances VALUES (1, '2027-01-01', 1, 'x', 'x'); \
             INSERT INTO opening_cash_items (id, description, form, amount_centavos, start_date, \
             created_by_user_id, created_at) VALUES (1, 'Old', 'cash', 500, '2027-01-01', 1, 'x'); \
             INSERT INTO deposits (id, deposit_date, period_id, bank_account_id, reference, \
             item_count, total_centavos, status, created_by_user_id, created_at) \
             VALUES (1, '2027-01-05', 1, 1, 'DS-1', 1, 500, 'posted', 1, 'x'); \
             INSERT INTO deposit_items (deposit_id, opening_cash_item_id, form, amount_centavos) \
             VALUES (1, 1, 'cash', 500); \
             INSERT INTO accounts (id, code, title, account_class, normal_balance, created_at, \
             updated_at) VALUES (900, '4-9', 'Income', 'income', 'credit', 'x', 'x'); \
             INSERT INTO funds (id, code, name, created_at, updated_at) \
             VALUES (900, 'F9', 'Fund', 'x', 'x'); \
             INSERT INTO bank_credits (id, credit_date, period_id, bank_account_id, reference, \
             source, total_centavos, status, created_by_user_id, created_at) \
             VALUES (1, '2027-01-06', 1, 1, 'CM-1', 'Synthetic', 900, 'posted', 1, 'x'); \
             INSERT INTO bank_credit_lines (credit_id, line_number, account_id, fund_id, \
             amount_centavos) VALUES (1, 1, 900, 900, 900);",
        )
        .unwrap();
    let records = |db: &Database| -> Vec<String> {
        dump(db.connection())
            .into_iter()
            .filter(|row| !row.contains("schema_version"))
            .collect()
    };
    let before = records(&db);
    assert!(
        before
            .iter()
            .any(|row| row.starts_with("  bank_credit_lines: "))
    );

    let report = Migrator::shipped().run(&mut db, &s.copies).unwrap();
    assert_eq!((report.from_version, report.to_version), (6, SHIPPED));
    assert!(report.safety_copy.is_some());
    let after = records(&db);
    for row in &before {
        assert!(after.contains(row), "changed by the upgrade: {row}");
    }
    for table in ["month_closings", "month_closing_balances"] {
        assert_eq!(count(&db, &format!("SELECT count(*) FROM {table}")), 0);
    }
}

#[test]
fn a_version_7_database_gets_the_budget_tables_and_keeps_every_record() {
    // The state Milestone 4 left: version 7, with a posted deposit and
    // bank credit, a closed month, two users and an audit entry.
    let s = setup();
    let mut db = open(&s);
    Migrator::new(&MIGRATIONS[..7], "test")
        .unwrap()
        .run(&mut db, &s.copies)
        .unwrap();
    insert_audit(&db, 1);
    db.connection()
        .execute_batch(
            "INSERT INTO users (id, username, full_name, role_id, password_hash, created_at, \
             updated_at) VALUES (1, 'a', 'Synthetic Admin', 1, 'x', 'x', 'x'), \
             (2, 't', 'Synthetic Treasurer', 2, 'y', 'x', 'x'); \
             INSERT INTO fiscal_years (id, year, start_date, end_date, created_at) \
             VALUES (1, 2027, '2027-01-01', '2027-12-31', 'x'); \
             INSERT INTO accounting_periods (id, fiscal_year_id, month, start_date, end_date, \
             status) VALUES (1, 1, 1, '2027-01-01', '2027-01-31', 'open'); \
             INSERT INTO accounts (id, code, title, account_class, normal_balance, created_at, \
             updated_at) VALUES (900, '4-9', 'Income', 'income', 'credit', 'x', 'x'), \
             (901, '5-9', 'Expense', 'expense', 'debit', 'x', 'x'); \
             INSERT INTO funds (id, code, name, created_at, updated_at) \
             VALUES (900, 'F9', 'Fund', 'x', 'x'); \
             INSERT INTO bank_accounts (id, bank_name, branch, account_name, account_number, \
             opening_centavos, created_by_user_id, created_at, updated_at) \
             VALUES (1, 'Synthetic Bank', '', 'Synthetic', '00-1', 700, 1, 'x', 'x'); \
             INSERT INTO opening_balances VALUES (1, '2027-01-01', 1, 'x', 'x'); \
             INSERT INTO opening_cash_items (id, description, form, amount_centavos, start_date, \
             created_by_user_id, created_at) VALUES (1, 'Old', 'cash', 500, '2027-01-01', 1, 'x'); \
             INSERT INTO deposits (id, deposit_date, period_id, bank_account_id, reference, \
             item_count, total_centavos, status, created_by_user_id, created_at) \
             VALUES (1, '2027-01-05', 1, 1, 'DS-1', 1, 500, 'posted', 1, 'x'); \
             INSERT INTO deposit_items (deposit_id, opening_cash_item_id, form, amount_centavos) \
             VALUES (1, 1, 'cash', 500); \
             INSERT INTO bank_credits (id, credit_date, period_id, bank_account_id, reference, \
             source, total_centavos, status, created_by_user_id, created_at) \
             VALUES (1, '2027-01-06', 1, 1, 'CM-1', 'Synthetic', 900, 'posted', 1, 'x'); \
             INSERT INTO bank_credit_lines (credit_id, line_number, account_id, fund_id, \
             amount_centavos) VALUES (1, 1, 900, 900, 900); \
             INSERT INTO month_closings (id, period_id, barangay_name, municipality, province, \
             treasurer_name, closed_by_user_id, closed_at) \
             VALUES (1, 1, 'Synthetic', 'x', 'x', 'Tess', 2, 'x'); \
             INSERT INTO month_closing_balances (closing_id, bank_account_id, bank_name, branch, \
             account_name, account_number, balance_centavos) \
             VALUES (1, NULL, '', '', '', '', 0), \
             (1, 1, 'Synthetic Bank', '', 'Synthetic', '00-1', 2100); \
             UPDATE accounting_periods SET status = 'closed', closed_at = 'x' WHERE id = 1;",
        )
        .unwrap();
    let records = |db: &Database| -> Vec<String> {
        dump(db.connection())
            .into_iter()
            .filter(|row| !row.contains("schema_version"))
            .collect()
    };
    let before = records(&db);
    assert!(
        before
            .iter()
            .any(|row| row.starts_with("  month_closing_balances: "))
    );

    let report = Migrator::shipped().run(&mut db, &s.copies).unwrap();
    assert_eq!((report.from_version, report.to_version), (7, SHIPPED));
    assert!(report.safety_copy.is_some());
    let after = records(&db);
    for row in &before {
        assert!(after.contains(row), "changed by the upgrade: {row}");
    }
    for table in ["appropriations", "budget_entries", "budget_entry_lines"] {
        assert_eq!(count(&db, &format!("SELECT count(*) FROM {table}")), 0);
    }
}

#[test]
fn a_version_8_database_gets_the_disbursement_tables_and_keeps_every_record() {
    // The state Milestone 5 left: version 8, with a posted budget, a bank
    // credit, a closed month, two users and an audit entry.
    let s = setup();
    let mut db = open(&s);
    Migrator::new(&MIGRATIONS[..8], "test")
        .unwrap()
        .run(&mut db, &s.copies)
        .unwrap();
    insert_audit(&db, 1);
    db.connection()
        .execute_batch(
            "INSERT INTO users (id, username, full_name, role_id, password_hash, created_at, \
             updated_at) VALUES (1, 'a', 'Synthetic Admin', 1, 'x', 'x', 'x'), \
             (2, 't', 'Synthetic Treasurer', 2, 'y', 'x', 'x'); \
             INSERT INTO fiscal_years (id, year, start_date, end_date, created_at) \
             VALUES (1, 2027, '2027-01-01', '2027-12-31', 'x'); \
             INSERT INTO accounting_periods (id, fiscal_year_id, month, start_date, end_date, \
             status) VALUES (1, 1, 1, '2027-01-01', '2027-01-31', 'open'); \
             INSERT INTO accounts (id, code, title, account_class, normal_balance, created_at, \
             updated_at) VALUES (900, '4-9', 'Income', 'income', 'credit', 'x', 'x'), \
             (901, '5-9', 'Expense', 'expense', 'debit', 'x', 'x'); \
             INSERT INTO funds (id, code, name, created_at, updated_at) \
             VALUES (900, 'F9', 'Fund', 'x', 'x'); \
             INSERT INTO bank_accounts (id, bank_name, branch, account_name, account_number, \
             opening_centavos, created_by_user_id, created_at, updated_at) \
             VALUES (1, 'Synthetic Bank', '', 'Synthetic', '00-1', 700, 1, 'x', 'x'); \
             INSERT INTO opening_balances VALUES (1, '2027-01-01', 1, 'x', 'x'); \
             INSERT INTO budget_entries (id, fiscal_year_id, kind, ordinance_number, \
             ordinance_date, status, created_by_user_id, created_at) \
             VALUES (1, 1, 'annual', 'Ord. 1', '2026-10-15', 'draft', 1, 'x'); \
             INSERT INTO budget_entry_lines (entry_id, fund_id, account_id, expense_class, \
             amount_centavos) VALUES (1, 900, 901, 'mooe', 5000); \
             INSERT INTO appropriations (fiscal_year_id, fund_id, account_id, expense_class, \
             created_at) VALUES (1, 900, 901, 'mooe', 'x'); \
             UPDATE budget_entries SET status = 'posted', posted_at = 'x', posted_by_user_id = 1; \
             INSERT INTO bank_credits (id, credit_date, period_id, bank_account_id, reference, \
             source, total_centavos, status, created_by_user_id, created_at) \
             VALUES (1, '2027-01-06', 1, 1, 'CM-1', 'Synthetic', 900, 'posted', 1, 'x'); \
             INSERT INTO bank_credit_lines (credit_id, line_number, account_id, fund_id, \
             amount_centavos) VALUES (1, 1, 900, 900, 900); \
             INSERT INTO month_closings (id, period_id, barangay_name, municipality, province, \
             treasurer_name, closed_by_user_id, closed_at) \
             VALUES (1, 1, 'Synthetic', 'x', 'x', 'Tess', 2, 'x'); \
             INSERT INTO month_closing_balances (closing_id, bank_account_id, bank_name, branch, \
             account_name, account_number, balance_centavos) \
             VALUES (1, NULL, '', '', '', '', 0), \
             (1, 1, 'Synthetic Bank', '', 'Synthetic', '00-1', 1600); \
             UPDATE accounting_periods SET status = 'closed', closed_at = 'x' WHERE id = 1;",
        )
        .unwrap();
    let records = |db: &Database| -> Vec<String> {
        dump(db.connection())
            .into_iter()
            .filter(|row| !row.contains("schema_version"))
            .collect()
    };
    let before = records(&db);
    assert!(
        before
            .iter()
            .any(|row| row.starts_with("  appropriations: "))
    );

    let report = Migrator::shipped().run(&mut db, &s.copies).unwrap();
    assert_eq!((report.from_version, report.to_version), (8, SHIPPED));
    assert!(report.safety_copy.is_some());
    let after = records(&db);
    for row in &before {
        assert!(after.contains(row), "changed by the upgrade: {row}");
    }
    for table in ["suppliers", "vouchers", "voucher_lines", "checks"] {
        assert_eq!(count(&db, &format!("SELECT count(*) FROM {table}")), 0);
    }
}

#[test]
fn running_again_does_nothing() {
    let s = setup();
    create_m1_02_database_with_records(&s, 5);
    let mut db = open(&s);
    Migrator::shipped().run(&mut db, &s.copies).unwrap();
    let copies = files_in(&s.copies);
    let before = dump(db.connection());

    let report = Migrator::shipped().run(&mut db, &s.copies).unwrap();
    assert!(report.applied.is_empty());
    assert_eq!(report.safety_copy, None);
    assert_eq!(dump(db.connection()), before);
    assert_eq!(files_in(&s.copies), copies, "no second copy");
}

#[test]
fn an_existing_database_keeps_its_records_and_gets_a_verified_copy() {
    let s = setup();
    create_m1_02_database_with_records(&s, 50);
    let mut db = open(&s);
    let before = dump(db.connection());

    let report = Migrator::shipped().run(&mut db, &s.copies).unwrap();
    assert_eq!((report.from_version, report.to_version), (0, SHIPPED));
    assert_eq!(count(&db, "SELECT count(*) FROM sample_records"), 50);

    // The copy is a complete database at version 0 with the same records.
    let copy_path = report.safety_copy.unwrap();
    let name = copy_path
        .file_name()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    assert!(
        name.starts_with("treasurer-v0000-") && name.ends_with(".db"),
        "{name}"
    );
    assert_eq!(files_in(&s.copies), vec![name]);
    db.close().unwrap();

    let copy = Database::open_or_create(&copy_path, &s.keys).unwrap();
    assert!(!copy.created);
    assert_eq!(copy.database.schema_version().unwrap(), 0);
    assert!(copy.database.check_integrity().unwrap().is_ok());
    assert_eq!(dump(copy.database.connection()), before);
}

#[test]
fn the_safety_copy_is_encrypted() {
    let s = setup();
    create_m1_02_database_with_records(&s, 20);
    let mut db = open(&s);
    let copy = Migrator::shipped()
        .run(&mut db, &s.copies)
        .unwrap()
        .safety_copy
        .unwrap();
    let bytes = fs::read(&copy).unwrap();
    assert!(!bytes.starts_with(b"SQLite format 3\0"));
    assert!(!bytes.windows(16).any(|w| w == b"synthetic record"));
}

// ----- Safety copy: active connections, WAL and interruptions ------------

#[test]
fn changes_still_in_the_write_ahead_log_are_in_the_copy() {
    let s = setup();
    create_m1_02_database_with_records(&s, 0);
    let mut db = open(&s);
    // Keep new rows in the WAL: no automatic checkpoint, connection open.
    db.connection()
        .pragma_update(None, "wal_autocheckpoint", 0)
        .unwrap();
    for i in 0..30 {
        db.connection()
            .execute(
                "INSERT INTO sample_records (note, amount_centavos) VALUES (?1, 1)",
                [format!("in the wal {i}")],
            )
            .unwrap();
    }
    let wal = fs::metadata(format!("{}-wal", s.path.display())).unwrap();
    assert!(wal.len() > 0, "rows should still be in the WAL");

    let copy_path = Migrator::shipped()
        .run(&mut db, &s.copies)
        .unwrap()
        .safety_copy
        .unwrap();
    let copy = Database::open_or_create(&copy_path, &s.keys)
        .unwrap()
        .database;
    assert_eq!(count(&copy, "SELECT count(*) FROM sample_records"), 30);
}

/// A second connection, like a second app window, unlocked with the same key.
fn other_connection(s: &Setup) -> Connection {
    let conn = Connection::open_with_flags(&s.path, OpenFlags::SQLITE_OPEN_READ_WRITE).unwrap();
    let key = s.keys.load_key().unwrap().unwrap();
    let hex: String = key.as_bytes().iter().map(|b| format!("{b:02x}")).collect();
    conn.execute_batch(&format!("PRAGMA key = \"x'{hex}'\";"))
        .unwrap();
    conn.query_row("SELECT count(*) FROM sqlite_schema", [], |r| {
        r.get::<_, i64>(0)
    })
    .unwrap();
    conn
}

#[test]
fn a_reader_on_another_connection_does_not_block_the_copy_or_the_migration() {
    let s = setup();
    create_m1_02_database_with_records(&s, 10);
    let mut db = open(&s);
    let reader = other_connection(&s);
    reader.execute_batch("BEGIN").unwrap();
    let seen: i64 = reader
        .query_row("SELECT count(*) FROM sample_records", [], |r| r.get(0))
        .unwrap();
    assert_eq!(seen, 10);

    let report = Migrator::shipped().run(&mut db, &s.copies).unwrap();
    assert_eq!(report.to_version, SHIPPED);
    assert!(report.safety_copy.is_some());
    reader.execute_batch("COMMIT").unwrap();
}

#[test]
fn a_writer_holding_the_lock_stops_the_migration_and_nothing_changes() {
    let s = setup();
    create_m1_02_database_with_records(&s, 10);
    let mut db = open(&s);
    let before = dump(db.connection());
    let writer = other_connection(&s);
    writer.execute_batch("BEGIN IMMEDIATE").unwrap();

    // The copy is made (readers are allowed), but the migration cannot take
    // the write lock and gives up after the busy timeout.
    let error = Migrator::shipped().run(&mut db, &s.copies).unwrap_err();
    assert!(matches!(error, StorageError::Sqlite(_)), "{error:?}");
    writer.execute_batch("ROLLBACK").unwrap();
    assert_eq!(dump(db.connection()), before);
    assert_eq!(db.schema_version().unwrap(), 0);

    // Once the other window lets go, the next start migrates normally.
    let report = Migrator::shipped().run(&mut db, &s.copies).unwrap();
    assert_eq!(report.to_version, SHIPPED);
}

#[test]
fn a_failed_safety_copy_means_no_migration() {
    let s = setup();
    create_m1_02_database_with_records(&s, 10);
    // A file where the copy folder should be: the copy cannot be made.
    fs::write(&s.copies, b"not a folder").unwrap();
    let mut db = open(&s);
    let before = dump(db.connection());

    let error = Migrator::shipped().run(&mut db, &s.copies).unwrap_err();
    assert!(matches!(error, StorageError::Io { .. }), "{error:?}");
    assert_eq!(dump(db.connection()), before);
    assert_eq!(db.schema_version().unwrap(), 0);
    assert_eq!(fs::read(&s.copies).unwrap(), b"not a folder");
}

#[test]
fn a_leftover_partial_copy_is_ignored_and_left_alone() {
    let s = setup();
    create_m1_02_database_with_records(&s, 10);
    // What an interrupted earlier attempt (power cut) would leave behind.
    fs::create_dir_all(&s.copies).unwrap();
    let leftover = s.copies.join("treasurer-v0000-20260101T000000Z.db.partial");
    fs::write(&leftover, b"half a copy").unwrap();
    let unrelated = s.copies.join("treasurer-v0000-20260101T000000Z.db");
    fs::write(&unrelated, b"an older copy").unwrap();

    let mut db = open(&s);
    let report = Migrator::shipped().run(&mut db, &s.copies).unwrap();
    let copy = report.safety_copy.unwrap();
    assert!(!copy.to_string_lossy().ends_with(".partial"));
    assert_eq!(fs::read(&leftover).unwrap(), b"half a copy");
    assert_eq!(fs::read(&unrelated).unwrap(), b"an older copy");
    assert_eq!(files_in(&s.copies).len(), 3);
}

#[test]
fn copies_never_overwrite_each_other() {
    let s = setup();
    create_m1_02_database_with_records(&s, 3);
    let list = with(&[GOOD_NEXT]);
    let first = Migrator::new(&list[..1], "test").unwrap();
    let second = Migrator::new(&list, "test").unwrap();
    let mut db = open(&s);
    let a = first.run(&mut db, &s.copies).unwrap().safety_copy.unwrap();
    let b = second.run(&mut db, &s.copies).unwrap().safety_copy.unwrap();
    assert_ne!(a, b);
    assert_eq!(files_in(&s.copies).len(), 2);
}

// ----- Failures roll everything back --------------------------------------

#[test]
fn a_failing_migration_leaves_data_unchanged() {
    let s = setup();
    create_m1_02_database_with_records(&s, 25);
    let mut db = open(&s);
    let before = dump(db.connection());

    let list = with(&[FAILING_NEXT]);
    let error = Migrator::new(&list, "test")
        .unwrap()
        .run(&mut db, &s.copies)
        .unwrap_err();
    assert!(
        matches!(error, StorageError::MigrationFailed { version: NEXT, .. }),
        "{error:?}"
    );
    // 0001 ran in the same transaction and was undone too.
    assert_eq!(dump(db.connection()), before);
    assert_eq!(db.schema_version().unwrap(), 0);
    assert!(db.check_integrity().unwrap().is_ok());
    // The safety copy taken first is kept.
    assert_eq!(files_in(&s.copies).len(), 1);
}

#[test]
fn a_failing_migration_after_earlier_ones_keeps_the_earlier_version() {
    let s = setup();
    let mut db = open(&s);
    Migrator::shipped().run(&mut db, &s.copies).unwrap();
    db.connection()
        .execute(
            "INSERT INTO funds (code, name, set_aside_bp, created_at, updated_at)
             VALUES ('GF', 'General Fund (synthetic)', 0, '2026-12-12T00:00:00Z', '2026-12-12T00:00:00Z')",
            [],
        )
        .unwrap();
    let before = dump(db.connection());

    let list = with(&[GOOD_NEXT, FAILING_AFTER_NEXT]);
    let error = Migrator::new(&list, "test")
        .unwrap()
        .run(&mut db, &s.copies)
        .unwrap_err();
    assert!(
        matches!(error, StorageError::MigrationFailed { version, .. } if version == NEXT + 1),
        "{error:?}"
    );
    // The first test migration succeeded on its own but is undone with the
    // failing one after it: no half-upgrade.
    assert_eq!(dump(db.connection()), before);
    assert_eq!(db.schema_version().unwrap(), SHIPPED);
}

#[test]
fn after_a_failure_the_fixed_migration_applies_on_the_next_start() {
    let s = setup();
    create_m1_02_database_with_records(&s, 5);
    {
        let mut db = open(&s);
        let broken = with(&[FAILING_NEXT]);
        assert!(
            Migrator::new(&broken, "test")
                .unwrap()
                .run(&mut db, &s.copies)
                .is_err()
        );
        db.close().unwrap();
    }
    // Recovery: the next app version ships a fixed migration 0002.
    let mut db = open(&s);
    let fixed = with(&[GOOD_NEXT]);
    let report = Migrator::new(&fixed, "test")
        .unwrap()
        .run(&mut db, &s.copies)
        .unwrap();
    assert_eq!((report.from_version, report.to_version), (0, NEXT));
    assert_eq!(count(&db, "SELECT count(*) FROM sample_records"), 5);
    assert_eq!(count(&db, "SELECT count(*) FROM test_notes"), 1);
    assert_eq!(files_in(&s.copies).len(), 2, "one copy per attempt");
}

#[test]
fn records_can_be_recovered_from_the_safety_copy() {
    let s = setup();
    create_m1_02_database_with_records(&s, 12);
    let mut db = open(&s);
    let before = dump(db.connection());
    let copy_path = Migrator::shipped()
        .run(&mut db, &s.copies)
        .unwrap()
        .safety_copy
        .unwrap();
    db.close().unwrap();

    // Manual recovery: put the copy in place of the database (app closed).
    let recovered = s.path.with_file_name("recovered.db");
    fs::copy(&copy_path, &recovered).unwrap();
    let db = Database::open_or_create(&recovered, &s.keys)
        .unwrap()
        .database;
    assert_eq!(dump(db.connection()), before);
}

// ----- Refusals: the database is left exactly as it was --------------------

fn refused_without_change(s: &Setup, db: &mut Database, migrator: Migrator<'_>) -> StorageError {
    let files_before = file_snapshot(&s.path);
    let copies_before = files_in(&s.copies);
    let error = migrator.run(db, &s.copies).unwrap_err();
    assert_eq!(
        file_snapshot(&s.path),
        files_before,
        "files must not change"
    );
    assert_eq!(files_in(&s.copies), copies_before, "no copy is made");
    error
}

#[test]
fn a_database_from_a_newer_app_is_refused() {
    let s = setup();
    let newer = with(&[GOOD_NEXT]);
    let mut db = open(&s);
    Migrator::new(&newer, "newer")
        .unwrap()
        .run(&mut db, &s.copies)
        .unwrap();
    let error = refused_without_change(&s, &mut db, Migrator::shipped());
    assert!(matches!(error, StorageError::DatabaseTooNew), "{error:?}");
    assert_eq!(db.schema_version().unwrap(), NEXT);
}

#[test]
fn an_edited_shipped_migration_is_refused() {
    let s = setup();
    let mut db = open(&s);
    Migrator::shipped().run(&mut db, &s.copies).unwrap();
    let edited = [Migration {
        sql: "-- someone changed this file\n",
        ..MIGRATIONS[0]
    }];
    let error = refused_without_change(&s, &mut db, Migrator::new(&edited, "test").unwrap());
    assert!(
        matches!(error, StorageError::MigrationChanged { version: 1 }),
        "{error:?}"
    );
}

#[test]
fn a_gap_in_the_recorded_history_is_refused() {
    let s = setup();
    let mut db = open(&s);
    db.connection()
        .execute_batch(
            "CREATE TABLE schema_version (version INTEGER PRIMARY KEY, name TEXT NOT NULL,
             checksum TEXT NOT NULL, applied_at TEXT NOT NULL, app_version TEXT NOT NULL) STRICT;
             INSERT INTO schema_version VALUES (2, 'x', 'x', 'x', 'x');",
        )
        .unwrap();
    let error = refused_without_change(&s, &mut db, Migrator::shipped());
    assert!(
        matches!(error, StorageError::MigrationHistoryInvalid),
        "{error:?}"
    );
}

#[test]
fn a_damaged_database_is_not_migrated() {
    let s = setup();
    create_m1_02_database_with_records(&s, 200);
    let mut bytes = fs::read(&s.path).unwrap();
    assert!(bytes.len() > 4 * PAGE_SIZE);
    for b in &mut bytes[2 * PAGE_SIZE + 1000..2 * PAGE_SIZE + 1016] {
        *b ^= 0xff;
    }
    fs::write(&s.path, &bytes).unwrap();

    let mut db = open(&s);
    let files_before = file_snapshot(&s.path);
    let error = Migrator::shipped()
        .run_if_healthy(&mut db, &s.copies)
        .unwrap_err();
    assert!(
        matches!(error, StorageError::NotMigratedBecauseDamaged),
        "{error:?}"
    );
    assert_eq!(file_snapshot(&s.path), files_before);
    assert!(files_in(&s.copies).is_empty());
}

// ----- Audit log protection -------------------------------------------------

fn migrated(s: &Setup) -> Database {
    let mut db = open(s);
    Migrator::shipped().run(&mut db, &s.copies).unwrap();
    db
}

fn insert_audit(db: &Database, n: i64) {
    db.connection()
        .execute(
            "INSERT INTO audit_log (occurred_at, action, entity_type, prev_hash, hash)
             VALUES ('2026-12-12T00:00:00Z', 'test.synthetic', 'test', ?1, ?2)",
            (format!("h{}", n - 1), format!("h{n}")),
        )
        .unwrap();
}

#[test]
fn audit_entries_can_be_added_but_not_changed_or_deleted() {
    let s = setup();
    let db = migrated(&s);
    insert_audit(&db, 1);
    let update = db
        .connection()
        .execute("UPDATE audit_log SET action = 'forged'", [])
        .unwrap_err();
    assert!(update.to_string().contains("cannot be changed"), "{update}");
    let delete = db
        .connection()
        .execute("DELETE FROM audit_log", [])
        .unwrap_err();
    assert!(delete.to_string().contains("cannot be deleted"), "{delete}");
    assert_eq!(count(&db, "SELECT count(*) FROM audit_log"), 1);
}

#[test]
fn a_migration_that_removes_the_audit_protection_is_refused() {
    let s = setup();
    let mut db = migrated(&s);
    insert_audit(&db, 1);
    let before = dump(db.connection());
    let list = with(&[Migration {
        version: NEXT,
        name: "drops_protection",
        sql: "DROP TRIGGER audit_log_no_delete;",
    }]);
    let error = Migrator::new(&list, "test")
        .unwrap()
        .run(&mut db, &s.copies)
        .unwrap_err();
    assert!(
        matches!(error, StorageError::AuditProtectionMissing),
        "{error:?}"
    );
    assert_eq!(dump(db.connection()), before);
}

#[test]
fn a_migration_cannot_alter_or_remove_audit_entries() {
    let s = setup();
    let mut db = migrated(&s);
    insert_audit(&db, 1);
    let before = dump(db.connection());
    for sql in [
        "UPDATE audit_log SET action = 'forged';",
        "DELETE FROM audit_log;",
    ] {
        let list = with(&[Migration {
            version: NEXT,
            name: "tampers",
            sql,
        }]);
        let error = Migrator::new(&list, "test")
            .unwrap()
            .run(&mut db, &s.copies)
            .unwrap_err();
        assert!(
            matches!(error, StorageError::MigrationFailed { version: NEXT, .. }),
            "{error:?}"
        );
        assert_eq!(dump(db.connection()), before);
    }
}

#[test]
fn a_reviewed_migration_can_restructure_the_audit_log_and_keep_every_entry() {
    // The pattern decision 0003 prescribes for changing the audit log's
    // structure later: add columns, or rebuild the table, copy every entry
    // unchanged and recreate both triggers in the same migration.
    let s = setup();
    let mut db = migrated(&s);
    for n in 1..=3 {
        insert_audit(&db, n);
    }
    let entries = |db: &Database| -> Vec<(i64, String, String)> {
        let mut st = db
            .connection()
            .prepare("SELECT id, action, hash FROM audit_log ORDER BY id")
            .unwrap();
        st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap()
    };
    let before = entries(&db);

    let list = with(&[Migration {
        version: NEXT,
        name: "audit_log_add_device",
        sql: "ALTER TABLE audit_log ADD COLUMN device TEXT;",
    }]);
    Migrator::new(&list, "test")
        .unwrap()
        .run(&mut db, &s.copies)
        .unwrap();
    assert_eq!(entries(&db), before);
    // Still protected after the change.
    assert!(
        db.connection()
            .execute("DELETE FROM audit_log", [])
            .is_err()
    );
}

#[test]
fn a_reviewed_rebuild_of_the_audit_log_keeps_every_entry() {
    // The full rebuild pattern from decision 0003, for changes ALTER TABLE
    // cannot make: new table, copy every entry unchanged, swap, and recreate
    // both triggers in the same migration.
    let s = setup();
    let mut db = migrated(&s);
    for n in 1..=3 {
        insert_audit(&db, n);
    }
    let before: Vec<String> = dump(db.connection())
        .into_iter()
        .filter(|line| line.starts_with("  audit_log:"))
        .collect();
    let list = with(&[Migration {
        version: NEXT,
        name: "audit_log_rebuild",
        sql: "CREATE TABLE audit_log_new (
                  id INTEGER PRIMARY KEY, occurred_at TEXT NOT NULL,
                  user_id INTEGER REFERENCES users (id),
                  action TEXT NOT NULL CHECK (length(action) > 0), entity_type TEXT NOT NULL,
                  entity_id TEXT, before_json TEXT, after_json TEXT,
                  prev_hash TEXT NOT NULL, hash TEXT NOT NULL UNIQUE) STRICT;
              INSERT INTO audit_log_new SELECT * FROM audit_log;
              DROP TABLE audit_log;
              ALTER TABLE audit_log_new RENAME TO audit_log;
              CREATE INDEX audit_log_entity ON audit_log (entity_type, entity_id);
              CREATE INDEX audit_log_occurred ON audit_log (occurred_at);
              CREATE TRIGGER audit_log_no_update BEFORE UPDATE ON audit_log
              BEGIN SELECT RAISE(ABORT, 'audit_log entries cannot be changed'); END;
              CREATE TRIGGER audit_log_no_delete BEFORE DELETE ON audit_log
              BEGIN SELECT RAISE(ABORT, 'audit_log entries cannot be deleted'); END;",
    }]);
    Migrator::new(&list, "test")
        .unwrap()
        .run(&mut db, &s.copies)
        .unwrap();
    let after: Vec<String> = dump(db.connection())
        .into_iter()
        .filter(|line| line.starts_with("  audit_log:"))
        .collect();
    assert_eq!(after, before);
    assert_eq!(after.len(), 3);
    assert!(
        db.connection()
            .execute("DELETE FROM audit_log", [])
            .is_err()
    );
}

#[test]
fn a_database_whose_audit_protection_was_removed_is_not_migrated() {
    let s = setup();
    let mut db = migrated(&s);
    // Tampering outside the app (someone with the key).
    db.connection()
        .execute_batch("DROP TRIGGER audit_log_no_update;")
        .unwrap();
    let list = with(&[GOOD_NEXT]);
    let error = refused_without_change(&s, &mut db, Migrator::new(&list, "test").unwrap());
    assert!(
        matches!(error, StorageError::AuditProtectionMissing),
        "{error:?}"
    );
}

// ----- Baseline schema --------------------------------------------------------

fn schema_text(connection: &Connection) -> String {
    let mut st = connection
        .prepare(
            "SELECT sql FROM sqlite_schema WHERE sql IS NOT NULL
             ORDER BY CASE type WHEN 'table' THEN 0 WHEN 'index' THEN 1 ELSE 2 END, name",
        )
        .unwrap();
    let parts: Vec<String> = st
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    let mut text = parts.join(";\n\n");
    text.push_str(";\n");
    text
}

/// The final schema must match `tests/expected_schema.sql`, so any change to
/// the structure is deliberate and visible in review. To accept an intended
/// change (a new migration), run with `UPDATE_EXPECTED_SCHEMA=1`.
#[test]
fn schema_matches_the_committed_snapshot() {
    let s = setup();
    let db = migrated(&s);
    let actual = schema_text(db.connection());
    let snapshot = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/expected_schema.sql");
    if std::env::var_os("UPDATE_EXPECTED_SCHEMA").is_some() {
        fs::write(&snapshot, &actual).unwrap();
    }
    let expected = fs::read_to_string(&snapshot).unwrap().replace("\r\n", "\n");
    assert_eq!(
        actual, expected,
        "schema differs from tests/expected_schema.sql"
    );
}

#[test]
fn baseline_has_the_m1_tables_and_the_four_roles() {
    let s = setup();
    let db = migrated(&s);
    for table in [
        "schema_version",
        "barangay_profile",
        "settings",
        "fiscal_years",
        "accounting_periods",
        "users",
        "roles",
        "role_permissions",
        "sessions",
        "audit_log",
        "funds",
        "accounts",
        "feature_config",
        "license",
    ] {
        let found: i64 = db
            .connection()
            .query_row(
                "SELECT count(*) FROM sqlite_schema WHERE type = 'table' AND name = ?1",
                [table],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(found, 1, "missing table {table}");
    }
    let roles: Vec<String> = {
        let mut st = db
            .connection()
            .prepare("SELECT key FROM roles ORDER BY id")
            .unwrap();
        st.query_map([], |r| r.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap()
    };
    assert_eq!(roles, ["administrator", "treasurer", "encoder", "viewer"]);
}

#[test]
fn baseline_constraints_reject_bad_values() {
    let s = setup();
    let db = migrated(&s);
    let c = db.connection();
    let ts = "'2026-12-12T00:00:00Z'";
    let ok = |sql: &str| c.execute(sql, []).unwrap();
    let rejected = |sql: &str| assert!(c.execute(sql, []).is_err(), "should be rejected: {sql}");

    // Funds: percentages are basis points 0..=10000.
    ok(&format!(
        "INSERT INTO funds (code, name, set_aside_bp, created_at, updated_at) VALUES ('DF', 'Development Fund', 2000, {ts}, {ts})"
    ));
    rejected(&format!(
        "INSERT INTO funds (code, name, set_aside_bp, created_at, updated_at) VALUES ('X1', 'Too much', 10001, {ts}, {ts})"
    ));
    rejected(&format!(
        "INSERT INTO funds (code, name, set_aside_bp, created_at, updated_at) VALUES ('X2', 'Negative', -1, {ts}, {ts})"
    ));
    // STRICT: text in an integer column is refused.
    rejected(&format!(
        "INSERT INTO funds (code, name, set_aside_bp, created_at, updated_at) VALUES ('X3', 'Text', 'twenty', {ts}, {ts})"
    ));
    rejected(&format!(
        "INSERT INTO funds (code, name, created_at, updated_at) VALUES ('DF', 'Duplicate code', {ts}, {ts})"
    ));

    // Fiscal years and periods.
    ok(&format!(
        "INSERT INTO fiscal_years (id, year, start_date, end_date, created_at) VALUES (1, 2027, '2027-01-01', '2027-12-31', {ts})"
    ));
    ok(
        "INSERT INTO accounting_periods (fiscal_year_id, month, start_date, end_date) VALUES (1, 1, '2027-01-01', '2027-01-31')",
    );
    rejected(
        "INSERT INTO accounting_periods (fiscal_year_id, month, start_date, end_date) VALUES (1, 13, '2027-01-01', '2027-01-31')",
    );
    rejected(
        "INSERT INTO accounting_periods (fiscal_year_id, month, start_date, end_date) VALUES (1, 1, '2027-01-01', '2027-01-31')",
    );
    rejected(
        "INSERT INTO accounting_periods (fiscal_year_id, month, start_date, end_date) VALUES (99, 2, '2027-02-01', '2027-02-28')",
    );
    rejected(&format!(
        "INSERT INTO fiscal_years (year, start_date, end_date, status, created_at) VALUES (2028, '2028-01-01', '2028-12-31', 'closed', {ts})"
    ));

    // Users: foreign key to roles, usernames unique ignoring case.
    ok(&format!(
        "INSERT INTO users (username, full_name, role_id, password_hash, created_at, updated_at) VALUES ('juan', 'Juan Synthetic', 2, 'not-a-real-hash', {ts}, {ts})"
    ));
    rejected(&format!(
        "INSERT INTO users (username, full_name, role_id, password_hash, created_at, updated_at) VALUES ('JUAN', 'Duplicate', 2, 'x', {ts}, {ts})"
    ));
    rejected(&format!(
        "INSERT INTO users (username, full_name, role_id, password_hash, created_at, updated_at) VALUES ('maria', 'No role', 9, 'x', {ts}, {ts})"
    ));
    rejected("INSERT INTO roles (key, name) VALUES ('superuser', 'Not allowed')");

    // Accounts and single-row tables.
    rejected(&format!(
        "INSERT INTO accounts (code, title, account_class, normal_balance, created_at, updated_at) VALUES ('1', 'Cash', 'cash', 'debit', {ts}, {ts})"
    ));
    ok(&format!(
        "INSERT INTO barangay_profile (id, barangay_name, municipality, province, region, created_at, updated_at) VALUES (1, 'Barangay Synthetic', 'Town', 'Province', 'Region', {ts}, {ts})"
    ));
    rejected(&format!(
        "INSERT INTO barangay_profile (id, barangay_name, municipality, province, region, created_at, updated_at) VALUES (2, 'Second', 'T', 'P', 'R', {ts}, {ts})"
    ));
}

#[test]
fn migrating_is_fast() {
    let s = setup();
    create_m1_02_database_with_records(&s, 2_000);
    let mut db = open(&s);
    let started = std::time::Instant::now();
    Migrator::shipped().run(&mut db, &s.copies).unwrap();
    let elapsed = started.elapsed();
    assert!(
        elapsed < std::time::Duration::from_secs(5),
        "took {elapsed:?}"
    );
}

/// Leaves a demonstration on disk for the Windows verification steps: a
/// synthetic M1-02-style database, upgraded to the latest version, with its
/// safety copy. Uses a throwaway in-memory key (lost when the test ends), so
/// the files can be inspected but not opened again. Run with:
///
/// ```powershell
/// $env:M1_03_DEMO_DIR = "$env:TEMP\btd-m1-03-demo"
/// cargo test -p treasurer-storage --test migrations leave_a_demo -- --ignored --exact --nocapture
/// ```
///
/// The folder must not exist yet or must be empty; nothing is overwritten.
#[test]
#[ignore = "manual demonstration for the Windows verification steps"]
fn leave_a_demo() {
    let folder = PathBuf::from(std::env::var_os("M1_03_DEMO_DIR").expect("set M1_03_DEMO_DIR"));
    fs::create_dir_all(&folder).unwrap();
    assert!(
        fs::read_dir(&folder).unwrap().next().is_none(),
        "{} must be empty",
        folder.display()
    );
    let s = Setup {
        _dir: TempDir::new().unwrap(),
        path: folder.join(DATABASE_FILE_NAME),
        copies: folder.join(SAFETY_COPY_FOLDER),
        keys: MemoryKeyProvider::new(),
    };
    create_m1_02_database_with_records(&s, 100);
    let mut db = open(&s);
    let report = Migrator::shipped().run(&mut db, &s.copies).unwrap();
    db.close().unwrap();
    println!("database:    {}", s.path.display());
    println!(
        "upgraded:    version {} -> {}",
        report.from_version, report.to_version
    );
    println!("safety copy: {}", report.safety_copy.unwrap().display());
}
