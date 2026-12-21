//! First-run setup (M1-14, decision 0014): the only write without a
//! signed-in user. It saves the barangay profile and creates the first
//! Administrator in one audited transaction, and is refused once any
//! Administrator exists. Synthetic data, temporary folders, in-memory key.

#![allow(clippy::unwrap_used, clippy::panic)]

use tempfile::TempDir;
use treasurer_core::auth::{CredentialHasher, HashCost, Moment};
use treasurer_core::{BarangayDetails, Edition, Entitlements, Role};
use treasurer_storage::commands::{
    self, CommandErrorKind, CompleteSetupRequest, CreateUserRequest, Secret,
};
use treasurer_storage::setup::{FirstRunSetup, complete_first_run_setup, setup_needed};
use treasurer_storage::users::create_first_administrator;
use treasurer_storage::{
    Authenticator, CommandContext, DATABASE_FILE_NAME, Database, MemoryKeyProvider, Migrator,
    SAFETY_COPY_FOLDER, StorageError,
};

const HASHER: CredentialHasher = CredentialHasher::with_cost(HashCost::FAST_FOR_TESTS);
const PASSWORD: &str = "synthetic-setup-pass";

fn new_database() -> (TempDir, Database) {
    let dir = TempDir::new().unwrap();
    let keys = MemoryKeyProvider::new();
    let mut db = Database::open_or_create(&dir.path().join(DATABASE_FILE_NAME), &keys)
        .unwrap()
        .database;
    Migrator::shipped()
        .run(&mut db, &dir.path().join(SAFETY_COPY_FOLDER))
        .unwrap();
    db.verify_audit_chain().unwrap();
    (dir, db)
}

fn barangay() -> BarangayDetails {
    BarangayDetails {
        barangay_name: "Barangay Synthetic".into(),
        municipality: "Sample City".into(),
        province: "Sample Province".into(),
        region: "Sample Region".into(),
        address: String::new(),
        contact: String::new(),
    }
}

fn setup<'a>(
    barangay: &'a BarangayDetails,
    username: &'a str,
    password: &'a str,
) -> FirstRunSetup<'a> {
    FirstRunSetup {
        barangay,
        username,
        full_name: "Ana Synthetic",
        password,
    }
}

fn count(db: &Database, sql: &str) -> i64 {
    db.connection().query_row(sql, [], |r| r.get(0)).unwrap()
}

/// Rows in every table the setup writes.
fn written(db: &Database) -> (i64, i64, i64) {
    (
        count(db, "SELECT count(*) FROM users"),
        count(db, "SELECT count(*) FROM barangay_profile"),
        count(db, "SELECT count(*) FROM audit_log"),
    )
}

fn audit_text(db: &Database) -> String {
    db.connection()
        .query_row(
            "SELECT group_concat(action || ' ' || coalesce(before_json, '') || \
             coalesce(after_json, ''), '\n') FROM audit_log",
            [],
            |r| r.get(0),
        )
        .unwrap()
}

#[test]
fn setup_saves_the_profile_and_the_first_administrator_in_one_audited_write() {
    let (_dir, mut db) = new_database();
    assert!(setup_needed(db.connection()).unwrap());
    let audit_before = count(&db, "SELECT count(*) FROM audit_log");
    let details = barangay();
    let created = complete_first_run_setup(
        &mut db,
        &HASHER,
        &setup(&details, " admin ", PASSWORD),
        chrono::Utc::now(),
    )
    .unwrap();
    assert_eq!(created.user.username, "admin");
    assert_eq!(created.user.role, Role::Administrator);
    assert!(
        !created.user.must_change_password,
        "they chose the password"
    );
    let code = created.recovery_code.unwrap();
    assert!(!setup_needed(db.connection()).unwrap());

    let actions: Vec<(String, Option<i64>)> = db
        .connection()
        .prepare("SELECT action, user_id FROM audit_log WHERE id > ?1 ORDER BY id")
        .unwrap()
        .query_map([audit_before], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(
        actions,
        [
            ("users.create".to_owned(), None),
            ("auth.recovery_issued".to_owned(), None),
            ("barangay_profile.create".to_owned(), None),
        ]
    );
    let name: String = db
        .connection()
        .query_row("SELECT barangay_name FROM barangay_profile", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(name, "Barangay Synthetic");

    // Only hashes are stored, and no secret is audited.
    let (password_hash, code_hash): (String, String) = db
        .connection()
        .query_row(
            "SELECT password_hash, recovery_code_hash FROM users",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(HASHER.verify(PASSWORD, &password_hash), Ok(true));
    assert_eq!(HASHER.verify(code.as_str(), &code_hash), Ok(true));
    let audit = audit_text(&db);
    assert!(!audit.contains(PASSWORD));
    assert!(!audit.contains(code.as_str()));
    assert!(!audit.contains(&*code.for_printing()));
    assert!(!audit.contains("$argon2"));
    assert!(db.verify_audit_chain().unwrap().status().is_intact());
}

#[test]
fn a_second_setup_is_refused_and_writes_nothing() {
    let (_dir, mut db) = new_database();
    let details = barangay();
    complete_first_run_setup(
        &mut db,
        &HASHER,
        &setup(&details, "admin", PASSWORD),
        chrono::Utc::now(),
    )
    .unwrap();
    let before = written(&db);
    let error = complete_first_run_setup(
        &mut db,
        &HASHER,
        &setup(&details, "intruder", PASSWORD),
        chrono::Utc::now(),
    )
    .unwrap_err();
    assert!(matches!(error, StorageError::SetupAlreadyDone), "{error:?}");
    assert_eq!(written(&db), before);
}

#[test]
fn setup_is_refused_while_any_administrator_exists_even_a_deactivated_one() {
    let (_dir, mut db) = new_database();
    create_first_administrator(&mut db, &HASHER, "admin", "Ana Admin", PASSWORD).unwrap();
    // Test data only: the only Administrator, deactivated outside the app.
    db.connection()
        .execute("UPDATE users SET is_active = 0", [])
        .unwrap();
    assert!(!setup_needed(db.connection()).unwrap());
    let before = written(&db);
    let details = barangay();
    let error = complete_first_run_setup(
        &mut db,
        &HASHER,
        &setup(&details, "intruder", PASSWORD),
        chrono::Utc::now(),
    )
    .unwrap_err();
    assert!(matches!(error, StorageError::SetupAlreadyDone), "{error:?}");
    assert_eq!(written(&db), before);
}

#[test]
fn nothing_is_saved_when_any_step_fails() {
    let (_dir, mut db) = new_database();
    let before = written(&db);
    let good = barangay();
    let mut no_name = barangay();
    no_name.barangay_name = "  ".into();
    for (details, username, password) in [
        (&no_name, "admin", PASSWORD),
        (&good, "two words", PASSWORD),
        (&good, "admin", "short"),
    ] {
        let error = complete_first_run_setup(
            &mut db,
            &HASHER,
            &setup(details, username, password),
            chrono::Utc::now(),
        )
        .unwrap_err();
        assert!(
            matches!(
                error,
                StorageError::Rule(_) | StorageError::InvalidUserDetails { .. }
            ),
            "{error:?}"
        );
        assert_eq!(written(&db), before, "{username}");
    }

    // A failure inside the transaction rolls back the account too: a profile
    // saved outside the app (test data only) makes the write refuse after
    // the checks.
    db.connection()
        .execute(
            "INSERT INTO barangay_profile (id, barangay_name, municipality, province, region, \
             address, contact, created_at, updated_at) VALUES (1, 'X', 'X', 'X', 'X', '', '', \
             '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')",
            [],
        )
        .unwrap();
    let before = written(&db);
    let error = complete_first_run_setup(
        &mut db,
        &HASHER,
        &setup(&good, "admin", PASSWORD),
        chrono::Utc::now(),
    )
    .unwrap_err();
    assert!(matches!(error, StorageError::SetupAlreadyDone), "{error:?}");
    assert_eq!(written(&db), before);
    assert!(setup_needed(db.connection()).unwrap());
}

fn request(username: &str) -> CompleteSetupRequest {
    CompleteSetupRequest {
        barangay_name: "Barangay Synthetic".into(),
        municipality: "Sample City".into(),
        province: "Sample Province".into(),
        region: "Sample Region".into(),
        address: String::new(),
        contact: String::new(),
        username: username.into(),
        full_name: "Ana Synthetic".into(),
        password: Secret::new(PASSWORD),
    }
}

#[test]
fn the_setup_command_signs_in_the_administrator_who_then_adds_the_treasurer() {
    let (_dir, db) = new_database();
    let mut context = CommandContext::new(
        Some(db),
        Authenticator::new(HASHER),
        Entitlements::for_edition(Edition::Standard),
    );
    let now = Moment::now();
    let response = commands::complete_first_run_setup(&mut context, request("admin"), now).unwrap();
    assert_eq!(response.session.user.role, "administrator");
    assert!(!response.session.must_change_password);
    assert_eq!(
        response.session.barangay_name.as_deref(),
        Some("Barangay Synthetic")
    );
    assert_eq!(response.recovery_code.len(), 23);
    assert!(!format!("{response:?}").contains(&response.recovery_code));
    commands::get_session(&mut context, now).unwrap();

    // The Treasurer is created through the normal guarded command, with a
    // temporary password to change at the first login.
    let created = commands::create_user(
        &mut context,
        CreateUserRequest {
            username: "treasurer".into(),
            full_name: "Tomas Synthetic".into(),
            role: "treasurer".into(),
        },
        now,
    )
    .unwrap();
    let treasurer = created
        .users
        .users
        .iter()
        .find(|user| user.username == "treasurer")
        .unwrap();
    assert_eq!(treasurer.status, "Must change password");

    // Calling setup again, as a bypassed or replayed UI would, is refused.
    let db = context.database_mut().unwrap();
    let before = written(db);
    let error =
        commands::complete_first_run_setup(&mut context, request("intruder"), now).unwrap_err();
    assert_eq!(error.kind, CommandErrorKind::Failed);
    assert!(
        error.message.contains("already set up"),
        "{}",
        error.message
    );
    assert_eq!(written(context.database_mut().unwrap()), before);
}

#[test]
fn setup_is_refused_in_a_read_only_database() {
    let (_dir, mut db) = new_database();
    // Test data only: a chain head with no entries, as if entries were
    // deleted outside the app.
    db.connection()
        .execute(
            "INSERT OR REPLACE INTO settings (key, value, updated_at) \
             VALUES ('audit.chain_head', '1:0000', '2026-01-01T00:00:00Z')",
            [],
        )
        .unwrap();
    assert!(!db.verify_audit_chain().unwrap().status().is_intact());
    let mut context = CommandContext::new(
        Some(db),
        Authenticator::new(HASHER),
        Entitlements::for_edition(Edition::Standard),
    );
    let error = commands::complete_first_run_setup(&mut context, request("admin"), Moment::now())
        .unwrap_err();
    assert_eq!(error.kind, CommandErrorKind::ReadOnly);
    let db = context.database_mut().unwrap();
    assert_eq!(count(db, "SELECT count(*) FROM users"), 0);
    assert_eq!(count(db, "SELECT count(*) FROM barangay_profile"), 0);
}
