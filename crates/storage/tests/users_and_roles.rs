//! User accounts and the role rules (M1-06): the first Administrator, the
//! last active Administrator, permission checks in the services, and audit
//! entries without secrets. Synthetic data, temporary folders, in-memory key.

#![allow(clippy::unwrap_used)]

use tempfile::TempDir;
use treasurer_core::Role;
use treasurer_core::auth::{CredentialHasher, HashCost, Moment};
use treasurer_storage::users::{
    self, active_administrators, change_role, create_first_administrator, create_user, deactivate,
    get_user,
};
use treasurer_storage::{
    Actor, Authenticator, DATABASE_FILE_NAME, Database, MemoryKeyProvider, Migrator, NewUser,
    SAFETY_COPY_FOLDER, StorageError,
};

const HASHER: CredentialHasher = CredentialHasher::with_cost(HashCost::FAST_FOR_TESTS);
const PASSWORD: &str = "synthetic-pass-1";

struct Setup {
    _dir: TempDir,
    db: Database,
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
    Setup { _dir: dir, db }
}

fn with_admin() -> (Setup, Actor) {
    let mut s = setup();
    let created =
        create_first_administrator(&mut s.db, &HASHER, "admin", "Ana Admin", PASSWORD).unwrap();
    let actor = Actor {
        user_id: created.user.id,
        role: Role::Administrator,
    };
    (s, actor)
}

fn new_user(username: &'static str, role: Role) -> NewUser<'static> {
    NewUser {
        username,
        full_name: "Synthetic Person",
        role,
        password: PASSWORD,
    }
}

fn audit_actions(db: &Database) -> Vec<String> {
    let mut st = db
        .connection()
        .prepare("SELECT action FROM audit_log ORDER BY id")
        .unwrap();
    st.query_map([], |r| r.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

fn audit_values(db: &Database) -> String {
    let mut st = db
        .connection()
        .prepare(
            "SELECT coalesce(before_json, '') || ' ' || coalesce(after_json, '') FROM audit_log",
        )
        .unwrap();
    let rows: Vec<String> = st
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    rows.join("\n")
}

fn count(db: &Database, sql: &str) -> i64 {
    db.connection().query_row(sql, [], |r| r.get(0)).unwrap()
}

#[test]
fn the_first_administrator_gets_a_recovery_code_and_is_audited_as_a_system_event() {
    let mut s = setup();
    let created =
        create_first_administrator(&mut s.db, &HASHER, " admin ", "Ana Admin", PASSWORD).unwrap();
    assert_eq!(created.user.username, "admin", "trimmed");
    assert_eq!(created.user.role, Role::Administrator);
    assert!(created.user.is_active);
    assert!(!created.user.must_change_password);
    let code = created.recovery_code.unwrap();

    assert_eq!(
        audit_actions(&s.db),
        ["users.create", "auth.recovery_issued"]
    );
    let (user_id, after): (Option<i64>, String) =
        s.db.connection()
            .query_row(
                "SELECT user_id, after_json FROM audit_log WHERE id = 1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
    assert_eq!(user_id, None, "no one was signed in during setup");
    assert_eq!(
        after,
        r#"{"username":"admin","full_name":"Ana Admin","role":"administrator","active":true,"change_required_at_login":false,"recovery_set":true}"#
    );
    let values = audit_values(&s.db);
    assert!(!values.contains("$argon2"));
    assert!(!values.contains(PASSWORD));
    assert!(!values.contains(code.as_str()));

    // Only hashes are stored.
    let (password_hash, code_hash): (String, String) =
        s.db.connection()
            .query_row(
                "SELECT password_hash, recovery_code_hash FROM users",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
    assert!(password_hash.starts_with("$argon2id$"));
    assert!(code_hash.starts_with("$argon2id$"));
    assert_eq!(HASHER.verify(code.as_str(), &code_hash), Ok(true));
}

#[test]
fn a_second_first_administrator_is_refused() {
    let (mut s, _) = with_admin();
    let error =
        create_first_administrator(&mut s.db, &HASHER, "admin2", "Other", PASSWORD).unwrap_err();
    assert!(
        matches!(error, StorageError::AdministratorExists),
        "{error:?}"
    );
    assert_eq!(count(&s.db, "SELECT count(*) FROM users"), 1);
}

#[test]
fn an_administrator_creates_accounts_that_must_change_their_password() {
    let (mut s, admin) = with_admin();
    let created = create_user(
        &mut s.db,
        &HASHER,
        &admin,
        &new_user("encoder1", Role::Encoder),
    )
    .unwrap();
    assert_eq!(created.user.role, Role::Encoder);
    assert!(created.user.must_change_password);
    assert!(
        created.recovery_code.is_none(),
        "only Administrators get codes"
    );
    let (by, after): (i64, String) =
        s.db.connection()
            .query_row(
                "SELECT user_id, after_json FROM audit_log WHERE action = 'users.create' \
             ORDER BY id DESC LIMIT 1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
    assert_eq!(by, admin.user_id);
    assert!(after.contains(r#""role":"encoder""#), "{after}");
    assert!(
        after.contains(r#""change_required_at_login":true"#),
        "{after}"
    );
}

#[test]
fn only_a_role_with_users_manage_can_change_accounts() {
    let (mut s, admin) = with_admin();
    let treasurer = create_user(
        &mut s.db,
        &HASHER,
        &admin,
        &new_user("treasurer", Role::Treasurer),
    )
    .unwrap();
    let audit_before = count(&s.db, "SELECT count(*) FROM audit_log");
    for role in [Role::Treasurer, Role::Encoder, Role::Viewer] {
        let actor = Actor {
            user_id: treasurer.user.id,
            role,
        };
        let error =
            create_user(&mut s.db, &HASHER, &actor, &new_user("x", Role::Viewer)).unwrap_err();
        assert!(matches!(error, StorageError::PermissionDenied), "{error:?}");
        let error = deactivate(&mut s.db, &actor, admin.user_id).unwrap_err();
        assert!(matches!(error, StorageError::PermissionDenied), "{error:?}");
        let error = change_role(
            &mut s.db,
            &HASHER,
            &actor,
            treasurer.user.id,
            Role::Administrator,
        )
        .unwrap_err();
        assert!(matches!(error, StorageError::PermissionDenied), "{error:?}");
    }
    assert_eq!(count(&s.db, "SELECT count(*) FROM users"), 2);
    assert_eq!(count(&s.db, "SELECT count(*) FROM audit_log"), audit_before);
}

#[test]
fn usernames_are_unique_ignoring_case() {
    let (mut s, admin) = with_admin();
    create_user(
        &mut s.db,
        &HASHER,
        &admin,
        &new_user("Encoder1", Role::Encoder),
    )
    .unwrap();
    let error = create_user(
        &mut s.db,
        &HASHER,
        &admin,
        &new_user("encoder1", Role::Viewer),
    )
    .unwrap_err();
    assert!(matches!(error, StorageError::UsernameTaken), "{error:?}");
}

#[test]
fn bad_details_and_short_passwords_are_refused() {
    let (mut s, admin) = with_admin();
    for (username, full_name, password) in [
        ("", "Name", PASSWORD),
        ("two words", "Name", PASSWORD),
        (&*"u".repeat(33), "Name", PASSWORD),
        ("ok", "  ", PASSWORD),
        ("ok", "Name", "short"),
    ] {
        let details = NewUser {
            username,
            full_name,
            role: Role::Viewer,
            password,
        };
        let error = create_user(&mut s.db, &HASHER, &admin, &details).unwrap_err();
        assert!(
            matches!(
                error,
                StorageError::InvalidUserDetails { .. } | StorageError::Rule(_)
            ),
            "{error:?}"
        );
    }
    assert_eq!(count(&s.db, "SELECT count(*) FROM users"), 1);
}

#[test]
fn the_last_active_administrator_cannot_be_deactivated_or_demoted() {
    let (mut s, admin) = with_admin();
    let error = deactivate(&mut s.db, &admin, admin.user_id).unwrap_err();
    assert!(
        matches!(error, StorageError::LastAdministrator),
        "{error:?}"
    );
    let error =
        change_role(&mut s.db, &HASHER, &admin, admin.user_id, Role::Treasurer).unwrap_err();
    assert!(
        matches!(error, StorageError::LastAdministrator),
        "{error:?}"
    );
    assert_eq!(active_administrators(s.db.connection()).unwrap(), 1);

    // With a second active Administrator, the first can be changed.
    let second = create_user(
        &mut s.db,
        &HASHER,
        &admin,
        &new_user("admin2", Role::Administrator),
    )
    .unwrap();
    assert!(second.recovery_code.is_some());
    deactivate(&mut s.db, &admin, admin.user_id).unwrap();
    assert_eq!(active_administrators(s.db.connection()).unwrap(), 1);

    // Now the second one is the last.
    let second_actor = Actor {
        user_id: second.user.id,
        role: Role::Administrator,
    };
    let error = deactivate(&mut s.db, &second_actor, second.user.id).unwrap_err();
    assert!(
        matches!(error, StorageError::LastAdministrator),
        "{error:?}"
    );
}

#[test]
fn becoming_an_administrator_issues_a_code_and_leaving_removes_it() {
    let (mut s, admin) = with_admin();
    let user = create_user(
        &mut s.db,
        &HASHER,
        &admin,
        &new_user("treasurer", Role::Treasurer),
    )
    .unwrap();
    let code = change_role(
        &mut s.db,
        &HASHER,
        &admin,
        user.user.id,
        Role::Administrator,
    )
    .unwrap()
    .unwrap();
    let stored: Option<String> =
        s.db.connection()
            .query_row(
                "SELECT recovery_code_hash FROM users WHERE id = ?1",
                [user.user.id],
                |r| r.get(0),
            )
            .unwrap();
    assert_eq!(HASHER.verify(code.as_str(), &stored.unwrap()), Ok(true));

    assert!(
        change_role(&mut s.db, &HASHER, &admin, user.user.id, Role::Viewer)
            .unwrap()
            .is_none()
    );
    let stored: Option<String> =
        s.db.connection()
            .query_row(
                "SELECT recovery_code_hash FROM users WHERE id = ?1",
                [user.user.id],
                |r| r.get(0),
            )
            .unwrap();
    assert_eq!(stored, None);
    assert_eq!(
        get_user(s.db.connection(), user.user.id).unwrap().role,
        Role::Viewer
    );

    let (before, after): (String, String) =
        s.db.connection()
            .query_row(
                "SELECT before_json, after_json FROM audit_log WHERE action = 'users.change_role' \
             ORDER BY id DESC LIMIT 1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
    assert!(before.contains(r#""role":"administrator""#), "{before}");
    assert!(after.contains(r#""role":"viewer""#), "{after}");
    assert!(after.contains(r#""recovery_set":false"#), "{after}");
}

#[test]
fn deactivating_a_user_ends_their_session() {
    let (mut s, admin) = with_admin();
    create_user(
        &mut s.db,
        &HASHER,
        &admin,
        &new_user("encoder1", Role::Encoder),
    )
    .unwrap();
    let mut auth = Authenticator::new(HASHER);
    let session = auth
        .login(&mut s.db, "encoder1", PASSWORD, Moment::now())
        .unwrap();
    deactivate(&mut s.db, &admin, session.user().id).unwrap();
    let reason: String =
        s.db.connection()
            .query_row(
                "SELECT end_reason FROM sessions WHERE id = ?1",
                [session.id()],
                |r| r.get(0),
            )
            .unwrap();
    assert_eq!(reason, "locked");
    let error = auth
        .login(&mut s.db, "encoder1", PASSWORD, Moment::now())
        .unwrap_err();
    assert!(matches!(error, StorageError::LoginFailed), "{error:?}");
    assert!(
        !users::get_user(s.db.connection(), session.user().id)
            .unwrap()
            .is_active
    );
}

#[test]
fn the_audit_chain_verifies_after_all_account_changes() {
    let (mut s, admin) = with_admin();
    let user = create_user(
        &mut s.db,
        &HASHER,
        &admin,
        &new_user("viewer1", Role::Viewer),
    )
    .unwrap();
    change_role(&mut s.db, &HASHER, &admin, user.user.id, Role::Encoder).unwrap();
    deactivate(&mut s.db, &admin, user.user.id).unwrap();
    let report = s.db.verify_audit_chain().unwrap();
    assert!(report.status().is_intact());
    assert_eq!(
        audit_actions(&s.db),
        [
            "users.create",
            "auth.recovery_issued",
            "users.create",
            "users.change_role",
            "users.deactivate",
        ]
    );
}
