//! User accounts and the role rules (M1-06): the first Administrator, the
//! last active Administrator, permission checks in the services, and audit
//! entries without secrets. Synthetic data, temporary folders, in-memory key.

#![allow(clippy::unwrap_used)]

use chrono::Utc;
use tempfile::TempDir;
use treasurer_core::Role;
use treasurer_core::auth::{CredentialHasher, HashCost, Moment};
use treasurer_storage::users::{
    self, active_administrators, change_role, create_first_administrator, create_user, deactivate,
    get_user, list_users, reset_password,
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
        &new_user("treasurer1", Role::Treasurer),
    )
    .unwrap();
    assert_eq!(created.user.role, Role::Treasurer);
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
    assert!(after.contains(r#""role":"treasurer""#), "{after}");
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
            create_user(&mut s.db, &HASHER, &actor, &new_user("x", Role::Treasurer)).unwrap_err();
        assert!(matches!(error, StorageError::PermissionDenied), "{error:?}");
        let error =
            reset_password(&mut s.db, &HASHER, &actor, treasurer.user.id, Utc::now()).unwrap_err();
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
        &new_user("Treasurer1", Role::Treasurer),
    )
    .unwrap();
    let error = create_user(
        &mut s.db,
        &HASHER,
        &admin,
        &new_user("treasurer1", Role::Administrator),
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
            role: Role::Treasurer,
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
        change_role(&mut s.db, &HASHER, &admin, user.user.id, Role::Treasurer)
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
        Role::Treasurer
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
    assert!(after.contains(r#""role":"treasurer""#), "{after}");
    assert!(after.contains(r#""recovery_set":false"#), "{after}");
}

#[test]
fn deactivating_a_user_ends_their_session() {
    let (mut s, admin) = with_admin();
    create_user(
        &mut s.db,
        &HASHER,
        &admin,
        &new_user("treasurer1", Role::Treasurer),
    )
    .unwrap();
    let mut auth = Authenticator::new(HASHER);
    let session = auth
        .login(&mut s.db, "treasurer1", PASSWORD, Moment::now())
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
        .login(&mut s.db, "treasurer1", PASSWORD, Moment::now())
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
        &new_user("treasurer1", Role::Treasurer),
    )
    .unwrap();
    reset_password(&mut s.db, &HASHER, &admin, user.user.id, Utc::now()).unwrap();
    change_role(
        &mut s.db,
        &HASHER,
        &admin,
        user.user.id,
        Role::Administrator,
    )
    .unwrap();
    deactivate(&mut s.db, &admin, user.user.id).unwrap();
    let report = s.db.verify_audit_chain().unwrap();
    assert!(report.status().is_intact());
    assert_eq!(
        audit_actions(&s.db),
        [
            "users.create",
            "auth.recovery_issued",
            "users.create",
            "users.password_reset",
            "users.change_role",
            "auth.recovery_issued",
            "users.deactivate",
        ]
    );
}

/// Test data set-up only: an Encoder or Viewer account can no longer be
/// created (decision 0011), so one is made as a Treasurer and given the old
/// role directly, like an account made before that decision.
fn give_legacy_role(db: &Database, user_id: i64, role: Role) {
    db.connection()
        .execute(
            "UPDATE users SET role_id = (SELECT id FROM roles WHERE key = ?1) WHERE id = ?2",
            (role.key(), user_id),
        )
        .unwrap();
}

#[test]
fn only_the_administrator_and_treasurer_roles_can_be_given() {
    let (mut s, admin) = with_admin();
    let treasurer = create_user(
        &mut s.db,
        &HASHER,
        &admin,
        &new_user("treasurer", Role::Treasurer),
    )
    .unwrap();
    let users_before = count(&s.db, "SELECT count(*) FROM users");
    let audit_before = count(&s.db, "SELECT count(*) FROM audit_log");
    for role in [Role::Encoder, Role::Viewer] {
        let error = create_user(&mut s.db, &HASHER, &admin, &new_user("other", role)).unwrap_err();
        assert!(
            matches!(error, StorageError::RoleNotAssignable { .. }),
            "{error:?}"
        );
        let error = change_role(&mut s.db, &HASHER, &admin, treasurer.user.id, role).unwrap_err();
        assert!(
            matches!(error, StorageError::RoleNotAssignable { .. }),
            "{error:?}"
        );
    }
    assert_eq!(count(&s.db, "SELECT count(*) FROM users"), users_before);
    assert_eq!(count(&s.db, "SELECT count(*) FROM audit_log"), audit_before);
    assert_eq!(
        get_user(s.db.connection(), treasurer.user.id).unwrap().role,
        Role::Treasurer
    );
}

#[test]
fn an_existing_encoder_or_viewer_account_keeps_working_and_can_be_moved() {
    let (mut s, admin) = with_admin();
    let mut auth = Authenticator::new(HASHER);
    for (name, role) in [("encoder1", Role::Encoder), ("viewer1", Role::Viewer)] {
        let user = create_user(&mut s.db, &HASHER, &admin, &new_user(name, Role::Treasurer))
            .unwrap()
            .user;
        give_legacy_role(&s.db, user.id, role);
        let session = auth
            .login(&mut s.db, name, PASSWORD, Moment::now())
            .unwrap();
        assert_eq!(session.role(), role);
        assert!(
            list_users(s.db.connection())
                .unwrap()
                .iter()
                .any(|listed| listed.id == user.id && listed.role == role)
        );
        assert_eq!(
            change_role(&mut s.db, &HASHER, &admin, user.id, Role::Treasurer).unwrap(),
            None
        );
        assert_eq!(
            get_user(s.db.connection(), user.id).unwrap().role,
            Role::Treasurer
        );
    }
}

#[test]
fn users_are_listed_active_first_then_by_role_and_username() {
    let (mut s, admin) = with_admin();
    for name in ["zed", "bea", "old"] {
        create_user(&mut s.db, &HASHER, &admin, &new_user(name, Role::Treasurer)).unwrap();
    }
    let old = list_users(s.db.connection())
        .unwrap()
        .into_iter()
        .find(|user| user.username == "old")
        .unwrap();
    deactivate(&mut s.db, &admin, old.id).unwrap();
    let names: Vec<String> = list_users(s.db.connection())
        .unwrap()
        .into_iter()
        .map(|user| user.username)
        .collect();
    assert_eq!(names, ["admin", "bea", "zed", "old"]);
}

#[test]
fn a_password_reset_gives_a_temporary_password_that_must_be_changed() {
    let (mut s, admin) = with_admin();
    let user = create_user(
        &mut s.db,
        &HASHER,
        &admin,
        &new_user("treasurer1", Role::Treasurer),
    )
    .unwrap()
    .user;
    let mut auth = Authenticator::new(HASHER);
    // A locked-out account with an open session.
    let session = auth
        .login(&mut s.db, "treasurer1", PASSWORD, Moment::now())
        .unwrap();
    s.db.connection()
        .execute(
            "UPDATE users SET failed_attempts = 5, locked_until = '2999-01-01T00:00:00Z', \
             must_change_password = 0 WHERE id = ?1",
            [user.id],
        )
        .unwrap();
    let audit_before = count(&s.db, "SELECT count(*) FROM audit_log");

    let temporary = reset_password(&mut s.db, &HASHER, &admin, user.id, Utc::now()).unwrap();

    // The open session ended and the lockout is cleared.
    let reason: String =
        s.db.connection()
            .query_row(
                "SELECT end_reason FROM sessions WHERE id = ?1",
                [session.id()],
                |r| r.get(0),
            )
            .unwrap();
    assert_eq!(reason, "locked");
    let (attempts, locked, stored): (i64, Option<String>, String) =
        s.db.connection()
            .query_row(
                "SELECT failed_attempts, locked_until, password_hash FROM users WHERE id = ?1",
                [user.id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .unwrap();
    assert_eq!((attempts, locked), (0, None));
    assert!(stored.starts_with("$argon2id$"));
    assert_eq!(HASHER.verify(temporary.as_str(), &stored), Ok(true));

    // The old password no longer works; the temporary one must be changed.
    let error = auth
        .login(&mut s.db, "treasurer1", PASSWORD, Moment::now())
        .unwrap_err();
    assert!(matches!(error, StorageError::LoginFailed), "{error:?}");
    let session = auth
        .login(&mut s.db, "treasurer1", temporary.as_str(), Moment::now())
        .unwrap();
    assert!(session.must_change_password());

    // Only account entries, and no secret in any of them.
    let actions: Vec<String> = audit_actions(&s.db)
        .into_iter()
        .skip(usize::try_from(audit_before).unwrap())
        .collect();
    assert_eq!(
        actions[..2],
        ["users.password_reset", "auth.session_closed"]
    );
    assert!(
        actions
            .iter()
            .all(|action| action.starts_with("users.") || action.starts_with("auth.")),
        "{actions:?}"
    );
    let values = audit_values(&s.db);
    assert!(!values.contains(temporary.as_str()));
    assert!(!values.contains("$argon2"));
    let (by, before, after): (i64, String, String) =
        s.db.connection()
            .query_row(
                "SELECT user_id, before_json, after_json FROM audit_log \
                 WHERE action = 'users.password_reset'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .unwrap();
    assert_eq!(by, admin.user_id);
    assert!(
        before.contains(r#""change_required_at_login":false"#),
        "{before}"
    );
    assert!(
        after.contains(r#""change_required_at_login":true"#),
        "{after}"
    );
    assert!(s.db.verify_audit_chain().unwrap().status().is_intact());
}

#[test]
fn a_reset_is_refused_for_administrators_your_own_account_and_deactivated_accounts() {
    let (mut s, admin) = with_admin();
    let second_admin = create_user(
        &mut s.db,
        &HASHER,
        &admin,
        &new_user("admin2", Role::Administrator),
    )
    .unwrap()
    .user;
    let old = create_user(
        &mut s.db,
        &HASHER,
        &admin,
        &new_user("old", Role::Treasurer),
    )
    .unwrap()
    .user;
    deactivate(&mut s.db, &admin, old.id).unwrap();
    let audit_before = count(&s.db, "SELECT count(*) FROM audit_log");
    for target in [admin.user_id, second_admin.id, old.id] {
        let error = reset_password(&mut s.db, &HASHER, &admin, target, Utc::now()).unwrap_err();
        assert!(
            matches!(error, StorageError::PasswordResetNotAllowed { .. }),
            "{error:?}"
        );
    }
    let error = reset_password(&mut s.db, &HASHER, &admin, 9999, Utc::now()).unwrap_err();
    assert!(matches!(error, StorageError::UserNotFound), "{error:?}");
    assert_eq!(count(&s.db, "SELECT count(*) FROM audit_log"), audit_before);
}

#[test]
fn an_existing_encoder_or_viewer_password_can_be_reset() {
    let (mut s, admin) = with_admin();
    let user = create_user(
        &mut s.db,
        &HASHER,
        &admin,
        &new_user("viewer1", Role::Treasurer),
    )
    .unwrap()
    .user;
    give_legacy_role(&s.db, user.id, Role::Viewer);
    let temporary = reset_password(&mut s.db, &HASHER, &admin, user.id, Utc::now()).unwrap();
    let mut auth = Authenticator::new(HASHER);
    let session = auth
        .login(&mut s.db, "viewer1", temporary.as_str(), Moment::now())
        .unwrap();
    assert_eq!(session.role(), Role::Viewer);
    assert!(session.must_change_password());
}
