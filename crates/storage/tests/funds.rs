//! Funds (M1-11, decision 0013): the template, audited changes, the
//! deactivate-only rule and the used-fund rule. Synthetic data, temporary
//! folders, in-memory key.

#![allow(clippy::unwrap_used)]

use chrono::{DateTime, Utc};
use tempfile::TempDir;
use treasurer_core::auth::{CredentialHasher, HashCost};
use treasurer_core::funds::{FUND_TEMPLATE, FundDetails};
use treasurer_core::{CoreError, Role};
use treasurer_storage::funds::{
    create_fund, list_funds, load_fund_template, set_fund_active, update_fund,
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

fn fund(code: &str, name: &str, set_aside: &str) -> FundDetails {
    FundDetails {
        code: code.into(),
        name: name.into(),
        set_aside: set_aside.into(),
    }
}

fn id_of(db: &Database, code: &str) -> i64 {
    list_funds(db.connection())
        .unwrap()
        .into_iter()
        .find(|f| f.code == code)
        .unwrap()
        .id
}

/// Test-only table that refers to funds, standing in for the receipts and
/// vouchers of later milestones.
fn use_fund(db: &Database, id: i64) {
    db.connection()
        .execute_batch(
            "CREATE TABLE IF NOT EXISTS test_postings (id INTEGER PRIMARY KEY, \
             fund_id INTEGER NOT NULL REFERENCES funds (id))",
        )
        .unwrap();
    db.connection()
        .execute("INSERT INTO test_postings (fund_id) VALUES (?1)", [id])
        .unwrap();
}

#[test]
fn the_template_loads_seven_funds_once_with_one_entry_each() {
    let mut s = setup();
    let before = audits(&s.db);
    assert_eq!(
        load_fund_template(&mut s.db, &s.treasurer, now()).unwrap(),
        7
    );
    let funds = list_funds(s.db.connection()).unwrap();
    let codes: Vec<&str> = funds.iter().map(|f| f.code.as_str()).collect();
    assert_eq!(codes, ["GF", "DF", "SK", "BDRRMF", "GAD", "SCPWD", "BCPC"]);
    for (stored, template) in funds.iter().zip(FUND_TEMPLATE.iter()) {
        assert_eq!(stored.name, template.name);
        assert_eq!(stored.set_aside_bp, template.set_aside_bp);
        assert!(stored.is_active && !stored.is_used);
    }
    assert_eq!(audits(&s.db), before + 7);
    let (action, user, _, before_json, after) = last_entry(&s.db);
    assert_eq!(action, "funds.create");
    assert_eq!(user, s.treasurer.user_id);
    assert_eq!(before_json, None);
    let after: serde_json::Value = serde_json::from_str(&after).unwrap();
    assert_eq!(after["code"], "BCPC");
    assert_eq!(after["set_aside_bp"], 100);

    // A second run adds nothing and writes nothing.
    let entries = audits(&s.db);
    assert_eq!(
        load_fund_template(&mut s.db, &s.treasurer, now()).unwrap(),
        0
    );
    assert_eq!(audits(&s.db), entries);
    assert_eq!(count(&s.db, "SELECT count(*) FROM funds"), 7);
    assert!(s.db.verify_audit_chain().unwrap().status().is_intact());
}

#[test]
fn loading_the_template_never_changes_an_existing_fund() {
    let mut s = setup();
    create_fund(
        &mut s.db,
        &s.treasurer,
        &fund("DF", "Our Development Fund", "25"),
        now(),
    )
    .unwrap();
    assert_eq!(
        load_fund_template(&mut s.db, &s.treasurer, now()).unwrap(),
        6
    );
    let df = list_funds(s.db.connection())
        .unwrap()
        .into_iter()
        .find(|f| f.code == "DF")
        .unwrap();
    assert_eq!(df.name, "Our Development Fund");
    assert_eq!(df.set_aside_bp, 2_500);
    // An edited template fund is not overwritten either.
    let sk = id_of(&s.db, "SK");
    update_fund(
        &mut s.db,
        &s.treasurer,
        sk,
        &fund("SK", "SK Fund", "12"),
        now(),
    )
    .unwrap();
    assert_eq!(
        load_fund_template(&mut s.db, &s.treasurer, now()).unwrap(),
        0
    );
    let sk = list_funds(s.db.connection())
        .unwrap()
        .into_iter()
        .find(|f| f.code == "SK")
        .unwrap();
    assert_eq!((sk.name.as_str(), sk.set_aside_bp), ("SK Fund", 1_200));
}

#[test]
fn any_percentage_from_0_to_100_is_accepted_with_no_minimum() {
    let mut s = setup();
    load_fund_template(&mut s.db, &s.treasurer, now()).unwrap();
    let df = id_of(&s.db, "DF");
    // Below the manual's 20% minimum: accepted, nothing is enforced.
    update_fund(
        &mut s.db,
        &s.treasurer,
        df,
        &fund("DF", "20% Development Fund", "5"),
        now(),
    )
    .unwrap();
    for (text, basis_points) in [("0", 0), ("100", 10_000), ("12.5", 1_250)] {
        update_fund(
            &mut s.db,
            &s.treasurer,
            df,
            &fund("DF", "Development Fund", text),
            now(),
        )
        .unwrap();
        let stored: u32 =
            s.db.connection()
                .query_row("SELECT set_aside_bp FROM funds WHERE id = ?1", [df], |r| {
                    r.get(0)
                })
                .unwrap();
        assert_eq!(stored, basis_points);
    }
    assert!(matches!(
        update_fund(
            &mut s.db,
            &s.treasurer,
            df,
            &fund("DF", "x", "100.5"),
            now()
        ),
        Err(StorageError::Rule(CoreError::InvalidField {
            field: "set-aside percentage",
            ..
        }))
    ));
}

#[test]
fn an_update_audits_only_the_changed_fields_and_no_change_writes_nothing() {
    let mut s = setup();
    let id = create_fund(
        &mut s.db,
        &s.treasurer,
        &fund("tf", "Trust Fund", "0"),
        now(),
    )
    .unwrap();
    assert_eq!(list_funds(s.db.connection()).unwrap()[0].code, "TF");
    let entries = audits(&s.db);
    assert!(
        !update_fund(
            &mut s.db,
            &s.treasurer,
            id,
            &fund("TF", " Trust Fund ", "0.00"),
            now()
        )
        .unwrap()
    );
    assert_eq!(audits(&s.db), entries);

    assert!(
        update_fund(
            &mut s.db,
            &s.treasurer,
            id,
            &fund("TF", "Trust Fund", "7.5"),
            now()
        )
        .unwrap()
    );
    let (action, user, entity, before, after) = last_entry(&s.db);
    assert_eq!(action, "funds.update");
    assert_eq!(user, s.treasurer.user_id);
    assert_eq!(entity, id.to_string());
    assert_eq!(before.unwrap(), r#"{"set_aside_bp":0}"#);
    assert_eq!(after, r#"{"set_aside_bp":750}"#);
}

#[test]
fn duplicate_codes_are_refused_and_change_nothing() {
    let mut s = setup();
    load_fund_template(&mut s.db, &s.treasurer, now()).unwrap();
    let entries = audits(&s.db);
    let error =
        create_fund(&mut s.db, &s.treasurer, &fund("gf", "Another", "0"), now()).unwrap_err();
    assert_eq!(
        error.to_string(),
        "The fund code GF is already used. Nothing was changed."
    );
    let sk = id_of(&s.db, "SK");
    assert!(matches!(
        update_fund(
            &mut s.db,
            &s.treasurer,
            sk,
            &fund("DF", "Sangguniang Kabataan", "10"),
            now()
        ),
        Err(StorageError::CodeTaken { .. })
    ));
    assert_eq!(audits(&s.db), entries);
    assert_eq!(count(&s.db, "SELECT count(*) FROM funds"), 7);
}

#[test]
fn an_unused_fund_can_be_recoded_but_a_used_fund_cannot() {
    let mut s = setup();
    load_fund_template(&mut s.db, &s.treasurer, now()).unwrap();
    let gad = id_of(&s.db, "GAD");
    update_fund(
        &mut s.db,
        &s.treasurer,
        gad,
        &fund("GAD-2", "Gender and Development", "5"),
        now(),
    )
    .unwrap();
    let (_, _, _, before, after) = last_entry(&s.db);
    assert_eq!(before.unwrap(), r#"{"code":"GAD"}"#);
    assert_eq!(after, r#"{"code":"GAD-2"}"#);

    let df = id_of(&s.db, "DF");
    use_fund(&s.db, df);
    assert!(list_funds(s.db.connection()).unwrap()[1].is_used);
    let entries = audits(&s.db);
    let error = update_fund(
        &mut s.db,
        &s.treasurer,
        df,
        &fund("DF2", "20% Development Fund", "20"),
        now(),
    )
    .unwrap_err();
    assert!(matches!(
        error,
        StorageError::CodeLocked { what: "fund", .. }
    ));
    assert!(error.to_string().contains("Nothing was changed"));
    assert_eq!(audits(&s.db), entries);
    // The name and the percentage of a used fund can still be edited.
    update_fund(
        &mut s.db,
        &s.treasurer,
        df,
        &fund("DF", "Development Fund", "25"),
        now(),
    )
    .unwrap();
    assert_eq!(audits(&s.db), entries + 1);
}

#[test]
fn funds_are_deactivated_and_reactivated_never_deleted() {
    let mut s = setup();
    load_fund_template(&mut s.db, &s.treasurer, now()).unwrap();
    let bcpc = id_of(&s.db, "BCPC");
    use_fund(&s.db, bcpc);
    assert!(set_fund_active(&mut s.db, &s.treasurer, bcpc, false, now()).unwrap());
    let (action, _, _, before, after) = last_entry(&s.db);
    assert_eq!(action, "funds.deactivate");
    assert_eq!(
        (before.unwrap().as_str(), after.as_str()),
        (r#"{"is_active":1}"#, r#"{"is_active":0}"#)
    );
    // Deactivating twice changes nothing.
    let entries = audits(&s.db);
    assert!(!set_fund_active(&mut s.db, &s.treasurer, bcpc, false, now()).unwrap());
    assert_eq!(audits(&s.db), entries);
    assert!(set_fund_active(&mut s.db, &s.treasurer, bcpc, true, now()).unwrap());
    assert_eq!(last_entry(&s.db).0, "funds.reactivate");
    assert_eq!(count(&s.db, "SELECT count(*) FROM funds"), 7);
    // The used fund still exists, and the record that refers to it is
    // intact.
    assert_eq!(count(&s.db, "SELECT count(*) FROM test_postings"), 1);
    assert!(matches!(
        set_fund_active(&mut s.db, &s.treasurer, 9_999, false, now()),
        Err(StorageError::RecordNotFound { what: "fund" })
    ));
    assert!(s.db.verify_audit_chain().unwrap().status().is_intact());
}

#[test]
fn invalid_fields_are_refused_with_a_plain_message() {
    let mut s = setup();
    for (details, field) in [
        (fund("", "Name", "0"), "fund code"),
        (fund("G F", "Name", "0"), "fund code"),
        (fund("GF", "", "0"), "fund name"),
        (fund("GF", "Name", "-1"), "set-aside percentage"),
    ] {
        let error = create_fund(&mut s.db, &s.treasurer, &details, now()).unwrap_err();
        assert!(
            matches!(&error, StorageError::Rule(CoreError::InvalidField { field: f, .. }) if *f == field),
            "{error}"
        );
        assert!(
            error.to_string().ends_with("Nothing was changed."),
            "{error}"
        );
    }
    assert_eq!(count(&s.db, "SELECT count(*) FROM funds"), 0);
}

#[test]
fn only_the_treasurer_role_may_change_funds() {
    let mut s = setup();
    for role in [Role::Administrator, Role::Encoder, Role::Viewer] {
        let actor = Actor {
            user_id: s.admin.user_id,
            role,
        };
        assert!(matches!(
            load_fund_template(&mut s.db, &actor, now()),
            Err(StorageError::PermissionDenied)
        ));
        assert!(matches!(
            create_fund(&mut s.db, &actor, &fund("GF", "General Fund", "0"), now()),
            Err(StorageError::PermissionDenied)
        ));
        assert!(matches!(
            update_fund(
                &mut s.db,
                &actor,
                1,
                &fund("GF", "General Fund", "0"),
                now()
            ),
            Err(StorageError::PermissionDenied)
        ));
        assert!(matches!(
            set_fund_active(&mut s.db, &actor, 1, false, now()),
            Err(StorageError::PermissionDenied)
        ));
    }
    assert_eq!(count(&s.db, "SELECT count(*) FROM funds"), 0);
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
        load_fund_template(&mut s.db, &s.treasurer, now()),
        Err(StorageError::AuditChainBroken)
    ));
    assert!(matches!(
        create_fund(
            &mut s.db,
            &s.treasurer,
            &fund("GF", "General Fund", "0"),
            now()
        ),
        Err(StorageError::AuditChainBroken)
    ));
    assert_eq!(count(&s.db, "SELECT count(*) FROM funds"), 0);
}
