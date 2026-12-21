//! The chart of accounts (M1-12, decision 0013): the bundled list,
//! audited changes, search speed, the deactivate-only rule and the
//! used-account rule. Synthetic data, temporary folders, in-memory key.

#![allow(clippy::unwrap_used)]

use chrono::{DateTime, Utc};
use std::time::{Duration, Instant};
use tempfile::TempDir;
use treasurer_core::auth::{CredentialHasher, HashCost};

use treasurer_core::accounts::{AccountClass, AccountDetails, seed_accounts};
use treasurer_core::{CoreError, Role};
use treasurer_storage::accounts::{
    account_count, create_account, load_account_seed, search_accounts, set_account_active,
    update_account,
};
use treasurer_storage::users::{create_first_administrator, create_user};
use treasurer_storage::{
    Actor, DATABASE_FILE_NAME, Database, MemoryKeyProvider, Migrator, NewUser, SAFETY_COPY_FOLDER,
    StorageError,
};

const HASHER: CredentialHasher = CredentialHasher::with_cost(HashCost::FAST_FOR_TESTS);
const PASSWORD: &str = "synthetic-pass-1";

struct Setup {
    _dir: TempDir,
    db: Database,
    admin: Actor,
    treasurer: Actor,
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
    let admin = create_first_administrator(&mut db, &HASHER, "admin", "Ana Admin", PASSWORD)
        .unwrap()
        .user
        .id;
    let admin = Actor {
        user_id: admin,
        role: Role::Administrator,
    };
    let treasurer = create_user(
        &mut db,
        &HASHER,
        &admin,
        &NewUser {
            username: "treasurer",
            full_name: "Synthetic Treasurer",
            role: Role::Treasurer,
            password: PASSWORD,
        },
    )
    .unwrap()
    .user
    .id;
    Setup {
        _dir: dir,
        db,
        admin,
        treasurer: Actor {
            user_id: treasurer,
            role: Role::Treasurer,
        },
    }
}

fn now() -> DateTime<Utc> {
    "2026-12-21T02:00:00Z".parse().unwrap()
}

fn count(db: &Database, sql: &str) -> i64 {
    db.connection().query_row(sql, [], |r| r.get(0)).unwrap()
}

fn audits(db: &Database) -> i64 {
    count(db, "SELECT count(*) FROM audit_log")
}

/// The newest audit entry: action, user, entity id, before, after.
fn last_entry(db: &Database) -> (String, i64, String, Option<String>, String) {
    db.connection()
        .query_row(
            "SELECT action, user_id, entity_id, before_json, after_json FROM audit_log \
             ORDER BY id DESC LIMIT 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )
        .unwrap()
}

fn account(code: &str, title: &str, class: &str) -> AccountDetails {
    AccountDetails {
        code: code.into(),
        title: title.into(),
        account_class: class.into(),
    }
}

fn id_of(db: &Database, code: &str) -> i64 {
    search_accounts(db.connection(), code)
        .unwrap()
        .into_iter()
        .find(|a| a.code == code)
        .unwrap()
        .id
}

/// Test-only table that refers to accounts, standing in for the
/// appropriations and postings of later milestones.
fn use_account(db: &Database, id: i64) {
    db.connection()
        .execute_batch(
            "CREATE TABLE IF NOT EXISTS test_lines (id INTEGER PRIMARY KEY, \
             account_id INTEGER NOT NULL REFERENCES accounts (id))",
        )
        .unwrap();
    db.connection()
        .execute("INSERT INTO test_lines (account_id) VALUES (?1)", [id])
        .unwrap();
}

#[test]
fn the_bundled_list_loads_once_with_one_entry_per_account() {
    let mut s = setup();
    let expected = seed_accounts().unwrap();
    let before = audits(&s.db);
    let added = load_account_seed(&mut s.db, &s.treasurer, now()).unwrap();
    assert_eq!(added, expected.len());
    assert_eq!(
        account_count(s.db.connection()).unwrap() as usize,
        expected.len()
    );
    assert_eq!(audits(&s.db), before + expected.len() as i64);
    let (action, user, _, before_json, after) = last_entry(&s.db);
    assert_eq!(action, "accounts.create");
    assert_eq!(user, s.treasurer.user_id);
    assert_eq!(before_json, None);
    let after: serde_json::Value = serde_json::from_str(&after).unwrap();
    assert_eq!(after["normal_balance"], "debit");

    // The class decides the normal balance; nothing has a parent.
    assert_eq!(
        count(
            &s.db,
            "SELECT count(*) FROM accounts WHERE parent_id IS NOT NULL \
             OR (account_class = 'income' AND normal_balance <> 'credit') \
             OR (account_class = 'expense' AND normal_balance <> 'debit') \
             OR account_class NOT IN ('income', 'expense')"
        ),
        0
    );

    let entries = audits(&s.db);
    assert_eq!(
        load_account_seed(&mut s.db, &s.treasurer, now()).unwrap(),
        0
    );
    assert_eq!(audits(&s.db), entries);
    assert!(s.db.verify_audit_chain().unwrap().status().is_intact());
}

#[test]
fn loading_the_list_never_changes_an_existing_account() {
    let mut s = setup();
    let first = seed_accounts().unwrap().remove(0);
    create_account(
        &mut s.db,
        &s.treasurer,
        &account(&first.code, "Our own title", "income"),
        now(),
    )
    .unwrap();
    load_account_seed(&mut s.db, &s.treasurer, now()).unwrap();
    let stored = search_accounts(s.db.connection(), &first.code).unwrap();
    assert_eq!(stored[0].title, "Our own title");
}

#[test]
fn search_finds_by_code_or_title_without_case_or_wildcards() {
    let mut s = setup();
    load_account_seed(&mut s.db, &s.treasurer, now()).unwrap();
    create_account(
        &mut s.db,
        &s.treasurer,
        &account("9-100", "Fees 100% paid", "income"),
        now(),
    )
    .unwrap();
    let titles = |query: &str| -> Vec<String> {
        search_accounts(s.db.connection(), query)
            .unwrap()
            .into_iter()
            .map(|a| a.title)
            .collect()
    };
    assert_eq!(titles("electricity"), ["Electricity Expenses"]);
    assert_eq!(titles("5-02-070"), ["Electricity Expenses"]);
    assert_eq!(titles("100%"), ["Fees 100% paid"]);
    assert!(titles("_").is_empty());
    assert!(titles("no such account").is_empty());
    // An empty query lists everything, ordered by code.
    let all = search_accounts(s.db.connection(), " ").unwrap();
    assert_eq!(all.len() as i64, account_count(s.db.connection()).unwrap());
    assert!(all.windows(2).all(|pair| pair[0].code < pair[1].code));
}

#[test]
fn search_takes_under_200_ms_with_5000_accounts() {
    let s = setup();
    // Test set-up only: 5,000 synthetic rows written directly; the audited
    // path is tested above.
    s.db.connection()
        .execute_batch(
            "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 5000) \
             INSERT INTO accounts (code, title, account_class, normal_balance, is_active, \
             created_at, updated_at) SELECT printf('9-%05d', i), \
             printf('Synthetic account number %d', i), \
             CASE i % 2 WHEN 0 THEN 'income' ELSE 'expense' END, \
             CASE i % 2 WHEN 0 THEN 'credit' ELSE 'debit' END, 1, \
             '2026-12-21T00:00:00Z', '2026-12-21T00:00:00Z' FROM n",
        )
        .unwrap();
    use_account(&s.db, 42);
    for query in ["9-04321", "number 4321", "synthetic", ""] {
        let start = Instant::now();
        let found = search_accounts(s.db.connection(), query).unwrap();
        let elapsed = start.elapsed();
        assert!(!found.is_empty(), "{query}");
        assert!(
            elapsed < Duration::from_millis(200),
            "search for {query:?} took {elapsed:?}"
        );
    }
    let used = search_accounts(s.db.connection(), "9-00042").unwrap();
    assert!(used[0].is_used);
}

#[test]
fn an_update_audits_only_the_changed_fields_and_no_change_writes_nothing() {
    let mut s = setup();
    let id = create_account(
        &mut s.db,
        &s.treasurer,
        &account("4-99", "Fees", "income"),
        now(),
    )
    .unwrap();
    let entries = audits(&s.db);
    assert!(
        !update_account(
            &mut s.db,
            &s.treasurer,
            id,
            &account("4-99", " Fees ", "income"),
            now()
        )
        .unwrap()
    );
    assert_eq!(audits(&s.db), entries);
    assert!(
        update_account(
            &mut s.db,
            &s.treasurer,
            id,
            &account("4-99", "Other Fees", "income"),
            now()
        )
        .unwrap()
    );
    let (action, _, entity, before, after) = last_entry(&s.db);
    assert_eq!(action, "accounts.update");
    assert_eq!(entity, id.to_string());
    assert_eq!(before.unwrap(), r#"{"title":"Fees"}"#);
    assert_eq!(after, r#"{"title":"Other Fees"}"#);

    // An unused account can change class; its normal balance follows.
    update_account(
        &mut s.db,
        &s.treasurer,
        id,
        &account("4-99", "Other Fees", "expense"),
        now(),
    )
    .unwrap();
    let (_, _, _, _, after) = last_entry(&s.db);
    assert_eq!(
        after,
        r#"{"account_class":"expense","normal_balance":"debit"}"#
    );
    let stored = &search_accounts(s.db.connection(), "4-99").unwrap()[0];
    assert_eq!(stored.class, AccountClass::Expense);
}

#[test]
fn a_used_account_keeps_its_code_and_class_but_its_title_can_change() {
    let mut s = setup();
    load_account_seed(&mut s.db, &s.treasurer, now()).unwrap();
    let id = id_of(&s.db, "5-02-030");
    use_account(&s.db, id);
    let entries = audits(&s.db);
    for details in [
        account("5-02-031", "Office Supplies Expenses", "expense"),
        account("5-02-030", "Office Supplies Expenses", "income"),
    ] {
        let error = update_account(&mut s.db, &s.treasurer, id, &details, now()).unwrap_err();
        assert!(matches!(
            error,
            StorageError::CodeLocked {
                what: "account",
                ..
            }
        ));
        assert_eq!(
            error.to_string(),
            "This account is already used in other records, so its code and class cannot be \
             changed. Nothing was changed."
        );
    }
    assert_eq!(audits(&s.db), entries);
    update_account(
        &mut s.db,
        &s.treasurer,
        id,
        &account("5-02-030", "Office Supplies", "expense"),
        now(),
    )
    .unwrap();
    assert_eq!(audits(&s.db), entries + 1);
    assert!(search_accounts(s.db.connection(), "5-02-030").unwrap()[0].is_used);
}

#[test]
fn accounts_are_deactivated_and_reactivated_never_deleted() {
    let mut s = setup();
    load_account_seed(&mut s.db, &s.treasurer, now()).unwrap();
    let total = account_count(s.db.connection()).unwrap();
    let id = id_of(&s.db, "5-03-010");
    use_account(&s.db, id);
    assert!(set_account_active(&mut s.db, &s.treasurer, id, false, now()).unwrap());
    assert_eq!(last_entry(&s.db).0, "accounts.deactivate");
    assert!(!set_account_active(&mut s.db, &s.treasurer, id, false, now()).unwrap());
    assert!(set_account_active(&mut s.db, &s.treasurer, id, true, now()).unwrap());
    assert_eq!(last_entry(&s.db).0, "accounts.reactivate");
    assert_eq!(account_count(s.db.connection()).unwrap(), total);
    assert_eq!(count(&s.db, "SELECT count(*) FROM test_lines"), 1);
    assert!(matches!(
        set_account_active(&mut s.db, &s.treasurer, 99_999, false, now()),
        Err(StorageError::RecordNotFound { what: "account" })
    ));
    assert!(s.db.verify_audit_chain().unwrap().status().is_intact());
}

#[test]
fn duplicates_and_invalid_fields_are_refused_and_change_nothing() {
    let mut s = setup();
    create_account(
        &mut s.db,
        &s.treasurer,
        &account("4-01", "Fees", "income"),
        now(),
    )
    .unwrap();
    let entries = audits(&s.db);
    assert_eq!(
        create_account(
            &mut s.db,
            &s.treasurer,
            &account("4-01", "Again", "income"),
            now()
        )
        .unwrap_err()
        .to_string(),
        "The account code 4-01 is already used. Nothing was changed."
    );
    for (details, field) in [
        (account("", "Title", "income"), "account code"),
        (account("4-02", "", "income"), "account title"),
        (account("4-02", "Cash", "asset"), "account class"),
    ] {
        let error = create_account(&mut s.db, &s.treasurer, &details, now()).unwrap_err();
        assert!(
            matches!(&error, StorageError::Rule(CoreError::InvalidField { field: f, .. }) if *f == field),
            "{error}"
        );
    }
    assert_eq!(audits(&s.db), entries);
    assert_eq!(account_count(s.db.connection()).unwrap(), 1);
}

#[test]
fn only_the_treasurer_role_may_change_accounts() {
    let mut s = setup();
    for role in [Role::Administrator, Role::Encoder, Role::Viewer] {
        let actor = Actor {
            user_id: s.admin.user_id,
            role,
        };
        assert!(matches!(
            load_account_seed(&mut s.db, &actor, now()),
            Err(StorageError::PermissionDenied)
        ));
        assert!(matches!(
            create_account(&mut s.db, &actor, &account("4-01", "Fees", "income"), now()),
            Err(StorageError::PermissionDenied)
        ));
        assert!(matches!(
            update_account(
                &mut s.db,
                &actor,
                1,
                &account("4-01", "Fees", "income"),
                now()
            ),
            Err(StorageError::PermissionDenied)
        ));
        assert!(matches!(
            set_account_active(&mut s.db, &actor, 1, false, now()),
            Err(StorageError::PermissionDenied)
        ));
    }
    assert_eq!(account_count(s.db.connection()).unwrap(), 0);
}

#[test]
fn nothing_is_saved_while_the_audit_log_is_broken() {
    let mut s = setup();
    s.db.connection()
        .execute(
            "UPDATE settings SET value = '1:0000' WHERE key = 'audit.chain_head'",
            [],
        )
        .unwrap();
    assert!(!s.db.verify_audit_chain().unwrap().status().is_intact());
    assert!(matches!(
        load_account_seed(&mut s.db, &s.treasurer, now()),
        Err(StorageError::AuditChainBroken)
    ));
    assert_eq!(account_count(s.db.connection()).unwrap(), 0);
}
