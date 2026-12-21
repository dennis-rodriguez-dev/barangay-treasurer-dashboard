//! Fiscal years and their 12 open accounting periods (M1-10, decision
//! 0010). Synthetic data, temporary folders, in-memory key.

#![allow(clippy::unwrap_used)]

use chrono::{DateTime, Utc};
use tempfile::TempDir;
use treasurer_core::auth::{CredentialHasher, HashCost};
use treasurer_core::{CoreError, Role};
use treasurer_storage::fiscal_years::{create_fiscal_year, list_fiscal_years};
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

/// 19 December 2026, 10:00 in Manila.
fn now() -> DateTime<Utc> {
    "2026-12-19T02:00:00Z".parse().unwrap()
}

fn count(db: &Database, sql: &str) -> i64 {
    db.connection().query_row(sql, [], |r| r.get(0)).unwrap()
}

#[test]
fn a_new_year_has_12_open_monthly_periods_and_one_audit_entry() {
    let mut s = setup();
    let before = count(&s.db, "SELECT count(*) FROM audit_log");
    let year = create_fiscal_year(&mut s.db, &s.treasurer, 2027, now()).unwrap();
    assert_eq!(year.year, 2027);
    assert_eq!(year.start_date, "2027-01-01");
    assert_eq!(year.end_date, "2027-12-31");
    assert_eq!(year.status, "open");
    assert_eq!(year.periods.len(), 12);
    assert!(year.periods.iter().all(|p| p.status == "open"));
    assert_eq!(year.periods[1].end_date, "2027-02-28");
    assert_eq!(year.periods[11].start_date, "2027-12-01");
    for (index, period) in year.periods.iter().enumerate() {
        assert_eq!(period.month as usize, index + 1);
    }

    assert_eq!(count(&s.db, "SELECT count(*) FROM audit_log"), before + 1);
    let (action, user, entity, after): (String, i64, String, String) =
        s.db.connection()
            .query_row(
                "SELECT action, user_id, entity_type, after_json FROM audit_log \
             ORDER BY id DESC LIMIT 1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .unwrap();
    assert_eq!(action, "fiscal_years.create");
    assert_eq!(user, s.treasurer.user_id);
    assert_eq!(entity, "fiscal_year");
    let after: serde_json::Value = serde_json::from_str(&after).unwrap();
    assert_eq!(after["year"], 2027);
    assert_eq!(after["periods"].as_array().unwrap().len(), 12);
    assert_eq!(after["periods"][0]["start_date"], "2027-01-01");
    assert_eq!(after["periods"][11]["end_date"], "2027-12-31");
    assert!(s.db.verify_audit_chain().unwrap().status().is_intact());
}

#[test]
fn leap_years_get_29_february() {
    let mut s = setup();
    let year = create_fiscal_year(&mut s.db, &s.treasurer, 2024, now()).unwrap();
    assert_eq!(year.periods[1].end_date, "2024-02-29");
}

#[test]
fn years_are_listed_newest_first_with_their_periods() {
    let mut s = setup();
    for year in [2026, 2027, 2025] {
        create_fiscal_year(&mut s.db, &s.treasurer, year, now()).unwrap();
    }
    let years = list_fiscal_years(s.db.connection()).unwrap();
    let order: Vec<i32> = years.iter().map(|y| y.year).collect();
    assert_eq!(order, [2027, 2026, 2025]);
    assert!(years.iter().all(|y| y.periods.len() == 12));
}

#[test]
fn a_duplicate_year_is_refused_and_changes_nothing() {
    let mut s = setup();
    create_fiscal_year(&mut s.db, &s.treasurer, 2026, now()).unwrap();
    let entries = count(&s.db, "SELECT count(*) FROM audit_log");
    let error = create_fiscal_year(&mut s.db, &s.treasurer, 2026, now()).unwrap_err();
    assert!(matches!(
        error,
        StorageError::FiscalYearExists { year: 2026 }
    ));
    assert_eq!(
        error.to_string(),
        "Fiscal year 2026 already exists. Nothing was changed."
    );
    assert_eq!(count(&s.db, "SELECT count(*) FROM fiscal_years"), 1);
    assert_eq!(count(&s.db, "SELECT count(*) FROM accounting_periods"), 12);
    assert_eq!(count(&s.db, "SELECT count(*) FROM audit_log"), entries);
}

#[test]
fn only_years_from_2000_to_next_year_can_be_created() {
    let mut s = setup();
    create_fiscal_year(&mut s.db, &s.treasurer, 2000, now()).unwrap();
    // On 19 December 2026 in Manila, next year is 2027.
    create_fiscal_year(&mut s.db, &s.treasurer, 2027, now()).unwrap();
    for bad in [1999, 2028, 3000] {
        assert!(
            matches!(
                create_fiscal_year(&mut s.db, &s.treasurer, bad, now()),
                Err(StorageError::Rule(CoreError::InvalidFiscalYear {
                    first: 2000,
                    last: 2027
                }))
            ),
            "{bad}"
        );
    }
    // 31 December 2026, 16:30 UTC is already 1 January 2027 in Manila.
    let new_year: DateTime<Utc> = "2026-12-31T16:30:00Z".parse().unwrap();
    create_fiscal_year(&mut s.db, &s.treasurer, 2028, new_year).unwrap();
    assert_eq!(count(&s.db, "SELECT count(*) FROM fiscal_years"), 3);
}

#[test]
fn only_the_treasurer_role_may_create_a_year() {
    let mut s = setup();
    for role in [Role::Administrator, Role::Encoder, Role::Viewer] {
        let actor = Actor {
            user_id: s.admin.user_id,
            role,
        };
        assert!(
            matches!(
                create_fiscal_year(&mut s.db, &actor, 2026, now()),
                Err(StorageError::PermissionDenied)
            ),
            "{role:?}"
        );
    }
    assert_eq!(count(&s.db, "SELECT count(*) FROM fiscal_years"), 0);
}

#[test]
fn nothing_is_created_while_the_audit_log_is_broken() {
    let mut s = setup();
    s.db.connection()
        .execute(
            "UPDATE settings SET value = '1:0000' WHERE key = 'audit.chain_head'",
            [],
        )
        .unwrap();
    assert!(!s.db.verify_audit_chain().unwrap().status().is_intact());
    assert!(matches!(
        create_fiscal_year(&mut s.db, &s.treasurer, 2026, now()),
        Err(StorageError::AuditChainBroken)
    ));
    assert_eq!(count(&s.db, "SELECT count(*) FROM fiscal_years"), 0);
    assert_eq!(count(&s.db, "SELECT count(*) FROM accounting_periods"), 0);
}
