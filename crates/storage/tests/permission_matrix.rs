//! Every permission called as every role, against the approved matrix (M1-06).
//!
//! The expected matrix below is typed out independently of the code, from
//! the planning document (section 6) with the Administrator / Treasurer
//! separation approved on 2026-12-12. If the code and this table disagree,
//! the test fails. Also checks that the stored copy in `role_permissions`
//! (migration 0002) equals the compiled matrix.

#![allow(clippy::unwrap_used, clippy::panic)]

use tempfile::TempDir;
use treasurer_core::{Permission, PermissionGroup, Role};
use treasurer_storage::{
    DATABASE_FILE_NAME, Database, MemoryKeyProvider, Migrator, RoleMatrixDifference,
    SAFETY_COPY_FOLDER, role_matrix_differences,
};

/// Permission key, then the roles that hold it: A Administrator,
/// T Treasurer, E Encoder, V Viewer.
const EXPECTED: [(&str, &str); 25] = [
    // Dashboard and reports
    ("dashboard.view", "ATEV"),
    ("reports.view", "ATEV"),
    // Encode ORs, deposits, DVs, checks
    ("collections.post", "TE"),
    ("deposits.post", "TE"),
    ("disbursements.post", "TE"),
    ("checks.post", "TE"),
    // Cancel or reverse posted entries
    ("transactions.cancel", "T"),
    ("transactions.reverse", "T"),
    // Bank reconciliation
    ("bank.reconcile", "T"),
    // Budget set-up and adjustments
    ("budget.manage", "T"),
    // Inventory, property, suppliers
    ("inventory.manage", "TE"),
    ("property.manage", "TE"),
    ("suppliers.manage", "TE"),
    // Funds, chart of accounts, fiscal years and periods (revision 2)
    ("funds.manage", "T"),
    ("accounts.manage", "T"),
    ("fiscal_years.manage", "T"),
    // Close or reopen a month
    ("periods.close", "T"),
    ("periods.reopen", "A"),
    // Excel export
    ("exports.excel", "ATEV"),
    // Users, settings, license, restore
    ("users.manage", "A"),
    ("settings.manage", "A"),
    ("license.manage", "A"),
    ("backup.restore", "A"),
    // Backup now
    ("backup.create", "ATE"),
    // View audit log
    ("audit.view", "AT"),
];

fn letter(role: Role) -> char {
    match role {
        Role::Administrator => 'A',
        Role::Treasurer => 'T',
        Role::Encoder => 'E',
        Role::Viewer => 'V',
    }
}

#[test]
fn every_permission_as_every_role_matches_the_matrix() {
    assert_eq!(Permission::ALL.len(), EXPECTED.len(), "every key is listed");
    for (key, holders) in EXPECTED {
        let permission =
            Permission::from_key(key).unwrap_or_else(|| panic!("unknown permission {key}"));
        for role in Role::ALL {
            assert_eq!(
                role.allows(permission),
                holders.contains(letter(role)),
                "{} / {key}",
                role.key()
            );
        }
    }
}

#[test]
fn the_administrator_cannot_post_or_manage_financial_data() {
    for permission in Permission::ALL {
        if permission.group() == PermissionGroup::FinancialManagement
            && permission != Permission::PeriodsReopen
        {
            assert!(!Role::Administrator.allows(permission), "{permission}");
        }
    }
    for key in [
        "collections.post",
        "deposits.post",
        "disbursements.post",
        "checks.post",
        "transactions.cancel",
        "transactions.reverse",
        "funds.manage",
        "accounts.manage",
        "fiscal_years.manage",
        "periods.close",
    ] {
        let permission = Permission::from_key(key).unwrap();
        assert!(!Role::Administrator.allows(permission), "{key}");
    }
    // The one approved exception.
    assert!(Role::Administrator.allows(Permission::PeriodsReopen));
}

#[test]
fn the_treasurer_has_no_system_administration() {
    for key in [
        "users.manage",
        "settings.manage",
        "license.manage",
        "backup.restore",
    ] {
        let permission = Permission::from_key(key).unwrap();
        assert_eq!(permission.group(), PermissionGroup::SystemAdministration);
        assert!(!Role::Treasurer.allows(permission), "{key}");
    }
}

#[test]
fn the_treasurer_holds_every_encoder_permission() {
    for permission in Permission::ALL {
        if Role::Encoder.allows(permission) {
            assert!(Role::Treasurer.allows(permission), "{permission}");
        }
    }
}

#[test]
fn the_viewer_only_looks() {
    let viewer: Vec<&str> = Role::Viewer.permissions().iter().map(|p| p.key()).collect();
    assert_eq!(viewer, ["dashboard.view", "reports.view", "exports.excel"]);
}

struct Setup {
    _dir: TempDir,
    database: Database,
}

fn migrated() -> Setup {
    let dir = TempDir::new().unwrap();
    let keys = MemoryKeyProvider::new();
    let mut database = Database::open_or_create(&dir.path().join(DATABASE_FILE_NAME), &keys)
        .unwrap()
        .database;
    Migrator::shipped()
        .run(&mut database, &dir.path().join(SAFETY_COPY_FOLDER))
        .unwrap();
    Setup {
        _dir: dir,
        database,
    }
}

#[test]
fn the_stored_matrix_equals_the_compiled_matrix() {
    let s = migrated();
    assert_eq!(
        role_matrix_differences(s.database.connection()).unwrap(),
        []
    );
    let rows: i64 = s
        .database
        .connection()
        .query_row("SELECT count(*) FROM role_permissions", [], |r| r.get(0))
        .unwrap();
    let expected: usize = EXPECTED.iter().map(|(_, roles)| roles.len()).sum();
    assert_eq!(rows, i64::try_from(expected).unwrap());
}

#[test]
fn an_edited_stored_matrix_is_noticed_and_grants_nothing() {
    let s = migrated();
    let c = s.database.connection();
    c.execute(
        "INSERT INTO role_permissions (role_id, permission_key)
         SELECT id, 'collections.post' FROM roles WHERE key = 'administrator'",
        [],
    )
    .unwrap();
    c.execute(
        "DELETE FROM role_permissions WHERE permission_key = 'funds.manage'",
        [],
    )
    .unwrap();
    let differences = role_matrix_differences(c).unwrap();
    assert_eq!(
        differences,
        [
            RoleMatrixDifference::Extra {
                role: "administrator".into(),
                permission: "collections.post".into(),
            },
            RoleMatrixDifference::Missing {
                role: Role::Treasurer,
                permission: Permission::FundsManage,
            },
        ]
    );
    // Decisions use the compiled matrix, so the edit has no effect.
    assert!(!Role::Administrator.allows(Permission::CollectionsPost));
    assert!(Role::Treasurer.allows(Permission::FundsManage));
}
